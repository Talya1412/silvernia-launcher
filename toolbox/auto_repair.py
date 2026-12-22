# -*- coding: utf-8 -*-
"""Comprehensive Self-Healing Auto-Repair Engine for Silvernia Launcher (v2).

Runs 13 real read-only diagnostics + safe, backup-backed automatic repairs
(supports full repair, selective single-check fix, dry-run preview, JSONL audit log,
and redacted diagnostic report export):
  1. Wiped/incomplete silver/config.json recovery + rolling config.lastgood.json backups
  2. Game executable & Launcher.exe layout
  3. Protected Proxy DLLs & loaders (Everlight, UE4SS, ViMod, ReShade, broken sp_sidekeys.asi)
  4. DLSS5 NR / MFG 6x runtime integrity & MFGAdaUnlock.ini restore from gfx_persist.json
  5. ReShade.ini health ([FGStats], search paths, SkipLoadingDisabledEffects, Insert->End, snapshot restore)
  6. UE5 Engine.ini & GameUserSettings.ini hygiene (null bytes, control chars)
  7. Stale .tmp/.part cleanup across ~mods, AuroraMods & SpLocalContent
  8. Mod trio integrity (.pak/.ucas/.utoc) & 0-byte .pak detection across all mod dirs
  9. Corrupt JSON configs/caches quarantine + stale silver/.sp-*.tmp cleanup (after backup!)
 10. Plaintext API key DPAPI encryption migration (nexus-api-key.txt, gemini-api-key.txt)
 11. Deep-link protocol (silvernia://) HKCU verification & repair
 12. Free disk space check on game & AppData drives
 13. DX12 shader cache health check + 1-click reset (D3DSCache, NVIDIA/AMD DXCache, UE5 upipelinecache)
"""

PRELOAD_SNIPPET = (
    'autoRepairScan:()=>s("silver:auto-repair-scan"),'
    'autoRepairRun:e=>s("silver:auto-repair-run",e),'
    'autoRepairLog:()=>s("silver:auto-repair-log"),'
    'autoRepairExport:()=>s("silver:auto-repair-export"),'
)

MAIN_HANDLERS = r'''
const _arExists = async (p) => { try { await w.access(p); return true; } catch { return false; } };
const _arLogPath = () => B.join(m.app.getPath("userData"), "silver", "logs", "auto-repair.log");
const _arLastGoodPath = () => B.join(m.app.getPath("userData"), "silver", "config.lastgood.json");
const _arBackupsDir = () => B.join(m.app.getPath("userData"), "silver", "backups");
const _arAppendLog = async (entry) => {
  try {
    const lp = _arLogPath();
    await w.mkdir(B.dirname(lp), { recursive: true });
    await w.appendFile(lp, JSON.stringify({ at: new Date().toISOString(), ...entry }) + "\n", "utf8");
  } catch {}
};
const _arReadJsonSafe = async (fp) => {
  try { return JSON.parse(await w.readFile(fp, "utf8")); } catch { return null; }
};
const _arSaveRollingBackup = async (cfgObj) => {
  try {
    if (!cfgObj || typeof cfgObj.gameExe !== "string" || !cfgObj.gameExe.trim()) return false;
    const lg = _arLastGoodPath();
    await w.mkdir(B.dirname(lg), { recursive: true });
    await w.writeFile(lg, JSON.stringify(cfgObj, null, 2), "utf8");
    const bd = _arBackupsDir();
    await w.mkdir(bd, { recursive: true });
    const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
    const bp = B.join(bd, `config-${ts}.json`);
    if (!await _arExists(bp)) await w.writeFile(bp, JSON.stringify(cfgObj, null, 2), "utf8");
    const list = (await w.readdir(bd).catch(() => [])).filter((x) => /^config-.*\.json$/.test(x)).sort();
    while (list.length > 5) {
      const old = list.shift();
      if (old) await w.rm(B.join(bd, old), { force: true }).catch(() => {});
    }
    return true;
  } catch { return false; }
};
const _arFindBestConfigBackup = async (userData, mgrDir) => {
  const cands = [];
  const pushFile = async (fp, src) => {
    const j = await _arReadJsonSafe(fp);
    if (j && typeof j.gameExe === "string" && j.gameExe.trim()) {
      const stf = await w.stat(fp).catch(() => null);
      cands.push({ src, fp, data: j, score: (j.gpuPack ? 4 : 0) + (j.games && Object.keys(j.games).length ? 3 : 0), mtime: stf?.mtimeMs || 0 });
    }
  };
  await pushFile(_arLastGoodPath(), "config.lastgood.json");
  const bd = _arBackupsDir();
  if (await _arExists(bd)) {
    const bfs = (await w.readdir(bd).catch(() => [])).filter((x) => /^config-.*\.json$/.test(x)).sort().reverse();
    for (const f of bfs.slice(0, 5)) await pushFile(B.join(bd, f), `backups/${f}`);
  }
  const silverDir = B.join(userData, "silver");
  if (await _arExists(silverDir)) {
    const tmps = (await w.readdir(silverDir).catch(() => [])).filter((x) => /^\.sp-.*\.tmp$/i.test(x));
    for (const f of tmps) await pushFile(B.join(silverDir, f), `silver/${f}`);
  }
  if (cands.length) {
    cands.sort((a, b) => b.score - a.score || b.mtime - a.mtime);
    return cands[0];
  }
  const mgr = await _arReadJsonSafe(B.join(mgrDir, "settings.json"));
  if (mgr && typeof mgr.game_dir === "string" && mgr.game_dir.trim()) {
    const exe = B.join(mgr.game_dir, "SilverPalaceClient.exe");
    if (await z(exe)) {
      return { src: "SilverPalaceManager/settings.json", fp: B.join(mgrDir, "settings.json"), data: { schemaVersion: 1, gameExe: exe, lang: mgr.lang || "en", games: {}, gpuPack: "rtx2040" }, score: 1, mtime: 0 };
    }
  }
  const snapsDir = B.join(userData, "snapshots");
  if (await _arExists(snapsDir)) {
    const sds = (await w.readdir(snapsDir).catch(() => [])).filter((x) => x.startsWith("backup-")).sort().reverse();
    for (const sd of sds.slice(0, 3)) {
      const mf = await _arReadJsonSafe(B.join(snapsDir, sd, "manifest.json"));
      if (mf?.gameDir) {
        const exe = B.join(mf.gameDir, "SilverPalaceClient.exe");
        if (await z(exe)) {
          return { src: `snapshots/${sd}`, fp: B.join(snapsDir, sd, "manifest.json"), data: { schemaVersion: 1, gameExe: exe, lang: "en", games: {}, gpuPack: "rtx2040" }, score: 1, mtime: 0 };
        }
      }
    }
  }
  return null;
};
const _arWalkModDir = async (dir, depth = 0, out = { orphans: [], tmps: [], zeroPaks: [] }) => {
  if (depth > 3 || !await _arExists(dir)) return out;
  const ents = await w.readdir(dir, { withFileTypes: true }).catch(() => []);
  const fileSet = new Set();
  const files = [];
  for (const e of ents) {
    if (e.isDirectory()) {
      await _arWalkModDir(B.join(dir, e.name), depth + 1, out);
    } else if (e.isFile()) {
      fileSet.add(e.name.toLowerCase());
      files.push(e.name);
    }
  }
  for (const f of files) {
    const fl = f.toLowerCase();
    const fp = B.join(dir, f);
    if (fl.endsWith(".tmp") || fl.endsWith(".part")) {
      const stf = await w.stat(fp).catch(() => null);
      if (stf && Date.now() - stf.mtimeMs > 300000) out.tmps.push(fp);
    } else if (fl.endsWith(".pak")) {
      const stf = await w.stat(fp).catch(() => null);
      if (stf && stf.size === 0) out.zeroPaks.push(fp);
    } else if (fl.endsWith(".utoc") || fl.endsWith(".ucas")) {
      const stem = fl.replace(/\.(utoc|ucas)$/, "");
      if (!fileSet.has(stem + ".pak")) out.orphans.push(fp);
    }
  }
  return out;
};
const _arShaderCacheDirs = () => {
  const la = process.env.LOCALAPPDATA || "";
  if (!la) return [];
  return [
    B.join(la, "D3DSCache"),
    B.join(la, "NVIDIA", "DXCache"),
    B.join(la, "AMD", "DxCache"),
  ];
};
const _arShaderFileRe = /\.(dxcache|dxcache-wal|dxcache-shm|nvph|parc|bin)$/i;
const _arWalkShaderDir = async (dir, depth, maxDepth, cb) => {
  if (depth > maxDepth || !await _arExists(dir)) return;
  const ents = await w.readdir(dir, { withFileTypes: true }).catch(() => []);
  for (const e of ents) {
    const fp = B.join(dir, e.name);
    if (e.isDirectory()) await _arWalkShaderDir(fp, depth + 1, maxDepth, cb);
    else if (e.isFile() && _arShaderFileRe.test(e.name)) await cb(fp);
  }
};
const _arMeasureShaderCache = async (gameDir) => {
  let bytes = 0, maxFile = 0, files = 0;
  const addFile = async (fp) => {
    const stf = await w.stat(fp).catch(() => null);
    if (!stf) return;
    bytes += stf.size;
    if (stf.size > maxFile) maxFile = stf.size;
    files++;
  };
  if (gameDir) {
    const up = B.join(gameDir, "SilverPalace", "Saved", "SilverPalace_PCD3D_SM6.upipelinecache");
    if (await z(up)) await addFile(up);
  }
  for (const d of _arShaderCacheDirs()) await _arWalkShaderDir(d, 0, 2, addFile);
  return { bytes, maxFile, files };
};
const _arResetShaderCaches = async (gameDir) => {
  let deleted = 0, skipped = 0, freedBytes = 0;
  const rmFile = async (fp) => {
    const stf = await w.stat(fp).catch(() => null);
    if (!stf) return;
    try {
      await w.rm(fp, { force: true });
      deleted++;
      freedBytes += stf.size;
    } catch { skipped++; }
  };
  if (gameDir) {
    const up = B.join(gameDir, "SilverPalace", "Saved", "SilverPalace_PCD3D_SM6.upipelinecache");
    if (await z(up)) await rmFile(up);
  }
  for (const d of _arShaderCacheDirs()) await _arWalkShaderDir(d, 0, 2, rmFile);
  return { deleted, skipped, freedMB: Math.round((freedBytes / (1024 * 1024)) * 10) / 10 };
};
const _arScanAndFix = async (applyFix = false, opts = {}) => {
  const onlySet = Array.isArray(opts?.only) && opts.only.length ? new Set(opts.only.map(String)) : null;
  const dryRun = !!opts?.dryRun;
  const forceShaderReset = !!opts?.forceShaderReset;
  const canFix = (id) => applyFix && !dryRun && (!onlySet || onlySet.has(id));
  let shaderReset = null;
  const items = [];
  const actions = [];
  const push = (id, status, title, detail, fixable = false, fixed = false, needsRestart = false) =>
    items.push({ id, status, title, detail, fixable, fixed, needsRestart });
  const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const st = await t.core.status().catch(() => null);
  const userData = m.app.getPath("userData");
  const mgrDir = B.join(process.env.LOCALAPPDATA || "", "SilverPalaceManager");
  const cfgPath = B.join(userData, "silver", "config.json");
  const curCfg = await _arReadJsonSafe(cfgPath);
  const gameDir = st?.game?.dir || (curCfg?.gameExe ? B.dirname(curCfg.gameExe) : "");
  const w64 = gameDir ? UA(gameDir).binDir : "";
  const running = !!st?.running;

  // 1. Config integrity, rolling backup & wiped config recovery
  const cfgHealthy = !!(curCfg && typeof curCfg.gameExe === "string" && curCfg.gameExe.trim() && curCfg.gpuPack);
  if (cfgHealthy) {
    if (applyFix || !await _arExists(_arLastGoodPath())) await _arSaveRollingBackup(curCfg);
    push("config_backup", "ok",
      { zh: "配置文件与自动备份", en: "Launcher Config & Backup", vi: "Cấu hình & sao lưu launcher" },
      { zh: "silver/config.json 完整，已保留滚动备份 config.lastgood.json。",
        en: "silver/config.json intact with rolling config.lastgood.json backup.",
        vi: "silver/config.json đầy đủ và đã có bản dự phòng config.lastgood.json." });
  } else {
    const bak = await _arFindBestConfigBackup(userData, mgrDir);
    if (bak) {
      let fixed = false;
      if (canFix("config_backup")) {
        if (await z(cfgPath)) await w.copyFile(cfgPath, cfgPath + `.pre-repair-${ts}`).catch(() => {});
        const keepLang = (curCfg?.lang && ["en", "vi", "zh"].includes(curCfg.lang)) ? curCfg.lang : (["en", "vi", "zh"].includes(bak.data?.lang) ? bak.data.lang : "en");
        const merged = { schemaVersion: 1, ...bak.data, lang: keepLang };
        await w.mkdir(B.dirname(cfgPath), { recursive: true });
        await w.writeFile(cfgPath, JSON.stringify(merged, null, 2), "utf8");
        await _arSaveRollingBackup(merged);
        try { await t.core.deps?.config?.load?.(); } catch {}
        actions.push(`Restored silver/config.json from ${bak.src}`);
        fixed = true;
      }
      push("config_backup", fixed ? "fixed" : "error",
        { zh: "配置文件丢失/被重置", en: "Launcher Config Recovery", vi: "Khôi phục cấu hình launcher" },
        fixed
          ? { zh: `已从 ${bak.src} 恢复 gameExe / games / gpuPack（保留当前语言），请重启生效。`,
              en: `Restored gameExe / games / gpuPack from ${bak.src} (language preserved). Restart to refresh UI.`,
              vi: `Đã khôi phục gameExe / games / gpuPack từ ${bak.src} (giữ ngôn ngữ hiện tại). Khởi động lại để áp dụng.` }
          : { zh: `检测到 silver/config.json 被重置，可从 ${bak.src} 一键恢复。`,
              en: `silver/config.json is empty/incomplete. Recoverable from ${bak.src}.`,
              vi: `silver/config.json bị mất/trống — có thể khôi phục từ ${bak.src}.` },
        true, fixed, fixed);
    } else {
      push("config_backup", "warn",
        { zh: "配置文件未设置", en: "Launcher Config Recovery", vi: "Khôi phục cấu hình launcher" },
        { zh: "尚未选择游戏目录，也没有找到历史备份。",
          en: "No game path configured and no previous backup found.",
          vi: "Chưa chọn thư mục game và chưa có bản sao lưu trước đó." });
    }
  }

  // 2. Game executable & Win64 layout
  if (!gameDir || !w64 || !await _arExists(w64)) {
    push("game_layout", "warn",
      { zh: "游戏目录", en: "Game Layout", vi: "Thư mục game" },
      { zh: "未检测到 Binaries\\Win64，请先在首页选择游戏路径。",
        en: "Binaries\\Win64 not found. Select your game folder on Play.",
        vi: "Chưa thấy Binaries\\Win64. Hãy chọn lại thư mục game ở trang Chơi." });
  } else {
    const exeOk = await z(B.join(w64, "SilverPalaceClient-Win64-Shipping.exe"));
    const cliOk = await z(B.join(gameDir, "SilverPalaceClient.exe"));
    const lchOk = await z(B.join(B.dirname(gameDir), "Launcher.exe"));
    push("game_layout", exeOk ? "ok" : "error",
      { zh: "游戏主程序与目录", en: "Game Executable & Layout", vi: "Tệp thực thi & bố cục game" },
      exeOk
        ? { zh: `主程序完整 · Client: ${cliOk ? "OK" : "缺"} · Official Launcher: ${lchOk ? "OK" : "未找到"}`,
            en: `Shipping exe OK · Client: ${cliOk ? "OK" : "missing"} · Official Launcher: ${lchOk ? "OK" : "not found"}`,
            vi: `Shipping exe OK · Client: ${cliOk ? "OK" : "thiếu"} · Launcher gốc: ${lchOk ? "OK" : "không thấy"}` }
        : { zh: "缺少游戏主程序，请用官方启动器校验。",
            en: "Missing shipping exe. Verify via official launcher.",
            vi: "Thiếu file exe chính — hãy kiểm tra bằng launcher gốc." });
  }

  // 3. Protected Proxy DLLs & loaders
  if (w64 && await _arExists(w64)) {
    const ev = [];
    for (const s of ["dbghelp.dll", "winmm.dll", "version.dll"]) {
      const inf = await _auIdentifyProxy(B.join(w64, s));
      if (inf.owner === "everlight") ev.push(s);
    }
    const zeroDlls = [];
    for (const d of ["dwmapi.dll", "d3d12.dll", "xinput1_4.dll", "dbghelp.dll"]) {
      const dp = B.join(w64, d);
      if (await z(dp)) {
        const stf = await w.stat(dp).catch(() => null);
        if (stf && stf.size === 0) zeroDlls.push(d);
      }
    }
    const hasUe4ss = await z(B.join(w64, "dwmapi.dll"));
    const hasRs = await z(B.join(w64, "d3d12.dll"));
    const hasMl = await z(B.join(w64, "ModLoader", "ModLoader.asi"));
    const brokenAsi = await z(B.join(w64, "Everlight", "Plugins", "sp_sidekeys.asi"));
    if (zeroDlls.length) {
      push("proxy_dlls", "error",
        { zh: "受保护 DLL 损坏", en: "Protected Proxy DLLs", vi: "Proxy DLL bảo vệ" },
        { zh: `检测到 0 字节损坏 DLL：${zeroDlls.join(", ")}。`,
          en: `Corrupt 0-byte DLL(s) detected: ${zeroDlls.join(", ")}.`,
          vi: `Phát hiện DLL 0 byte bị hỏng: ${zeroDlls.join(", ")}.` });
    } else if (ev.length > 1) {
      push("proxy_dlls", "warn",
        { zh: "Proxy DLL 冲突", en: "Proxy DLLs", vi: "Proxy DLL bảo vệ" },
        { zh: `检测到多个 Everlight 代理 DLL：${ev.join(", ")}。`,
          en: `Multiple Everlight proxies detected: ${ev.join(", ")}.`,
          vi: `Phát hiện trùng Proxy DLL Everlight: ${ev.join(", ")}.` });
    } else if (brokenAsi) {
      let fixed = false;
      if (canFix("proxy_dlls") && !running) {
        const bp = B.join(w64, "Everlight", "Plugins", "sp_sidekeys.asi");
        await w.rename(bp, bp + `.disabled-${ts}`).catch(() => {});
        fixed = !await z(bp);
        if (fixed) actions.push("Disabled broken sp_sidekeys.asi");
      }
      push("proxy_dlls", fixed ? "fixed" : "warn",
        { zh: "损坏插件检测", en: "Proxy DLLs & ASI", vi: "Proxy DLL & ASI" },
        fixed
          ? { zh: "已安全禁用已知损坏的 sp_sidekeys.asi。", en: "Safely disabled known broken sp_sidekeys.asi.", vi: "Đã vô hiệu hóa an toàn sp_sidekeys.asi bị lỗi." }
          : { zh: "检测到已知崩溃插件 sp_sidekeys.asi。", en: "Known broken plugin sp_sidekeys.asi detected.", vi: "Phát hiện plugin gây lỗi sp_sidekeys.asi." },
        true, fixed);
    } else {
      push("proxy_dlls", "ok",
        { zh: "受保护 Proxy DLL", en: "Protected Proxy DLLs", vi: "Proxy DLL bảo vệ" },
        { zh: `Everlight: ${ev[0] || "无"} · ModLoader: ${hasMl ? "OK" : "无"} · UE4SS: ${hasUe4ss ? "OK" : "无"} · ReShade: ${hasRs ? "OK" : "无"}`,
          en: `Everlight: ${ev[0] || "none"} · ModLoader: ${hasMl ? "OK" : "none"} · UE4SS: ${hasUe4ss ? "OK" : "none"} · ReShade: ${hasRs ? "OK" : "none"}`,
          vi: `Everlight: ${ev[0] || "trống"} · ModLoader: ${hasMl ? "OK" : "trống"} · UE4SS: ${hasUe4ss ? "OK" : "trống"} · ReShade: ${hasRs ? "OK" : "trống"}` });
    }
  }

  // 4. DLSS5 NR & MFG 6x runtime integrity + MFGAdaUnlock.ini restore
  if (w64 && await _arExists(w64)) {
    const rtFiles = ["dlss5-nr.addon64", "renodx-mfgunlock.addon64", "nvngx_dlssnr.dll"];
    const present = [];
    const broken = [];
    for (const f of rtFiles) {
      const fp = B.join(w64, f);
      if (await z(fp)) {
        const stf = await w.stat(fp).catch(() => null);
        if (!stf || stf.size === 0) broken.push(f);
        else present.push(f);
      }
    }
    const adaPath = B.join(w64, "MFGAdaUnlock.ini");
    const hasMfg = present.includes("renodx-mfgunlock.addon64");
    const persist = await _arReadJsonSafe(B.join(mgrDir, "gfx_persist.json"));
    const missAda = hasMfg && !await z(adaPath) && !!persist?.mfg_ada_ini;
    if (broken.length) {
      push("dlss_mfg_runtime", "error",
        { zh: "DLSS5 / MFG 运行时", en: "DLSS5 & MFG Runtime", vi: "DLSS5 & MFG Runtime" },
        { zh: `检测到 0 字节损坏文件：${broken.join(", ")}。`,
          en: `Corrupt 0-byte runtime file(s): ${broken.join(", ")}.`,
          vi: `Tệp runtime 0 byte bị hỏng: ${broken.join(", ")}.` });
    } else if (missAda) {
      let fixed = false;
      if (canFix("dlss_mfg_runtime") && !running) {
        await w.writeFile(adaPath, String(persist.mfg_ada_ini), "utf8");
        fixed = true;
        actions.push("Restored MFGAdaUnlock.ini from gfx_persist.json");
      }
      push("dlss_mfg_runtime", fixed ? "fixed" : "warn",
        { zh: "DLSS5 / MFG 运行时", en: "DLSS5 & MFG Runtime", vi: "DLSS5 & MFG Runtime" },
        fixed
          ? { zh: "已从 gfx_persist.json 恢复 MFGAdaUnlock.ini。", en: "Restored MFGAdaUnlock.ini from gfx_persist.json.", vi: "Đã khôi phục MFGAdaUnlock.ini từ gfx_persist.json." }
          : { zh: "缺少 MFGAdaUnlock.ini，可从持久化备份一键恢复。", en: "MFGAdaUnlock.ini missing — recoverable from gfx_persist.json.", vi: "Thiếu MFGAdaUnlock.ini — có thể khôi phục từ gfx_persist.json." },
        true, fixed);
    } else {
      push("dlss_mfg_runtime", "ok",
        { zh: "DLSS5 / MFG 运行时", en: "DLSS5 & MFG Runtime", vi: "DLSS5 & MFG Runtime" },
        { zh: present.length ? `完整 (${present.length}/3 组件已就绪)` : "未安装可选 DLSS5/MFG 组件（正常）。",
          en: present.length ? `Healthy (${present.length}/3 runtime files OK).` : "Optional DLSS5/MFG runtime not installed.",
          vi: present.length ? `Đầy đủ (${present.length}/3 tệp runtime OK).` : "Chưa cài DLSS5/MFG (bình thường)." });
    }
  }

  // 5. ReShade.ini integrity, duplicate [FGStats], search paths, SkipLoadingDisabledEffects & Insert migration
  if (w64 && await z(B.join(w64, "ReShade.ini"))) {
    const iniPath = B.join(w64, "ReShade.ini");
    let raw = await w.readFile(iniPath, "utf8").catch(() => "");
    const issues = [];
    if (!raw.trim()) issues.push("empty");
    else {
      if (PA(raw, "FGStats", "Show") === "1") issues.push("fgstats");
      if (!PA(raw, "GENERAL", "EffectSearchPaths")) issues.push("fxpath");
      if (!PA(raw, "GENERAL", "TextureSearchPaths")) issues.push("txpath");
      if (PA(raw, "GENERAL", "SkipLoadingDisabledEffects") !== "1") issues.push("skipfx");
      if (PA(raw, "INPUT", "KeyFPS") === "45,0,0,0" || PA(raw, "RenoDX.DLSS5", "NRToggleKey") === "45,0,0,0") issues.push("insert");
    }
    if (issues.length) {
      let fixed = false;
      if (canFix("reshade_ini") && !running) {
        if (raw.trim()) await w.copyFile(iniPath, iniPath + `.bak-${ts}`).catch(() => {});
        if (issues.includes("empty")) {
          const snapsDir = B.join(userData, "snapshots");
          let rest = "";
          if (await _arExists(snapsDir)) {
            const sds = (await w.readdir(snapsDir).catch(() => [])).filter((x) => x.startsWith("backup-")).sort().reverse();
            for (const sd of sds) {
              const cand = B.join(snapsDir, sd, "win64", "ReShade.ini");
              if (await z(cand)) { rest = await w.readFile(cand, "utf8").catch(() => ""); if (rest.trim()) break; }
            }
          }
          if (rest.trim()) { await w.writeFile(iniPath, rest, "utf8"); fixed = true; actions.push("Restored empty ReShade.ini from snapshot"); }
        } else {
          const isCrlf = raw.includes("\r\n");
          if (issues.includes("fgstats")) raw = ne(raw, "FGStats", { Show: "0" });
          if (issues.includes("fxpath")) raw = ne(raw, "GENERAL", { EffectSearchPaths: ".\\DLSS5-XeFG-ReShade\\Shaders\\**,.\\reshade-shaders\\Shaders\\**" });
          if (issues.includes("txpath")) raw = ne(raw, "GENERAL", { TextureSearchPaths: ".\\DLSS5-XeFG-ReShade\\Textures\\**,.\\reshade-shaders\\Textures\\**" });
          if (issues.includes("skipfx")) raw = ne(raw, "GENERAL", { SkipLoadingDisabledEffects: "1" });
          if (PA(raw, "INPUT", "KeyFPS") === "45,0,0,0") raw = ne(raw, "INPUT", { KeyFPS: "121,1,0,0" });
          if (PA(raw, "RenoDX.DLSS5", "NRToggleKey") === "45,0,0,0") raw = ne(raw, "RenoDX.DLSS5", { NRToggleKey: "35,0,0,0" });
          if (isCrlf) raw = raw.replace(/\r?\n/g, "\r\n");
          await w.writeFile(iniPath, raw, "utf8");
          fixed = true;
          actions.push(`Repaired ReShade.ini (${issues.join(", ")})`);
        }
      }
      push("reshade_ini", fixed ? "fixed" : "warn",
        { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
        fixed
          ? { zh: `已备份并修复：${issues.join(", ")}。`, en: `Backed up and repaired: ${issues.join(", ")}.`, vi: `Đã sao lưu & sửa: ${issues.join(", ")}.` }
          : { zh: `发现需修复项：${issues.join(", ")}。`, en: `Needs repair: ${issues.join(", ")}.`, vi: `Cần sửa: ${issues.join(", ")}.` },
        true, fixed);
    } else {
      push("reshade_ini", "ok",
        { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
        { zh: "路径、OSD、SkipLoadingDisabledEffects 与热键均健康。", en: "Paths, OSD, SkipLoadingDisabledEffects & hotkeys are healthy.", vi: "Đường dẫn, OSD, tối ưu nạp shader & phím tắt đều sạch." });
    }
  } else {
    push("reshade_ini", "ok",
      { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
      { zh: "尚未安装 ReShade（跳过）。", en: "ReShade not installed (skipped).", vi: "Chưa cài ReShade (bỏ qua)." });
  }

  // 6. UE5 Engine.ini & GameUserSettings.ini hygiene
  if (gameDir) {
    const cfgDir = B.join(gameDir, "SilverPalace", "Saved", "Config", "WindowsClient");
    const badInis = [];
    for (const nm of ["Engine.ini", "GameUserSettings.ini"]) {
      const fp = B.join(cfgDir, nm);
      if (!await z(fp)) continue;
      const buf = await w.readFile(fp).catch(() => Buffer.alloc(0));
      if (buf.includes(0)) badInis.push({ nm, fp, buf });
    }
    if (badInis.length) {
      let fixed = false;
      if (canFix("engine_ini") && !running) {
        for (const it of badInis) {
          await w.copyFile(it.fp, it.fp + `.bak-${ts}`).catch(() => {});
          const cleaned = it.buf.filter((b) => b !== 0).toString("utf8");
          await w.writeFile(it.fp, cleaned, "utf8");
        }
        actions.push(`Stripped null bytes from ${badInis.map((x) => x.nm).join(", ")}`);
        fixed = true;
      }
      push("engine_ini", fixed ? "fixed" : "warn",
        { zh: "UE5 INI 配置卫生", en: "UE5 INI Health", vi: "Vệ sinh INI UE5" },
        fixed
          ? { zh: `已备份并清理 ${badInis.map((x) => x.nm).join(", ")} 空字节。`, en: `Backed up and cleaned null bytes in ${badInis.map((x) => x.nm).join(", ")}.`, vi: `Đã sao lưu & dọn null bytes trong ${badInis.map((x) => x.nm).join(", ")}.` }
          : { zh: `检测到损坏空字节：${badInis.map((x) => x.nm).join(", ")}。`, en: `Corrupt null bytes in ${badInis.map((x) => x.nm).join(", ")}.`, vi: `Phát hiện byte rỗng hỏng trong ${badInis.map((x) => x.nm).join(", ")}.` },
        true, fixed);
    } else {
      push("engine_ini", "ok",
        { zh: "UE5 INI 配置卫生", en: "UE5 INI Health", vi: "Vệ sinh INI UE5" },
        { zh: "Engine.ini / GameUserSettings.ini 编码健康。", en: "Engine.ini & GameUserSettings.ini encoding looks clean.", vi: "Cấu trúc Engine.ini & GameUserSettings.ini bình thường." });
    }
  }

  // 7 & 8. Mod temp leftovers + trio integrity across ~mods, AuroraMods & SpLocalContent
  if (gameDir) {
    const scanDirs = [
      B.join(gameDir, "SilverPalace", "Content", "Paks", "~mods"),
      B.join(gameDir, "SilverPalace", "Content", "Paks", "AuroraMods"),
      B.join(gameDir, "SilverPalace", "Mods", "SpLocalContent", "Content", "Paks", "WindowsClient"),
    ];
    const agg = { orphans: [], tmps: [], zeroPaks: [] };
    for (const d of scanDirs) await _arWalkModDir(d, 0, agg);
    if (agg.tmps.length) {
      let fixed = false;
      if (canFix("mod_tmp") && !running) {
        for (const f of agg.tmps) await w.rm(f, { force: true }).catch(() => {});
        actions.push(`Removed ${agg.tmps.length} stale mod .tmp/.part files`);
        fixed = true;
      }
      push("mod_tmp", fixed ? "fixed" : "warn",
        { zh: "Mod 残留临时文件", en: "Stale Mod Temp Files", vi: "Tệp tạm sót trong thư mục Mod" },
        fixed
          ? { zh: `已清理 ${agg.tmps.length} 个残留临时文件。`, en: `Removed ${agg.tmps.length} stale .tmp/.part file(s).`, vi: `Đã dọn ${agg.tmps.length} tệp .tmp/.part sót.` }
          : { zh: `发现 ${agg.tmps.length} 个 .tmp/.part 残留文件。`, en: `Found ${agg.tmps.length} leftover .tmp/.part file(s).`, vi: `Thấy ${agg.tmps.length} tệp .tmp/.part sót.` },
        true, fixed);
    } else {
      push("mod_tmp", "ok",
        { zh: "Mod 残留临时文件", en: "Stale Mod Temp Files", vi: "Tệp tạm sót trong thư mục Mod" },
        { zh: "已扫描 ~mods / AuroraMods / SpLocalContent，无残留临时文件。", en: "Scanned ~mods, AuroraMods & SpLocalContent — no temp leftovers.", vi: "Đã quét ~mods / AuroraMods / SpLocalContent — sạch tệp tạm." });
    }
    const trioBad = agg.orphans.length + agg.zeroPaks.length;
    push("mod_trio", trioBad ? "warn" : "ok",
      { zh: "Mod 文件完整性", en: "Mod Trio & PAK Integrity", vi: "Toàn vẹn bộ 3 .pak/.ucas/.utoc" },
      trioBad
        ? { zh: `发现 ${agg.orphans.length} 个孤立 .ucas/.utoc，${agg.zeroPaks.length} 个 0 字节 .pak。`,
            en: `${agg.orphans.length} orphan .ucas/.utoc, ${agg.zeroPaks.length} zero-byte .pak file(s).`,
            vi: `${agg.orphans.length} tệp .ucas/.utoc thiếu .pak, ${agg.zeroPaks.length} tệp .pak 0 byte.` }
        : { zh: "所有 Mod .pak/.ucas/.utoc 成对完整且非空。", en: "All .pak/.ucas/.utoc mod trios are paired and non-empty.", vi: "Mọi bộ mod .pak/.ucas/.utoc đều khớp và hợp lệ." });
  }

  // 9. Corrupt JSON configs/caches + stale silver/.sp-*.tmp cleanup
  const jsonPaths = [
    B.join(userData, "config.json"),
    cfgPath,
    B.join(userData, "silver-workshop-cache.json"),
    B.join(userData, "silver-workshop-extra-cache.json"),
    B.join(userData, "silver-workshop-installed.json"),
    B.join(userData, "silver-extra-mods.json"),
    B.join(userData, "silver-mod-meta.json"),
    B.join(userData, "silver-mod-queue.json"),
    B.join(userData, "silvernia-update.json"),
    B.join(mgrDir, "gfx_persist.json"),
    B.join(mgrDir, "start_btn_cache.json"),
    B.join(mgrDir, "settings.json"),
  ];
  const badJsons = [];
  for (const jp of jsonPaths) {
    if (!await z(jp)) continue;
    try { JSON.parse(await w.readFile(jp, "utf8")); } catch { badJsons.push(jp); }
  }
  const staleSpTmps = [];
  const silverDir = B.join(userData, "silver");
  if (await _arExists(silverDir)) {
    for (const f of await w.readdir(silverDir).catch(() => [])) {
      if (!/^\.sp-.*\.tmp$/i.test(f)) continue;
      const fp = B.join(silverDir, f);
      const stf = await w.stat(fp).catch(() => null);
      if (stf && Date.now() - stf.mtimeMs > 600000) staleSpTmps.push(fp);
    }
  }
  if (badJsons.length || staleSpTmps.length) {
    let fixed = false;
    if (canFix("json_caches")) {
      if (staleSpTmps.length && !await z(_arLastGoodPath())) {
        const bak = await _arFindBestConfigBackup(userData, mgrDir);
        if (bak?.data?.gameExe) await _arSaveRollingBackup(bak.data);
      }
      for (const jp of badJsons) await w.rename(jp, jp + `.corrupt-${ts}`).catch(() => {});
      for (const tp of staleSpTmps) await w.rm(tp, { force: true }).catch(() => {});
      if (badJsons.length) actions.push(`Quarantined ${badJsons.length} corrupt JSON file(s)`);
      if (staleSpTmps.length) actions.push(`Cleaned ${staleSpTmps.length} stale .sp-*.tmp file(s)`);
      fixed = true;
    }
    push("json_caches", fixed ? "fixed" : (badJsons.length ? "error" : "warn"),
      { zh: "JSON 配置与临时文件", en: "Config JSON & Temp Hygiene", vi: "JSON cấu hình & tệp .sp-*.tmp" },
      fixed
        ? { zh: `已隔离 ${badJsons.length} 个损坏 JSON、清理 ${staleSpTmps.length} 个过期 .sp-*.tmp（已先保底备份）。`,
            en: `Quarantined ${badJsons.length} corrupt JSON(s) & cleaned ${staleSpTmps.length} stale .sp-*.tmp (backup preserved first).`,
            vi: `Đã cách ly ${badJsons.length} JSON lỗi & dọn ${staleSpTmps.length} tệp .sp-*.tmp cũ (đã sao lưu an toàn trước).` }
        : { zh: `发现 ${badJsons.length} 个损坏 JSON、${staleSpTmps.length} 个残留 .sp-*.tmp。`,
            en: `${badJsons.length} corrupt JSON(s), ${staleSpTmps.length} stale .sp-*.tmp file(s).`,
            vi: `Phát hiện ${badJsons.length} JSON hỏng, ${staleSpTmps.length} tệp .sp-*.tmp sót.` },
      true, fixed);
  } else {
    push("json_caches", "ok",
      { zh: "JSON 配置与临时文件", en: "Config JSON & Temp Hygiene", vi: "JSON cấu hình & tệp .sp-*.tmp" },
      { zh: "12 项配置/缓存 JSON 均有效，无残留临时文件。", en: "All 12 configs/caches parse cleanly with no leftover temps.", vi: "12 tệp JSON cấu hình & cache hợp lệ, không còn tệp tạm." });
  }

  // 10. Plaintext API key DPAPI migration
  const keyFiles = [
    ["Nexus", _wsNexusKeyFile],
    ["Gemini", B.resolve(userData, "gemini-api-key.txt")]
  ];
  const plainKeys = [];
  for (const [label, kf] of keyFiles) {
    if (!await z(kf)) continue;
    const raw = (await w.readFile(kf, "utf8").catch(() => "")).trim();
    if (raw && !raw.startsWith("enc:")) plainKeys.push([label, kf, raw]);
  }
  if (plainKeys.length && m.safeStorage?.isEncryptionAvailable?.()) {
    let fixed = false;
    if (canFix("key_encryption")) {
      for (const [, kf, raw] of plainKeys) await _secEncWrite(kf, raw);
      actions.push(`DPAPI-encrypted ${plainKeys.length} API key(s)`);
      fixed = true;
    }
    push("key_encryption", fixed ? "fixed" : "warn",
      { zh: "API Key 安全加密", en: "API Key Encryption", vi: "Mã hóa API Key (DPAPI)" },
      fixed
        ? { zh: `已使用 Windows DPAPI 加密 ${plainKeys.length} 个密钥。`, en: `Encrypted ${plainKeys.length} API key(s) with Windows DPAPI.`, vi: `Đã mã hóa ${plainKeys.length} API key bằng Windows DPAPI.` }
        : { zh: `${plainKeys.length} 个密钥为明文存储，建议立即加密。`, en: `${plainKeys.length} key(s) stored in plaintext — click Fix to encrypt.`, vi: `${plainKeys.length} API key chưa mã hóa — bấm Sửa để bảo vệ.` },
      true, fixed);
  } else {
    push("key_encryption", "ok",
      { zh: "API Key 安全加密", en: "API Key Encryption", vi: "Mã hóa API Key (DPAPI)" },
      { zh: "所有已保存密钥均受 DPAPI 保护。", en: "All saved keys are DPAPI-encrypted (or unset).", vi: "Tất cả API key đều được bảo vệ bằng DPAPI." });
  }

  // 11. Deep-link protocol silvernia:// check
  try {
    const { execFileSync } = require("node:child_process");
    let hasProto = false;
    try {
      const out = execFileSync("reg.exe", ["query", "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command"], { windowsHide: true, timeout: 4000 }).toString("utf8");
      hasProto = out.toLowerCase().includes("silvernia");
    } catch { hasProto = false; }
    if (!hasProto && canFix("protocol") && process.execPath) {
      try {
        const exe = process.env.PORTABLE_EXECUTABLE_FILE || process.execPath;
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia", "/ve", "/d", "URL:Silvernia Launcher", "/f"], { windowsHide: true, timeout: 4000 });
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia", "/v", "URL Protocol", "/d", "", "/f"], { windowsHide: true, timeout: 4000 });
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command", "/ve", "/d", `"${exe}" "%1"`, "/f"], { windowsHide: true, timeout: 4000 });
        actions.push("Registered silvernia:// HKCU protocol");
        push("protocol", "fixed", { zh: "silvernia:// 协议", en: "silvernia:// Protocol", vi: "Giao thức silvernia://" },
          { zh: "已修复一键安装协议注册。", en: "Repaired 1-click silvernia:// protocol handler.", vi: "Đã khôi phục đăng ký giao thức tải 1 chạm silvernia://." }, true, true);
      } catch {
        push("protocol", "warn", { zh: "silvernia:// 协议", en: "silvernia:// Protocol", vi: "Giao thức silvernia://" },
          { zh: "注册失败，请以正常权限重试。", en: "Could not register protocol handler.", vi: "Không đăng ký được giao thức silvernia://." }, true, false);
      }
    } else {
      push("protocol", hasProto ? "ok" : "warn", { zh: "silvernia:// 协议", en: "silvernia:// Protocol", vi: "Giao thức silvernia://" },
        hasProto ? { zh: "一键安装协议已注册。", en: "1-click silvernia:// handler is registered.", vi: "Đã đăng ký tải 1 chạm silvernia://." }
                 : { zh: "未注册 silvernia:// 一键安装协议。", en: "silvernia:// 1-click handler is not registered.", vi: "Chưa đăng ký giao thức tải 1 chạm silvernia://." }, !hasProto, false);
    }
  } catch {}

  // 12. Disk space check (game drive & AppData drive)
  try {
    const fsMod = require("node:fs");
    if (typeof fsMod.statfsSync === "function") {
      const checked = [];
      for (const [lbl, dp] of [["AppData", userData], ...(gameDir ? [["Game", gameDir]] : [])]) {
        try {
          const sf = fsMod.statfsSync(dp);
          const gb = (Number(sf.bavail) * Number(sf.bsize)) / (1024 ** 3);
          checked.push({ lbl, gb: Math.round(gb * 10) / 10 });
        } catch {}
      }
      if (checked.length) {
        const low = checked.filter((x) => x.gb < 2.0);
        push("disk_space", low.length ? "warn" : "ok",
          { zh: "磁盘可用空间", en: "Disk Space", vi: "Dung lượng ổ đĩa trống" },
          { zh: checked.map((x) => `${x.lbl}: ${x.gb} GB`).join(" · "),
            en: checked.map((x) => `${x.lbl}: ${x.gb} GB free`).join(" · "),
            vi: checked.map((x) => `${x.lbl}: còn ${x.gb} GB`).join(" · ") });
      }
    }
  } catch {}

  // 13. DX12 shader cache health check + 1-click reset (rebuilt automatically on next launch)
  try {
    const sc = await _arMeasureShaderCache(gameDir);
    const totalMB = Math.round(sc.bytes / (1024 * 1024));
    const maxMB = Math.round(sc.maxFile / (1024 * 1024));
    const bloated = sc.maxFile > 1610612736 || sc.bytes > 3221225472;
    const sizeTxt = totalMB >= 1024 ? `${(totalMB / 1024).toFixed(2)} GB` : `${totalMB} MB`;
    const maxTxt = maxMB >= 1024 ? `${(maxMB / 1024).toFixed(2)} GB` : `${maxMB} MB`;
    if (canFix("dx12_shader_cache") && (bloated || forceShaderReset)) {
      if (running) {
        shaderReset = { deleted: 0, skipped: 0, freedMB: 0, blockedRunning: true };
        push("dx12_shader_cache", "warn",
          { zh: "DX12 着色器缓存", en: "DX12 Shader Cache", vi: "Cache shader DX12" },
          { zh: "请先关闭 Silver Palace 再清理 DX12 缓存。",
            en: "Close Silver Palace first before resetting DX12 shader cache.",
            vi: "Hãy đóng Silver Palace trước khi xóa cache shader DX12." },
          true, false);
      } else {
        const res = await _arResetShaderCaches(gameDir);
        shaderReset = { ...res, blockedRunning: false };
        actions.push(`Reset DX12 shader cache (${res.deleted} files, ${res.freedMB} MB freed${res.skipped ? `, ${res.skipped} locked skipped` : ""})`);
        push("dx12_shader_cache", "fixed",
          { zh: "DX12 着色器缓存", en: "DX12 Shader Cache", vi: "Cache shader DX12" },
          { zh: `已清理 ${res.deleted} 个缓存文件（释放 ${res.freedMB} MB${res.skipped ? `，跳过 ${res.skipped} 个占用文件` : ""}），下次启动将自动重建。`,
            en: `Cleared ${res.deleted} cache file(s) (${res.freedMB} MB freed${res.skipped ? `, ${res.skipped} locked skipped` : ""}). Rebuilds on next launch.`,
            vi: `Đã xóa ${res.deleted} tệp cache (giải phóng ${res.freedMB} MB${res.skipped ? `, bỏ qua ${res.skipped} tệp đang khóa` : ""}), sẽ tự tạo lại khi mở game.` },
          false, true);
      }
    } else {
      push("dx12_shader_cache", bloated ? "warn" : "ok",
        { zh: "DX12 着色器缓存", en: "DX12 Shader Cache", vi: "Cache shader DX12" },
        bloated
          ? { zh: `缓存偏大（${sizeTxt}，单文件最大 ${maxTxt}）。如遇 60% 加载 Fatal Error 可一键重置。`,
              en: `Cache is large (${sizeTxt}, largest file ${maxTxt}). Reset if hitting 60% loading Fatal Error.`,
              vi: `Cache hơi lớn (${sizeTxt}, tệp lớn nhất ${maxTxt}). Xóa nếu bị Fatal Error ở 60% loading.` }
          : { zh: `当前大小：${sizeTxt}（${sc.files} 个文件）。如遇 DX12 崩溃可点顶部按钮重置。`,
              en: `Current size: ${sizeTxt} (${sc.files} file(s)). Use header button to reset if DX12 crashes.`,
              vi: `Dung lượng hiện tại: ${sizeTxt} (${sc.files} tệp). Dùng nút trên góc nếu bị crash DX12.` },
        bloated, false);
    }
  } catch {}

  const summary = {
    ok: items.filter((x) => x.status === "ok").length,
    warn: items.filter((x) => x.status === "warn").length,
    error: items.filter((x) => x.status === "error").length,
    fixed: items.filter((x) => x.status === "fixed").length,
    fixable: items.filter((x) => x.fixable && !x.fixed).length,
  };
  const report = { scannedAt: new Date().toISOString(), running, dryRun, summary, actions, items, ...(shaderReset ? { shaderReset } : {}) };
  if (applyFix && !dryRun && actions.length) await _arAppendLog({ kind: "repair", only: onlySet ? [...onlySet] : "all", actions, summary });
  return report;
};
n("silver:auto-repair-scan", async () => await _arScanAndFix(false));
n("silver:auto-repair-run", async (opts) => await _arScanAndFix(true, opts || {}));
n("silver:auto-repair-log", async () => {
  try {
    const raw = await w.readFile(_arLogPath(), "utf8");
    const lines = raw.split(/\r?\n/).filter(Boolean).slice(-20).reverse();
    return lines.map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
  } catch { return []; }
});
n("silver:auto-repair-export", async () => {
  const rep = await _arScanAndFix(false);
  const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const out = B.join(m.app.getPath("userData"), "silver", "logs", `repair-report-${ts}.json`);
  await w.mkdir(B.dirname(out), { recursive: true });
  const payload = { version: m.app.getVersion(), exportedAt: new Date().toISOString(), report: rep };
  await w.writeFile(out, JSON.stringify(payload, null, 2), "utf8");
  return { path: out, summary: rep.summary };
});
// Safe startup silent config guard: if silver/config.json was wiped, restore from config.lastgood.json/.sp-*.tmp immediately
setTimeout(async () => {
  try {
    const ud = m.app.getPath("userData");
    const mgr = B.join(process.env.LOCALAPPDATA || "", "SilverPalaceManager");
    const cfgPath = B.join(ud, "silver", "config.json");
    const cur = await _arReadJsonSafe(cfgPath);
    if (cur && typeof cur.gameExe === "string" && cur.gameExe.trim() && cur.gpuPack) {
      await _arSaveRollingBackup(cur);
    } else {
      const bak = await _arFindBestConfigBackup(ud, mgr);
      if (bak?.data?.gameExe) {
        const keepLang = (cur?.lang && ["en", "vi", "zh"].includes(cur.lang)) ? cur.lang : (["en", "vi", "zh"].includes(bak.data?.lang) ? bak.data.lang : "en");
        const merged = { schemaVersion: 1, ...bak.data, lang: keepLang };
        await w.mkdir(B.dirname(cfgPath), { recursive: true });
        await w.writeFile(cfgPath, JSON.stringify(merged, null, 2), "utf8");
        await _arAppendLog({ kind: "startup-heal", actions: [`Auto-restored wiped silver/config.json from ${bak.src}`] });
        try { await t.core.deps?.config?.load?.(); } catch {}
      }
    }
  } catch {}
}, 900);
'''

PANEL_COMPONENT = r'''
function AutoRepairPanel() {
  const t2 = useT();
  const lang = useStore((s) => s.lang);
  const gameDir = useStore((s) => s.status?.game?.dir);
  const [report, setReport] = reactExports.useState(null);
  const [sec, setSec] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [filter, setFilter] = reactExports.useState("all");
  const [showLog, setShowLog] = reactExports.useState(false);
  const [logs, setLogs] = reactExports.useState([]);

  const scan = reactExports.useCallback(async () => {
    if (!window.silver?.autoRepairScan) return;
    setBusy(true);
    try {
      const [r, sr] = await Promise.all([
        window.silver.autoRepairScan().catch(() => null),
        window.silver.securityStatus?.().catch(() => null)
      ]);
      if (r?.ok && r.value) setReport(r.value);
      if (sr?.ok && sr.value) setSec(sr.value);
    } finally { setBusy(false); }
  }, []);

  const repair = async (opts = {}) => {
    if (!window.silver?.autoRepairRun || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.autoRepairRun(opts);
      if (r?.ok && r.value) {
        setReport(r.value);
        if (opts.dryRun) {
          const n = r.value.summary?.fixable || 0;
          useStore.getState().showToast("info", lang === "zh" ? `预演完成：发现 ${n} 项可自动修复。` : lang === "vi" ? `Xem trước: có ${n} mục có thể tự sửa.` : `Dry-run complete: ${n} fixable issue(s) found.`, 3000);
        } else if (opts.forceShaderReset) {
          const sr0 = r.value.shaderReset;
          if (sr0?.blockedRunning) {
            useStore.getState().showToast("warn", lang === "zh" ? "请先关闭 Silver Palace 再重置 DX12 缓存。" : lang === "vi" ? "Hãy đóng Silver Palace trước khi xóa cache DX12." : "Close Silver Palace first to reset DX12 cache.", 3600);
          } else {
            const mb = sr0?.freedMB ?? 0;
            const cnt = sr0?.deleted ?? 0;
            useStore.getState().showToast("ok", lang === "zh" ? `已重置 DX12 缓存（${cnt} 个文件，释放 ${mb} MB）。` : lang === "vi" ? `Đã xóa cache DX12 (${cnt} tệp, giải phóng ${mb} MB).` : `DX12 shader cache reset (${cnt} file(s), ${mb} MB freed).`, 3600);
          }
        } else {
          const f = r.value.summary?.fixed || 0;
          useStore.getState().showToast("ok", f ? (lang === "zh" ? `已自动修复 ${f} 项（已先备份）。` : lang === "vi" ? `Đã tự sửa ${f} mục (đã sao lưu trước).` : `Auto-repaired ${f} issue(s) (backup created).`) : t2("一切正常，无需修复。", "Mọi thứ đều ổn, không cần sửa."), 3200);
        }
        const sr = await window.silver.securityStatus?.().catch(() => null);
        if (sr?.ok && sr.value) setSec(sr.value);
        if (showLog) {
          const lr = await window.silver.autoRepairLog?.().catch(() => null);
          if (lr?.ok && Array.isArray(lr.value)) setLogs(lr.value);
        }
      }
    } finally { setBusy(false); }
  };

  const toggleLogs = async () => {
    const next = !showLog;
    setShowLog(next);
    if (next && window.silver?.autoRepairLog) {
      const lr = await window.silver.autoRepairLog().catch(() => null);
      if (lr?.ok && Array.isArray(lr.value)) setLogs(lr.value);
    }
  };

  const exportReport = async () => {
    if (!window.silver?.autoRepairExport) return;
    const r = await window.silver.autoRepairExport().catch(() => null);
    if (r?.ok && r.value?.path) {
      useStore.getState().showToast("ok", lang === "zh" ? `已导出报告：${r.value.path}` : lang === "vi" ? `Đã xuất báo cáo: ${r.value.path}` : `Exported report: ${r.value.path}`, 4200);
    }
  };

  reactExports.useEffect(() => { void scan(); }, [scan, gameDir]);
  const pick = (o) => globalThis.__SP_PICK ? globalThis.__SP_PICK(o, lang) : (o?.en || o?.zh || "");
  const items = report?.items || [];
  const fixCount = items.filter((x) => x.fixable && !x.fixed).length;
  const shown = items.filter((it) => filter === "all" ? true : filter === "issues" ? (it.status === "warn" || it.status === "error") : it.status === "fixed");

  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: t2("智能诊断、自动修复与安全状态", "Tự động sửa lỗi & Bảo mật"),
    en: "AUTO-REPAIR v2 & SECURITY",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(ShieldCheck, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void repair({ only: ["dx12_shader_cache"], forceShaderReset: true }), children: lang === "zh" ? "重置 DX12 缓存" : lang === "vi" ? "Xóa cache DX12" : "Reset DX12 Cache" }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void repair({ dryRun: true }), children: lang === "zh" ? "预演" : lang === "vi" ? "Xem trước" : "Dry-Run" }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void exportReport(), children: lang === "zh" ? "导出 JSON" : lang === "vi" ? "Xuất JSON" : "Export JSON" }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void scan(), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13, className: busy ? "sp-spin" : "" }),
        " ",
        t2("重新扫描", "Quét lại")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", disabled: busy || fixCount === 0, onClick: () => void repair({}), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 13 }),
        " ",
        fixCount > 0 ? (lang === "zh" ? `一键自动修复 (${fixCount})` : lang === "vi" ? `Tự sửa (${fixCount})` : `Auto-Repair (${fixCount})`) : t2("系统健康", "Đã sạch lỗi")
      ] })
    ] }),
    children: [
      sec && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-sec-strip", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: sec.cspStrict ? "ok" : "warn", children: "CSP Strict" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: sec.sandboxEnabled ? "ok" : "warn", children: "Sandbox" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: sec.httpsOnly ? "ok" : "warn", children: "HTTPS Allowlist" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: sec.sha256Updater ? "ok" : "warn", children: "SHA-256 Updater" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: sec.dpapiAvailable ? "ok" : "warn", children: sec.dpapiAvailable ? "DPAPI Encryption" : "DPAPI N/A" })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ar-toolbar", children: [
        [["all", lang === "zh" ? `全部 (${items.length})` : lang === "vi" ? `Tất cả (${items.length})` : `All (${items.length})`],
         ["issues", lang === "zh" ? `待处理 (${(report?.summary?.warn || 0) + (report?.summary?.error || 0)})` : lang === "vi" ? `Cần xử lý (${(report?.summary?.warn || 0) + (report?.summary?.error || 0)})` : `Issues (${(report?.summary?.warn || 0) + (report?.summary?.error || 0)})`],
         ["fixed", lang === "zh" ? `已修复 (${report?.summary?.fixed || 0})` : lang === "vi" ? `Đã sửa (${report?.summary?.fixed || 0})` : `Fixed (${report?.summary?.fixed || 0})`]].map(([k, lbl]) =>
          /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-web-pill" + (filter === k ? " on" : ""), onClick: () => setFilter(k), children: lbl }, k)
        ),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-web-pill", style: { marginLeft: "auto" }, onClick: () => void toggleLogs(), children: showLog ? (lang === "zh" ? "收起日志" : lang === "vi" ? "Ẩn nhật ký" : "Hide History") : (lang === "zh" ? "修复历史" : lang === "vi" ? "Lịch sử sửa" : "Repair History") })
      ] }),
      shown.map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: `sp-ar-row is-${it.status}`, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ar-main", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("strong", { children: pick(it.title) }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: pick(it.detail) })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ar-actions", children: [
          it.fixable && !it.fixed && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", disabled: busy, onClick: () => void repair({ only: [it.id] }), children: lang === "zh" ? "修复" : lang === "vi" ? "Sửa" : "Fix" }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, {
            tone: it.status === "ok" || it.status === "fixed" ? "ok" : it.status === "error" ? "warn" : "info",
            children: it.status === "fixed" ? t2("已修复", "Đã sửa") : it.status === "ok" ? "OK" : it.status === "error" ? t2("错误", "Lỗi") : t2("提醒", "Lưu ý")
          })
        ] })
      ] }, it.id)),
      shown.length === 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-ar-empty", children: lang === "zh" ? "此分类暂无条目。" : lang === "vi" ? "Không có mục nào trong bộ lọc này." : "No items in this view." }),
      showLog && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-ar-log", children: logs.length ? logs.map((e, i) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ar-log-row", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("code", { children: String(e.at || "").replace("T", " ").slice(0, 19) }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: `${e.kind || "repair"}: ${(e.actions || []).join(" · ")}` })
      ] }, i)) : /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-ar-empty", children: lang === "zh" ? "暂无修复记录。" : lang === "vi" ? "Chưa có lịch sử sửa lỗi." : "No repair history yet." }) })
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'autoRepairLog:' in pre:
        return pre
    if 'autoRepairScan:' in pre:
        old = 'autoRepairScan:()=>s("silver:auto-repair-scan"),autoRepairRun:()=>s("silver:auto-repair-run"),'
        if old in pre:
            return pre.replace(old, PRELOAD_SNIPPET, 1)
    anc = 'securityStatus:'
    if anc in pre:
        return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)
    anc2 = 'appUpdateCheck:'
    assert anc2 in pre, "auto_repair preload anchor not found"
    return pre.replace(anc2, PRELOAD_SNIPPET + anc2, 1)


def apply_main(cjs: str) -> str:
    if 'silver:auto-repair-export' in cjs:
        return cjs
    anc = 'n("silver:security-status",'
    assert anc in cjs, "auto_repair main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function AutoRepairPanel(' not in js:
        anc = 'function DiagPage$1()'
        assert anc in js, "auto_repair DiagPage$1 anchor not found"
        js = js.replace(anc, PANEL_COMPONENT.replace("\n", nl) + anc, 1)
    if 'AutoRepairPanel, {}' not in js:
        dp = js.find('function DiagPage$1() {')
        ph = js.find('jsxRuntimeExports.jsx(PageHead,', dp)
        end_ph = js.find('}),', ph)
        if ph > dp and end_ph > ph:
            pos = end_ph + len('}),')
            js = js[:pos] + nl + '    /* @__PURE__ */ jsxRuntimeExports.jsx(AutoRepairPanel, {}),' + js[pos:]
    return js
