//! Workshop download transfer control: per-mod progress, pause/resume, cancellation,
//! throughput sampling, and bandwidth caps. The registry intentionally exposes only
//! numeric progress fields over IPC; never paths, URLs, file names, or credentials.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const PAUSE_SLICE: Duration = Duration::from_millis(50);
const CAP_SLICE: Duration = Duration::from_millis(100);
const MAX_FILE_PAUSE: Duration = Duration::from_secs(15 * 60);
const MAX_COVER_PAUSE: Duration = Duration::from_secs(2);
const MAX_LIMIT_KIB: u64 = 1_048_576;

struct Shared {
    mod_id: i64,
    cancel: crate::net::CancelToken,
    active: AtomicBool,
    paused: AtomicBool,
    bytes: AtomicU64,
    total: AtomicU64,
    speed_bps: AtomicU64,
    limit_kib: AtomicU64,
}

impl Shared {
    fn new(mod_id: i64) -> Self {
        Self {
            mod_id,
            cancel: crate::net::CancelToken::new(),
            active: AtomicBool::new(true),
            paused: AtomicBool::new(false),
            bytes: AtomicU64::new(0),
            total: AtomicU64::new(0),
            speed_bps: AtomicU64::new(0),
            limit_kib: AtomicU64::new(0),
        }
    }
}

fn registry() -> &'static Mutex<HashMap<i64, Arc<Shared>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<i64, Arc<Shared>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn registry_lock() -> MutexGuard<'static, HashMap<i64, Arc<Shared>>> {
    registry().lock().unwrap_or_else(|e| e.into_inner())
}

/// Scoped registration for one transfer. Drop removes only this exact registration,
/// so a stale guard can never delete or control a newer transfer for the same mod.
pub(crate) struct TransferGuard {
    mod_id: i64,
    shared: Arc<Shared>,
}

impl TransferGuard {
    pub(crate) fn control(&self) -> TransferControl {
        TransferControl {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        self.shared.active.store(false, Ordering::SeqCst);
        self.shared.speed_bps.store(0, Ordering::SeqCst);
        let mut reg = registry_lock();
        if matches!(reg.get(&self.mod_id), Some(cur) if Arc::ptr_eq(cur, &self.shared)) {
            reg.remove(&self.mod_id);
        }
    }
}

pub(crate) fn begin(mod_id: i64) -> Result<TransferGuard, String> {
    if mod_id <= 0 {
        return Err("invalid mod id".into());
    }
    let shared = Arc::new(Shared::new(mod_id));
    let mut reg = registry_lock();
    if reg.contains_key(&mod_id) {
        return Err("transfer-active".into());
    }
    reg.insert(mod_id, Arc::clone(&shared));
    Ok(TransferGuard { mod_id, shared })
}

#[derive(Clone)]
pub(crate) struct TransferControl {
    shared: Arc<Shared>,
}

impl TransferControl {
    pub(crate) fn is_cancelled(&self) -> bool {
        self.shared.cancel.is_cancelled()
    }

    pub(crate) fn make_progress(&self, cover: bool) -> crate::net::ProgressCb {
        let shared = Arc::clone(&self.shared);
        let sample = Arc::new(Mutex::new(None::<ProgressSample>));
        Box::new(move |done, total| record_progress(&shared, &sample, cover, done, total))
    }
}

impl crate::workshopdl::DownloadControl for TransferControl {
    fn cancel_token(&self) -> crate::net::CancelToken {
        self.shared.cancel.clone()
    }

    fn progress_cb(&self, cover: bool) -> Option<crate::net::ProgressCb> {
        Some(self.make_progress(cover))
    }
}

struct ProgressSample {
    start: Instant,
    base_bytes: u64,
    last_bytes: u64,
    last_time: Instant,
    paused_for: Duration,
}

impl ProgressSample {
    fn new(done: u64) -> Self {
        let now = Instant::now();
        Self {
            start: now,
            base_bytes: done,
            last_bytes: done,
            last_time: now,
            paused_for: Duration::ZERO,
        }
    }
}

fn sample_lock<'a>(
    sample: &'a Arc<Mutex<Option<ProgressSample>>>,
) -> MutexGuard<'a, Option<ProgressSample>> {
    sample.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait_while_paused(shared: &Shared, cover: bool, sample: &mut ProgressSample) {
    if !shared.paused.load(Ordering::SeqCst) {
        return;
    }
    shared.speed_bps.store(0, Ordering::SeqCst);
    let max_pause = if cover {
        MAX_COVER_PAUSE
    } else {
        MAX_FILE_PAUSE
    };
    let began = Instant::now();
    while shared.paused.load(Ordering::SeqCst) && !shared.cancel.is_cancelled() {
        let elapsed = began.elapsed();
        if elapsed >= max_pause {
            // A cover image must never hold an install hostage; primary archives also
            // use a finite pause interval so a forgotten transfer eventually resumes.
            shared.paused.store(false, Ordering::SeqCst);
            break;
        }
        std::thread::sleep(PAUSE_SLICE.min(max_pause - elapsed));
    }
    let waited = began.elapsed();
    if !waited.is_zero() {
        sample.paused_for = sample.paused_for.saturating_add(waited);
        sample.last_time = Instant::now();
    }
}

fn sleep_cap_slice(
    shared: &Shared,
    cover: bool,
    mut remaining: Duration,
    sample: &mut ProgressSample,
) {
    while !remaining.is_zero() {
        if shared.cancel.is_cancelled() {
            return;
        }
        if shared.paused.load(Ordering::SeqCst) {
            wait_while_paused(shared, cover, sample);
            continue;
        }
        let step = remaining.min(CAP_SLICE);
        std::thread::sleep(step);
        remaining = remaining.saturating_sub(step);
    }
}

fn apply_bandwidth_cap(shared: &Shared, cover: bool, sample: &mut ProgressSample) {
    let limit_bps = shared
        .limit_kib
        .load(Ordering::SeqCst)
        .checked_mul(1024)
        .filter(|v| *v > 0);
    let Some(limit_bps) = limit_bps else {
        return;
    };
    let elapsed = sample.start.elapsed().saturating_sub(sample.paused_for);
    if elapsed.is_zero() {
        return;
    }
    let received = sample.last_bytes.saturating_sub(sample.base_bytes);
    let allowed = limit_bps as f64 * elapsed.as_secs_f64();
    if (received as f64) <= allowed {
        return;
    }
    let wait = Duration::from_secs_f64(((received as f64) - allowed) / limit_bps as f64);
    sleep_cap_slice(shared, cover, wait, sample);
}

fn record_progress(
    shared: &Arc<Shared>,
    sample: &Arc<Mutex<Option<ProgressSample>>>,
    cover: bool,
    done: u64,
    total: u64,
) {
    shared.bytes.store(done, Ordering::SeqCst);
    shared.total.store(total, Ordering::SeqCst);
    if shared.cancel.is_cancelled() {
        shared.speed_bps.store(0, Ordering::SeqCst);
        return;
    }

    let mut guard = sample_lock(sample);
    if guard.is_none() {
        *guard = Some(ProgressSample::new(done));
    }
    let Some(sample) = guard.as_mut() else {
        return;
    };

    let now = Instant::now();
    let elapsed = now.saturating_duration_since(sample.last_time);
    if !elapsed.is_zero() {
        let delta = done.saturating_sub(sample.last_bytes);
        if delta > 0 {
            let bps = (delta as f64 / elapsed.as_secs_f64()).round().max(0.0) as u64;
            shared.speed_bps.store(bps, Ordering::SeqCst);
        }
    }
    sample.last_bytes = done;
    sample.last_time = now;

    wait_while_paused(shared, cover, sample);
    if !shared.cancel.is_cancelled() {
        apply_bandwidth_cap(shared, cover, sample);
    }
}

fn snapshot(mod_id: i64, ok: bool, shared: Option<&Arc<Shared>>) -> Value {
    if let Some(s) = shared {
        let paused = s.paused.load(Ordering::SeqCst);
        json!({
            "ok": ok,
            "active": s.active.load(Ordering::SeqCst),
            "modId": s.mod_id,
            "bytes": s.bytes.load(Ordering::SeqCst),
            "total": s.total.load(Ordering::SeqCst),
            "speedBps": if paused { 0 } else { s.speed_bps.load(Ordering::SeqCst) },
            "paused": paused,
            "limitKib": s.limit_kib.load(Ordering::SeqCst),
        })
    } else {
        json!({
            "ok": ok,
            "active": false,
            "modId": mod_id,
            "bytes": 0,
            "total": 0,
            "speedBps": 0,
            "paused": false,
            "limitKib": 0,
        })
    }
}

fn inactive(mod_id: i64, ok: bool) -> Value {
    snapshot(mod_id.max(0), ok, None)
}

pub(crate) fn handle(req: &Value) -> Value {
    let action = req
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("status");
    let valid_action = matches!(action, "status" | "pause" | "resume" | "cancel" | "limit");
    let mod_id = req.get("modId").and_then(|v| v.as_i64()).filter(|v| *v > 0);
    let Some(mod_id) = mod_id else {
        return inactive(0, false);
    };
    if !valid_action {
        return inactive(mod_id, false);
    }

    let shared = {
        let reg = registry_lock();
        reg.get(&mod_id).cloned()
    };
    if action == "status" {
        return snapshot(mod_id, true, shared.as_ref());
    }
    let Some(shared) = shared else {
        // Fail closed for stale mod identities: control actions never create state.
        return inactive(mod_id, false);
    };

    let ok = match action {
        "pause" => {
            shared.paused.store(true, Ordering::SeqCst);
            true
        }
        "resume" => {
            shared.paused.store(false, Ordering::SeqCst);
            true
        }
        "cancel" => {
            shared.paused.store(false, Ordering::SeqCst);
            shared.speed_bps.store(0, Ordering::SeqCst);
            shared.cancel.cancel();
            true
        }
        "limit" => {
            let Some(limit) = req
                .get("limitKib")
                .and_then(|v| v.as_u64())
                .filter(|v| *v <= MAX_LIMIT_KIB)
            else {
                return snapshot(mod_id, false, Some(&shared));
            };
            shared.limit_kib.store(limit, Ordering::SeqCst);
            true
        }
        _ => false,
    };
    snapshot(mod_id, ok, Some(&shared))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    fn test_mod_id() -> i64 {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        1_000_000_000_000
            + (std::process::id() as i64 * 10_000)
            + SEQ.fetch_add(1, Ordering::SeqCst) as i64
    }

    #[test]
    fn ipc_shape_is_numeric_and_fail_closed() {
        let bad = handle(&json!({"action":"cancel","modId":0}));
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["active"], false);
        for key in [
            "ok", "active", "modId", "bytes", "total", "speedBps", "paused", "limitKib",
        ] {
            assert!(bad.get(key).is_some(), "missing {key}");
        }
        assert_eq!(bad.as_object().map(|o| o.len()), Some(8));
        let stale = handle(&json!({"action":"pause","modId":test_mod_id()}));
        assert_eq!(stale["ok"], false);
        assert_eq!(stale["active"], false);
    }

    #[test]
    fn guard_actions_and_scoped_removal() {
        let id = test_mod_id();
        let guard = begin(id).unwrap();
        assert!(begin(id).is_err());
        assert_eq!(
            handle(&json!({"action":"pause","modId":id}))["paused"],
            true
        );
        assert_eq!(
            handle(&json!({"action":"resume","modId":id}))["paused"],
            false
        );
        assert_eq!(
            handle(&json!({"action":"limit","modId":id,"limitKib":512}))["limitKib"],
            512
        );
        assert_eq!(handle(&json!({"action":"cancel","modId":id}))["ok"], true);
        assert!(guard.control().is_cancelled());
        drop(guard);
        let after = handle(&json!({"action":"status","modId":id}));
        assert_eq!(after["ok"], true);
        assert_eq!(after["active"], false);
    }

    #[test]
    fn synthetic_progress_updates_only_numeric_state() {
        let id = test_mod_id();
        let guard = begin(id).unwrap();
        let control = guard.control();
        let cb = control.make_progress(false);
        cb(512, 4096);
        std::thread::sleep(Duration::from_millis(30));
        cb(1536, 4096);
        let status = handle(&json!({"action":"status","modId":id}));
        assert_eq!(status["bytes"], 1536);
        assert_eq!(status["total"], 4096);
        assert!(status["speedBps"].as_u64().unwrap_or(0) > 0);
        drop(guard);
    }
}
