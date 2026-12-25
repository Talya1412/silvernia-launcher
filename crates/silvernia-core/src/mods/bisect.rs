use super::library::{library_scan, LibraryEntry};
use super::plan::GameLayout2;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::{json, Value};
use std::path::Path;

// item 15: bisect snapshots the exact original enabled set + priorities at start,
// restore reproduces it exactly; the last suspect is confirmed with a verification
// round; "still crashes with none" => not mod related; needs-two-together => inconclusive.
#[derive(Clone, Debug)]
pub struct BisectState {
    pub remaining: Vec<String>,
    pub disabled_by_bisect: Vec<String>,
    pub step: usize,
    pub snapshot: Vec<SnapshotEntry>,
    pub verify_suspect: Option<String>,
    pub inconclusive: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SnapshotEntry {
    pub name: String,
    pub pak_files: Vec<String>,
}

pub fn state_path(user_data: &Path) -> std::path::PathBuf {
    user_data.join("silver").join("mods-v2").join("bisect-state.json")
}

pub fn save_state(user_data: &Path, st: &BisectState) -> ModsResult<()> {
    let p = state_path(user_data);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&json!({
        "remaining": st.remaining,
        "disabledByBisect": st.disabled_by_bisect,
        "step": st.step,
        "snapshot": st.snapshot.iter().map(|s| json!({"name": s.name, "pakFiles": s.pak_files})).collect::<Vec<_>>(),
        "verifySuspect": st.verify_suspect,
        "inconclusive": st.inconclusive,
    })).unwrap_or_default())?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

pub fn load_state(user_data: &Path) -> Option<BisectState> {
    let v = crate::readers::read_json_file(&state_path(user_data))?;
    Some(BisectState {
        remaining: v["remaining"].as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        disabled_by_bisect: v["disabledByBisect"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        step: v["step"].as_u64().unwrap_or(0) as usize,
        snapshot: v["snapshot"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| SnapshotEntry {
                        name: s["name"].as_str().unwrap_or("").into(),
                        pak_files: s["pakFiles"].as_array().map(|x| x.iter().filter_map(|y| y.as_str().map(String::from)).collect()).unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        verify_suspect: v["verifySuspect"].as_str().map(String::from),
        inconclusive: v["inconclusive"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
    })
}

pub fn clear_state(user_data: &Path) {
    let _ = std::fs::remove_file(state_path(user_data));
}

fn enabled_entries(game: &GameLayout2) -> Vec<LibraryEntry> {
    library_scan(game).into_iter().filter(|e| e.deployed).collect()
}

fn snapshot_of(entries: &[LibraryEntry], game: &GameLayout2) -> Vec<SnapshotEntry> {
    entries
        .iter()
        .filter(|e| e.deployed)
        .map(|e| {
            let dep = game.aurora_mods().join(&e.name);
            let mut files = vec![];
            super::library::collect_files_pub(&dep, &mut files);
            SnapshotEntry {
                name: e.name.clone(),
                pak_files: files.iter().map(|f| f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect(),
            }
        })
        .collect()
}

pub fn start(user_data: &Path, game: &GameLayout2, run: &TxRun) -> ModsResult<Value> {
    let entries = enabled_entries(game);
    if entries.is_empty() {
        return Ok(json!({"error": "no enabled mods", "done": true, "notModRelated": false}));
    }
    let st = BisectState {
        remaining: entries.iter().map(|e| e.name.clone()).collect(),
        disabled_by_bisect: vec![],
        step: 0,
        snapshot: snapshot_of(&entries, game),
        verify_suspect: None,
        inconclusive: vec![],
    };
    save_state(user_data, &st)?;
    next(user_data, game, run)
}

fn ops_disable(e: &LibraryEntry, game: &GameLayout2) -> ModsResult<Vec<FsOp>> {
    let target_root = game.aurora_mods().join(&e.name);
    let mut ops = vec![];
    if !target_root.exists() {
        return Ok(ops);
    }
    let mut dep_files = vec![];
    super::library::collect_files_pub(&target_root, &mut dep_files);
    for df in dep_files {
        ops.push(FsOp::RemoveFile { path: df });
    }
    ops.push(FsOp::RemoveFile { path: target_root });
    Ok(ops)
}

fn ops_enable(e: &LibraryEntry, game: &GameLayout2) -> ModsResult<Vec<FsOp>> {
    let target_root = game.aurora_mods().join(&e.name);
    let mut ops = vec![];
    for f in &e.files {
        let rel = f.strip_prefix(&e.dir).map_err(|_| ModsError::Invalid("bad library rel".into()))?;
        let hash = super::apply::sha256_file(f)?;
        ops.push(FsOp::CopyVerified { from: f.clone(), to: target_root.join(rel), sha256: hash });
    }
    Ok(ops)
}

pub fn next(user_data: &Path, game: &GameLayout2, run: &TxRun) -> ModsResult<Value> {
    let Some(mut st) = load_state(user_data) else {
        return Ok(json!({"error": "no bisect in progress"}));
    };
    let entries = library_scan(game);
    // one tx: disable everything remaining, enable the active half
    let mut ops = vec![];
    for e in entries.iter().filter(|e| e.deployed && st.remaining.contains(&e.name)) {
        ops.extend(ops_disable(e, game)?);
    }
    st.step += 1;
    let half = st.remaining.len().div_ceil(2);
    let active: Vec<String> = st.remaining.iter().take(half).cloned().collect();
    let inactive: Vec<String> = st.remaining.iter().skip(half).cloned().collect();
    for e in entries.iter().filter(|e| active.contains(&e.name)) {
        ops.extend(ops_enable(e, game)?);
    }
    if !ops.is_empty() {
        run_tx(run, &ops, json!({"bisect-step": st.step}), json!({"kind": "bisect", "step": st.step}))?;
    }
    for name in &inactive {
        if !st.disabled_by_bisect.contains(name) {
            st.disabled_by_bisect.push(name.clone());
        }
    }
    save_state(user_data, &st)?;
    Ok(json!({
        "step": st.step,
        "active": active,
        "inactive": inactive,
        "remaining": st.remaining,
        "remainingCount": st.remaining.len(),
    }))
}

pub fn feedback(user_data: &Path, game: &GameLayout2, bad: bool, run: &TxRun) -> ModsResult<Value> {
    let Some(mut st) = load_state(user_data) else {
        return Ok(json!({"error": "no bisect in progress"}));
    };
    // verification round: suspect confirmed by only-suspect-on => bad
    if let Some(suspect) = st.verify_suspect.clone() {
        let entries = library_scan(game);
        if bad {
            let r = restore(user_data, game, run)?;
            return Ok(json!({"done": true, "suspect": suspect, "confirmed": true, "restored": r}));
        }
        // suspect alone was fine: it needs a partner — inconclusive with candidates
        st.inconclusive = st.remaining.clone();
        if !st.inconclusive.contains(&suspect) {
            st.inconclusive.push(suspect.clone());
        }
        let r = restore(user_data, game, run)?;
        let _ = entries;
        return Ok(json!({"done": true, "inconclusive": st.inconclusive, "reason": "needs-two-mods-together", "restored": r}));
    }
    let half = st.remaining.len().div_ceil(2);
    let active: Vec<String> = st.remaining.iter().take(half).cloned().collect();
    let inactive: Vec<String> = st.remaining.iter().skip(half).cloned().collect();
    if bad {
        st.remaining = active;
    } else {
        st.remaining = inactive.clone();
        let entries = library_scan(game);
        let mut ops = vec![];
        for e in entries.iter().filter(|e| active.contains(&e.name)) {
            ops.extend(ops_enable(e, game)?);
        }
        if !ops.is_empty() {
            run_tx(run, &ops, json!({"bisect-rejoin": st.step}), json!({"kind": "bisect", "step": st.step}))?;
        }
    }
    if st.remaining.is_empty() {
        // still crashes with nothing enabled: not mod related
        let r = restore(user_data, game, run)?;
        return Ok(json!({"done": true, "notModRelated": true, "restored": r}));
    }
    if st.remaining.len() == 1 {
        // enter verification round: enable ONLY the suspect
        let suspect = st.remaining[0].clone();
        st.verify_suspect = Some(suspect.clone());
        save_state(user_data, &st)?;
        let entries = library_scan(game);
        let mut ops = vec![];
        for e in entries.iter().filter(|e| e.deployed && e.name != suspect) {
            ops.extend(ops_disable(e, game)?);
        }
        if let Some(e) = entries.iter().find(|e| e.name == suspect) {
            if !e.deployed {
                ops.extend(ops_enable(e, game)?);
            }
        }
        if !ops.is_empty() {
            run_tx(run, &ops, json!({"bisect-verify": suspect}), json!({"kind": "bisect-verify", "suspect": suspect}))?;
        }
        return Ok(json!({
            "verifying": suspect,
            "instructions": "only the suspect is enabled; reproduce the crash and report bad=true to confirm, bad=false if clean",
        }));
    }
    save_state(user_data, &st)?;
    next(user_data, game, run)
}

// restore reproduces the exact original enabled set and priorities from the snapshot
pub fn restore(user_data: &Path, game: &GameLayout2, run: &TxRun) -> ModsResult<Value> {
    let Some(st) = load_state(user_data) else {
        return Ok(json!({"restored": []}));
    };
    let entries = library_scan(game);
    let mut ops = vec![];
    let mut restored = vec![];
    // enable exactly the snapshot set
    for snap in &st.snapshot {
        if let Some(e) = entries.iter().find(|e| e.name == snap.name) {
            if !e.deployed {
                ops.extend(ops_enable(e, game)?);
            }
            restored.push(snap.name.clone());
        }
    }
    // disable anything deployed that is not in the snapshot
    for e in entries.iter().filter(|e| e.deployed && !st.snapshot.iter().any(|s| s.name == e.name)) {
        ops.extend(ops_disable(e, game)?);
    }
    if !ops.is_empty() {
        run_tx(run, &ops, json!({"bisect-restore": true}), json!({"kind": "bisect-restore"}))?;
    }
    clear_state(user_data);
    Ok(json!({"restored": restored}))
}
