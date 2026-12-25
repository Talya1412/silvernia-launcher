# Silvernia Launcher — Electron Patch Pipeline (`toolbox/`)

Idempotent patching, verification, and ASAR packaging modules for **Silvernia Launcher v1.7.6.11**.

| Module | Purpose |
| --- | --- |
| `mfg6x.py` | Main entry point orchestrating `preload`, `main`, and `renderer` patches (MFG 6×, Ray Tracing, FastLaunch v2, Multi-Source Workshop, SpLocalContent, secure `<webview>`). |
| `aurora_suite.py` | Batch mod manager, metadata/notes/rename, screenshot manager, quick snapshots, launch args & backup proxy DLL switcher. |
| `ux_polish.py` | Multilingual translator IPC (`auto`/`en`/`zh`/`vi`, optional Gemini 2.5 Flash Lite), safe hotkey guide & live conflict warnings. |
| `fps_osd.py` | Real ReShade 6.8.0 **FPS OSD** editor (`[OVERLAY]` / `[STYLE]` / `[INPUT]`) with live preview. |
| `workshop_ux.py` | Searchable, expandable character picker and progressive zero-stall mod grid. |
| `security_hardening.py` | DPAPI (`safeStorage`) encryption for API keys, strict launch-arg allowlist, path traversal guard, `allowRunningInsecureContent: false`. |
| `auto_repair.py` | **Auto-Repair v2** (13 health checks incl. DX12 shader cache check & 1-click reset, rolling `config.lastgood.json` backups, silent startup recovery, dry-run, per-row fix, JSON export, JSONL repair history). |
| `agent_bridge.py` | Loopback-only `127.0.0.1` HTTP/JSON bridge with 256-bit Bearer token for `silvernia-cli.exe` / MCP. |
| `smart_detect.py` | Scored multi-source game folder detector (running processes, backups, Uninstall Registry, `MuiCache`, Steam, Epic, `A:`–`Z:`). |
| `github_star.py` | Top-right TitleBar 1-click GitHub ★ Star button + Liquid Glass thank-you popup. |
| `auto_updater.py` | GitHub Releases auto-updater (`Talya1412/silvernia-launcher`) + multilingual Markdown `SilverniaReleaseNotes`. |
| `vfx_engine.py` | Subtle GPU-composited obsidian-gold ambient VFX. |
| `polish_vi.py` / `polish_vi_extra.py` | Natural Vietnamese localization strings for the `VI` locale option. |
| `i18n_multi.py` / `i18n_en.json` | 3-language support (**English default / Vietnamese / Simplified Chinese**), Liquid Glass dropdown switcher & `od.load()`/`od.save()` hardening. |
| `clipboard_paths.py` | Clipboard through main-process IPC and click-to-copy game/launcher paths. |
| `diag_accuracy.py` | PAK mount confirmation from `sp_pak_mount.log`, stale engine log filtering, frame-generation state and the persistent event log. |
| `workshop_detail.py` (+ `_main.js`, `_ui.js`, `.css`) | Full Workshop mod details (GameBanana / Nexus / Modulus) with tabs, safe rich text and translation. |
| `i18n_runtime.js` / `i18n_extra.json` | Display-boundary translation runtime and the extra EN / VI / source-text dictionaries. |
| `audit_i18n.cjs` / `audit_ignore.json` | i18n audit of the patched bundles; exits non-zero on unresolved user-visible strings. |
| `pack.py` | Repacks `resources/app.asar`, injects Liquid Glass CSS & strict CSP, and verifies SHA-256 integrity. |
| `testmfg.cjs` | AST parse checks, `ReShade.ini` round-trip tests, MFG 6× / FastBoot / conflict scanner / module assertions. |

## Safe Offline Build Workflow

```powershell
# Always extract the baseline offline via sp-helper (never run old EXEs against live %APPDATA%)
sp-helper.exe extract-sfx --exe SilverniaLauncher-1.7.6.3.exe --out-dir build_base
python mfg6x.py
node --check localized-preload.cjs
node --check localized-index.cjs
python pack.py
node testmfg.cjs
node audit_i18n.cjs localized-index-BKBZt0e8.js
node audit_i18n.cjs localized-index.cjs
```
