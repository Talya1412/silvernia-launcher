<div align="center">

<img src="assets/banner.svg" alt="Silvernia Launcher" width="100%" />

<br/>

[![Release](https://img.shields.io/github/v/release/Talya1412/silvernia-launcher?label=Release&color=D8B36A&style=for-the-badge)](https://github.com/Talya1412/silvernia-launcher/releases/latest)
[![Rust](https://img.shields.io/badge/Core%20%26%20CLI-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Languages](https://img.shields.io/badge/UI-EN%20%7C%20VI%20%7C%20%E4%B8%AD%E6%96%87-5A4628?style=for-the-badge)](#highlights)
[![Platform](https://img.shields.io/badge/Windows-x64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#quick-start)
[![License](https://img.shields.io/badge/License-MIT--NC-D8B36A?style=for-the-badge)](LICENSE)

**Unified launcher, mod manager, ReShade 6.8 / MFG 6× hub & AI-agent-ready CLI for *Silver Palace*.**  
*Single portable EXE (`SilverniaLauncher-1.7.6.9.exe`) — versioned as `<upstream>.<silvernia>` (`1.7.6` → `1.7.6.9`).*

[Download Latest](https://github.com/Talya1412/silvernia-launcher/releases/latest) · [Highlights](#highlights) · [Agent CLI & MCP](#agent-cli--mcp-server) · [Hotkeys](#safe-in-game-hotkeys) · [Build from Source](#build-from-source)

</div>

---

## Highlights

| Area | Details |
| --- | --- |
| **Multilingual Liquid Glass UI** | Apple-inspired obsidian-gold Liquid Glass theme, full **Zen Mode** wallpaper hide, a compact dropdown switcher for **English (default) / Tiếng Việt / 简体中文** with Windows locale auto-detection, and a **1-click GitHub ★ Star** button in the top-right TitleBar. |
| **GitHub Releases Auto-Updater** | Checks and downloads updates directly from `Talya1412/silvernia-launcher` (strict HTTPS allowlist, 10–500 MB cap, PE `MZ` header check, SHA-256 verification), paired with formatted **Markdown release notes** that support `en`/`vi`/`zh` sections and cached auto-translation. |
| **Auto-Repair v2 (12 Checks) & Security** | Rolling `config.lastgood.json` + 5-copy backups under `silver/backups/`, silent startup recovery if config is wiped, checks for Win64 layout, protected proxy DLLs, DLSS5/MFG runtime, `ReShade.ini`, `Engine.ini`/`GameUserSettings.ini`, mod trios across `~mods` / `AuroraMods` / `SpLocalContent`, JSON hygiene, DPAPI key migration, `silvernia://` protocol, and disk space. Supports **Dry-Run**, **per-row Fix**, **JSON export**, and **JSONL repair history**. API keys are encrypted at rest with **Windows DPAPI**; Electron runs with **strict CSP** and **Sandbox** enabled. |
| **Smart Multi-Source Game Detection** | Scored discovery across running processes, launcher configs & rolling backups, Windows Uninstall Registry (`HKLM`/`WOW6432Node`/`HKCU`), `MuiCache`, Steam Registry + `libraryfolders.vdf`, Epic Games manifests, and all mounted drives `A:`–`Z:`. |
| **Agent Bridge + CLI & MCP Server** | Loopback-only **`127.0.0.1` HTTP/JSON bridge** (256-bit per-session Bearer token, `Host` header check, no CORS, never exposes API keys) paired with **`silvernia-cli.exe`**, a native Rust CLI (`--json`) and **stdio MCP JSON-RPC 2.0 server** (7 tools) for AI agents. |
| **Graphics & Real ReShade 6.8 FPS OSD** | One-click **MFG 6× + VRAM Bypass** (`dlss5-nr.addon64`, `renodx-mfgunlock.addon64`), **UE5 FastBoot**, **Ray Tracing** toggle, and a live **FPS OSD** editor writing directly to `ReShade.ini [OVERLAY] / [STYLE] / [INPUT]` with real-time preview. |
| **Rust FastLaunch v2** | Pure Win32/COM engine ([src/fast_launch.rs](src/fast_launch.rs)) that clears hung ghost processes, triggers `Start Game`, boosts CPU priority, avoids Detours deadlocks, and clicks straight through to 3D gameplay. |
| **Multi-Source Mod Workshop & Web Tools** | Aggregates **Modulus + GameBanana + Nexus Mods** with `silvernia://` 1-click installs, smart translation (optional **Gemini 2.5 Flash Lite**), in-game mod queue, real `.utoc`/`.pak` conflict scanning, runtime loader `sp_pak_mount.asi` v1.3, plus embedded **SilverPalaceTools** and **Wiki VN** (5,263-pin Live Map). |

---

## Architecture

```mermaid
flowchart LR
  User["User (GUI)"] --> App["SilverniaLauncher.exe\n(Electron · Liquid Glass · Sandbox)"]
  App -->|"127.0.0.1 + 256-bit Bearer"| Bridge["Agent Bridge"]
  Agent["AI Agent\n(Antigravity / Claude / Cursor)"] -->|"MCP stdio / --json"| CLI["silvernia-cli.exe\n(Rust Native CLI & MCP)"]
  CLI --> Bridge
  CLI --> Core["Game & Configs\n(ReShade.ini · config.lastgood.json)"]
  App --> Helper["sp-helper.exe\n(FastLaunch v2 · Patchers · SFX)"]
  Helper --> Game["Silver Palace\n(UE5.4 · DLSS5 · MFG 6× · Mods)"]
```

---

## Quick Start

1. Close **Silver Palace** completely.
2. Download **`SilverniaLauncher-1.7.6.9.exe`** (and optionally **`silvernia-cli.exe`**) from [**GitHub Releases**](https://github.com/Talya1412/silvernia-launcher/releases/latest).
3. Run `SilverniaLauncher-1.7.6.9.exe` from anywhere:
   - First launch extracts via multithreaded `zstd` into `%LOCALAPPDATA%\SilverniaLauncher-Cache\`.
   - All user configs, backups, and web sessions stay safely in `%APPDATA%\SilverPalaceToolbox\`.
4. On the **Play** page, click **Detect** to locate *Silver Palace* automatically.

---

## Agent CLI & MCP Server

Register `silvernia-cli.exe` in any MCP-compatible AI agent (Antigravity, Claude Desktop, Cursor, Codex, etc.):

```json
{
  "mcpServers": {
    "silvernia-launcher": {
      "command": "C:\\path\\to\\silvernia-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

| CLI Command | Description |
| --- | --- |
| `silvernia-cli status --json` | Launcher, game, DLSS5/MFG/ViMod, security & live bridge status |
| `silvernia-cli detect --json` | Multi-source game folder detection (`A:`–`Z:`, Steam, Epic, Registry) |
| `silvernia-cli doctor` | 10-point disk diagnostic (exit code `0` healthy, `2` warnings/errors) |
| `silvernia-cli repair [--fix <id>] [--dry-run] --json` | Backup-backed self-healing repair |
| `silvernia-cli config <get\|backup\|restore> --json` | Inspect, back up, or restore `silver/config.json` |
| `silvernia-cli mods list --json` | List Workshop mods and `.pak` counts |
| `silvernia-cli graphics <get\|set> --json` | Read or update DLSS5 NR, MFG 6× & FPS OSD |
| `silvernia-cli bridge <status\|health\|doctor\|mods\|navigate\|toast>` | Control the running GUI over `127.0.0.1` |

---

## Safe In-Game Hotkeys

All defaults avoid **Silver Palace** system keys (`F1`–`F6`, `Alt+WASD`) and wardrobe mod menus (`F7` / `` ` ``):

| Hotkey | Action |
| --- | --- |
| `Home` / `Alt + Home` | Toggle **DLSS 5 NR** panel / **MFG 6× Unlock** panel |
| `Shift + Home` | Toggle native **ReShade** menu |
| `End` | Toggle DLSS 5 NR *(avoids `Insert` and `F6` Photo Mode)* |
| `Ctrl + F10` | Toggle ReShade 6.8 **FPS OSD** |
| `Ctrl + [` / `Ctrl + ]` | Cycle previous / next color filter preset |
| `Alt + O` | Toggle **Mod Overlay** |
| `F12` / `F10` | Hot Reload: suspend/restore mods / force reload |
| `F9` / `F8` / `F11` | FreeCam / Anti-Dither / Camera lock |
| `Ctrl + Shift + F10` | Scan & hot-mount `.pak` mods via `sp_pak_mount.asi` v1.3 |

---

## Repository Structure

```text
silvernia-launcher/
├── assets/
│   ├── banner.svg             # Obsidian-gold vector banner for README
│   └── icon.ico               # Application icon
├── src/                       # Native Rust workspace (3 binaries)
│   ├── cli_main.rs            # Agent CLI & stdio MCP JSON-RPC 2.0 server
│   ├── helper_main.rs         # FastLaunch, patchers, pack-sfx & offline extract-sfx
│   ├── sfx_stub.rs            # Win32 zstd single-EXE bootstrapper
│   ├── detect.rs              # Multi-source game detector (A-Z, Steam, Epic, backups)
│   ├── fast_launch.rs         # FastLaunch v2 (UIA/GDI/SendInput + Ghost Watchdog)
│   ├── sp_pak_mount.rs        # Everlight runtime loader ASI v1.3
│   ├── workshop.rs            # GameBanana & Nexus downloader / translator / updater
│   ├── viet_hoa.rs            # Optional Vietnamese patch, UID hide & font manager
│   ├── patchers.rs            # Pure Rust VRAM bypass patchers
│   └── config.rs              # Safe ReShade.ini & Ray Tracing config helpers
├── toolbox/                   # Electron ASAR patch pipeline (see toolbox/README.md)
├── configs/                   # Reference MFGAdaUnlock.ini & ReShade snippet
├── patchers/                  # Reference Python VRAM patch scripts
├── Cargo.toml                 # Rust crate manifest
├── SHA256SUMS.txt             # SHA-256 hashes for bundled runtime files
└── LICENSE                    # MIT-NC (Non-Commercial) license
```

---

## Build from Source

```powershell
# 1. Test & build all 3 Rust binaries (GNU toolchain)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --target x86_64-pc-windows-gnu --bin silvernia-cli
cargo build --release --target x86_64-pc-windows-gnu --bin sp-helper --bin sp-sfx-stub --bin silvernia-cli

# 2. Extract baseline offline (never touches live %APPDATA%)
target\x86_64-pc-windows-gnu\release\sp-helper.exe extract-sfx `
  --exe SilverniaLauncher-1.7.6.3.exe --out-dir build_base

# 3. Patch, verify & repack ASAR (see toolbox/README.md)
python toolbox\mfg6x.py
python toolbox\pack.py
node toolbox\testmfg.cjs

# 4. Pack single portable EXE
target\x86_64-pc-windows-gnu\release\sp-helper.exe pack-sfx `
  --stub target\x86_64-pc-windows-gnu\release\sp-sfx-stub.exe `
  --dir sfx_stage --out SilverniaLauncher-1.7.6.9.exe --level 19
```

---

## Credits & License

- **Upstream base**: [modulus-dot/silverpalace-toolbox](https://github.com/modulus-dot/silverpalace-toolbox) · **MFG Unlock**: [mavismmg/MFGAdaUnlock-RenoDx](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **Community tools**: [SilverPalaceTools](https://silverpalacetools.com/vi) · [Silver Palace Wiki VN](https://silverpalacewikivietnam.com/)
- **Graphics**: ReShade (BSD 3-Clause) · NVIDIA Streamline & DLSS

Licensed under **[MIT-NC (MIT License with Non-Commercial Clause)](LICENSE)** by `Talya1412`. Unofficial community project, independent of the game developer. All file modifications are backed up automatically before writing.
