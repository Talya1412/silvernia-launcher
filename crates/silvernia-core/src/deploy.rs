use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn q(zh: &str, en: &str) -> Value {
    json!({"zh": zh, "en": en})
}

pub fn qi(t: &str) -> Value {
    json!({"zh": t, "en": t})
}

pub fn ua_layout(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let project = root.join("SilverPalace");
    let bin = root.join("SilverPalace").join("Binaries").join("Win64");
    let saved = project.join("Saved");
    (bin, project, saved)
}

fn is_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_file()).unwrap_or(false)
}


fn is_dir_real(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false)
}

pub fn fmt_time(ms: u64, vi: bool) -> String {
    let (y, mo, d, h, mi, _s) = local_civil((ms / 1000) as i64);
    if vi {
        format!("{:02}:{:02} {:02}/{:02}/{}", h, mi, d, mo, y)
    } else {
        format!("{}-{:02}-{:02} {:02}:{:02}", y, mo, d, h, mi)
    }
}

pub fn locale_string(ms: u64, vi: bool) -> String {
    let (y, mo, d, h, mi, s) = local_civil((ms / 1000) as i64);
    if vi {
        format!("{}:{:02}:{:02} {}/{}/{}", h, mi, s, d, mo, y)
    } else {
        format!("{}/{}/{} {}:{:02}:{:02}", y, mo, d, h, mi, s)
    }
}

pub fn local_civil(secs: i64) -> (i64, u32, u32, i64, i64, i64) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
        let days = secs.div_euclid(86400);
        let tod = secs.rem_euclid(86400);
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let yy = if m <= 2 { y + 1 } else { y };
        let utc = SYSTEMTIME {
            wYear: yy as u16,
            wMonth: m as u16,
            wDayOfWeek: 0,
            wDay: d as u16,
            wHour: (tod / 3600) as u16,
            wMinute: ((tod % 3600) / 60) as u16,
            wSecond: (tod % 60) as u16,
            wMilliseconds: 0,
        };
        let mut local = SYSTEMTIME::default();
        if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_ok() {
            return (local.wYear as i64, local.wMonth as u32, local.wDay as u32, local.wHour as i64, local.wMinute as i64, local.wSecond as i64);
        }
        (yy, m as u32, d as u32, tod / 3600, (tod % 3600) / 60, tod % 60)
    }
    #[cfg(not(windows))]
    {
        let days = secs.div_euclid(86400);
        let tod = secs.rem_euclid(86400);
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let yy = if m <= 2 { y + 1 } else { y };
        (yy, m as u32, d as u32, tod / 3600, (tod % 3600) / 60, tod % 60)
    }
}

pub fn session_start(line: &str) -> u64 {
    let re = regex::Regex::new(r"^\s*(\d{4})-(\d\d)-(\d\d)[ T](\d\d):(\d\d):(\d\d)").unwrap();
    let x = match re.captures(line) {
        Some(x) => x,
        None => return 0,
    };
    let y: i64 = x[1].parse().unwrap_or(0);
    let mo: u32 = x[2].parse().unwrap_or(0);
    let d: u32 = x[3].parse().unwrap_or(0);
    let h: i64 = x[4].parse().unwrap_or(0);
    let mi: i64 = x[5].parse().unwrap_or(0);
    let s: i64 = x[6].parse().unwrap_or(0);
    match crate::detail::local_civil_to_epoch_pub(y, mo, d, h, mi, s) {
        Some(secs) => (secs as u64) * 1000,
        None => 0,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mounts {
    pub found: u64,
    pub mounted: Vec<String>,
    pub failed: Vec<String>,
}

pub fn parse_mount_log(text: &str) -> Mounts {
    fold_mount_lines(|visit| {
        for line in text.split("\r\n").flat_map(|part| part.split('\n')) {
            visit(line);
        }
        Ok(())
    }).unwrap_or_default()
}

// Keep one matcher and result accumulator for the entire snapshot. Both
// the in-memory reference and streaming diagnostics feed exactly this logic.
fn fold_mount_lines(
    visit_lines: impl FnOnce(&mut dyn FnMut(&str)) -> std::io::Result<()>,
) -> std::io::Result<Mounts> {
    let mut mounted: Vec<String> = vec![];
    let mut mounted_lc: Vec<String> = vec![];
    let mut failed: Vec<String> = vec![];
    let mut failed_lc: Vec<String> = vec![];
    let mut found: u64 = 0;
    let base = |v: &str| v.replace('\\', "/").split('/').next_back().unwrap_or("").trim().to_string();
    let re_ok_mounted = regex::Regex::new(r"(?i)\bOK already mounted:\s*(.+?\.pak)\s+order=").unwrap();
    let re_mount = regex::Regex::new(r"(?i)\bMount\([^)]*\)\s+(.+?\.pak)\b.*?->\s*(OK|FAILED)\b").unwrap();
    let re_summary = regex::Regex::new(r"(?i)\bsummary:.*\bfound_mods=(\d+)").unwrap();
    visit_lines(&mut |line| {
        if let Some(x) = re_ok_mounted.captures(line) {
            let n = base(&x[1]);
            let lc = n.to_lowercase();
            if !mounted_lc.contains(&lc) {
                mounted_lc.push(lc.clone());
                mounted.push(n.clone());
            }
            if let Some(pos) = failed_lc.iter().position(|f| f == &lc) {
                failed_lc.remove(pos);
                failed.remove(pos);
            }
        } else if let Some(x) = re_mount.captures(line) {
            let n = base(&x[1]);
            let lc = n.to_lowercase();
            if x[2].eq_ignore_ascii_case("OK") {
                if !mounted_lc.contains(&lc) {
                    mounted_lc.push(lc.clone());
                    mounted.push(n.clone());
                }
                if let Some(pos) = failed_lc.iter().position(|f| f == &lc) {
                    failed_lc.remove(pos);
                    failed.remove(pos);
                }
            } else if !mounted_lc.contains(&lc) && !failed_lc.contains(&lc) {
                failed_lc.push(lc);
                failed.push(n);
            }
        } else if let Some(x) = re_summary.captures(line) {
            found = found.max(x[1].parse().unwrap_or(0));
        }
    })?;
    Ok(Mounts { found, mounted, failed })
}

/// Never retain an entire growing log, nor a single pathological record.
/// Ordinary records (up to 256 KiB including their delimiter) preserve their
/// original order. Ignore an overlong line rather than joining its fragments.
fn read_mount_snapshot(reader: impl std::io::BufRead) -> std::io::Result<Mounts> {
    use std::io::{BufRead, Read};
    const MAX_LINE: u64 = 256 * 1024;
    let mut reader = reader;
    let mut line = Vec::with_capacity(8192);
    fold_mount_lines(|visit| {
        loop {
            line.clear();
            let n = Read::by_ref(&mut reader).take(MAX_LINE + 1).read_until(b'\n', &mut line)?;
            if n == 0 { return Ok(()); }
            if n as u64 > MAX_LINE {
                if !line.ends_with(b"\n") { reader.skip_until(b'\n')?; }
                continue;
            }
            let raw = line.strip_suffix(b"\n").unwrap_or(&line);
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let text = std::str::from_utf8(raw).map_err(|_| std::io::ErrorKind::InvalidData)?;
            visit(text);
        }
    })
}

pub fn read_mounts(bin_dir: &Path, since: u64) -> Option<Value> {
    if since == 0 {
        return None;
    }
    let file = bin_dir.join("sp_pak_mount.log");
    let st = std::fs::metadata(&file).ok()?;
    let mtime = st.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    if (mtime as i64) < (since as i64) - 2000 {
        return None;
    }
    use std::io::Read;
    let m = std::fs::File::open(&file)
        // A log appended during export is a new snapshot, not more work for this one.
        .and_then(|f| read_mount_snapshot(std::io::BufReader::new(f.take(st.len()))))
        .unwrap_or_default();
    Some(json!({
        "time": mtime,
        "found": m.found,
        "mounted": m.mounted,
        "failed": m.failed
    }))
}

pub fn mount_state(info: &Value) -> &'static str {
    let m = info.get("mounts").and_then(|x| x.get("mounted")).and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
    let n = info.get("paks").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let bad = info.get("mounts").and_then(|x| x.get("failed")).and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
    if m > 0 && n > 0 {
        if m >= n && bad == 0 { "all" } else { "some" }
    } else {
        ""
    }
}

pub fn mount_text(info: &Value, time: u64) -> Value {
    let empty: Vec<Value> = vec![];
    let list: Vec<String> = info.get("mounts").and_then(|x| x.get("mounted")).and_then(|x| x.as_array()).unwrap_or(&empty).iter().map(|v| v.as_str().unwrap_or("").to_string()).collect();
    let bad: Vec<String> = info.get("mounts").and_then(|x| x.get("failed")).and_then(|x| x.as_array()).map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    let m = list.len();
    let n = info.get("paks").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let fz = if bad.is_empty() { String::new() } else { format!("（失败：{}）", bad.join("、")) };
    let fv = if bad.is_empty() { String::new() } else { format!("; lỗi: {}", bad.join(", ")) };
    if m >= n && bad.is_empty() {
        q(
            &format!("sp_pak_mount 日志确认游戏已在 {} 的会话中挂载 {}/{} 个 PAK：{}。", fmt_time(time, false), m, n, list.join("、")),
            &format!("Nhật ký sp_pak_mount xác nhận game đã gắn {}/{} PAK trong phiên {}: {}.", m, n, fmt_time(time, true), list.join(", ")),
        )
    } else {
        q(
            &format!("sp_pak_mount 日志显示 {} 的会话中只挂载了 {}/{} 个 PAK：{}{}。", fmt_time(time, false), m, n, list.join("、"), fz),
            &format!("Nhật ký sp_pak_mount cho thấy phiên {} chỉ gắn {}/{} PAK: {}{}.", fmt_time(time, true), m, n, list.join(", "), fv),
        )
    }
}

pub fn xi_read(path: &Path) -> Option<(Vec<String>, String, u64)> {
    let st = std::fs::metadata(path).ok()?;
    let mtime_ms = st.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    let size = st.len() as usize;
    let take = size.min(512 * 1024);
    let mut f = std::fs::File::open(path).ok()?;
    use std::io::{Read, Seek, SeekFrom};
    f.seek(SeekFrom::Start((size - take) as u64)).ok()?;
    let mut buf = vec![0u8; take];
    f.read_exact(&mut buf).ok()?;
    let text = if buf.len() > 1 && buf[1] == 0 {
        let (pairs, _) = buf.as_chunks::<2>();
        let u16s: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(&buf).to_string()
    };
    let lines: Vec<String> = text.split("\r\n").flat_map(|l| l.split('\n')).map(|s| s.to_string()).collect();
    let secs = (mtime_ms / 1000) as i64;
    let mspart = (mtime_ms % 1000) as u32;
    Some((lines, crate::detail::iso_format_pub(secs, mspart), mtime_ms))
}

pub fn loader_log_path(bin_dir: &Path) -> PathBuf {
    let name = if ve_autoreload(bin_dir) { "ModLoader.log" } else { "Everlight.log" };
    bin_dir.join(name)
}

pub fn cg(bin_dir: &Path) -> Value {
    let log = loader_log_path(bin_dir);
    let read = if is_file(&log) { xi_read(&log) } else { None };
    let lines: Vec<String> = read.as_ref().map(|(l, _, _)| l.clone()).unwrap_or_default();
    let mut n = lines.len() as i64 - 1;
    let re_host = regex::Regex::new(r#"(?i)<(?:Proxy|Everlight):\d+>: .*loaded\. host=\"SilverPalaceClient-Win64-Shipping\.exe\""#).unwrap();
    while n >= 0 && !re_host.is_match(&lines[n as usize]) {
        n -= 1;
    }
    let s: Vec<String> = if n < 0 { vec![] } else { lines[(n as usize)..].to_vec() };
    let joined = s.join("\n");
    let re_pakscan = regex::Regex::new(r"(?i)<PakScan:\d+>: .*SilverPalace[\\/]Content[\\/]Paks\b").unwrap();
    let o = s.iter().find(|e| re_pakscan.is_match(e));
    let initialized = regex::Regex::new(r"<Everlight:\d+>: Everlight finished\.").unwrap().is_match(&joined);
    let re_engine = regex::Regex::new(r"(?i)(?:Everlight|HotReload)EngineLib-x64\.asi").unwrap();
    let r = s.iter().rev().find(|e| re_engine.is_match(e));
    let pid = regex::Regex::new(r"(?i)\bpid=(\d+)\b").unwrap().captures(s.first().map(|x| x.as_str()).unwrap_or("")).and_then(|c| c[1].parse::<u64>().ok()).filter(|&c| c > 0 && c <= 4294967295);
    let sess = session_start(s.first().map(|x| x.as_str()).unwrap_or(""));
    let mounts = read_mounts(bin_dir, sess);
    let scan_status = if o.is_some() {
        "recorded"
    } else if initialized {
        let has_mounts = mounts.as_ref().and_then(|m| m.get("mounted")).and_then(|m| m.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_mounts { "recorded" } else { "not-recorded" }
    } else {
        "unknown"
    };
    let directory_event = match o {
        Some(line) => {
            if regex::Regex::new(r"(?i)Hid the .*listing").unwrap().is_match(line) { "listing-filtered" } else { "directory-activity" }
        }
        None => "unknown",
    };
    let engine_load = match r {
        Some(line) => {
            if regex::Regex::new(r"(?i)not present|skipping").unwrap().is_match(line) {
                "skipped"
            } else if regex::Regex::new(r"(?i)fail|error").unwrap().is_match(line) {
                "failed"
            } else if regex::Regex::new(r"(?i)\bloaded\b").unwrap().is_match(line) {
                "loaded"
            } else {
                "unknown"
            }
        }
        None => "unknown",
    };
    let loader_version = regex::Regex::new(r"(?i)Everlight ([\d.]+) (?:wrapper .*? )?loaded\.").unwrap().captures(&joined).map(|c| c[1].to_string());
    let configured = regex::Regex::new(r#"(?i)Config loaded\.[^\n]*folder=\"([^\"\\/\r\n]+)\""#).unwrap().captures(&joined).map(|c| c[1].to_string());
    let log_time = match &read {
        Some((lines, time, _)) if lines.len() > 1 || !lines[0].is_empty() => Value::String(time.clone()),
        _ => Value::Null,
    };
    let mut out = json!({
        "sessionStart": sess,
        "mounts": mounts,
        "logTime": log_time,
        "configuredFolder": configured,
        "initialized": initialized,
        "scanStatus": scan_status,
        "directoryEvent": directory_event,
        "engineLoad": engine_load
    });
    if let Some(p) = pid {
        out["pid"] = json!(p);
    }
    if let Some(v) = loader_version {
        out["loaderVersion"] = json!(v);
    }
    out
}

pub fn zt(target: &str) -> String {
    if target == "Everlight/Plugins/ipc.asi" {
        "ModLoader/Plugins/ModNotices.disabled".to_string()
    } else {
        target.replace("EverlightEngineLib-x64.asi", "HotReloadEngineLib-x64.asi").replace("Everlight", "ModLoader")
    }
}

pub const FE: &str = "ue4ss/Mods/AutoReload";

pub fn ve_autoreload(bin_dir: &Path) -> bool {
    is_file(&bin_dir.join(FE).join("installed-by-toolbox.json"))
}

pub fn engine_log_candidates(bin_dir: &Path) -> Vec<(PathBuf, u64)> {
    let sub = if ve_autoreload(bin_dir) { zt("Everlight") } else { "Everlight".to_string() };
    let mut out = vec![];
    for dir in ["", sub.as_str(), &format!("{}/Logs", sub)] {
        let p = if dir.is_empty() { bin_dir.join("EverlightEngineLib-x64.log") } else { bin_dir.join(dir).join("EverlightEngineLib-x64.log") };
        if is_file(&p) {
            if let Ok(st) = std::fs::metadata(&p) {
                if st.len() > 0 {
                    if let Ok(mt) = st.modified() {
                        if let Ok(d) = mt.duration_since(std::time::UNIX_EPOCH) {
                            out.push((p, d.as_millis() as u64));
                        }
                    }
                }
            }
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out
}

pub fn gg(bin_dir: &Path, since: u64) -> Option<Value> {
    let cands = engine_log_candidates(bin_dir);
    let (path, mtime) = cands.into_iter().next()?;
    if since == 0 || (mtime as i64) < (since as i64) - 2000 {
        return None;
    }
    let (lines, time, _) = xi_read(&path)?;
    let re_read = regex::Regex::new(r"(?i)=== mod manager|scan: \d+ pak\(s\)|game-mounted mod:").unwrap();
    if !lines.iter().any(|c| re_read.is_match(c)) {
        return None;
    }
    let mut n = lines.len() as i64 - 1;
    while n >= 0 && !lines[n as usize].contains("=== mod manager ===") {
        n -= 1;
    }
    let s: Vec<String> = lines[(n.max(0) as usize)..].to_vec();
    let re_shortcut = regex::Regex::new(r"\|\s*([\w+\-.\[\] ]{1,32})\s*=\s*hot reload").unwrap();
    let shortcut = s.iter().filter_map(|c| re_shortcut.captures(c)).map(|c| c[1].trim().to_string()).next();
    let mut mounted: Vec<String> = vec![];
    let mut failures: Vec<String> = vec![];
    let mut scans: u64 = 0;
    let re_mounted = regex::Regex::new(r"(?i)\bgame-mounted mod:\s*(.+?\.pak)\b").unwrap();
    let re_scan = regex::Regex::new(r"(?i)\bscan: \d+ pak\(s\) on disk").unwrap();
    let re_fail = regex::Regex::new(r"HOOK FAILED|reload FAILED|FPakPlatformFile not found|stays on until restart|components stay on the old mesh").unwrap();
    for c in &s {
        if let Some(m) = re_mounted.captures(c) {
            if mounted.len() < 200 {
                let base = m[1].replace('\\', "/");
                let base = base.rsplit('/').next().unwrap_or("").to_string();
                if !mounted.contains(&base) {
                    mounted.push(base);
                }
            }
        }
        if re_scan.is_match(c) {
            scans += 1;
        }
        if let Some(f) = re_fail.captures(c) {
            if failures.len() < 20 {
                failures.push(f[0].to_string());
            }
        }
    }
    let mut out = json!({
        "logTime": time,
        "reloadScans": scans,
        "mountEvidence": mounted,
        "failures": failures
    });
    if let Some(sc) = shortcut {
        out["shortcut"] = json!(sc);
    }
    Some(out)
}

pub struct EmScan {
    pub active_folder: String,
    pub paks: u64,
    pub disabled: u64,
    pub bili_script_enabled: bool,
    pub other_paks: u64,
    pub incomplete: u64,
    pub metadata: u64,
    pub files: Vec<Value>,
    pub truncated: bool,
    pub errors: Vec<Value>,
}

pub fn em_scan(paks_dir: &Path, active: &str, other: Option<&str>) -> EmScan {
    let mut files: Vec<Value> = vec![];
    let mut errors: Vec<Value> = vec![];
    let mut paks: u64 = 0;
    let mut disabled: u64 = 0;
    let mut other_paks: u64 = 0;
    let mut incomplete: u64 = 0;
    let mut metadata: u64 = 0;
    let mut truncated = false;
    let mut bili = false;
    #[allow(clippy::too_many_arguments)]
    fn walk(
        base: &Path,
        rel: &str,
        count_mods: bool,
        depth: u32,
        files: &mut Vec<Value>,
        errors: &mut Vec<Value>,
        paks: &mut u64,
        disabled: &mut u64,
        other: &mut u64,
        incomplete: &mut u64,
        metadata: &mut u64,
        truncated: &mut bool,
        bili: &mut bool,
    ) {
        let dir = if rel.is_empty() { base.to_path_buf() } else { base.join(rel) };
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                if errors.len() < 40 {
                    errors.push(json!({"path": rel, "code": format!("{}", e.kind())}));
                }
                return;
            }
        };
        let mut file_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut entries = vec![];
        for ent in rd.flatten() {
            entries.push(ent);
        }
        for ent in &entries {
            if ent.file_type().map(|t| t.is_file()).unwrap_or(false) {
                file_names.insert(ent.file_name().to_string_lossy().to_lowercase());
            }
        }
        let mut stems: std::collections::HashSet<String> = std::collections::HashSet::new();
        let re_pak = regex::Regex::new(r"(?i)\.(pak(?:\.disabled)?|utoc|ucas)$").unwrap();
        for ent in &entries {
            let name = ent.file_name().to_string_lossy().to_string();
            if !ent.file_type().map(|t| t.is_file()).unwrap_or(false) || !re_pak.is_match(&name) {
                continue;
            }
            let stem = {
                let lc = name.to_lowercase();
                let lc = lc.strip_suffix(".disabled").unwrap_or(&lc).to_string();
                match lc.rfind('.') {
                    Some(i) => lc[..i].to_string(),
                    None => lc,
                }
            };
            stems.insert(stem);
            if files.len() >= 3000 {
                *truncated = true;
                continue;
            }
            let rel_path = if rel.is_empty() { name.clone() } else { format!("{}/{}", rel, name) };
            match ent.metadata() {
                Ok(md) => {
                    let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| crate::detail::iso_format_pub((d.as_millis() / 1000) as i64, (d.as_millis() % 1000) as u32)).unwrap_or_default();
                    files.push(json!({"path": rel_path, "bytes": md.len(), "modified": mtime}));
                }
                Err(e) => {
                    if errors.len() < 40 {
                        errors.push(json!({"path": rel_path, "code": format!("{}", e.kind())}));
                    }
                }
            }
        }
        for stem in &stems {
            let has_pak = file_names.contains(&format!("{}.pak", stem));
            let has_disabled = file_names.contains(&format!("{}.pak.disabled", stem));
            if !count_mods {
                if has_pak {
                    *other += 1;
                }
                continue;
            }
            if has_pak && stem.to_lowercase() == "z_luaappold_21474835_p" {
                *bili = true;
            }
            if has_pak {
                *paks += 1;
            }
            if has_disabled {
                *disabled += 1;
            }
            let utoc = file_names.contains(&format!("{}.utoc", stem));
            let ucas = file_names.contains(&format!("{}.ucas", stem));
            if has_pak == has_disabled || utoc != ucas {
                *incomplete += 1;
            }
        }
        if count_mods && !stems.is_empty() && (file_names.contains("tags.json") || file_names.contains(".qaqm-dx12-pak.json")) {
            *metadata += 1;
        }
        for ent in &entries {
            let ft = match ent.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if ft.is_dir() && !ft.is_symlink() {
                if depth >= 6 {
                    *truncated = true;
                    continue;
                }
                let child = if rel.is_empty() { ent.file_name().to_string_lossy().to_string() } else { format!("{}/{}", rel, ent.file_name().to_string_lossy()) };
                walk(base, &child, count_mods, depth + 1, files, errors, paks, disabled, other, incomplete, metadata, truncated, bili);
            }
        }
    }
    if is_dir_real(&paks_dir.join(active)) {
        walk(paks_dir, active, true, 0, &mut files, &mut errors, &mut paks, &mut disabled, &mut other_paks, &mut incomplete, &mut metadata, &mut truncated, &mut bili);
    }
    if let Some(o) = other {
        if is_dir_real(&paks_dir.join(o)) {
            walk(paks_dir, o, false, 0, &mut files, &mut errors, &mut paks, &mut disabled, &mut other_paks, &mut incomplete, &mut metadata, &mut truncated, &mut bili);
        }
    }
    EmScan { active_folder: active.to_string(), paks, disabled, bili_script_enabled: bili, other_paks, incomplete, metadata, files, truncated, errors }
}

pub const RN: [(&str, &str, &str); 3] = [
    ("EverlightEngineLib-x64.asi", "Everlight/EverlightEngineLib-x64.asi", "c9839a373ed6cf8abf8052966c7d719445a0aaa93ffca1255049c8d1f0ef7d48"),
    ("Plugins/ipc.asi", "Everlight/Plugins/ipc.asi", "0c9f54e5767aac95f17fd68d2173afcdbb4b7091dedddc2be666211ccb3d8100"),
    ("Configurations/Everlight.sig", "Everlight/Configuration/Everlight.sig", "3463785fb9ee0fc5c4901686613e33fd5c49deee9fd978691bfe6180b548d73a"),
];

pub fn sig_hash(path: &Path) -> Option<String> {
    if !is_file(path) {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    if path.extension().map(|e| e == "sig" || e == "cfg").unwrap_or(false) {
        let s = String::from_utf8_lossy(&data).replace("\r\n", "\n");
        let latin: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
        return Some(crate::status::sha256_bytes(&latin));
    }
    Some(crate::status::sha256_file(path))
}

pub fn hot_issues(bin_dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let auto = ve_autoreload(bin_dir);
    for (_, target, sha) in RN {
        let t = if auto { zt(target) } else { target.to_string() };
        let p = bin_dir.join(t.replace('/', "\\"));
        let bad = match std::fs::read(&p) {
            Ok(data) => {
                let h = if target == "Everlight/Configuration/Everlight.sig" {
                    let s = String::from_utf8_lossy(&data).replace("\r\n", "\n");
                    let latin: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
                    crate::status::sha256_bytes(&latin)
                } else {
                    crate::status::sha256_bytes(&data)
                };
                h != sha
            }
            Err(_) => true,
        };
        if bad {
            out.push(t);
        }
    }
    out
}

pub fn ye_hotreload(root: &Path) -> bool {
    let marker = root.join(".sp-hot-reload");
    match std::fs::read_to_string(&marker) {
        Ok(text) => text == "Silver Palace Toolbox / Aurora 2.4.0",
        Err(_) => false,
    }
}

pub const AR_DLL: &str = "afeb1cdda9cac1cba7cd80c9f363b074f96cb71ce814150a193ee988c93d00bf";
pub const AR_LUA: &str = "3276ffcceacec03bfddb905fd519db9c2cf8a1e5f5148cdc70d0f93bce69adac";
pub const AR_EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub const AR_OLD: [(&str, &str); 7] = [
    ("4b1f1c717fe7c58361a0174e3108b03b88138ba45116b2bbe21c1e2624843b65", "31d043df59b8486f37654785d887423f0a069bae7da5ca313ef46380bc8282ec"),
    ("3c1110c16645a3a34b94ea71a65fdf4b489420aecefe852315fb1697c404f38a", "e93daa59c0bdd44351e75fecaad32f03a24d3668254a06bec9f52e7cc655c07d"),
    ("3c1110c16645a3a34b94ea71a65fdf4b489420aecefe852315fb1697c404f38a", "6dd27d1c95936675aed1637843659fec35bde9683035947ef88f5c5fd6852eb3"),
    ("e04521e354f43394b4ee8fdb4235b71d7ae531753fc81fbd55a09c2c0e57fc2c", "d873f641c27ce956cea9f2e640b3ad7591dd8ee764ec417cd59a007696937fec"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "7ee7d82a2ed725fc411c1f67221629b1087b523c915560a3c3dc5110900cb3fd"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "6ed57be1b40a9f9e538b79b94bf382fdb99d530943a8a99e9696d3d1a8ca22e9"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "dd75bc8bbff80dfde06862641ee4b836ef1d66aedb2394b44447d7a8e831570a"),
];

pub const MT_FILES: [&str; 5] = ["dwmapi.dll", "ue4ss/UE4SS.dll", "ue4ss/UE4SS-settings.ini", "ue4ss/UE4SS_SDK_Backends/UE4SS.json", "ue4ss/LICENSE"];

fn valid_key(k: &str) -> bool {
    matches!(k, "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12")
}

pub fn ta_keys(bin_dir: &Path) -> Result<Value, String> {
    let keys_file = bin_dir.join(FE).join("keys.txt");
    if !path_exists(&keys_file) {
        return Ok(json!({"toggle": "F12", "reload": "F10"}));
    }
    let st = std::fs::metadata(&keys_file).map_err(|e| e.to_string())?;
    let text = if st.len() <= 16 { std::fs::read_to_string(&keys_file).unwrap_or_default() } else { String::new() };
    let parts: Vec<&str> = text.split(' ').collect();
    let toggle = parts.first().copied().unwrap_or("");
    let reload = parts.get(1).copied().unwrap_or("");
    let third = parts.get(2).copied();
    let ashley = match third {
        None => None,
        Some("ashley") => Some(json!(true)),
        Some(s) => Some(json!(s)),
    };
    if !valid_key(toggle) || !valid_key(reload) || toggle == reload {
        return Err("conflict".into());
    }
    let reconstruct = match &ashley {
        None => format!("{} {}", toggle, reload),
        Some(v) if v.as_str() == Some("local") => format!("{} {} local", toggle, reload),
        Some(v) if v.as_bool() == Some(true) => format!("{} {} ashley", toggle, reload),
        _ => format!("{} {}", toggle, reload),
    };
    if text != reconstruct {
        return Err("conflict".into());
    }
    let mut out = json!({"toggle": toggle, "reload": reload});
    if let Some(a) = ashley {
        out["ashleyReturn"] = a;
    }
    Ok(out)
}

pub fn ai_status(bin_dir: &Path) -> Option<&'static str> {
    let dir = bin_dir.join(FE);
    if !path_exists(&dir) {
        return Some("available");
    }
    let marker = dir.join("installed-by-toolbox.json");
    let marker_ok = std::fs::read_to_string(&marker).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| v.get("name").and_then(|x| x.as_str()).is_some() && v.get("added").and_then(|x| x.as_array()).is_some()).unwrap_or(false);
    if !marker_ok {
        return Some("damaged");
    }
    let hash_of = |name: &str| -> String {
        let p = dir.join(name.replace('/', "\\"));
        match std::fs::read(&p) {
            Ok(d) => crate::status::sha256_bytes(&d),
            Err(_) => String::new(),
        }
    };
    let dll = hash_of("AutoReload.dll");
    let lua = hash_of("Scripts/main.lua");
    let enabled = hash_of("enabled.txt");
    if enabled != AR_EMPTY {
        return Some("damaged");
    }
    for f in MT_FILES {
        if !is_file(&bin_dir.join(f.replace('/', "\\"))) {
            return Some("damaged");
        }
    }
    if ta_keys(bin_dir).is_err() {
        return Some("damaged");
    }
    if dll == AR_DLL && lua == AR_LUA && enabled == AR_EMPTY {
        return Some("enabled");
    }
    for (od, ol) in AR_OLD {
        if dll == od && lua == ol {
            return Some("update");
        }
    }
    Some("damaged")
}

pub fn am_log(bin_dir: &Path) -> Option<Value> {
    let log = bin_dir.join("ue4ss").join("UE4SS.log");
    if !is_file(&log) {
        return None;
    }
    let (lines, time, _) = xi_read(&log)?;
    let re_main = regex::Regex::new(r"\[AutoReload\] (ready|change received|restore requested|(?:toggle|reload) requested(?: F(?:1[0-2]|[1-9]))?|F7 reserved for MuninMenu|complete|partial|deferred|failed|unconfirmed|callback failed|outfit callback failed|adapter unavailable)\b").unwrap();
    let re_outfit = regex::Regex::new(r"\[AutoReload\] (outfit (?:wardrobe|munin|knit|body|gratia|ashley|bentham|tinsley|faessy|firtho|cordelia|alf|morgane|rosy|callback) (.+))$").unwrap();
    let re_stamp = regex::Regex::new(r"^\[(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d(?:\.\d{1,9})?)\]").unwrap();
    let mut events: Vec<(String, Option<String>)> = vec![];
    for line in &lines {
        let caps = re_main.captures(line).or_else(|| re_outfit.captures(line));
        let caps = match caps {
            Some(c) => c,
            None => continue,
        };
        let stamp = re_stamp.captures(line).map(|c| c[1].to_string());
        events.push((caps[1].to_string(), stamp));
    }
    if events.is_empty() {
        return None;
    }
    let names: Vec<String> = events.iter().map(|(e, _)| e.clone()).collect();
    let last_ready = names.iter().rposition(|e| e == "ready").map(|x| x as i64).unwrap_or(-1);
    let start = *[last_ready, events.len() as i64 - 80, 0].iter().max().unwrap() as usize;
    let sliced: Vec<String> = names[start..].to_vec();
    let timeline: Vec<Value> = events[start..]
        .iter()
        .map(|(e, t)| {
            let mut o = json!({"event": e});
            if let Some(ts) = t {
                o["localTime"] = json!(ts);
            }
            o
        })
        .collect();
    Some(json!({"time": time, "events": sliced, "timeline": timeline}))
}

pub fn sg_antidither(bin_dir: &Path) -> Option<bool> {
    let f = bin_dir.join("ue4ss").join("Mods").join("FreeCamDither").join("dither_state.txt");
    let st = std::fs::metadata(&f).ok()?;
    if !st.is_file() || st.len() > 3 {
        return None;
    }
    let text = std::fs::read_to_string(&f).ok()?;
    let re = regex::Regex::new(r"^[01](?:\r?\n)?$").unwrap();
    if re.is_match(&text) {
        Some(text.starts_with('1'))
    } else {
        None
    }
}

pub fn ka_components(root: &Path, bin_dir: &Path, autoreload: bool) -> Vec<(String, PathBuf)> {
    let i = |n: &str| bin_dir.join(if autoreload { zt(n) } else { n.to_string() }.replace('/', "\\"));
    let mut out: Vec<(String, PathBuf)> = vec![
        ("dbghelp.dll".into(), root.join("dbghelp.dll")),
        ("dbghelp.dll".into(), bin_dir.join("dbghelp.dll")),
        ("Everlight/Everlight.asi".into(), i("Everlight/Everlight.asi")),
        ("Everlight/Configuration/Everlight.cfg".into(), i("Everlight/Configuration/Everlight.cfg")),
        ("Everlight/Configuration/Everlight.sig".into(), i("Everlight/Configuration/Everlight.sig")),
    ];
    if !autoreload {
        out.push(("Everlight/Modules/sp_pak_mount.asi".into(), i("Everlight/Modules/sp_pak_mount.asi")));
    }
    out
}

pub fn za_marker(dir: &Path) -> Option<&'static str> {
    let read_first = |name: &str| -> Option<String> {
        let p = dir.join(name);
        if !is_file(&p) {
            return None;
        }
        std::fs::read_to_string(&p).ok().and_then(|t| t.split("\r\n").next().map(|s| s.trim().to_string()))
    };
    if read_first("installed-by-silverpalace-toolbox.txt").as_deref() == Some("silverpalace toolbox mod loader") {
        return Some("current");
    }
    if read_first("installed-by-aurora-chain.txt").as_deref() == Some("aurora silver palace pak chain") {
        return Some("legacy");
    }
    None
}

pub fn pa_identity(root: &Path) -> (String, Option<String>, Option<String>) {
    let conf = root.join("SDKGamedata").join("Version").join("game.conf.dat");
    let parsed: Value = (|| {
        let st = std::fs::metadata(&conf).ok()?;
        if !st.is_file() || st.len() > 256 * 1024 {
            return None;
        }
        let text = std::fs::read_to_string(&conf).ok()?;
        let first = text.trim_start_matches('\u{feff}').lines().next()?.trim().to_string();
        if !first.starts_with('[') {
            return None;
        }
        let arr: Value = serde_json::from_str(&first).ok()?;
        let mut out = json!({});
        if let Some(items) = arr.as_array() {
            for it in items {
                if let Some(obj) = it.as_object() {
                    for (k, v) in obj {
                        out[k] = v.clone();
                    }
                }
            }
        }
        Some(out)
    })()
    .unwrap_or(json!({}));
    let or_region = |v: Option<&str>| -> String {
        match v {
            None => "unknown".into(),
            Some(s) => {
                if regex::Regex::new(r"(?i)^cn[_-]?").unwrap().is_match(s) {
                    "cn".into()
                } else if regex::Regex::new(r"(?i)^(glb|global|os|oversea)").unwrap().is_match(s) {
                    "global".into()
                } else {
                    "unknown".into()
                }
            }
        }
    };
    let mut region = or_region(parsed.get("gamePackageRegion").and_then(|v| v.as_str()));
    if region == "unknown" {
        let (_, _, saved) = ua_layout(root);
        let env = std::fs::read_to_string(saved.join("Env").join("LaunchEnv.ini")).unwrap_or_default();
        let re = regex::Regex::new(r"(?im)^\s*LaunchRegion\s*=\s*(\S+)").unwrap();
        region = or_region(re.captures(&env).map(|c| c[1].to_string()).as_deref());
    }
    let mut platform = parsed.get("gamePackagePlatform").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
    let bili_name = regex::Regex::new(r"(?i)^bili(?:bili)?(?:[-_ ].*)?$").unwrap();
    let is_bili_platform = platform.as_deref().map(|p| bili_name.is_match(p)).unwrap_or(false);
    let (bin_dir, _, _) = ua_layout(root);
    let has_pcgame = is_file(&bin_dir.join("BLPlatform64").join("PCGamePlatform.exe"));
    let base_is_bili = root.file_name().map(|n| n.to_string_lossy().to_lowercase()) == Some("silver palace bilibili".into());
    let launcher_bili = {
        let mut found = false;
        if let Some(parent) = root.parent().and_then(|p| p.parent()) {
            if let Ok(rd) = std::fs::read_dir(parent) {
                let re_launcher = regex::Regex::new(r"(?i)^SilverPalaceLauncherBiliBili(?:[-_ ].*)?$").unwrap();
                for ent in rd.flatten() {
                    if re_launcher.is_match(&ent.file_name().to_string_lossy()) {
                        found = true;
                        break;
                    }
                }
            }
        }
        found
    };
    let channel_hint = base_is_bili || launcher_bili || has_pcgame;
    if region != "global" && platform.as_deref().map(|p| p.to_lowercase()) != Some("taptap".into()) && (is_bili_platform || channel_hint) {
        region = "cn".into();
        platform = Some("bilibili".into());
    }
    let version = parsed.get("gamePackageVersion").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
    (region, platform, version)
}

pub fn li_region(platform: Option<&str>, region: &str) -> Value {
    if platform == Some("bilibili") {
        return json!({"zh": "国服 · B服", "en": "Trung Quốc · Bilibili"});
    }
    let a = match region {
        "cn" => ("国服", "Trung Quốc"),
        "global" => ("国际服", "Quốc tế"),
        _ => ("未知区服", "Không rõ khu vực"),
    };
    let e = platform.map(|p| p.to_lowercase());
    let i = match e.as_deref() {
        Some("taptap") => Some(("TapTap", "TapTap")),
        Some("official") => Some(("官方", "Chính thức")),
        Some(other) => Some((other, other)),
        None => None,
    };
    match i {
        Some((iz, ie)) => json!({"zh": format!("{} · {}", a.0, iz), "en": format!("{} · {}", a.1, ie)}),
        None => json!({"zh": a.0, "en": a.1}),
    }
}

pub fn deploy_scan(root: &Path) -> Value {
    let (bin_dir, project_dir, saved_dir) = ua_layout(root);
    let autoreload = ve_autoreload(&bin_dir);
    let loader_dir = bin_dir.join(if autoreload { "ModLoader" } else { "Everlight" });
    let installed = za_marker(&loader_dir).is_some();
    let hot_reload = ye_hotreload(root);
    let mut comp_list = ka_components(root, &bin_dir, autoreload);
    let initial_set: std::collections::HashSet<String> = comp_list.iter().map(|(n, _)| n.clone()).collect();
    for (_, target, _) in RN {
        if target != "Everlight/Configuration/Everlight.sig" {
            comp_list.push((target.to_string(), bin_dir.join(if autoreload { zt(target) } else { target.to_string() }.replace('/', "\\"))));
        }
    }
    if autoreload {
        for f in ["AutoReload.dll", "Scripts/main.lua", "enabled.txt"] {
            comp_list.push((format!("{}/{}", FE, f), bin_dir.join(FE).join(f.replace('/', "\\"))));
        }
    }
    let mut missing: Vec<String> = vec![];
    let mut components: Vec<Value> = vec![];
    for (name, path) in &comp_list {
        let rel = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| path.to_string_lossy().to_string());
        let st = std::fs::metadata(path).ok().filter(|m| m.is_file());
        if st.is_none() && (hot_reload || initial_set.contains(name)) {
            missing.push(rel.clone());
        }
        let sha = st.as_ref().filter(|m| m.len() <= 16 * 1024 * 1024).and_then(|_| sig_hash(path));
        let rn_match = RN.iter().find(|(_, target, _)| target == name);
        let release = match rn_match {
            Some((_, target, sha256)) => {
                let matches = sha.as_deref() == Some(*sha256) || (target == &"Everlight/Configuration/Everlight.sig" && sha.as_deref() == Some(*sha256));
                if matches { Some("Aurora 2.4.0") } else { None }
            }
            None => None,
        };
        let group = if name.starts_with("ue4ss") {
            "AutoReload"
        } else if rn_match.is_some() && (name != "Everlight/Configuration/Everlight.sig" || hot_reload) {
            "HotReload"
        } else {
            "ModLoader"
        };
        let mut c = json!({
            "group": group,
            "path": rel,
            "present": st.is_some(),
        });
        if let Some(m) = &st {
            c["bytes"] = json!(m.len());
        }
        if let Some(h) = sha {
            c["sha256"] = json!(h);
        }
        if let Some(r) = release {
            c["release"] = json!(r);
        }
        components.push(c);
    }
    let paks_dir = project_dir.join("Content").join("Paks");
    let separated = crate::writes::separation::separated(root);
    let active_path = crate::mods::ti::TiGame::new(root).deployed_root(hot_reload);
    let active = active_path.file_name().and_then(|n| n.to_str()).unwrap_or(crate::mods::ti::PAKS_NORMAL);
    let aurora_linked = if !hot_reload { is_symlink(&paks_dir.join("AuroraMods")) } else { false };
    let other = if separated {
        None
    } else if hot_reload {
        Some("SilverPalaceMods")
    } else if aurora_linked {
        None
    } else {
        Some("AuroraMods")
    };
    let scan = em_scan(&paks_dir, active, other);
    let q = cg(&bin_dir);
    let session_start_ms = q.get("sessionStart").and_then(|v| v.as_u64()).unwrap_or(0);
    let engine_log = gg(&bin_dir, session_start_ms);
    let (region, platform, version) = pa_identity(root);
    let ver_file = saved_dir.join("Version").join("Version.txt");
    let resource_version = std::fs::metadata(&ver_file).ok().filter(|m| m.is_file() && m.len() <= 128).and_then(|_| {
        let text = std::fs::read_to_string(&ver_file).ok()?;
        let t = text.trim();
        let re = regex::Regex::new(r"^\d+(?:\.\d+){1,5}$").unwrap();
        if re.is_match(t) { Some(t.to_string()) } else { None }
    });
    let hot = if hot_reload { hot_issues(&bin_dir) } else { vec![] };
    let mut out = json!({
        "installed": installed,
        "missing": missing,
        "components": components,
        "region": region,
        "resourceVersion": resource_version,
        "auroraLinked": aurora_linked,
        "activeFolder": scan.active_folder,
        "paks": scan.paks,
        "disabled": scan.disabled,
        "biliScriptEnabled": scan.bili_script_enabled,
        "otherPaks": scan.other_paks,
        "incomplete": scan.incomplete,
        "metadata": scan.metadata,
        "files": scan.files,
        "truncated": scan.truncated,
        "errors": scan.errors,
        "hotReload": hot_reload,
        "reloadMode": if hot_reload { if autoreload { "toolbox-auto" } else { "aurora-manual" } } else { "off" },
        "hotIssues": hot,
        "engineLog": engine_log,
        "recentChanges": [],
        "lastAntiDither": sg_antidither(&bin_dir),
    });
    if let Some(p) = platform {
        out["platform"] = json!(p);
    }
    if let Some(v) = version {
        out["gameVersion"] = json!(v);
    }
    for (k, v) in q.as_object().unwrap() {
        out[k] = v.clone();
    }
    if autoreload {
        let keys = ta_keys(&bin_dir).unwrap_or(Value::Null);
        out["autoReload"] = json!({
            "status": ai_status(&bin_dir),
            "keys": keys,
            "log": am_log(&bin_dir)
        });
    }
    out
}

fn is_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn tmpdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sp-deploy-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn stamp(secs: i64) -> String {
        let (y, mo, d, h, mi, s) = local_civil(secs);
        format!("{}-{:02}-{:02} {:02}:{:02}:{:02}.000000000", y, mo, d, h, mi, s)
    }

    fn setup_loader_log(bin: &Path, started_secs: i64) {
        let text = format!(
            "{} [INFO] <Everlight:48>: Everlight 4.0.0 loaded. host=\"SilverPalaceClient-Win64-Shipping.exe\" pid=42\r\n{} [INFO] <Loader:114>: Loaded HotReloadEngineLib-x64.asi (base 0x1).\r\n{} [INFO] <Everlight:90>: Everlight finished.\r\n",
            stamp(started_secs),
            stamp(started_secs),
            stamp(started_secs)
        );
        std::fs::write(bin.join("ModLoader.log"), text).unwrap();
    }

    fn write_mount_log(bin: &Path) {
        let text = concat!(
            "=== sp_pak_mount.asi v1.2 started ===\r\n",
            "[+ 1750ms] [boot] OK already mounted: a_99_p.pak order=10703 ucas=OPEN\r\n",
            "[+ 1751ms] [boot] Mount(auto) D:/Silver Palace/mods/Alf Meo_100_P.pak base=500051 -> OK (ucas=OPEN)\r\n",
            "[+ 1752ms] [boot] Mount(../../../) D:/Silver Palace/mods/bad_1_P.pak base=500051 -> FAILED (ucas=UNMOUNTED)\r\n",
            "[+ 1753ms] [boot] summary: total_paks=25 max_official=2601 found_mods=3 already_mounted=1 newly_mounted=1\r\n"
        );
        std::fs::write(bin.join("sp_pak_mount.log"), text).unwrap();
    }

    #[test]
    fn mount_log_fresh_stale_partial() {
        let dir = tmpdir("mounts");
        let bin = dir.join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(bin.join(FE)).unwrap();
        std::fs::write(bin.join(FE).join("installed-by-toolbox.json"), "{}").unwrap();
        let now_ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as i64;
        let started_ms = (now_ms / 1000) * 1000 - 60000;
        setup_loader_log(&bin, started_ms / 1000);
        let mut info = cg(&bin);
        assert_eq!(info.get("scanStatus").and_then(|x| x.as_str()), Some("not-recorded"));
        assert_eq!(info.get("sessionStart").and_then(as_i64), Some(started_ms));
        assert_eq!(info.get("engineLoad").and_then(|x| x.as_str()), Some("loaded"));
        write_mount_log(&bin);
        let f = std::fs::File::options().write(true).open(bin.join("sp_pak_mount.log")).unwrap();
        f.set_modified(SystemTime::now()).unwrap();
        drop(f);
        info = cg(&bin);
        assert_eq!(info.get("scanStatus").and_then(|x| x.as_str()), Some("recorded"), "mount log next to the binaries must be read");
        let mounts = info.get("mounts").unwrap();
        let mounted: Vec<String> = mounts.get("mounted").and_then(|x| x.as_array()).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        assert_eq!(mounted, vec!["a_99_p.pak", "Alf Meo_100_P.pak"]);
        let failed: Vec<String> = mounts.get("failed").and_then(|x| x.as_array()).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        assert_eq!(failed, vec!["bad_1_P.pak"]);
        assert_eq!(mounts.get("found").and_then(|x| x.as_u64()), Some(3));
        let sess = info.get("sessionStart").and_then(as_i64).unwrap() as u64;
        let mut with_paks = info.clone();
        with_paks["paks"] = json!(2);
        assert_eq!(mount_state(&with_paks), "some", "failed PAKs must never report all");
        let mut no_fail = with_paks.clone();
        no_fail["mounts"]["failed"] = json!([]);
        assert_eq!(mount_state(&no_fail), "all");
        let mut three = info.clone();
        three["paks"] = json!(3);
        assert_eq!(mount_state(&three), "some");
        assert!(mount_text(&no_fail, sess).get("en").and_then(|x| x.as_str()).unwrap().contains("2/2 PAK"));
        let partial = mount_text(&three, sess).get("en").and_then(|x| x.as_str()).unwrap().to_string();
        assert!(partial.contains("chỉ gắn 2/3"));
        assert!(partial.contains("bad_1_P.pak"), "partial mount text must name the failed PAKs");
        assert!(partial.trim_end().ends_with('.'), "PAK list sentence must end with a period");
        let stale = SystemTime::now() - Duration::from_secs(3700);
        let f = std::fs::File::options().write(true).open(bin.join("sp_pak_mount.log")).unwrap();
        f.set_modified(stale).unwrap();
        drop(f);
        info = cg(&bin);
        assert!(info.get("mounts").map(|m| m.is_null()).unwrap_or(false), "mount log from an older session must be ignored");
        assert_eq!(info.get("scanStatus").and_then(|x| x.as_str()), Some("not-recorded"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn as_i64(v: &Value) -> Option<i64> {
        v.as_i64().or_else(|| v.as_u64().map(|x| x as i64)).or_else(|| v.as_f64().map(|x| x as i64))
    }

    #[test]
    fn engine_log_freshness() {
        let dir = tmpdir("engine");
        let bin = dir.join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(bin.join(FE)).unwrap();
        std::fs::write(bin.join(FE).join("installed-by-toolbox.json"), "{}").unwrap();
        let now_ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as u64;
        let started = ((now_ms / 1000) * 1000) - 60000;
        let log = bin.join("ModLoader").join("EverlightEngineLib-x64.log");
        std::fs::create_dir_all(bin.join("ModLoader")).unwrap();
        std::fs::write(&log, "=== mod manager ===\r\nscan: 2 pak(s) on disk\r\ngame-mounted mod: x/y.pak\r\n").unwrap();
        let stale = SystemTime::now() - Duration::from_secs(3700);
        let f = std::fs::File::options().write(true).open(&log).unwrap();
        f.set_modified(stale).unwrap();
        drop(f);
        assert!(gg(&bin, started).is_none(), "stale engine log must be ignored");
        let f = std::fs::File::options().write(true).open(&log).unwrap();
        f.set_modified(SystemTime::now()).unwrap();
        drop(f);
        assert_eq!(gg(&bin, started).and_then(|v| v.get("reloadScans").and_then(|x| x.as_u64())), Some(1));
        std::fs::write(&log, "#EVERLIGHT-LOG-2\r\n^!9074^1559/^#1569\r\n").unwrap();
        assert!(gg(&bin, started).is_none(), "unreadable engine log must be ignored");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
// ---------- Everlight deployment (Electron `Ue`/`ka`/`er`/`za` port) ----------


fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

pub const UN_MARKER: &str = "installed-by-silverpalace-toolbox.txt";
pub const MA_MARKER: &str = "installed-by-aurora-chain.txt";
pub const GE_SIG: &str = "Everlight/Configuration/Everlight.sig";
pub const IPC_ASI_SHA: &str = "9de734966999a60c7862c699bce46eddd5af986dcd6201ef04540ae942bcc370";

/// `Ng` — marker file content, exact Electron text.
pub fn marker_text() -> String {
    ["silverpalace toolbox mod loader", "",
     "这个文件夹是「白银之城画面工具箱」安装的 Mod 加载器（Everlight）。可从「Mod 启动与设置」打开当前游戏 Mod 目录。",
     "要卸载，请在工具箱的 Mod 页关闭加载器，不要手动删除这里的文件。", "",
     "This folder is the Mod loader (Everlight) installed by the Silver Palace Graphics Toolbox. It lets the game load the",
     "PAK Mods. Open the active folder in Launch & settings. To remove it, turn the loader off in the toolbox.", ""]
        .join("\r\n")
}

/// old-version hashes Electron accepts as "old" (eS).
pub fn es_old_hashes(rel: &str) -> &'static [&'static str] {
    match rel {
        "Everlight/Everlight.asi" => &["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],
        "Everlight/Configuration/Everlight.sig" => &["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],
        "Everlight/Modules/sp_pak_mount.asi" => &[
            "d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51",
            "7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05",
            "b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115",
        ],
        _ => &[],
    }
}

/// sha256 of a file's bytes; None when missing/not a file (tA).
pub fn file_sha256(path: &Path) -> Option<String> {
    use sha2::Digest;
    let md = std::fs::metadata(path).ok()?;
    if !md.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(hex_encode(&sha2::Sha256::digest(&bytes)))
}

/// `AI` — sig/cfg-aware hash: latin1 bytes with CRLF normalised to LF.
pub fn ai_hash(path: &Path) -> Option<String> {
    use sha2::Digest;
    let low = path.to_string_lossy().to_lowercase();
    if !(low.ends_with(".cfg") || low.ends_with(".sig")) {
        return file_sha256(path);
    }
    let md = std::fs::metadata(path).ok()?;
    if !md.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut norm: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            norm.push(b'\n');
            i += 2;
        } else {
            norm.push(bytes[i]);
            i += 1;
        }
    }
    Some(hex_encode(&sha2::Sha256::digest(&norm)))
}

/// `kt` — resource path: <res>/ModLoader/<rel> or <res>/mod-loader/<rel>.
pub fn resource_file(res_dir: &Path, rel: &str) -> PathBuf {
    let sub = if res_dir.join("ModLoader").exists() { "ModLoader" } else { "mod-loader" };
    res_dir.join(sub).join(rel.replace('/', "\\"))
}

/// `za` — first line of either marker in the loader dir.
pub fn loader_state(loader_dir: &Path) -> Option<&'static str> {
    let first_line = |name: &str| -> Option<String> {
        let p = loader_dir.join(name);
        let md = std::fs::metadata(&p).ok()?;
        if !md.is_file() {
            return None;
        }
        let txt = std::fs::read_to_string(&p).ok()?;
        Some(txt.lines().next().unwrap_or("").trim().to_string())
    };
    if first_line(UN_MARKER).as_deref() == Some("silverpalace toolbox mod loader") {
        return Some("current");
    }
    if first_line(MA_MARKER).as_deref() == Some("aurora silver palace pak chain") {
        return Some("legacy");
    }
    None
}

/// `ka` — [resource-rel, destination] pairs, non-hotreload layout. (The write
/// path always runs with hotreload off: Ue throws a state error otherwise.)
pub fn ka_files(game_root: &Path, bin_dir: &Path) -> Vec<(String, PathBuf)> {
    vec![
        ("dbghelp.dll".to_string(), game_root.join("dbghelp.dll")),
        ("dbghelp.dll".to_string(), bin_dir.join("dbghelp.dll")),
        ("Everlight/Everlight.asi".to_string(), bin_dir.join("Everlight").join("Everlight.asi")),
        ("Everlight/Configuration/Everlight.cfg".to_string(), bin_dir.join("Everlight").join("Configuration").join("Everlight.cfg")),
        (GE_SIG.to_string(), bin_dir.join("Everlight").join("Configuration").join("Everlight.sig")),
        ("Everlight/Modules/sp_pak_mount.asi".to_string(), bin_dir.join("Everlight").join("Modules").join("sp_pak_mount.asi")),
    ]
}

#[derive(PartialEq, Debug)]
pub enum FileClass {
    Current,
    Old,
    Foreign,
    Missing,
}

/// `er` — classify the destination file against the resource copy.
pub fn classify_file(rel: &str, dest: &Path, res_dir: &Path) -> FileClass {
    let Some(n) = ai_hash(dest) else {
        return FileClass::Missing;
    };
    let res = resource_file(res_dir, rel);
    if Some(n.clone()) == ai_hash(&res) {
        return FileClass::Current;
    }
    if es_old_hashes(rel).contains(&n.as_str()) {
        return FileClass::Old;
    }
    FileClass::Foreign
}

fn path_exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// `Ue(gameDir, binDir, resDir, install)` — install or remove the Everlight
/// loader files. `install=None`: status query, touches nothing.
/// Error strings either carry the plain Vietnamese throw text, or a coded
/// p-error encoded as "kind\u{1}zh\u{1}en" for the caller to split.
pub fn ue_deploy(game_root: &Path, bin_dir: &Path, res_dir: &Path, install: Option<bool>) -> Result<bool, String> {
    let hot = ve_autoreload(bin_dir);
    // Ar(n): hotreload layout uses "ModLoader" + zt-renamed files, plain uses "Everlight".
    let loader_dir = bin_dir.join(if hot { "ModLoader" } else { "Everlight" });
    let a = loader_dir.join(UN_MARKER);
    let o = loader_dir.join(MA_MARKER);
    let state = loader_state(&loader_dir);
    let installed = state.is_some();
    if install.is_none() || install == Some(installed) {
        return Ok(installed);
    }
    let want = install.unwrap();
    if hot {
        return Err("state\u{1}请先关闭 AutoReload。\u{1}Hãy tắt AutoReload trước.".to_string());
    }
    let ipc = loader_dir.join("Plugins").join("ipc.asi");
    if want && path_exists(&ipc) {
        return Err(format!("Phát hiện plugin thông báo Everlight (ipc.asi), hãy kiểm tra trước: {}", ipc.display()));
    }
    let files = ka_files(game_root, bin_dir);
    for (rel, dest) in &files {
        if path_exists(dest) && (want || classify_file(rel, dest, res_dir) == FileClass::Foreign) {
            return Err(format!("Phát hiện tệp sẵn có hoặc đã chỉnh sửa nên đã dừng thao tác: {}", dest.display()));
        }
    }
    if !want {
        if crate::mods::has_reparse_ancestor_or_target(&loader_dir) {
            return Err("refusing to uninstall through symlink/reparse point".to_string());
        }
        if ipc.is_file()
            && !crate::mods::has_reparse_ancestor_or_target(&ipc)
            && file_sha256(&ipc).as_deref() == Some(IPC_ASI_SHA)
        {
            let _ = std::fs::remove_file(&ipc);
        }
        for (_, dest) in &files {
            if !crate::mods::has_reparse_ancestor_or_target(dest) {
                let _ = std::fs::remove_file(dest);
            }
        }
        let marker = if state == Some("current") { &a } else { &o };
        if !crate::mods::has_reparse_ancestor_or_target(marker) {
            let _ = std::fs::remove_file(marker);
        }
        for d in ["Configuration", "Plugins", "Modules"] {
            let sub = loader_dir.join(d);
            if !crate::mods::has_reparse_ancestor_or_target(&sub) {
                let _ = std::fs::remove_dir(&sub);
            }
        }
        let _ = std::fs::remove_dir(&loader_dir);
        return Ok(false);
    }
    if path_exists(&a) || path_exists(&o) {
        return Err("Phát hiện dấu vết cài đặt Everlight khác. Hãy kiểm tra trước.".to_string());
    }
    // Walk the FULL ancestor chain — a junctioned Binaries/Win64 ancestor whose
    // target already contains intermediate dirs would redirect the loader files
    // outside the game tree.
    if crate::mods::has_reparse_ancestor_or_target(&loader_dir) {
        return Err("refusing to deploy through symlink/reparse point".to_string());
    }
    let mut copied: Vec<PathBuf> = vec![];
    let result = (|| -> Result<(), String> {
        for (rel, dest) in files.iter().rev() {
            if let Some(par) = dest.parent() {
                std::fs::create_dir_all(par).map_err(|e| e.to_string())?;
            }
            let src = resource_file(res_dir, rel);
            if path_exists(dest) {
                return Err(format!("dest exists: {}", dest.display()));
            }
            if crate::mods::is_reparse_point(&src)
                || std::fs::symlink_metadata(&src).map(|m| m.file_type().is_symlink()).unwrap_or(false)
                || crate::mods::has_reparse_ancestor_or_target(dest)
            {
                return Err(format!("refusing to copy through symlink/reparse point: {}", dest.display()));
            }
            std::fs::copy(&src, dest).map_err(|e| format!("copy {}: {}", rel, e))?;
            copied.push(dest.clone());
        }
        crate::writes::engine::atomic_write(&a, marker_text().as_bytes()).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = result {
        for m in copied.iter().rev() {
            let _ = std::fs::remove_file(m);
        }
        return Err(e);
    }
    Ok(true)
}

/// `Ye` — hot-reload active: the `.sp-hot-reload` marker exists in binDir.
/// (Electron additionally validates the record content and throws on mismatch;
/// the presence check is the scan-relevant half.)
pub fn ye_hot_reload(game_root: &Path) -> bool {
    // Electron Ye: J(root, ".sp-hot-reload") must exist and its content must be
    // the rg record string; unrecognized content throws upstream — treated as
    // inactive here (scan-only consumer).
    let p = game_root.join(".sp-hot-reload");
    if !p.symlink_metadata().is_ok() {
        return false;
    }
    match std::fs::read_to_string(&p) {
        Ok(t) => t.trim_end_matches(['\r', '\n']) == "Silver Palace Toolbox / Aurora 2.4.0",
        Err(_) => false,
    }
}
