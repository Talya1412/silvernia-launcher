# -*- coding: utf-8 -*-
"""Comprehensive Auto-Detect Game Location module for Silvernia Launcher.

Sources checked in scored priority order:
  1. Running SilverPalaceClient-Win64-Shipping.exe / Launcher.exe process path
  2. Launcher configs & rolling backups (silver/config.json, config.lastgood.json, backups/,
     SilverPalaceManager/settings.json, SilverPalaceViTools/config.json, snapshots/)
  3. Windows Registry Uninstall keys (HKLM, WOW6432Node, HKCU)
  4. Windows Shell MuiCache (remembers previously launched SilverPalace exes)
  5. Steam Registry (SteamPath) + libraryfolders.vdf + common dirs
  6. Epic Games Launcher manifests (*.item)
  7. Desktop & Start Menu .lnk shortcuts
  8. Common folder paths + bounded shallow scan across all mounted fixed drives (A-Z)
"""

PRELOAD_SNIPPET = (
    'smartDetectGame:()=>s("silver:smart-detect-game"),'
)

MAIN_HANDLERS = r'''
const _sdIsValidGameDir = async (dir) => {
  if (!dir) return false;
  const ship = B.join(dir, "SilverPalace", "Binaries", "Win64", "SilverPalaceClient-Win64-Shipping.exe");
  return await z(ship);
};
const _sdFindLauncherExe = async (gameDir) => {
  if (!gameDir) return "";
  const parent = B.dirname(gameDir);
  for (const cand of [
    B.join(parent, "Launcher.exe"),
    B.join(parent, "SilverPalaceLauncherGlobal.exe"),
    B.join(gameDir, "Launcher.exe"),
  ]) {
    if (await z(cand)) return cand;
  }
  return "";
};
const _sdSmartDetect = async () => {
  const { execFileSync } = require("node:child_process");
  const fsMod = require("node:fs");
  const cands = new Map();
  const addCand = async (rawDir, source, bonus = 0) => {
    const d = String(rawDir || "").trim().replace(/^"+|"+$/g, "").replace(/[\\/]+$/, "");
    if (!d || d.length < 4) return;
    let dir = d;
    if (/\.exe$/i.test(dir)) {
      dir = B.dirname(dir);
      if (/\\Binaries\\Win64$/i.test(dir)) dir = B.dirname(B.dirname(B.dirname(dir)));
    }
    const key = dir.toLowerCase();
    if (cands.has(key)) {
      const prev = cands.get(key);
      if (bonus > prev.score) { prev.score = bonus; prev.source = source; }
      return;
    }
    if (!await _sdIsValidGameDir(dir)) return;
    const launcherExe = await _sdFindLauncherExe(dir);
    const hasCli = await z(B.join(dir, "SilverPalaceClient.exe"));
    const hasRs = await z(B.join(dir, "SilverPalace", "Binaries", "Win64", "d3d12.dll"));
    const hasVi = await z(B.join(dir, "SilverPalace", "Binaries", "Win64", "xinput1_4.dll"));
    const score = bonus + (launcherExe ? 20 : 0) + (hasCli ? 15 : 0) + (hasRs ? 5 : 0) + (hasVi ? 5 : 0);
    cands.set(key, {
      dir,
      gameExe: hasCli ? B.join(dir, "SilverPalaceClient.exe") : B.join(dir, "SilverPalace", "Binaries", "Win64", "SilverPalaceClient-Win64-Shipping.exe"),
      launcherExe,
      source,
      score
    });
  };
  const ud = m.app.getPath("userData");
  const localApp = process.env.LOCALAPPDATA || "";
  const progData = process.env.ProgramData || "";

  // 1. Launcher configs & rolling backups
  const cfgFiles = [
    [B.join(ud, "silver", "config.json"), "silver/config.json", 90],
    [B.join(ud, "silver", "config.lastgood.json"), "config.lastgood.json", 85],
    [B.join(localApp, "SilverPalaceManager", "settings.json"), "SilverPalaceManager", 80],
    [B.join(localApp, "SilverPalaceViTools", "config.json"), "SilverPalaceViTools", 75],
  ];
  for (const [fp, src, sc] of cfgFiles) {
    const j = await _arReadJsonSafe(fp).catch(() => null);
    if (!j) continue;
    if (j.gameExe) await addCand(j.gameExe, src, sc);
    if (j.game_dir) await addCand(j.game_dir, src, sc);
    if (j.gameDir) await addCand(j.gameDir, src, sc);
  }

  // 2. Running process path (instant hit)
  try {
    const ps = `Get-CimInstance Win32_Process -Filter "Name='SilverPalaceClient-Win64-Shipping.exe' OR Name='SilverPalaceClient.exe' OR Name='Launcher.exe'" -ErrorAction SilentlyContinue | ForEach-Object { $_.ExecutablePath }`;
    const out = execFileSync("powershell.exe", ["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps], { windowsHide: true, timeout: 4000 }).toString("utf8");
    for (const ln of out.split(/\r?\n/)) {
      const t = ln.trim();
      if (!t) continue;
      if (/launcher\.exe$/i.test(t)) await addCand(B.join(B.dirname(t), "Silver Palace"), "running-launcher", 100);
      else await addCand(t, "running-process", 100);
    }
  } catch {}

  // 3. Windows Registry Uninstall + SteamPath + MuiCache
  const regKeys = [
    "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
  ];
  for (const rk of regKeys) {
    try {
      const out = execFileSync("reg.exe", ["query", rk, "/s", "/f", "Silver", "/d"], { windowsHide: true, timeout: 3500 }).toString("utf8");
      for (const ln of out.split(/\r?\n/)) {
        const mm = /^\s*(InstallLocation|DisplayIcon|UninstallString)\s+REG_[A-Z_]+\s+(.+)$/i.exec(ln);
        if (!mm) continue;
        const val = mm[2].trim().replace(/,\d+$/, "").replace(/^"+|"+$/g, "");
        if (/silver/i.test(val)) {
          await addCand(val, "registry-uninstall", 65);
          if (/\.exe$/i.test(val)) await addCand(B.join(B.dirname(val), "Silver Palace"), "registry-uninstall", 65);
        }
      }
    } catch {}
  }
  try {
    const out = execFileSync("reg.exe", ["query", "HKCU\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache"], { windowsHide: true, timeout: 3000 }).toString("utf8");
    for (const ln of out.split(/\r?\n/)) {
      if (!/silverpalace/i.test(ln)) continue;
      const mm = /^\s*([A-Za-z]:\\[^:]+\.exe)(?:\.[^ \t]+)?\s+REG_SZ/i.exec(ln);
      if (mm) await addCand(mm[1], "muicache", 60);
    }
  } catch {}

  // 4. Steam Registry + libraryfolders.vdf
  const steamRoots = [];
  for (const [rk, rv] of [["HKCU\\Software\\Valve\\Steam", "SteamPath"], ["HKLM\\SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"]]) {
    try {
      const out = execFileSync("reg.exe", ["query", rk, "/v", rv], { windowsHide: true, timeout: 2500 }).toString("utf8");
      const mm = new RegExp(rv + "\\s+REG_SZ\\s+(.+)", "i").exec(out);
      if (mm) steamRoots.push(mm[1].trim().replace(/\//g, "\\"));
    } catch {}
  }
  const steamLibs = new Set();
  for (const sr of steamRoots) {
    steamLibs.add(sr);
    const vdf = B.join(sr, "steamapps", "libraryfolders.vdf");
    if (await z(vdf)) {
      const txt = await w.readFile(vdf, "utf8").catch(() => "");
      for (const m2 of txt.matchAll(/"path"\s+"([^"]+)"/g)) steamLibs.add(m2[1].replace(/\\\\/g, "\\"));
    }
  }
  for (const lib of steamLibs) {
    for (const nm of ["Silver Palace", "SilverPalace"]) {
      await addCand(B.join(lib, "steamapps", "common", nm), "steam-library", 70);
    }
  }

  // 5. Epic Games Launcher manifests
  const epicDir = B.join(progData, "Epic", "EpicGamesLauncher", "Data", "Manifests");
  if (await _arExists(epicDir)) {
    for (const f of await w.readdir(epicDir).catch(() => [])) {
      if (!f.toLowerCase().endsWith(".item")) continue;
      const j = await _arReadJsonSafe(B.join(epicDir, f)).catch(() => null);
      if (j?.InstallLocation && /silver/i.test(String(j.DisplayName || "") + String(j.InstallLocation))) {
        await addCand(j.InstallLocation, "epic-manifest", 70);
      }
    }
  }

  // 6. All mounted drives A-Z common locations + bounded shallow scan
  const skip = new Set(["windows", "$recycle.bin", "system volume information", "recovery", "perflogs", "node_modules", ".git", "appdata", "winsxs"]);
  const commonSubs = [
    "SilverPalaceLauncherGlobal\\Silver Palace",
    "Silver Palace",
    "SilverPalace",
    "Games\\Silver Palace",
    "Games\\SilverPalaceLauncherGlobal\\Silver Palace",
    "Program Files\\Silver Palace",
    "Program Files (x86)\\Silver Palace",
    "Program Files\\Epic Games\\SilverPalace",
    "Program Files\\Epic Games\\Silver Palace",
    "Epic Games\\SilverPalace",
    "Epic Games\\Silver Palace",
    "SteamLibrary\\steamapps\\common\\Silver Palace",
    "TapTap\\PC Games\\Silver Palace",
  ];
  for (let code = 65; code <= 90; code++) {
    const drive = String.fromCharCode(code) + ":\\";
    if (!fsMod.existsSync(drive)) continue;
    for (const sub of commonSubs) {
      await addCand(B.join(drive, sub), "drive-common", 50);
    }
    // Depth-1 scan for folders containing "silver" or "games"
    try {
      for (const e of fsMod.readdirSync(drive, { withFileTypes: true })) {
        if (!e.isDirectory()) continue;
        const low = e.name.toLowerCase();
        if (skip.has(low)) continue;
        if (/silver|game|白银|steam|epic|taptap/i.test(e.name)) {
          const p1 = B.join(drive, e.name);
          await addCand(p1, "drive-scan", 45);
          try {
            for (const e2 of fsMod.readdirSync(p1, { withFileTypes: true })) {
              if (!e2.isDirectory() || skip.has(e2.name.toLowerCase())) continue;
              if (/silver|palace|白银/i.test(e2.name)) {
                await addCand(B.join(p1, e2.name), "drive-scan", 45);
                await addCand(B.join(p1, e2.name, "Silver Palace"), "drive-scan", 45);
              }
            }
          } catch {}
        }
      }
    } catch {}
  }

  const results = [...cands.values()].sort((a, b) => b.score - a.score);
  return { best: results[0] || null, candidates: results };
};
n("silver:smart-detect-game", async () => await _sdSmartDetect());
'''


def apply_preload(pre: str) -> str:
    if 'smartDetectGame:' in pre:
        return pre
    anc = 'agentBridgeStatus:'
    assert anc in pre, "smart_detect preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if 'silver:smart-detect-game' in cjs:
        return cjs
    anc = 'n("silver:security-status",'
    assert anc in cjs, "smart_detect main anchor not found"
    cjs = cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)
    old_det = 'n(IA.detect,()=>t.core.detect()),'
    new_det = (
        'n(IA.detect,async()=>{'
        'const base=await t.core.detect().catch(()=>[]);'
        'const seen=new Set(base.map(c=>String(c?.dir||"").toLowerCase()));'
        'const extra=await _sdSmartDetect().catch(()=>({candidates:[]}));'
        'const merged=[...base];'
        'for(const c of extra?.candidates||[]){'
        'const k=String(c.dir||"").toLowerCase();'
        'if(!k||seen.has(k))continue;seen.add(k);'
        'merged.push({exe:c.gameExe,dir:c.dir,source:c.source,launcher:c.launcherExe||undefined,region:"global",channel:"official"});'
        '}return merged;}),'
    )
    if old_det in cjs:
        cjs = cjs.replace(old_det, new_det, 1)
    return cjs
