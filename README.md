# Silvernia Launcher v1.7.5 — Silver Palace Vietnamese Launcher (MFG 6× · DLSS 5 VRAM Bypass · Rust FastLaunch · Mod Manager)

[![Version](https://img.shields.io/badge/Silvernia-v1.7.5-D8B36A?style=flat-square)](https://github.com/Talya1412/silvernia-launcher/releases/latest)
[![Rust](https://img.shields.io/badge/Core%20%26%20SFX-100%25%20Rust-DEA584?style=flat-square&logo=rust)](Cargo.toml)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/Talya1412/silvernia-launcher)
[![Streamline](https://img.shields.io/badge/Streamline-2.14.16-informational?style=flat-square)](https://github.com/Talya1412/silvernia-launcher)
[![DLSS](https://img.shields.io/badge/DLSS%20%2F%20DLSS--G-310.9.16-informational?style=flat-square)](https://github.com/Talya1412/silvernia-launcher)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat-square)](LICENSE)

Single-file portable **Silvernia Launcher v1.7.5** (`SilverniaLauncher-1.7.5.exe`) — streamlined **Silver Palace–only, Vietnamese-first** launcher and mod manager powered by a **native Rust core** (`sp-helper.exe` + zstd SFX bootstrapper `sp-sfx-stub.exe`) and clean-room Rust Everlight runtime mounter (`sp_pak_mount.asi`):

- **Clean Silver Palace–Only Vietnamese UI** — stripped of unrelated games (Azur Promilia), Chinese-only netdisks (Quark / PikPak), Bilibili-only patches, Chinese announcements, and language switcher clutter; preserves existing `%APPDATA%\SilverPalaceToolbox` settings & mod records seamlessly
- **MFG 6× + DLSS 5 Neural Rendering VRAM Bypass** — 1-click install, backup & restore for Streamline `2.14.16`, DLSS / DLSS-G `310.9.16`, and both VRAM-patched add-ons (`dlss5-nr.addon64` + `renodx-mfgunlock.addon64`)
- **Built-in Low-Latency Mode** — Reflex On+Boost, VRR Headroom, DXGI Waitable `MaxFrameLatency=1`, Minimal NR VRAM Buffering, Fast Half-Res Optical Flow, and UE5 low-latency CVars without lowering graphics quality or ReShade filters
- **Multi-Source Mod Workshop (`Modulus` + `GameBanana` + `Nexus Mods`)** — source filter tabs, deduplication, persistent Vietnamese auto-translation, 1-click install / toggle / uninstall, Auto-Enable after download, In-Game Mod Queue, and **full Auto-Update** for installed mods across all 3 sources
- **Enhanced Mod Loader & Runtime IoStore/PAK Mounter (`sp_pak_mount.asi` v1.2)** — clean-room native Rust Everlight module (`src/sp_pak_mount.rs`) that automatically mounts all `Content\Paks\SilverPalaceMods` & `AuroraMods` IoStore/PAK mods via `FPakPlatformFile::Mount` on Silver Palace Global `v1.0.1.16+` (neutralizing boot-race zombie `.pak`-only entries so `.ucas` textures/meshes always render, plus `F10` live mount), alongside per-mod `_P` load-order priority, real `.utoc`/`.pak` asset-level conflict detection, and safe **ASI / Lua / UE5 INI / Companion Tool (`TOOL`) / ReShade Preset** management
- **Native Rust Win32 FastLaunch** — auto-clicks Start on the official Launcher via UIAutomation, detects & recovers from Detours startup deadlocks, raises CPU priority to `AboveNormal`, minimizes the Launcher, auto-launches enabled companion tools (`SideKeys.exe`, etc.), and auto-clicks `CLICK TO START` straight into 3D
- **In-Game Ray Tracing Toggle** — updates `GameUserSettings.ini` and `GraphicsQuality.json` in one click
- **Vietnamese Game Translation Integration** ([silverpalacetools.com/vi/viet-hoa](https://silverpalacetools.com/vi/viet-hoa)) — live manifest update checks, 1-click Enable/Disable `ViMod`, and direct launch/download of `SilverPalaceTools`

> Verified live in open-world gameplay on an **RTX 4060 Laptop GPU (8 GB, Driver 621.47, Windows 11 26200)** with sustained **MFG 6×** + **DLSS 5 NR Passes 2** and zero `sl::Result 39` errors.

---

## Quick Start (Single `.exe`)

1. **Close Silver Palace** completely.
2. Download **`SilverniaLauncher-1.7.5.exe`** from [**GitHub Releases**](https://github.com/Talya1412/silvernia-launcher/releases/latest) and double-click it anywhere (no manual unzipping!).
   - First launch unpacks to `%LOCALAPPDATA%\SilverniaLauncher-Cache\` via multi-threaded zstd in ~1.5 seconds.
   - Every subsequent launch starts in **< 3 ms** directly from cache.
   - All settings, GPU quality packs, installed mod lists, and Nexus API keys stay safely in `%APPDATA%\SilverPalaceToolbox\`.
3. Select your Silver Palace folder on the Home tab (**Tự tìm** or **Chọn thư mục**).
4. Open the **DLSS5 và FG** tab:
   - Install **ReShade DLSS5** first if not installed yet.
   - Click **Cài MFG 6× + Vá VRAM** inside the **MFG 6×** panel (backs up originals to `_Backups\`, installs Streamline `2.14.16` + DLSS `310.9.16` + both VRAM-bypass add-ons, merges `ReShade.ini`, and syncs `sp-dlss5-install.json`).
   - Pick your multiplier (**2×–6×**), **Dynamic MFG**, and toggle **Ray Tracing** off *(recommended on 8 GB GPUs)*.
   - Optional: enable or update the Vietnamese game translation (`silverpalacetools.com/vi/viet-hoa`) right in the **Việt hóa** panel or from Quick Tweaks on the Home tab.
5. Keep **Vào game siêu nhanh (FastLaunch)** enabled on the Home tab and click **Chơi Silver Palace**!

---

## What This Fixes & Integrates

| Component | Details |
| --- | --- |
| **Single-EXE Rust SFX (`src/sfx_stub.rs`)** | `~716 KB` native Win32 zstd bootstrapper with embedded Silver Palace icon; extracts once to `%LOCALAPPDATA%\SilverniaLauncher-Cache\`, auto-cleans stale cache versions, and launches in `< 3 ms` thereafter. |
| **Native Rust Helper (`src/helper_main.rs`)** | `~2.7 MB` zero-dependency Win32 binary (`resources\silver\bin\sp-helper.exe`) powering FastLaunch (COM `IUIAutomation` + GDI + `SendInput` + Detours deadlock recovery), multi-source Workshop fetching/translation/downloads (`src/workshop.rs`), binary patchers (`src/patchers.rs`), and `silverpalacetools.com` manifest/download verification (`src/viet_hoa.rs`) — zero PowerShell or Python needed at runtime. |
| **`dlss5-nr.addon64` VRAM Guard Bypass** | 4-byte patch at `RVA 0xeed65` (`margin_mb = 0`, `budget_guard = off`) eliminating `event=pass_held` lockouts on 8 GB GPUs so `NRPasses 1 / 2 / 3` switch freely. |
| **`renodx-mfgunlock.addon64` `sl::Result 39` Fix** | Pure RIP-relative (ASLR-safe, `GUARD_CF=False`) shims in `.text` cave + `.detourd` mapping `sl::Result::eWarnOutOfVRAM (39) → 0 (eOk)` for `slDLSSGSetOptions` & `slDLSSGGetState`, keeping NVIDIA-signed `sl.dlss_g.dll` 100% untouched. |
| **Runtime Mod Mounter (`src/sp_pak_mount.rs` v1.2)** | Clean-room Rust Everlight module (`Everlight\Modules\sp_pak_mount.asi`) that dynamically resolves `FPakPlatformFile::Mount` + `FPlatformFileManager`, checks `.ucas` handle mounting to eliminate boot-race zombie `.pak` entries, and mounts all `SilverPalaceMods` / `AuroraMods` IoStore/PAK archives above `PersistentDownloadDir` hotfixes and below `ViMod` (plus `F10` live mount and diagnostics verification). |
| **Streamlined Silvernia UI** | Dedicated Silver Palace Vietnamese experience with Multi-Source Workshop (Modulus + GameBanana + Nexus), Auto-Translate/Auto-Update/Auto-Enable, In-Game Mod Queue, Load Order `_P`, Real `.utoc`/`.pak` Conflict Scanner, ASI/Lua/INI/Tool Extra Mods, ReShade filters, FreeCam/Anti-Dither, and profiles — with Azur Promilia, Quark/PikPak, Bilibili, and Chinese announcement clutter removed. |

---

## Default In-Game Hotkeys (Unified Silvernia Hub)

| Hotkey | Action |
| --- | --- |
| `Home` | Open / close **Silvernia Hub** (single unified menu: Graphics, MFG 6×, DLSS 5 NR, Single FPS HUD, Color Filters, FreeCam/Anti-Dither & Live Mod Mount) |
| `F6` | Quick toggle DLSS 5 Neural Rendering |
| `Ctrl + [` / `Ctrl + ]` | Cycle ReShade color filter presets |
| `F9` / `F10` / `F11` | FreeCam / Anti-Dither / Camera Lock |
| `Ctrl + Shift + F10` | Live-mount newly added `.pak` mods via `sp_pak_mount.asi` v1.3 (or click inside Silvernia Hub) |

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

# Package a Silvernia Launcher directory into a single portable .exe
sp-helper.exe pack-sfx --stub sp-sfx-stub.exe --dir path\to\SilverPalace-VI-1.7.5 --out SilverniaLauncher-1.7.5.exe --level 19
```

---

## Repository Structure

```text
silvernia-launcher/
├── Cargo.toml                 # Rust crate v1.7.5 (sp-helper + sp-sfx-stub)
├── build.rs                   # Embeds assets/icon.ico via windres
├── assets/icon.ico            # Silver Palace launcher icon
├── src/
│   ├── helper_main.rs         # Headless Rust CLI helper + multi-threaded zstd SFX packer
│   ├── sfx_stub.rs            # Native Win32 zstd single-EXE cached bootstrapper
│   ├── sp_pak_mount.rs        # Clean-room Rust Everlight ASI module (v1.2 IoStore/PAK mounter + F10 live mount)
│   ├── workshop.rs            # Multi-source GameBanana/Nexus fetchers, translator & direct downloader
│   ├── fast_launch.rs         # Pure Win32/COM UIA/GDI FastLaunch + Detours deadlock recovery
│   ├── patchers.rs            # Native Rust binary patchers (dlss5-nr.addon64 & renodx-mfgunlock.addon64)
│   ├── viet_hoa.rs            # silverpalacetools.com/vi/viet-hoa manifest & ViMod manager
│   ├── config.rs              # Non-destructive ReShade.ini & Ray Tracing config engine
│   └── detect.rs              # Auto-detection & Win32 process checks
├── patchers/                  # Standalone Python reference patchers (--verify / --restore)
├── configs/                   # Reference MFGAdaUnlock.ini & ReShade-MFG6x-snippet.ini
├── scripts/                   # Standalone Windows CLI helpers
├── toolbox/                   # Silvernia Launcher UI patch/pack/test scripts
└── SHA256SUMS.txt             # SHA-256 manifest for bundled payload binaries
```

---

## Credits & Disclaimer

- **Upstream Base**: Silver Palace Toolbox v1.7.5 by [modulus-dot](https://github.com/modulus-dot/silverpalace-toolbox)
- **MFG Unlock (MFGAdaUnlock-RenoDx)** by [mavismmg](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **Silver Palace Tools (Vietnamese Localization)** by [silverpalacetools.com](https://silverpalacetools.com/vi/viet-hoa)
- **ReShade** by crosire (BSD 3-Clause)
- **NVIDIA Streamline & DLSS** binaries belong to NVIDIA Corporation

> Unofficial community project. Always keep backups before modifying game files and use third-party overlays/modifications at your own risk.
