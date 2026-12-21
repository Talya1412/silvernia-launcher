# Silver Palace Toolbox v1.7.5 — Single-EXE Launcher (MFG 6× · DLSS 5 VRAM Bypass · Rust FastLaunch)

[![Version](https://img.shields.io/badge/Toolbox-v1.7.5-D8B36A?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest)
[![Rust](https://img.shields.io/badge/Core%20%26%20SFX-100%25%20Rust-DEA584?style=flat-square&logo=rust)](Cargo.toml)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![Streamline](https://img.shields.io/badge/Streamline-2.14.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![DLSS](https://img.shields.io/badge/DLSS%20%2F%20DLSS--G-310.9.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat-square)](LICENSE)

Single-file portable **Silver Palace Toolbox v1.7.5** (`SilverPalaceToolbox-1.7.5.exe`) keeping the **original Silver Palace Toolbox UI** while replacing script tooling with a **native Rust core** (`sp-helper.exe` + zstd SFX launcher `sp-sfx-stub.exe`) and bundling:

- **MFG 6× + DLSS 5 Neural Rendering VRAM Bypass** — 1-click install, backup & restore for Streamline `2.14.16`, DLSS / DLSS-G `310.9.16`, and both VRAM-patched add-ons (`dlss5-nr.addon64` + `renodx-mfgunlock.addon64`)
- **Built-in Low-Latency Mode** — Reflex On+Boost, VRR Headroom, DXGI Waitable `MaxFrameLatency=1`, Minimal NR VRAM Buffering, Fast Half-Res Optical Flow, and UE5 low-latency CVars without lowering graphics quality or ReShade filters
- **Multi-Source Mod Workshop (`Modulus` + `GameBanana` + `Nexus Mods`)** — source filter tabs, deduplication, persistent Vietnamese auto-translation, 1-click install / toggle / uninstall, Auto-Enable after download, and **full Auto-Update** for installed mods across all 3 sources
- **Enhanced Mod Loader & Runtime IoStore/PAK Mounter (`sp_pak_mount.asi`)** — ships a clean-room native Rust Everlight module (`src/sp_pak_mount.rs`) that automatically mounts all `Content\Paks\SilverPalaceMods` & `AuroraMods` IoStore/PAK mods via `FPakPlatformFile::Mount` on Silver Palace Global `v1.0.1.16+` (plus in-game `F10` live mount for newly added mods), alongside per-mod `_P` load-order priority, real `.utoc`/`.pak` asset-level conflict detection, and safe **ASI / Lua / UE5 INI / ReShade Preset** management
- **Native Rust Win32 FastLaunch** — auto-clicks Start on the official Launcher via UIAutomation, detects & recovers from Detours startup deadlocks, raises CPU priority to `AboveNormal`, minimizes the Launcher, and auto-clicks `CLICK TO START` straight into 3D
- **In-Game Ray Tracing Toggle** — updates `GameUserSettings.ini` and `GraphicsQuality.json` in one click
- **Vietnamese Game Translation Integration** ([silverpalacetools.com/vi/viet-hoa](https://silverpalacetools.com/vi/viet-hoa)) — live manifest update checks, 1-click Enable/Disable `ViMod`, and direct launch/download of `SilverPalaceTools`

> Verified live in open-world gameplay on an **RTX 4060 Laptop GPU (8 GB, Driver 621.47, Windows 11 26200)** with sustained **MFG 6×** + **DLSS 5 NR Passes 2** and zero `sl::Result 39` errors.

---

## Quick Start (Single `.exe`)

1. **Close Silver Palace** completely.
2. Download **`SilverPalaceToolbox-1.7.5.exe`** from [**GitHub Releases**](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest) and double-click it anywhere (no manual unzipping!).
   - First launch unpacks to `%LOCALAPPDATA%\SilverPalaceToolbox-Cache\` via multi-threaded zstd in ~1.5 seconds.
   - Every subsequent launch starts in **< 3 ms** directly from cache.
3. Select your Silver Palace folder on the Home tab (**Auto-detect** or **Browse**).
4. Open the **DLSS5 & FG** tab:
   - Install **ReShade DLSS5** first if not installed yet.
   - Click **Install MFG 6× + VRAM Bypass** inside the **MFG 6×** panel (backs up originals to `_Backups\`, installs Streamline `2.14.16` + DLSS `310.9.16` + both VRAM-bypass add-ons, merges `ReShade.ini`, and syncs `sp-dlss5-install.json`).
   - Pick your multiplier (**2×–6×**), **Dynamic MFG**, and toggle **Ray Tracing** off *(recommended on 8 GB GPUs)*.
   - Optional: enable or update the Vietnamese game translation (`silverpalacetools.com/vi/viet-hoa`) right in the **Vietnamese Mod** panel or from Quick Tweaks on the Home tab.
5. Keep **Fast Launch** enabled on the Home tab and click **Play Silver Palace**!

---

## What This Fixes & Integrates

| Component | Details |
| --- | --- |
| **Single-EXE Rust SFX (`src/sfx_stub.rs`)** | `716 KB` native Win32 zstd bootstrapper with embedded Silver Palace icon; extracts once to `%LOCALAPPDATA%`, auto-cleans stale cache versions, and launches in `< 3 ms` thereafter. |
| **Native Rust Helper (`src/helper_main.rs`)** | `2.7 MB` zero-dependency Win32 binary (`resources\silver\bin\sp-helper.exe`) powering FastLaunch (COM `IUIAutomation` + GDI + `SendInput` + Detours deadlock recovery), binary patchers (`src/patchers.rs`), and `silverpalacetools.com` manifest/download verification (`src/viet_hoa.rs`) — zero PowerShell or Python needed at runtime. |
| **`dlss5-nr.addon64` VRAM Guard Bypass** | 4-byte patch at `RVA 0xeed65` (`margin_mb = 0`, `budget_guard = off`) eliminating `event=pass_held` lockouts on 8 GB GPUs so `NRPasses 1 / 2 / 3` switch freely. |
| **`renodx-mfgunlock.addon64` `sl::Result 39` Fix** | Pure RIP-relative (ASLR-safe, `GUARD_CF=False`) shims in `.text` cave + `.detourd` mapping `sl::Result::eWarnOutOfVRAM (39) → 0 (eOk)` for `slDLSSGSetOptions` & `slDLSSGGetState`, keeping NVIDIA-signed `sl.dlss_g.dll` 100% untouched. |
| **Runtime Mod Mounter (`src/sp_pak_mount.rs`)** | `304 KB` clean-room Rust Everlight module (`Everlight\Modules\sp_pak_mount.asi`) that dynamically resolves `FPakPlatformFile::Mount` + `FPlatformFileManager` and mounts all `SilverPalaceMods` / `AuroraMods` IoStore/PAK archives above `PersistentDownloadDir` hotfixes and below `ViMod`, fixing mods not rendering on Silver Palace Global `v1.0.1.16+` (plus `F10` live mount for newly added mods and diagnostics log verification). |
| **Toolbox v1.7.5 UI Preserved** | Retains the full Silver Palace Toolbox `v1.7.5` interface (including download queue & improved dialogs), upgraded with Multi-Source Workshop (Modulus + GameBanana + Nexus), Auto-Translate/Auto-Update/Auto-Enable, In-Game Mod Queue, Load Order `_P`, Real `.utoc`/`.pak` Conflict Scanner, ASI/Lua/INI Extra Mods, ReShade filters, FreeCam/Anti-Dither, profiles, and About credits. |

---

## Default In-Game Hotkeys

| Hotkey | Action |
| --- | --- |
| `Home` | Open / close ReShade overlay |
| `Alt + Home` | Open / close **MFG Unlock** floating panel (`2×–6×`, Dynamic MFG) |
| `Alt + F8` | Toggle MFG performance overlay |
| `F6` | Toggle DLSS 5 Neural Rendering |
| `F9` / `F10` / `F11` | FreeCam / Anti-Dither (`F10` also live-mounts newly added `.pak` mods via `sp_pak_mount.asi`) / Camera Lock |
| `Ctrl + [` / `Ctrl + ]` | Cycle ReShade filter presets |

---

## Build From Source (Rust)

```powershell
# Run Rust unit tests (includes byte-exact binary patcher & INI round-trip verification)
cargo test --target x86_64-pc-windows-gnu

# Build native Rust helper & single-EXE SFX stub
cargo build --release --target x86_64-pc-windows-gnu
# Outputs:
#   target\x86_64-pc-windows-gnu\release\sp-helper.exe   (~2.7 MB)
#   target\x86_64-pc-windows-gnu\release\sp-sfx-stub.exe (~716 KB)

# Build clean-room Rust Everlight IoStore/PAK mounter module (sp_pak_mount.asi)
rustc --edition 2021 --crate-type cdylib --target x86_64-pc-windows-gnu -C opt-level=s -C panic=abort -C lto=thin -C strip=symbols -o sp_pak_mount.asi src\sp_pak_mount.rs

# Package a Toolbox 1.7.5 directory into a single portable .exe
sp-helper.exe pack-sfx --stub sp-sfx-stub.exe --dir path\to\SilverPalace-Toolbox-1.7.5 --out SilverPalaceToolbox-1.7.5.exe --level 19
```

---

## Repository Structure

```text
silverpalace-mfg6x/
├── Cargo.toml                 # Rust crate v1.7.5 (sp-helper + sp-sfx-stub)
├── build.rs                   # Embeds assets/icon.ico via windres
├── assets/icon.ico            # Silver Palace launcher icon
├── src/
│   ├── helper_main.rs         # Headless Rust CLI helper + multi-threaded zstd SFX packer
│   ├── sfx_stub.rs            # Native Win32 zstd single-EXE cached bootstrapper
│   ├── sp_pak_mount.rs        # Clean-room Rust Everlight ASI module (FPakPlatformFile::Mount + F10 live mount)
│   ├── workshop.rs            # Multi-source GameBanana/Nexus fetchers, translator & direct downloader
│   ├── fast_launch.rs         # Pure Win32/COM UIA/GDI FastLaunch + Detours deadlock recovery
│   ├── patchers.rs            # Native Rust binary patchers (dlss5-nr.addon64 & renodx-mfgunlock.addon64)
│   ├── viet_hoa.rs            # silverpalacetools.com/vi/viet-hoa manifest & ViMod manager
│   ├── config.rs              # Non-destructive ReShade.ini & Ray Tracing config engine
│   └── detect.rs              # Auto-detection & Win32 process checks
├── patchers/                  # Standalone Python reference patchers (--verify / --restore)
├── configs/                   # Reference MFGAdaUnlock.ini & ReShade-MFG6x-snippet.ini
├── scripts/                   # Standalone Windows CLI helpers
├── toolbox/                   # Silver Palace Toolbox 1.7.5 UI patch/pack/test scripts
└── SHA256SUMS.txt             # SHA-256 manifest for bundled payload binaries
```

---

## Credits & Disclaimer

- **Silver Palace Toolbox v1.7.5** by [modulus-dot](https://github.com/modulus-dot/silverpalace-toolbox)
- **MFG Unlock (MFGAdaUnlock-RenoDx)** by [mavismmg](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **Silver Palace Tools (Vietnamese Localization)** by [silverpalacetools.com](https://silverpalacetools.com/vi/viet-hoa)
- **ReShade** by crosire (BSD 3-Clause)
- **NVIDIA Streamline & DLSS** binaries belong to NVIDIA Corporation

> Unofficial community project. Always keep backups before modifying game files and use third-party overlays/modifications at your own risk.
