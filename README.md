# Silver Palace — MFG 6× & DLSS 5 Neural Rendering VRAM Bypass

[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![Tested](https://img.shields.io/badge/Tested-RTX%204060%20Laptop%208GB-76B900?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![Streamline](https://img.shields.io/badge/Streamline-2.14.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![DLSS](https://img.shields.io/badge/DLSS%20%2F%20DLSS--G-310.9.16-informational?style=flat-square)](https://github.com/Talya1412/silverpalace-mfg6x)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat-square)](LICENSE)

All-in-one **Silver Palace Toolbox 1.7.4** build and reproducible binary patchers to run **NVIDIA DLSS Multi Frame Generation (up to 6×)** simultaneously with **DLSS 5 Neural Rendering (`NRPasses = 2/3`)** on **RTX 40-series 8 GB+ GPUs** — eliminating hardcoded VRAM budget lockouts and Streamline `sl::Result 39` (`eWarnOutOfVRAM`) shutdowns.

Everything is bundled directly inside **`SilverPalaceToolbox.exe`** — download **one single ZIP** from [Releases](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest) and install, configure, or uninstall in one click.

> Verified live in open-world gameplay on an **RTX 4060 Laptop GPU (8 GB, Driver 621.47, Windows 11 26200)** with sustained **MFG 6×** + **DLSS 5 NR Passes 2** and zero `sl::Result 39` errors.

---

## Quick Start (Single-ZIP Install)

### Prerequisites
- **NVIDIA RTX 40-series (or newer) GPU** with a recent Game Ready driver and **Hardware-Accelerated GPU Scheduling (HAGS)** enabled in Windows.

### Steps
1. **Close Silver Palace** completely.
2. Download **`SilverPalace-Toolbox-1.7.4.zip`** from [**GitHub Releases**](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest), extract it into its own folder, and run **`SilverPalaceToolbox.exe`**.
3. On the Home page, click **Auto-detect** or **Browse** to select your Silver Palace folder.
4. Open the **DLSS5 & FG** tab:
   - Install **ReShade DLSS5** first if you haven't already (provides ReShade `d3d12.dll` and the DLSS 5 NR runtime).
   - Inside the **MFG 6× & VRAM Bypass** panel, click **Install MFG 6× + VRAM Bypass**.
     - Automatically backs up existing files to `<GameDir>\_Backups\Before-MFG6x-*\`.
     - Deploys **Streamline 2.14.16**, **DLSS / DLSS-G 310.9.16**, VRAM-patched **`dlss5-nr.addon64`**, VRAM-patched **`renodx-mfgunlock.addon64`**, and **`MFGAdaUnlock.ini`** from the bundled `resources\silver\mfg6x\` payload.
     - Safely merges `[RenoDX.DLSS5]` & `[RenoDX.MFGUnlock]` into `ReShade.ini` and syncs SHA-256 hashes in `sp-dlss5-install.json`.
   - Pick your **MFG multiplier (`2×–6×`)**, **Dynamic MFG**, and toggle **Ray Tracing** off right inside the same panel *(recommended on 8 GB GPUs for high base FPS and smooth camera pacing)*.
5. Leave **Fast Launch** enabled on the Home page and click **Launch** — Toolbox automatically clicks Start on the official launcher, recovers from Detours startup deadlocks, boosts game CPU priority, minimizes the launcher, and clicks `CLICK TO START` straight into the 3D world. Enable **DLSS Frame Generation** in-game.

### Clean Uninstall
Click **Uninstall & Restore** inside the **MFG 6×** panel at any time to restore your automatic backup and remove added MFG files cleanly.

---

## What This Fixes

| Bottleneck on 8 GB GPUs | Stock Behavior | Fixed Behavior |
| --- | --- | --- |
| `dlss5-nr.addon64` VRAM Guard | Hardcoded `budget_guard=on` + `margin_mb=512` locks `NRPasses` at `1` (`event=pass_held`) and auto-downgrades NR quality. | Patched 4 bytes (`budget_guard=off`, `margin_mb=0`) so `NRPasses 1 / 2 / 3` switch freely without throttling. |
| Streamline `sl::Result 39` (`eWarnOutOfVRAM`) | Crossing DXGI soft VRAM budget in open world causes `sl.dlss_g.dll` to return warning `39`. Both MFG Unlock and UE5 treat `39 != 0` as fatal → drops 6× to 2×, then kills DLSS-G. | ASLR-safe RIP-relative shims inside `renodx-mfgunlock.addon64` map `0x27 (39) → 0 (eOk)` for `slDLSSGSetOptions` & `slDLSSGGetState`. **`sl.dlss_g.dll` stays 100% NVIDIA-signed and untouched.** |
| Multi-file manual setup | Requires manually hunting Streamline 2.14.16 DLLs, editing `ReShade.ini`, and running separate scripts. | Bundled natively inside `SilverPalaceToolbox.exe` (`resources\silver\mfg6x\`) with 1-click Install, Uninstall, Multiplier (`2×–6×`), Dynamic MFG, and Ray Tracing toggle. |
| Slow launch / Detours startup deadlock | Official launcher requires manual Start click, wastes CEF GPU memory, occasionally deadlocks during ReShade/Detours init, and waits on the title screen. | Built-in **Fast Launch** toggle auto-clicks Start Game via Windows UIA, detects & retries startup deadlocks, sets `AboveNormal` CPU priority, minimizes the launcher, and auto-clicks `CLICK TO START` straight into 3D. |

---

## Default Hotkeys

| Hotkey | Action |
| --- | --- |
| `Home` | Open / close ReShade overlay |
| `Alt + Home` | Open / close **MFG Unlock** floating panel (`2×–6×`, Dynamic MFG) |
| `Alt + F8` | Toggle MFG Unlock performance overlay |
| `F6` | Toggle DLSS 5 Neural Rendering |
| `F9` / `F10` / `F11` | FreeCam / Anti-Dither / Camera Lock |
| `Ctrl + [` / `Ctrl + ]` | Cycle ReShade filter presets |

---

## Repository Structure

This repository stays lightweight and auditable — all source scripts, configs, and reproducible binary patchers live here, while the single all-in-one executable bundle (`SilverPalace-Toolbox-1.7.4.zip`) is published on [GitHub Releases](https://github.com/Talya1412/silverpalace-mfg6x/releases/latest):

```text
silverpalace-mfg6x/
├── README.md                          # Overview, quick start, and technical notes
├── LICENSE                            # MIT License
├── SHA256SUMS.txt                     # SHA-256 checksums of all bundled payload binaries
├── patchers/
│   ├── patch_dlss5_nr_vram.py         # Reproducible 4-byte binary patcher for dlss5-nr.addon64 v15.2.0
│   └── patch_mfgunlock_vram.py        # Reproducible ASLR-safe sl::Result 39 shim for renodx-mfgunlock.addon64 v1.13.0
├── configs/
│   ├── MFGAdaUnlock.ini               # Coexist config (DLSS 5 NR + MFG Unlock)
│   └── ReShade-MFG6x-snippet.ini      # Reference [RenoDX.DLSS5] & [RenoDX.MFGUnlock] keys
├── scripts/
│   ├── Disable-Ray-Tracing.cmd        # Optional standalone CLI helper to disable in-game Ray Tracing
│   └── FastLaunch-SilverPalace.ps1    # Automated fast-launch script (also bundled inside Toolbox)
└── toolbox/                           # Build/patch/test scripts for the all-in-one Toolbox 1.7.4 package
```

---

## DIY Binary Patching (Auditable / Reproducible)

If you prefer patching your own original `.addon64` files manually instead of using the all-in-one Toolbox installer, both Python 3 patchers verify exact bytes, save `.orig` backups, and support `--verify` and `--restore`:

```powershell
# Apply patches
python patchers/patch_dlss5_nr_vram.py "path\to\dlss5-nr.addon64"
python patchers/patch_mfgunlock_vram.py "path\to\renodx-mfgunlock.addon64"

# Verify patch state & SHA-256
python patchers/patch_dlss5_nr_vram.py --verify "path\to\dlss5-nr.addon64"
python patchers/patch_mfgunlock_vram.py --verify "path\to\renodx-mfgunlock.addon64"

# Restore original bytes at any time
python patchers/patch_dlss5_nr_vram.py --restore "path\to\dlss5-nr.addon64"
python patchers/patch_mfgunlock_vram.py --restore "path\to\renodx-mfgunlock.addon64"
```

### Technical Summary

1. **`patch_dlss5_nr_vram.py` (`dlss5-nr.addon64` v15.2.0.3000)**
   - Patches 4 bytes at `RVA 0xeed65` (file offset `0xee165`) where `margin_mb = 512` and `budget_guard = 1` are hardcoded regardless of INI values.
   - Sets `margin_mb = 0`, `budget_guard = 0`, updates the log string pointer `"on" → "off"`, and synchronizes `sp-dlss5-install.json`.
   - Verified in `ReShade.log`: `NR-VRAM v2 budget_guard=off margin_mb=0`, sustained `NR-COST ... pass=2`.

2. **`patch_mfgunlock_vram.py` (`renodx-mfgunlock.addon64` v1.13.0.0)**
   - In Streamline 2.14.16, `sl.dlss_g.dll` returns `sl::Result::eWarnOutOfVRAM` (`39` / `0x27`) at the end of `slDLSSGSetOptions` and `slDLSSGGetState` whenever DXGI `CurrentUsage` exceeds the soft budget.
   - Injects pure RIP-relative (ASLR-safe, `GUARD_CF=False`) wrapper shims into the zero-padded tail of `.text` (`VA 0x1803776e0..0x18037777b`) with real-pointer slots in `.detourd` (`VA 0x18072b020..0x18072b02f`).
   - Each shim calls the untouched NVIDIA-signed `sl.dlss_g.dll` function and maps `eax == 0x27 → 0 (eOk)` while leaving all real error codes untouched.

> **Note on Toolbox localization:** The custom Toolbox 1.7.4 build also includes an optional Vietnamese UI language toggle alongside Chinese (`toolbox/README.md`).

---

## Credits & Disclaimer

- **Silver Palace Toolbox** by [modulus-dot](https://github.com/modulus-dot/silverpalace-toolbox)
- **MFG Unlock (MFGAdaUnlock-RenoDx)** by [mavismmg](https://github.com/mavismmg/MFGAdaUnlock-RenoDx) (MIT)
- **ReShade** by crosire
- **NVIDIA Streamline & DLSS** binaries belong to NVIDIA Corporation

> Unofficial community project. Always keep backups before modifying game files and use third-party overlays/modifications at your own risk.
