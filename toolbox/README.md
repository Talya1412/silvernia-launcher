# Silver Palace Toolbox 1.7.4 — All-in-One Build Scripts

This folder contains the patch, test, and packaging scripts that build the all-in-one **Silver Palace Toolbox v1.7.4** archive (`SilverPalace-Toolbox-1.7.4.zip`) on [GitHub Releases](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest).

## Key Files

| File | Purpose |
| --- | --- |
| `mfg6x.py` | Patches Electron preload, main, and renderer bundles to embed the 1-click **MFG 6× + VRAM Bypass** installer (`resources/silver/mfg6x/`), backup/restore uninstaller, `2×–6×` + Dynamic MFG controls, in-game Ray Tracing toggle, and **Fast Launch** automation (`resources/silver/scripts/FastLaunch-SilverPalace.ps1`). |
| `testmfg.cjs` | Automated Node.js test suite (Acorn AST check, `ReShade.ini` round-trip, and end-to-end mock install / Ray Tracing toggle / uninstall verification). |
| `fix2.py` / `testfix.cjs` | Adds Retry UX handling when the official Silver Palace Launcher is open during mod changes. |
| `pack.py` / `verify.py` / `zip174.py` | Repacks `resources/app.asar`, verifies exact modified entries, and builds `SilverPalace-Toolbox-1.7.4.zip` with the bundled `resources/silver/mfg6x/` payload. |
| `build.cjs`, `vi.json`, `characters.json`, `locales/vi-VN.json` | Optional community Vietnamese UI localization files and string QA helpers (`qa.cjs`, `scan.cjs`, `missing.cjs`). |
