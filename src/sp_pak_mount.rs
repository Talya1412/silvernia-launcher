//! Clean-room Everlight module for Silver Palace (UE5 IoStore + PAK runtime mounter).
//!
//! Why this exists:
//! On Silver Palace Global (v1.0.1.16+), Everlight's SigBypass patches signature & IoStore checks
//! (`SP`, `SP_IOStore`, `SP_PakScan`), but the game client only mounts its hardcoded base PAKs,
//! `Saved/PersistentDownloadDir/Paks/*`, and `Mods/SpLocalContent/*` — it does not recursively
//! auto-mount `Content/Paks/SilverPalaceMods/`.
//!
//! This module resolves `FPlatformFileManager::Get`, `FPlatformFileManager::FindPlatformFile`,
//! and `FPakPlatformFile::Mount` dynamically from the unpacked game image, waits for
//! `FPakPlatformFile`, and mounts every valid `.pak` (and its companion `.utoc`/`.ucas` IoStore
//! container automatically via UE5's `FPakPlatformFile::Mount`) from `Content/Paks/SilverPalaceMods`
//! at base PakOrder 500,000 (above official hotfix paks ~2,401 & SpLocalContent 10,000, while
//! safely below ViMod localization at 1,009,999). Pressing F10 in-game rescans and mounts any
//! newly added `.pak` files without restarting.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr;

type HANDLE = *mut c_void;
type HMODULE = *mut c_void;
type BOOL = i32;
type DWORD = u32;

const DLL_PROCESS_ATTACH: DWORD = 1;
const MEM_COMMIT: DWORD = 0x1000;
const PAGE_READONLY: DWORD = 0x02;
const PAGE_READWRITE: DWORD = 0x04;
const PAGE_EXECUTE_READ: DWORD = 0x20;
const PAGE_EXECUTE_READWRITE: DWORD = 0x40;
const VK_CONTROL: i32 = 0x11;
const VK_SHIFT: i32 = 0x10;
const VK_F10: i32 = 0x79;
const GENERIC_READ: DWORD = 0x8000_0000;
const OPEN_EXISTING: DWORD = 3;
const FILE_ATTRIBUTE_NORMAL: DWORD = 0x80;
const ERROR_SHARING_VIOLATION: DWORD = 32;
const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

// Base order for SilverPalaceMods: UE5's FPakPlatformFile::Mount automatically adds
// (PatchNum + 1) * 100 for *_<N>_P.pak, placing mods at 500,100 .. ~600,000:
// strictly above PersistentDownloadDir (~2,401) & SpLocalContent (10,000),
// and strictly below ViMod localization (1,009,999).
const MOD_BASE_ORDER: u32 = 500_000;

// Fallback RVAs verified on Silver Palace Global v1.0.1.16 (only used if dynamic scan fails).
const FALLBACK_RVA_PFM_GET: usize = 0x12EDBB0;
const FALLBACK_RVA_FIND_PF: usize = 0x12EC680;
const FALLBACK_RVA_MOUNT: usize = 0x236E430;

#[repr(C)]
#[derive(Default)]
struct MEMORY_BASIC_INFORMATION {
    BaseAddress: *mut c_void,
    AllocationBase: *mut c_void,
    AllocationProtect: DWORD,
    PartitionId: u16,
    _pad: u16,
    RegionSize: usize,
    State: DWORD,
    Protect: DWORD,
    Type: DWORD,
}

#[repr(C)]
struct FPakListEntry {
    read_order: u32,
    _pad: u32,
    pak_file: *const c_void,
}

type PfmGetFn = unsafe extern "system" fn() -> *mut c_void;
type FindPfFn = unsafe extern "system" fn(*mut c_void, *const u16) -> *mut c_void;
type MountFn = unsafe extern "system" fn(
    *mut c_void,
    *const u16,
    u32,
    *const u16,
    u8,
    *mut c_void,
) -> u8;

#[link(name = "kernel32")]
extern "system" {
    fn DisableThreadLibraryCalls(hLibModule: HMODULE) -> BOOL;
    fn CreateThread(
        lpThreadAttributes: *mut c_void,
        dwStackSize: usize,
        lpStartAddress: unsafe extern "system" fn(*mut c_void) -> DWORD,
        lpParameter: *mut c_void,
        dwCreationFlags: DWORD,
        lpThreadId: *mut DWORD,
    ) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn Sleep(dwMilliseconds: DWORD);
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn GetModuleFileNameW(hModule: HMODULE, lpFilename: *mut u16, nSize: DWORD) -> DWORD;
    fn VirtualQuery(
        lpAddress: *const c_void,
        lpBuffer: *mut MEMORY_BASIC_INFORMATION,
        dwLength: usize,
    ) -> usize;
    fn EnterCriticalSection(lpCriticalSection: *mut c_void);
    fn LeaveCriticalSection(lpCriticalSection: *mut c_void);
    fn GetCurrentThreadId() -> DWORD;
    fn GetTickCount64() -> u64;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: DWORD,
        dwShareMode: DWORD,
        lpSecurityAttributes: *mut c_void,
        dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    fn GetLastError() -> DWORD;
}

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vKey: i32) -> i16;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_readable(prot: DWORD) -> bool {
    let base = prot & 0xFF;
    matches!(
        base,
        PAGE_READONLY | PAGE_READWRITE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE
    ) && (prot & 0x100) == 0
}

fn is_executable(prot: DWORD) -> bool {
    let base = prot & 0xFF;
    matches!(base, PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE) && (prot & 0x100) == 0
}

fn is_writable(prot: DWORD) -> bool {
    let base = prot & 0xFF;
    matches!(base, PAGE_READWRITE | PAGE_EXECUTE_READWRITE) && (prot & 0x100) == 0
}

/// Returns `true` if `pak_path` is either a pure `.pak` (no real `.ucas` container)
/// OR its companion `.ucas` IoStore container is actively held open by UE5's `FIoDispatcher`.
///
/// Why this check matters:
/// If UE5's early `MountAllPakFiles` scans `Content/Paks/SilverPalaceMods` before Everlight
/// finishes patching `SP_IOStore`, the 339-byte stub `.pak` gets added to `FPakPlatformFile::PakFiles`
/// while `FIoStoreReader::Initialize` rejects `.utoc`/`.ucas` and never opens `.ucas`.
/// Requesting `GENERIC_READ` with `dwShareMode = 0` (exclusive) fails with `ERROR_SHARING_VIOLATION`
/// if and only if `FIoDispatcher` currently holds the `.ucas` file open.
unsafe fn is_ucas_mounted(pak_path: &Path) -> bool {
    let ucas = pak_path.with_extension("ucas");
    if !ucas.is_file() {
        return true;
    }
    if fs::metadata(&ucas).map(|m| m.len() <= 64).unwrap_or(false) {
        return true;
    }
    let w = to_wide(&ucas.to_string_lossy());
    let h = CreateFileW(
        w.as_ptr(),
        GENERIC_READ,
        0,
        ptr::null_mut(),
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,
        ptr::null_mut(),
    );
    if h == INVALID_HANDLE_VALUE {
        GetLastError() == ERROR_SHARING_VIOLATION
    } else {
        CloseHandle(h);
        false
    }
}

/// Neutralize a stale/zombie `FPakListEntry` in `FPakPlatformFile::PakFiles` (e.g., mounted at boot
/// before `SP_IOStore` was patched, leaving `.ucas` unmounted) without reallocating `PakFiles` or
/// touching refcounts: drops its `read_order` to 0 and changes its trailing `.pak` char to `.pa_`
/// so a fresh `FPakPlatformFile::Mount()` call will not short-circuit on duplicate filename and will
/// cleanly mount both `.pak` and `.utoc`/`.ucas` into `FIoDispatcher` at high mod order.
unsafe fn neutralize_stale_pak_entry(pak_pf: *mut c_void, fname_low: &str) -> u32 {
    let mut neutralized = 0u32;
    let cs = (pak_pf as usize + 0x38) as *mut c_void;
    EnterCriticalSection(cs);
    let data = *((pak_pf as usize + 0x10) as *const *mut FPakListEntry);
    let len = *((pak_pf as usize + 0x18) as *const i32);
    if !data.is_null() && len > 0 && len < 100_000 {
        let data_writable = query_ptr(data as usize)
            .map(|m| is_writable(m.Protect))
            .unwrap_or(false);
        for i in 0..(len as usize) {
            let entry = &mut *data.add(i);
            let pf = entry.pak_file as usize;
            if pf <= 0x10000 {
                continue;
            }
            let Some(mbi) = query_ptr(pf + 0x18) else {
                continue;
            };
            if !is_readable(mbi.Protect) {
                continue;
            }
            let str_ptr = *((pf + 0x18) as *const *mut u16);
            let str_len = *((pf + 0x20) as *const i32);
            if str_ptr.is_null() || str_len < 5 || str_len >= 1024 {
                continue;
            }
            let Some(smbi) = query_ptr(str_ptr as usize) else {
                continue;
            };
            if !is_readable(smbi.Protect) {
                continue;
            }
            let slice = std::slice::from_raw_parts(str_ptr, (str_len - 1) as usize);
            let name_low = String::from_utf16_lossy(slice).to_ascii_lowercase();
            if name_low.ends_with(fname_low) {
                if data_writable {
                    entry.read_order = 0;
                }
                if is_writable(smbi.Protect) && *str_ptr.add((str_len - 1) as usize) == 0 {
                    *str_ptr.add((str_len - 2) as usize) = b'_' as u16;
                    neutralized += 1;
                }
            }
        }
    }
    LeaveCriticalSection(cs);
    neutralized
}

unsafe fn query_ptr(ptr_val: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    if VirtualQuery(
        ptr_val as *const c_void,
        &mut mbi,
        std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
    ) == 0
    {
        return None;
    }
    if mbi.State != MEM_COMMIT {
        return None;
    }
    Some(mbi)
}

unsafe fn get_image_bounds(base: usize) -> Option<(usize, usize)> {
    let mbi = query_ptr(base)?;
    if !is_readable(mbi.Protect) {
        return None;
    }
    let e_lfanew = *(base.wrapping_add(0x3C) as *const u32) as usize;
    if e_lfanew > 0x4000 {
        return None;
    }
    let size_of_image = *(base.wrapping_add(e_lfanew + 0x50) as *const u32) as usize;
    if size_of_image < 0x10000 {
        return None;
    }
    Some((base, base + size_of_image))
}

unsafe fn find_bytes_in_image(base: usize, end: usize, needle: &[u8], limit: usize) -> Vec<usize> {
    let mut hits = Vec::new();
    let mut cur = base;
    while cur < end {
        let Some(mbi) = query_ptr(cur) else {
            cur = cur.saturating_add(0x1000);
            continue;
        };
        let seg_start = (mbi.BaseAddress as usize).max(cur);
        let seg_end = (mbi.BaseAddress as usize)
            .saturating_add(mbi.RegionSize)
            .min(end);
        if is_readable(mbi.Protect) && seg_end > seg_start + needle.len() {
            let slice = std::slice::from_raw_parts(seg_start as *const u8, seg_end - seg_start);
            let mut pos = 0;
            while pos + needle.len() <= slice.len() {
                if let Some(rel) = slice[pos..]
                    .windows(needle.len())
                    .position(|w| w == needle)
                {
                    hits.push(seg_start + pos + rel);
                    pos += rel + needle.len();
                    if hits.len() >= limit {
                        return hits;
                    }
                } else {
                    break;
                }
            }
        }
        cur = seg_end.max(cur.saturating_add(0x1000));
    }
    hits
}

unsafe fn find_lea_xrefs(base: usize, end: usize, targets: &[usize]) -> Vec<(usize, usize)> {
    let mut hits = Vec::new();
    if targets.is_empty() {
        return hits;
    }
    let mut cur = base;
    while cur < end {
        let Some(mbi) = query_ptr(cur) else {
            cur = cur.saturating_add(0x1000);
            continue;
        };
        let seg_start = (mbi.BaseAddress as usize).max(cur);
        let seg_end = (mbi.BaseAddress as usize)
            .saturating_add(mbi.RegionSize)
            .min(end);
        if is_executable(mbi.Protect) && seg_end > seg_start + 7 {
            let slice = std::slice::from_raw_parts(seg_start as *const u8, seg_end - seg_start);
            for i in 0..(slice.len() - 7) {
                let b0 = slice[i];
                let b1 = slice[i + 1];
                let modrm = slice[i + 2];
                if (b0 == 0x48 || b0 == 0x4C) && b1 == 0x8D && (modrm & 0xC7) == 0x05 {
                    let disp = i32::from_le_bytes([
                        slice[i + 3],
                        slice[i + 4],
                        slice[i + 5],
                        slice[i + 6],
                    ]) as isize;
                    let rip = (seg_start + i + 7) as isize;
                    let ea = rip.wrapping_add(disp) as usize;
                    if targets.contains(&ea) {
                        hits.push((seg_start + i, ea));
                    }
                }
            }
        }
        cur = seg_end.max(cur.saturating_add(0x1000));
    }
    hits
}

unsafe fn find_func_start(addr: usize, max_back: usize) -> Option<usize> {
    let start_bound = addr.saturating_sub(max_back);
    let mbi = query_ptr(addr)?;
    let seg_start = (mbi.BaseAddress as usize).max(start_bound);
    let mut p = addr;
    while p > seg_start + 2 {
        p -= 1;
        let prev = *(p.wrapping_sub(1) as *const u8);
        let cur = *(p as *const u8);
        if (prev == 0xCC || prev == 0xC3)
            && (p & 0xF) == 0
            && matches!(cur, 0x40 | 0x48 | 0x4C | 0x55 | 0x53 | 0x56 | 0x57)
        {
            return Some(p);
        }
    }
    None
}

/// Dynamically resolve `(FPlatformFileManager::Get, FPlatformFileManager::FindPlatformFile)`
/// by locating standalone `L"PakFile\0"` literals and majority-voting on nearby
/// `call PFMGet; ... lea rdx, [L"PakFile"]; ... call FindPF` call sites.
unsafe fn resolve_pfm_pair(img_base: usize, img_end: usize) -> Option<(usize, usize)> {
    let pakfile_bytes: Vec<u8> = "PakFile\0"
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let raw_hits = find_bytes_in_image(img_base, img_end, &pakfile_bytes, 64);
    let standalone: Vec<usize> = raw_hits
        .into_iter()
        .filter(|&va| {
            if va < img_base + 2 {
                return true;
            }
            let prev = *((va - 2) as *const u16);
            let is_ident = (prev >= b'A' as u16 && prev <= b'Z' as u16)
                || (prev >= b'a' as u16 && prev <= b'z' as u16)
                || (prev >= b'0' as u16 && prev <= b'9' as u16)
                || prev == b'_' as u16;
            !is_ident
        })
        .collect();

    let xrefs = find_lea_xrefs(img_base, img_end, &standalone);
    let mut votes: HashMap<(usize, usize), u32> = HashMap::new();

    for (x, _) in xrefs {
        // Check this is `lea rdx, [rip+disp]` (48 8D 15 ...)
        let b0 = *(x as *const u8);
        let modrm = *((x + 2) as *const u8);
        if b0 != 0x48 || modrm != 0x15 {
            continue;
        }
        // Scan backward up to 24 bytes for `call rel32` (E8) -> PFMGet
        let mut pfm_cand = 0usize;
        for back in 5..=24usize {
            let p = x.saturating_sub(back);
            if p < img_base {
                break;
            }
            if *(p as *const u8) == 0xE8 {
                let rel = *(p.wrapping_add(1) as *const i32) as isize;
                let dst = (p.wrapping_add(5) as isize).wrapping_add(rel) as usize;
                if dst >= img_base && dst < img_end && (dst & 0xF) == 0 {
                    if let Some(mbi) = query_ptr(dst) {
                        if is_executable(mbi.Protect) {
                            pfm_cand = dst;
                            break;
                        }
                    }
                }
            }
        }
        // Scan forward up to 20 bytes after `lea rdx` (7 bytes) for `call rel32` (E8) -> FindPF
        let mut find_cand = 0usize;
        for fwd in 7..=24usize {
            let p = x.wrapping_add(fwd);
            if p + 5 >= img_end {
                break;
            }
            if *(p as *const u8) == 0xE8 {
                let rel = *(p.wrapping_add(1) as *const i32) as isize;
                let dst = (p.wrapping_add(5) as isize).wrapping_add(rel) as usize;
                if dst >= img_base && dst < img_end && (dst & 0xF) == 0 && dst != pfm_cand {
                    if let Some(mbi) = query_ptr(dst) {
                        if is_executable(mbi.Protect) {
                            find_cand = dst;
                            break;
                        }
                    }
                }
            }
        }
        if pfm_cand != 0 && find_cand != 0 {
            *votes.entry((pfm_cand, find_cand)).or_insert(0) += 1;
        }
    }

    votes
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .filter(|&(_, count)| count >= 2)
        .map(|(pair, _)| pair)
}

fn is_complete_mod_pak(pak_path: &Path) -> bool {
    let fname = pak_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if fname.to_ascii_lowercase().ends_with(".disabled") {
        return false;
    }
    let utoc = pak_path.with_extension("utoc");
    let ucas = pak_path.with_extension("ucas");
    // Valid if pure .pak (neither utoc nor ucas) OR complete IoStore triplet (both utoc & ucas)
    utoc.is_file() == ucas.is_file()
}

fn is_reparse_point(p: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        fs::symlink_metadata(p)
            .map(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
    }
}

fn collect_paks(dir: &Path, out: &mut Vec<PathBuf>) {
    const MAX_DEPTH: usize = 32;
    const MAX_PAKS: usize = 4096;
    if is_reparse_point(dir) {
        return;
    }
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((cur, depth)) = stack.pop() {
        if depth >= MAX_DEPTH || out.len() >= MAX_PAKS {
            continue;
        }
        let Ok(rd) = fs::read_dir(&cur) else { continue };
        for entry in rd.flatten() {
            if out.len() >= MAX_PAKS {
                break;
            }
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() || is_reparse_point(&p) {
                continue;
            }
            if meta.is_dir() {
                stack.push((p, depth + 1));
            } else if meta.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("pak") && is_complete_mod_pak(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
}

unsafe fn snapshot_mounted_paks(pak_pf: *mut c_void) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let cs = (pak_pf as usize + 0x38) as *mut c_void;
    EnterCriticalSection(cs);
    let data = *((pak_pf as usize + 0x10) as *const *const FPakListEntry);
    let len = *((pak_pf as usize + 0x18) as *const i32);
    if !data.is_null() && len > 0 && len < 100_000 {
        for i in 0..(len as usize) {
            let entry = &*data.add(i);
            let order = entry.read_order;
            let pf = entry.pak_file as usize;
            let mut name = String::new();
            if pf > 0x10000 {
                if let Some(mbi) = query_ptr(pf + 0x18) {
                    if is_readable(mbi.Protect) {
                        let str_ptr = *((pf + 0x18) as *const *const u16);
                        let str_len = *((pf + 0x20) as *const i32);
                        if !str_ptr.is_null() && str_len > 1 && str_len < 1024 {
                            if let Some(smbi) = query_ptr(str_ptr as usize) {
                                if is_readable(smbi.Protect) {
                                    let slice = std::slice::from_raw_parts(
                                        str_ptr,
                                        (str_len - 1) as usize,
                                    );
                                    name = String::from_utf16_lossy(slice);
                                }
                            }
                        }
                    }
                }
            }
            out.push((order, name));
        }
    }
    LeaveCriticalSection(cs);
    out
}

fn exe_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..n as usize]);
    PathBuf::from(full).parent().map(|p| p.to_path_buf())
}

struct Logger {
    path: PathBuf,
    t0: u64,
}

impl Logger {
    fn new(win64: &Path) -> Self {
        let path = win64.join("sp_pak_mount.log");
        let _ = fs::write(&path, "=== sp_pak_mount.asi v1.2 started ===\r\n");
        Self {
            path,
            t0: unsafe { GetTickCount64() },
        }
    }
    fn log(&self, msg: &str) {
        let dt = unsafe { GetTickCount64().saturating_sub(self.t0) };
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "[+{:5}ms] {}", dt, msg);
        }
    }
}

unsafe fn mount_mods_pass(
    tag: &str,
    pak_pf: *mut c_void,
    mount_fn: MountFn,
    mods_dirs: &[PathBuf],
    log: &Logger,
) -> (u32, u32) {
    let mounted = snapshot_mounted_paks(pak_pf);
    let mut max_official_order: u32 = 0;
    for (ord, name) in &mounted {
        let low = name.to_ascii_lowercase();
        let is_mod = low.contains("silverpalacemods")
            || low.contains("auroramods")
            || low.contains("splocalcontent")
            || low.contains("vimod");
        if !is_mod && *ord > max_official_order && *ord < 10_000_000 {
            max_official_order = *ord;
        }
    }

    let mut mod_paks = Vec::new();
    for d in mods_dirs {
        if d.is_dir() {
            collect_paks(d, &mut mod_paks);
        }
    }
    mod_paks.sort();

    let base_order = max_official_order
        .saturating_add(50_000)
        .max(MOD_BASE_ORDER)
        .min(800_000);
    let mut newly_mounted = 0u32;
    let mut already_mounted = 0u32;

    for pak_path in &mod_paks {
        let fname_low = pak_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if fname_low.is_empty() {
            continue;
        }
        let ucas_open = is_ucas_mounted(pak_path);
        let existing = mounted
            .iter()
            .find(|(_, n)| n.to_ascii_lowercase().ends_with(&fname_low));
        if let Some((ord, _)) = existing {
            if ucas_open && *ord > max_official_order {
                already_mounted += 1;
                log.log(&format!(
                    "[{}] OK already mounted: {} order={} ucas=OPEN",
                    tag, fname_low, ord
                ));
                continue;
            }
            let n_stale = neutralize_stale_pak_entry(pak_pf, &fname_low);
            log.log(&format!(
                "[{}] RECOVER zombie/low-order {} (old_order={}, max_official={}, ucas_open={}, neutralized={})",
                tag, fname_low, ord, max_official_order, ucas_open, n_stale
            ));
        }

        let path_str = pak_path.to_string_lossy().replace('\\', "/");
        let path_w = to_wide(&path_str);
        let ok = mount_fn(
            pak_pf,
            path_w.as_ptr(),
            base_order,
            ptr::null(),
            1,
            ptr::null_mut(),
        );
        if ok != 0 {
            newly_mounted += 1;
            let ucas_after = is_ucas_mounted(pak_path);
            log.log(&format!(
                "[{}] Mount(auto) {} base={} -> OK (ucas={})",
                tag,
                path_str,
                base_order,
                if ucas_after { "OPEN" } else { "UNMOUNTED" }
            ));
        } else {
            let mp_w = to_wide("../../../");
            let ok2 = mount_fn(
                pak_pf,
                path_w.as_ptr(),
                base_order,
                mp_w.as_ptr(),
                1,
                ptr::null_mut(),
            );
            if ok2 != 0 {
                newly_mounted += 1;
            }
            let ucas_after = is_ucas_mounted(pak_path);
            log.log(&format!(
                "[{}] Mount(../../../) {} base={} -> {} (ucas={})",
                tag,
                path_str,
                base_order,
                if ok2 != 0 { "OK" } else { "FAILED" },
                if ucas_after { "OPEN" } else { "UNMOUNTED" }
            ));
        }
    }

    let after = snapshot_mounted_paks(pak_pf);
    log.log(&format!(
        "[{}] summary: total_paks={} max_official={} found_mods={} already_mounted={} newly_mounted={}",
        tag,
        after.len(),
        max_official_order,
        mod_paks.len(),
        already_mounted,
        newly_mounted
    ));
    (already_mounted, newly_mounted)
}

unsafe extern "system" fn worker(_param: *mut c_void) -> DWORD {
    let Some(win64) = exe_dir() else { return 0 };
    let log = Logger::new(&win64);
    log.log(&format!("sp_pak_mount v1.3 Worker tid={} win64={}", GetCurrentThreadId(), win64.display()));

    let exe_base = GetModuleHandleW(ptr::null()) as usize;
    let Some((img_base, img_end)) = get_image_bounds(exe_base) else {
        log.log("ERROR: Could not read PE image bounds");
        return 0;
    };

    // 1. Dynamically resolve FPakPlatformFile::Mount via UTF-16 "Mount Begin Pak='%s'"
    let needle_w: Vec<u8> = "Mount Begin Pak='%s'"
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let mut mount_addr = 0usize;
    for attempt in 0..80 {
        let str_hits = find_bytes_in_image(img_base, img_end, &needle_w, 8);
        if !str_hits.is_empty() {
            for (x, _) in find_lea_xrefs(img_base, img_end, &str_hits) {
                if let Some(fn_start) = find_func_start(x, 0x240) {
                    mount_addr = fn_start;
                    break;
                }
            }
        }
        if mount_addr != 0 {
            log.log(&format!(
                "Dynamic Mount=0x{:X} (rva=0x{:X}, attempt {})",
                mount_addr,
                mount_addr - img_base,
                attempt + 1
            ));
            break;
        }
        Sleep(100);
    }
    if mount_addr == 0 {
        let cand = img_base + FALLBACK_RVA_MOUNT;
        if query_ptr(cand).map(|m| is_executable(m.Protect)).unwrap_or(false) {
            mount_addr = cand;
            log.log(&format!("Fallback Mount=0x{:X}", mount_addr));
        }
    }

    // 2. Dynamically resolve FPlatformFileManager::Get & FindPlatformFile via L"PakFile\0"
    let (pfm_get_addr, find_pf_addr) = if let Some((g, f)) = resolve_pfm_pair(img_base, img_end) {
        log.log(&format!(
            "Dynamic PFMGet=0x{:X} (rva=0x{:X}) FindPF=0x{:X} (rva=0x{:X})",
            g,
            g - img_base,
            f,
            f - img_base
        ));
        (g, f)
    } else {
        let g = img_base + FALLBACK_RVA_PFM_GET;
        let f = img_base + FALLBACK_RVA_FIND_PF;
        log.log(&format!("Fallback PFMGet=0x{:X} FindPF=0x{:X}", g, f));
        (g, f)
    };

    let ok_exec = mount_addr != 0
        && query_ptr(pfm_get_addr).map(|m| is_executable(m.Protect)).unwrap_or(false)
        && query_ptr(find_pf_addr).map(|m| is_executable(m.Protect)).unwrap_or(false);
    if !ok_exec {
        log.log("ABORT: Function addresses not executable");
        return 0;
    }

    let pfm_get: PfmGetFn = std::mem::transmute(pfm_get_addr);
    let find_pf: FindPfFn = std::mem::transmute(find_pf_addr);
    let mount_fn: MountFn = std::mem::transmute(mount_addr);
    let pakfile_w = to_wide("PakFile");

    // 3. Wait for FPakPlatformFile to initialize with at least 1 base pak
    let mut pak_pf: *mut c_void = ptr::null_mut();
    for _ in 0..400 {
        let pfm = pfm_get();
        if !pfm.is_null() {
            let pf = find_pf(pfm, pakfile_w.as_ptr());
            if !pf.is_null() {
                let n = *((pf as usize + 0x18) as *const i32);
                if n >= 4 {
                    pak_pf = pf;
                    log.log(&format!("FPakPlatformFile=0x{:X} ready ({} paks)", pf as usize, n));
                    break;
                }
            }
        }
        Sleep(100);
    }
    if pak_pf.is_null() {
        log.log("TIMEOUT waiting for FPakPlatformFile");
        return 0;
    }

    let sp_dir = win64
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&win64);
    let mods_dirs = vec![
        sp_dir.join("Content").join("Paks").join("SilverPalaceMods"),
        sp_dir.join("Content").join("Paks").join("AuroraMods"),
    ];

    // Pass 1 (early boot): mount immediately (and recover any zombie .pak mounted before SP_IOStore)
    Sleep(200);
    mount_mods_pass("boot", pak_pf, mount_fn, &mods_dirs, &log);

    // Pass 2 (post PersistentDownloadDir settle): wait up to 180s for hotfix paks to finish mounting
    // and verify every mod .ucas is genuinely mounted above official hotfix order
    let mut last_cnt = *((pak_pf as usize + 0x18) as *const i32);
    let mut settled = 0u32;
    let mut mid_checked = false;
    for tick in 0..720u32 {
        Sleep(250);
        let cnt = *((pak_pf as usize + 0x18) as *const i32);
        if cnt != last_cnt {
            last_cnt = cnt;
            settled = 0;
        } else if cnt >= 50 {
            settled += 1;
            if settled >= 8 {
                mount_mods_pass("post-pdd", pak_pf, mount_fn, &mods_dirs, &log);
                break;
            }
        }
        if !mid_checked && tick == 60 {
            mid_checked = true;
            mount_mods_pass("mid-boot", pak_pf, mount_fn, &mods_dirs, &log);
        }
    }

    // Lightweight trigger watcher (Silvernia Hub button -> Everlight\sp_pak_mount.trigger)
    // + Ctrl+Shift+F10 hotkey (avoids colliding with FreeCam's F10 Anti-Dither toggle!)
    let trigger_path = win64.join("Everlight").join("sp_pak_mount.trigger");
    let _ = fs::remove_file(&trigger_path);
    let mut combo_down = false;
    loop {
        Sleep(150);
        if trigger_path.is_file() {
            let _ = fs::remove_file(&trigger_path);
            mount_mods_pass("hub", pak_pf, mount_fn, &mods_dirs, &log);
        }
        let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
        let f10 = (GetAsyncKeyState(VK_F10) as u16 & 0x8000) != 0;
        let pressed = ctrl && shift && f10;
        if pressed && !combo_down {
            combo_down = true;
            mount_mods_pass("Ctrl+Shift+F10", pak_pf, mount_fn, &mods_dirs, &log);
        } else if !pressed {
            combo_down = false;
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst: HMODULE,
    reason: DWORD,
    _reserved: *mut c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(hinst);
        let h = CreateThread(ptr::null_mut(), 0, worker, ptr::null_mut(), 0, ptr::null_mut());
        if !h.is_null() {
            CloseHandle(h);
        }
    }
    1
}
