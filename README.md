# Silver Palace Manager — Native Rust Launcher, MFG 6× & DLSS 5 VRAM Bypass

[![Language](https://img.shields.io/badge/Written%20in-100%25%20Rust-DEA584?style=flat-square&logo=rust)](Cargo.toml)
[![Binary](https://img.shields.io/badge/Single%20EXE-5.4%20MB-76B900?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![Streamline](https://img.shields.io/badge/Streamline-2.14.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![DLSS](https://img.shields.io/badge/DLSS%20%2F%20DLSS--G-310.9.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat-square)](LICENSE)

Ultra-fast, portable **single-file Rust `.exe` (~5.4 MB, zero Electron, zero external DLLs, ~40 ms startup)** to install, patch, configure, and fast-launch **Silver Palace** with **NVIDIA DLSS Multi Frame Generation (up to 6×)** + **DLSS 5 Neural Rendering (`NRPasses = 2/3`)** on **RTX 40-series 8 GB+ GPUs** — plus built-in **Ray Tracing toggle**, **native Win32 FastLaunch**, and **Vietnamese game translation (`silverpalacetools.com/vi/viet-hoa`)** integration.

> Verified live in open-world gameplay on an **RTX 4060 Laptop GPU (8 GB, Driver 621.47, Windows 11 26200)** with sustained **MFG 6×** + **DLSS 5 NR Passes 2** and zero `sl::Result 39` errors.

---

## Quick Start (Single `.exe`)

1. **Close Silver Palace** completely.
2. Download **`SilverPalaceManager.exe`** (~5.4 MB) from [**GitHub Releases**](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest) and run it anywhere (no install required).
3. Your Silver Palace folder & official `Launcher.exe` are auto-detected (or click **Browse...**).
4. Open the **MFG 6× & DLSS 5** tab and click **Install MFG 6× + VRAM Bypass**:
   - Automatically downloads and SHA-256 verifies `SilverPalace-MFG6x-Pack.zip` from GitHub Releases (cached locally for instant offline reuse).
   - Creates a timestamped backup in `<GameDir>\_Backups\Before-MFG6x-*\`.
   - Deploys **Streamline 2.14.16**, **DLSS / DLSS-G 310.9.16**, VRAM-bypass patched **`renodx-mfgunlock.addon64`** & **`dlss5-nr.addon64`**, ReShade `d3d12.dll` (if missing), and **`MFGAdaUnlock.ini`**.
   - Non-destructively merges `[RenoDX.DLSS5]` & `[RenoDX.MFGUnlock]` into `ReShade.ini` and syncs `sp-dlss5-install.json`.
5. Pick your multiplier (**2×–6×**), **Dynamic MFG**, toggle **Ray Tracing** off *(recommended on 8 GB GPUs)*, and click **⚡ FAST LAUNCH** on the Home tab!

> To revert all MFG changes cleanly at any time, click **Uninstall & Restore**.

---

## Built-In Features (100% Native Rust)

| Feature | Details |
| --- | --- |
| **Zero-Bloat Single `.exe`** | Built with `eframe/egui` + native Win32 APIs (`5.4 MB`, zero Chromium/Node/Python/PowerShell runtime, links only built-in Windows DLLs). |
| **MFG 6× + VRAM Bypass Installer** | 1-click install, automatic timestamped backup, SHA-256 verification, and 1-click clean restore. |
| **Native Rust Binary Patchers** | Built-in `src/patchers.rs` ports of both VRAM bypass patches (`dlss5-nr.addon64` 4-byte guard bypass + `renodx-mfgunlock.addon64` ASLR-safe RIP-relative `sl::Result 39 -> eOk` shim, keeping NVIDIA-signed `sl.dlss_g.dll` 100% untouched). |
| **Native Win32 FastLaunch** | Pure Rust UIAutomation + GDI + `SendInput` (`src/fast_launch.rs`): auto-elevates via self-invocation if needed, clicks Start Game on the official Launcher, detects & auto-recovers from Detours startup deadlocks, raises CPU priority to `AboveNormal`, minimizes the Launcher, and auto-clicks `CLICK TO START` straight into 3D. |
| **Live Config & Ray Tracing** | Instant `< 1 ms` updates to `ReShade.ini`, `MFGAdaUnlock.ini`, `GameUserSettings.ini`, and `GraphicsQuality.json`. |
| **Vietnamese Mod Integration** | Integrates with [silverpalacetools.com/vi/viet-hoa](https://silverpalacetools.com/vi/viet-hoa) (`src/viet_hoa.rs`): checks live updates from `assets.silverpalacetools.com/vi-tools/manifest.json`, 1-click Enable/Disable `ViMod` (`pakchunk99999` + `xinput1_4.dll`), downloads/launches the official setup or installed `SilverPalaceTools` app for custom fonts, UID hiding, and OCR subtitles. |

---

## Default In-Game Hotkeys

| Hotkey | Action |
| --- | --- |
| `Home` | Open / close ReShade overlay |
| `Alt + Home` | Open / close **MFG Unlock** panel (`2×–6×`, Dynamic MFG) |
| `Alt + F8` | Toggle MFG performance overlay |
| `F6` | Toggle DLSS 5 Neural Rendering |

---

## Build From Source (Rust)

```powershell
# Run unit tests (including byte-exact binary patcher & INI round-trip tests)
cargo test --target x86_64-pc-windows-gnu

# Build single standalone release executable (~5.4 MB)
cargo build --release --target x86_64-pc-windows-gnu
# Output: target\x86_64-pc-windows-gnu\release\SilverPalaceManager.exe
```

---

## Repository Structure

```text
silverpalace-mfg6x/
├── Cargo.toml                 # Release-optimized Rust manifest (opt-level="z", thin LTO, strip)
├── src/
│   ├── main.rs                # GUI entry point + headless --fast-launch CLI worker
│   ├── app.rs                 # Dark-gold egui desktop interface (EN / VI toggle)
│   ├── detect.rs              # Auto-detect game/launcher paths, process monitor, integrity checks
│   ├── config.rs              # Non-destructive ReShade.ini, MFGAdaUnlock.ini & Ray Tracing config engine
│   ├── patchers.rs            # Native Rust binary patchers (dlss5-nr.addon64 & renodx-mfgunlock.addon64)
│   ├── installer.rs           # GitHub Release pack downloader, SHA-256 verifier, backup & restore
│   ├── fast_launch.rs         # Pure Win32/COM UIA/GDI FastLaunch with Detours deadlock auto-recovery
│   └── viet_hoa.rs            # silverpalacetools.com/vi/viet-hoa live manifest & ViMod manager
├── patchers/                  # Standalone Python reference patchers (CLI --verify / --restore)
├── configs/                   # Reference MFGAdaUnlock.ini & ReShade-MFG6x-snippet.ini
├── scripts/                   # Standalone Windows CLI helpers
├── toolbox/                   # Legacy Electron Toolbox 1.7.4 patch scripts
└── SHA256SUMS.txt             # SHA-256 checksums for all payload binaries
```

---

## Credits & Disclaimer

- **MFG Unlock (MFGAdaUnlock-RenoDx)** by [mavismmg](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **Silver Palace Tools (Vietnamese Localization)** by [silverpalacetools.com](https://silverpalacetools.com/vi/viet-hoa)
- **Silver Palace Toolbox** by [modulus-dot](https://github.com/modulus-dot/silverpalace-toolbox)
- **ReShade** by crosire (BSD 3-Clause)
- **NVIDIA Streamline & DLSS** binaries belong to NVIDIA Corporation

> Unofficial community tool. Always keep backups before modifying game files and use third-party overlays/modifications at your own risk.
