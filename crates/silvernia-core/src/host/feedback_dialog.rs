//! Windows feedback ZIP destination picker. No file is created by this module.
//! The caller starts collection and writes only after the owner chooses a path.
use super::{HostError, HostResult};
use std::path::PathBuf;

#[cfg(windows)]
pub(super) fn choose(default_name: &str) -> HostResult<Option<PathBuf>> {
    let name = default_name.to_owned();
    // Tauri's calling thread may already be MTA. Keep COM interfaces and their
    // releases on one dedicated STA and never change the caller's apartment.
    std::thread::Builder::new()
        .name("feedback-save".into())
        .spawn(move || {
            use std::ffi::OsString;
            use std::os::windows::ffi::OsStringExt;
            use windows::core::{w, HRESULT, HSTRING};
            use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            };
            use windows::Win32::UI::Shell::{
                Common::COMDLG_FILTERSPEC, FileSaveDialog, IFileSaveDialog, FOS_FORCEFILESYSTEM,
                FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, SIGDN_FILESYSPATH,
            };
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    unsafe {
                        CoUninitialize();
                    }
                }
            }
            let show = || -> windows::core::Result<Option<PathBuf>> {
                // SAFETY: Initialize this new thread's apartment before creating
                // COM objects; drop the guard after all interfaces are released.
                unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                    let _apartment = Apartment;
                    let dialog: IFileSaveDialog =
                        CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                    dialog.SetOptions(
                        dialog.GetOptions()?
                            | FOS_FORCEFILESYSTEM
                            | FOS_NOCHANGEDIR
                            | FOS_OVERWRITEPROMPT
                            | FOS_PATHMUSTEXIST,
                    )?;
                    dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                        pszName: w!("ZIP"),
                        pszSpec: w!("*.zip"),
                    }])?;
                    dialog.SetDefaultExtension(w!("zip"))?;
                    dialog.SetFileName(&HSTRING::from(&name))?;
                    // Native localized Save As title, not a custom untranslated label.
                    if let Err(err) = dialog.Show(HWND::default()) {
                        if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                            return Ok(None);
                        }
                        return Err(err);
                    }
                    let raw = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                    // SIGDN_FILESYSPATH is a COM-allocated, nul-terminated path.
                    // Construct from UTF-16, not a lossy UTF-8 conversion.
                    let result = PathBuf::from(OsString::from_wide(raw.as_wide()));
                    CoTaskMemFree(Some(raw.0.cast()));
                    Ok(Some(result))
                }
            };
            show().map_err(|e| HostError::Failed(e.to_string()))
        })
        .map_err(|e| HostError::Failed(e.to_string()))?
        .join()
        .map_err(|_| HostError::Failed("feedback chooser thread failed".into()))?
}
#[cfg(not(windows))]
pub(super) fn choose(_default_name: &str) -> HostResult<Option<PathBuf>> {
    Err(HostError::Failed(
        "feedback Save As is unavailable on this platform".into(),
    ))
}
