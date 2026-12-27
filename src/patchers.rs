use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[allow(dead_code)]
pub const PATCHED_NR_SHA256: &str =
    "dfb4f167e9fb7e56a3fa9a9637e2469c1fc7fdb08fa06484f8857c7fde06360b";
#[allow(dead_code)]
pub const ORIG_NR_SHA256: &str =
    "41f0d9d4d3cb702910a0d75022e22e51c6c707e711466b61afebee89026706f8";

#[allow(dead_code)]
pub const PATCHED_MFG_SHA256: &str =
    "87a6141ca3d2f95a734f30c585a32a61b66d0e21f380b413a73807f4a96bf060";
#[allow(dead_code)]
pub const ORIG_MFG_SHA256: &str =
    "2495b4079892217435fad32ca70e9d86ece1fb158e8d396e30cbafe8994177dd";

pub const STREAMLINE_21416_DLSSG_SHA256: &str =
    "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchState {
    Missing,
    Original,
    Patched,
    Unknown,
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let out = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in out {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    hex
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    Ok(sha256_bytes(&data))
}

// ============================================================================
// 1. dlss5-nr.addon64 (v15.2.0.3000) — disable hardcoded 512 MiB VRAM guard
// ============================================================================

const NR_FILE_OFF: usize = 0xEE165;
const NR_ORIG_BYTES: [u8; 27] = [
    0x48, 0xC7, 0x45, 0x38, 0x00, 0x02, 0x00, 0x00, // mov qword ptr [rbp+0x38], 0x200
    0xC6, 0x45, 0x40, 0x01,                         // mov byte  ptr [rbp+0x40], 1
    0x48, 0x8D, 0x05, 0x28, 0x8B, 0xB0, 0x00,       // lea rax, [rip+0xb08b28] ("on")
    0x48, 0x89, 0x45, 0xB8,                         // mov [rbp+0xb8], rax
    0x48, 0xC7, 0x45, 0xC0,                         // mov qword ptr [rbp+0xc0], ...
];
const NR_ORIG_TAIL: [u8; 4] = [0x02, 0x00, 0x00, 0x00];

const NR_PATCHED_BYTES: [u8; 31] = [
    0x48, 0xC7, 0x45, 0x38, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rbp+0x38], 0
    0xC6, 0x45, 0x40, 0x00,                         // mov byte  ptr [rbp+0x40], 0
    0x48, 0x8D, 0x05, 0x25, 0x8B, 0xB0, 0x00,       // lea rax, [rip+0xb08b25] ("off")
    0x48, 0x89, 0x45, 0xB8,                         // mov [rbp+0xb8], rax
    0x48, 0xC7, 0x45, 0xC0, 0x03, 0x00, 0x00, 0x00, // mov qword ptr [rbp+0xc0], 3
];

fn nr_orig_full() -> [u8; 31] {
    let mut out = [0u8; 31];
    out[..27].copy_from_slice(&NR_ORIG_BYTES);
    out[27..].copy_from_slice(&NR_ORIG_TAIL);
    out
}

pub fn verify_dlss5_nr(path: &Path) -> PatchState {
    if !path.is_file() {
        return PatchState::Missing;
    }
    let Ok(buf) = fs::read(path) else {
        return PatchState::Unknown;
    };
    if buf.len() < NR_FILE_OFF + 31 {
        return PatchState::Unknown;
    }
    let slice = &buf[NR_FILE_OFF..NR_FILE_OFF + 31];
    if slice == NR_PATCHED_BYTES {
        PatchState::Patched
    } else if slice == nr_orig_full() {
        PatchState::Original
    } else {
        PatchState::Unknown
    }
}

pub fn patch_dlss5_nr(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    let mut buf = fs::read(path).map_err(|e| e.to_string())?;
    if buf.len() < NR_FILE_OFF + 31 {
        return Err("dlss5-nr.addon64 is smaller than expected for v15.2.0.3000.".into());
    }
    let slice = &buf[NR_FILE_OFF..NR_FILE_OFF + 31];
    if slice == NR_PATCHED_BYTES {
        let digest = sha256_bytes(&buf);
        let _ = sync_install_json_for_win64(path.parent().unwrap_or(Path::new(".")));
        return Ok(format!("Already patched (SHA-256: {})", &digest[..12]));
    }
    if slice != nr_orig_full() {
        return Err("Unsupported dlss5-nr.addon64 version (only v15.2.0.3000 is supported).".into());
    }

    let bak = path.with_extension("addon64.orig");
    if !bak.exists() {
        fs::copy(path, &bak).map_err(|e| format!("Failed to save backup: {}", e))?;
    }
    buf[NR_FILE_OFF..NR_FILE_OFF + 31].copy_from_slice(&NR_PATCHED_BYTES);
    fs::write(path, &buf).map_err(|e| format!("Failed to write patched file: {}", e))?;
    let digest = sha256_bytes(&buf);
    if let Some(win64) = path.parent() {
        let _ = sync_install_json_for_win64(win64);
    }
    Ok(format!("Patched dlss5-nr.addon64 (SHA-256: {})", &digest[..12]))
}

pub fn restore_dlss5_nr(path: &Path) -> Result<String, String> {
    let bak = path.with_extension("addon64.orig");
    if bak.is_file() {
        fs::copy(&bak, path).map_err(|e| e.to_string())?;
    } else {
        let mut buf = fs::read(path).map_err(|e| e.to_string())?;
        if buf.len() < NR_FILE_OFF + 31 {
            return Err("File too small.".into());
        }
        let slice = &buf[NR_FILE_OFF..NR_FILE_OFF + 31];
        if slice == nr_orig_full() {
            return Ok("Already original.".into());
        }
        if slice != NR_PATCHED_BYTES {
            return Err("Unrecognized bytes and no .orig backup found.".into());
        }
        buf[NR_FILE_OFF..NR_FILE_OFF + 31].copy_from_slice(&nr_orig_full());
        fs::write(path, &buf).map_err(|e| e.to_string())?;
    }
    if let Some(win64) = path.parent() {
        let _ = sync_install_json_for_win64(win64);
    }
    let digest = sha256_file(path)?;
    Ok(format!("Restored dlss5-nr.addon64 (SHA-256: {})", &digest[..12]))
}

// ============================================================================
// 2. renodx-mfgunlock.addon64 (v1.13.0.0) — map sl::Result 39 -> 0 (eOk)
// ============================================================================

const ORIG_SET_OPT_VA: u64 = 0x0001_805B_C210;
const ORIG_GET_ST_VA: u64 = 0x0001_805B_C268;
const REAL_SET_OPT_VA: u64 = 0x0001_8072_B020;
const REAL_GET_ST_VA: u64 = 0x0001_8072_B028;

const CAVE_INSTALL_SET: u64 = 0x0001_8037_76E0;
const CAVE_INSTALL_GET: u64 = 0x0001_8037_7700;
const CAVE_SHIM_SET: u64 = 0x0001_8037_7720;
const CAVE_SHIM_GET: u64 = 0x0001_8037_7740;
const CAVE_INSTALL_SET2: u64 = 0x0001_8037_7760;

const S1_VA: u64 = 0x0001_800A_4008;
const S1_ORIG: [u8; 11] = [0x48, 0x8B, 0x07, 0x90, 0x48, 0x89, 0x05, 0xFD, 0x81, 0x51, 0x00];
const S2_VA: u64 = 0x0001_800A_408E;
const S2_ORIG: [u8; 11] = [0x48, 0x8B, 0x07, 0x90, 0x48, 0x89, 0x05, 0xCF, 0x81, 0x51, 0x00];
const S3_VA: u64 = 0x0001_8011_CCF9;
const S3_ORIG: [u8; 8] = [0x90, 0x48, 0x89, 0x05, 0x0F, 0xF5, 0x49, 0x00];

fn va_to_text_off(va: u64) -> usize {
    (va - 0x0001_8000_0C00) as usize
}

fn rel32(next_va: u64, target_va: u64) -> [u8; 4] {
    let delta = (target_va as i64) - (next_va as i64);
    (delta as i32).to_le_bytes()
}

fn build_install_rdi(base_va: u64, real_slot_va: u64, shim_va: u64, orig_slot_va: u64) -> Vec<u8> {
    let mut code = Vec::with_capacity(28);
    code.extend_from_slice(&[0x48, 0x8B, 0x07]); // mov rax, [rdi]
    code.extend_from_slice(&[0x48, 0x89, 0x05]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, real_slot_va));
    code.extend_from_slice(&[0x48, 0x8D, 0x05]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, shim_va));
    code.extend_from_slice(&[0x48, 0x89, 0x05]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, orig_slot_va));
    code.push(0xC3); // ret
    code
}

fn build_install_rax(base_va: u64, real_slot_va: u64, shim_va: u64, orig_slot_va: u64) -> Vec<u8> {
    let mut code = Vec::with_capacity(28);
    code.extend_from_slice(&[0x48, 0x8D, 0x0D]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, shim_va));
    code.extend_from_slice(&[0x48, 0x39, 0xC8]); // cmp rax, rcx
    code.extend_from_slice(&[0x74, 0x0E]);       // je .ret
    code.extend_from_slice(&[0x48, 0x89, 0x05]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, real_slot_va));
    code.extend_from_slice(&[0x48, 0x89, 0x0D]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, orig_slot_va));
    code.push(0xC3); // ret
    code
}

fn build_shim(base_va: u64, real_slot_va: u64) -> Vec<u8> {
    let mut code = Vec::with_capacity(24);
    code.extend_from_slice(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 0x28
    code.extend_from_slice(&[0xFF, 0x15]);
    code.extend_from_slice(&rel32(base_va + code.len() as u64 + 4, real_slot_va));
    code.extend_from_slice(&[0x83, 0xF8, 0x27]);       // cmp eax, 0x27 (eWarnOutOfVRAM)
    code.extend_from_slice(&[0x75, 0x02]);             // jne +2
    code.extend_from_slice(&[0x31, 0xC0]);             // xor eax, eax (eOk)
    code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x28]); // add rsp, 0x28
    code.push(0xC3);                                   // ret
    code
}

fn call_patch(va: u64, target_va: u64, orig_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(orig_len);
    out.push(0xE8);
    out.extend_from_slice(&rel32(va + 5, target_va));
    out.resize(orig_len, 0x90);
    out
}

fn set_section_vsizes(buf: &mut [u8], text_vsize: u32, detourd_vsize: u32) {
    let pe_off = u32::from_le_bytes(buf[0x3C..0x40].try_into().unwrap()) as usize;
    let num_sec = u16::from_le_bytes(buf[pe_off + 6..pe_off + 8].try_into().unwrap()) as usize;
    let opt_size = u16::from_le_bytes(buf[pe_off + 20..pe_off + 22].try_into().unwrap()) as usize;
    let sec_off = pe_off + 24 + opt_size;
    for i in 0..num_sec {
        let o = sec_off + i * 40;
        let name = &buf[o..o + 8];
        if name.starts_with(b".text\0") {
            buf[o + 8..o + 12].copy_from_slice(&text_vsize.to_le_bytes());
        } else if name == b".detourd" {
            buf[o + 8..o + 12].copy_from_slice(&detourd_vsize.to_le_bytes());
        }
    }
}

pub fn verify_mfgunlock(path: &Path) -> PatchState {
    if !path.is_file() {
        return PatchState::Missing;
    }
    let Ok(buf) = fs::read(path) else {
        return PatchState::Unknown;
    };
    let sites = [
        (S1_VA, S1_ORIG.as_slice(), call_patch(S1_VA, CAVE_INSTALL_SET, S1_ORIG.len())),
        (S2_VA, S2_ORIG.as_slice(), call_patch(S2_VA, CAVE_INSTALL_GET, S2_ORIG.len())),
        (S3_VA, S3_ORIG.as_slice(), call_patch(S3_VA, CAVE_INSTALL_SET2, S3_ORIG.len())),
    ];
    let max_need = sites.iter().map(|(va, o, _)| va_to_text_off(*va) + o.len()).max().unwrap_or(0);
    if buf.len() < max_need {
        return PatchState::Unknown;
    }
    let is_patched = sites.iter().all(|(va, _, p)| {
        let off = va_to_text_off(*va);
        &buf[off..off + p.len()] == p.as_slice()
    });
    if is_patched {
        return PatchState::Patched;
    }
    let is_orig = sites.iter().all(|(va, o, _)| {
        let off = va_to_text_off(*va);
        &buf[off..off + o.len()] == *o
    });
    if is_orig {
        PatchState::Original
    } else {
        PatchState::Unknown
    }
}

pub fn patch_mfgunlock(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    match verify_mfgunlock(path) {
        PatchState::Patched => {
            let d = sha256_file(path)?;
            return Ok(format!("Already patched (SHA-256: {})", &d[..12]));
        }
        PatchState::Original => {}
        _ => return Err("Unsupported renodx-mfgunlock.addon64 version (only v1.13.0.0 is supported).".into()),
    }

    let mut buf = fs::read(path).map_err(|e| e.to_string())?;
    let cave_off = va_to_text_off(CAVE_INSTALL_SET);
    let det_off = 0x5C5A00 + 0x20;
    if buf.len() < det_off + 0x10 {
        return Err("Unexpected file size for renodx-mfgunlock.addon64.".into());
    }
    if !buf[cave_off..cave_off + 0x120].iter().all(|&b| b == 0) {
        return Err(".text cave is not empty.".into());
    }
    if !buf[det_off..det_off + 0x10].iter().all(|&b| b == 0) {
        return Err(".detourd padding slots are not empty.".into());
    }

    let bak = path.with_extension("addon64.orig");
    if !bak.exists() {
        fs::copy(path, &bak).map_err(|e| format!("Failed to save backup: {}", e))?;
    }

    buf[cave_off..cave_off + 0xA0].fill(0xCC);
    let stubs = [
        (CAVE_INSTALL_SET, build_install_rdi(CAVE_INSTALL_SET, REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA)),
        (CAVE_INSTALL_GET, build_install_rdi(CAVE_INSTALL_GET, REAL_GET_ST_VA, CAVE_SHIM_GET, ORIG_GET_ST_VA)),
        (CAVE_SHIM_SET, build_shim(CAVE_SHIM_SET, REAL_SET_OPT_VA)),
        (CAVE_SHIM_GET, build_shim(CAVE_SHIM_GET, REAL_GET_ST_VA)),
        (CAVE_INSTALL_SET2, build_install_rax(CAVE_INSTALL_SET2, REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA)),
    ];
    for (va, blob) in &stubs {
        let off = va_to_text_off(*va);
        buf[off..off + blob.len()].copy_from_slice(blob);
    }

    let sites = [
        (S1_VA, call_patch(S1_VA, CAVE_INSTALL_SET, S1_ORIG.len())),
        (S2_VA, call_patch(S2_VA, CAVE_INSTALL_GET, S2_ORIG.len())),
        (S3_VA, call_patch(S3_VA, CAVE_INSTALL_SET2, S3_ORIG.len())),
    ];
    for (va, patch) in &sites {
        let off = va_to_text_off(*va);
        buf[off..off + patch.len()].copy_from_slice(patch);
    }

    set_section_vsizes(&mut buf, 0x376800, 0x30);
    fs::write(path, &buf).map_err(|e| e.to_string())?;
    let d = sha256_bytes(&buf);
    Ok(format!("Patched renodx-mfgunlock.addon64 (SHA-256: {})", &d[..12]))
}

pub fn restore_mfgunlock(path: &Path) -> Result<String, String> {
    let bak = path.with_extension("addon64.orig");
    if bak.is_file() {
        fs::copy(&bak, path).map_err(|e| e.to_string())?;
    } else {
        match verify_mfgunlock(path) {
            PatchState::Original => return Ok("Already original.".into()),
            PatchState::Patched => {
                let mut buf = fs::read(path).map_err(|e| e.to_string())?;
                for (va, orig) in [(S1_VA, S1_ORIG.as_slice()), (S2_VA, S2_ORIG.as_slice()), (S3_VA, S3_ORIG.as_slice())] {
                    let off = va_to_text_off(va);
                    buf[off..off + orig.len()].copy_from_slice(orig);
                }
                let cave_off = va_to_text_off(CAVE_INSTALL_SET);
                buf[cave_off..cave_off + 0xA0].fill(0);
                set_section_vsizes(&mut buf, 0x3766D4, 0x18);
                fs::write(path, &buf).map_err(|e| e.to_string())?;
            }
            _ => return Err("Unrecognized bytes and no .orig backup found.".into()),
        }
    }
    let d = sha256_file(path)?;
    Ok(format!("Restored renodx-mfgunlock.addon64 (SHA-256: {})", &d[..12]))
}

pub fn sync_install_json_for_win64(win64_dir: &Path) -> Result<usize, String> {
    let json_path = win64_dir.join("sp-dlss5-install.json");
    if !json_path.is_file() {
        return Ok(0);
    }
    let raw = fs::read_to_string(&json_path).map_err(|e| e.to_string())?;
    let mut val: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let game_root = win64_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent());
    let sl_dir = game_root.map(|r| {
        r.join("Engine")
            .join("Plugins")
            .join("SilverPalace")
            .join("StreamlineCore")
            .join("Binaries")
            .join("ThirdParty")
            .join("Win64")
    });

    let mut updated = 0usize;
    if let Some(files) = val.get_mut("files").and_then(|f| f.as_array_mut()) {
        for entry in files {
            let scope = entry.get("scope").and_then(|s| s.as_str()).unwrap_or("");
            let name = entry.get("name").and_then(|s| s.as_str()).unwrap_or("");
            let target = match scope {
                "game" => Some(win64_dir.join(name)),
                "streamline" => sl_dir.as_ref().map(|d| d.join(name)),
                _ => None,
            };
            if let Some(path) = target {
                if path.is_file() {
                    if let Ok(digest) = sha256_file(&path) {
                        let cur = entry.get("sha256").and_then(|s| s.as_str()).unwrap_or("");
                        if cur != digest {
                            entry["sha256"] = serde_json::Value::String(digest);
                            updated += 1;
                        }
                    }
                }
            }
        }
    }
    if updated > 0 {
        let out = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())? + "\n";
        fs::write(&json_path, out).map_err(|e| e.to_string())?;
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stub_sizes_and_call_sites() {
        assert!(build_install_rdi(CAVE_INSTALL_SET, REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA).len() <= 0x20);
        assert!(build_install_rdi(CAVE_INSTALL_GET, REAL_GET_ST_VA, CAVE_SHIM_GET, ORIG_GET_ST_VA).len() <= 0x20);
        assert!(build_shim(CAVE_SHIM_SET, REAL_SET_OPT_VA).len() <= 0x20);
        assert!(build_shim(CAVE_SHIM_GET, REAL_GET_ST_VA).len() <= 0x20);
        assert!(build_install_rax(CAVE_INSTALL_SET2, REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA).len() <= 0x20);
        assert_eq!(call_patch(S1_VA, CAVE_INSTALL_SET, S1_ORIG.len()).len(), 11);
        assert_eq!(call_patch(S2_VA, CAVE_INSTALL_GET, S2_ORIG.len()).len(), 11);
        assert_eq!(call_patch(S3_VA, CAVE_INSTALL_SET2, S3_ORIG.len()).len(), 8);
    }

    #[test]
    fn test_verify_real_backups_if_present() {
        let nr_orig = Path::new(r"C:\Users\hoang\Downloads\SilverPalace-Backups\Before-MFG6x-20261220\SilverPalace\Binaries\Win64\dlss5-nr.addon64");
        let tag = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        if nr_orig.is_file() {
            let tmp = std::env::temp_dir().join(format!("sp_test_nr_{}.addon64", tag));
            fs::copy(nr_orig, &tmp).unwrap();
            assert_eq!(verify_dlss5_nr(&tmp), PatchState::Original);
            patch_dlss5_nr(&tmp).unwrap();
            assert_eq!(verify_dlss5_nr(&tmp), PatchState::Patched);
            assert_eq!(sha256_file(&tmp).unwrap(), PATCHED_NR_SHA256);
            restore_dlss5_nr(&tmp).unwrap();
            assert_eq!(sha256_file(&tmp).unwrap(), ORIG_NR_SHA256);
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(tmp.with_extension("addon64.orig"));
        }

        let mfg_orig = Path::new(r"C:\Users\hoang\Downloads\SilverPalace-Backups\Before-MFG6x-20261220\renodx-mfgunlock.orig.addon64");
        if mfg_orig.is_file() {
            let tmp = std::env::temp_dir().join(format!("sp_test_mfg_{}.addon64", tag));
            fs::copy(mfg_orig, &tmp).unwrap();
            assert_eq!(verify_mfgunlock(&tmp), PatchState::Original);
            patch_mfgunlock(&tmp).unwrap();
            assert_eq!(verify_mfgunlock(&tmp), PatchState::Patched);
            assert_eq!(sha256_file(&tmp).unwrap(), PATCHED_MFG_SHA256);
            restore_mfgunlock(&tmp).unwrap();
            assert_eq!(sha256_file(&tmp).unwrap(), ORIG_MFG_SHA256);
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(tmp.with_extension("addon64.orig"));
        }
    }
}
