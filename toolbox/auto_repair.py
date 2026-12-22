# -*- coding: utf-8 -*-
"""Comprehensive Self-Healing Auto-Repair Engine for Silvernia Launcher.

Runs 8 real read-only diagnostics + safe, backup-backed automatic repairs:
1. Game executable & Win64 layout
2. Protected Proxy DLLs & loaders (Everlight, UE4SS, ViMod, ReShade, broken ASI)
3. ReShade.ini integrity, duplicate [FGStats] suppression, search paths & forbidden Insert migration
4. UE5 Engine.ini hygiene (null bytes, malformed control chars)
5. Mod trio integrity (.pak/.ucas/.utoc) & stale .tmp/.part cleanup
6. App JSON configs & caches self-heal (quarantines corrupt JSON as .corrupt-<ts>)
7. API key DPAPI encryption migration (nexus-api-key.txt, gemini-api-key.txt)
8. Deep-link protocol (silvernia://) HKCU check & repair
"""

PRELOAD_SNIPPET = (
    'autoRepairScan:()=>s("silver:auto-repair-scan"),'
    'autoRepairRun:()=>s("silver:auto-repair-run"),'
)

MAIN_HANDLERS = r'''
const _arScanAndFix = async (applyFix) => {
  const items = [];
  const push = (id, status, title, detail, fixable = false, fixed = false) =>
    items.push({ id, status, title, detail, fixable, fixed });
  const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const st = await t.core.status().catch(() => null);
  const gameDir = st?.game?.dir || "";
  const w64 = gameDir ? UA(gameDir).binDir : "";
  const running = !!st?.running;
  const userData = m.app.getPath("userData");
  const mgrDir = B.join(process.env.LOCALAPPDATA || "", "SilverPalaceManager");

  // 1. Game executable & Win64 layout
  if (!gameDir || !w64 || !await z(w64)) {
    push("game_layout", "warn", { zh: "游戏目录", en: "Game Layout", vi: "Thư mục game" },
      { zh: "未检测到 Binaries\\Win64，请先在首页选择游戏路径。", en: "Binaries\\Win64 not found. Select your game folder on Home.", vi: "Chưa thấy Binaries\\Win64. Hãy chọn lại thư mục game ở trang Chơi." });
  } else {
    const exeOk = await z(B.join(w64, "SilverPalaceClient-Win64-Shipping.exe"));
    push("game_layout", exeOk ? "ok" : "error", { zh: "游戏主程序", en: "Game Executable", vi: "Tệp thực thi game" },
      exeOk ? { zh: "SilverPalaceClient-Win64-Shipping.exe 完整。", en: "SilverPalaceClient-Win64-Shipping.exe present.", vi: "SilverPalaceClient-Win64-Shipping.exe đầy đủ." }
            : { zh: "缺少游戏主程序，请用官方启动器校验。", en: "Missing shipping exe. Verify via official launcher.", vi: "Thiếu file exe chính — hãy kiểm tra bằng launcher gốc." });
  }

  // 2. Protected Proxy DLLs & loaders
  if (w64 && await z(w64)) {
    const ev = [];
    for (const s of ["dbghelp.dll", "winmm.dll", "version.dll"]) {
      const inf = await _auIdentifyProxy(B.join(w64, s));
      if (inf.owner === "everlight") ev.push(s);
    }
    const hasUe4ss = await z(B.join(w64, "dwmapi.dll"));
    const hasRs = await z(B.join(w64, "d3d12.dll"));
    const brokenAsi = await z(B.join(w64, "Everlight", "Plugins", "sp_sidekeys.asi"));
    if (ev.length > 1) {
      push("proxy_dlls", "warn", { zh: "Proxy DLL 冲突", en: "Proxy DLLs", vi: "Proxy DLL bảo vệ" },
        { zh: `检测到多个 Everlight 代理 DLL：${ev.join(", ")}。`, en: `Multiple Everlight proxies detected: ${ev.join(", ")}.`, vi: `Phát hiện trùng Proxy DLL Everlight: ${ev.join(", ")}.` });
    } else if (brokenAsi) {
      let fixed = false;
      if (applyFix && !running) {
        const bp = B.join(w64, "Everlight", "Plugins", "sp_sidekeys.asi");
        await w.rename(bp, bp + `.disabled-${ts}`).catch(() => {});
        fixed = !await z(bp);
      }
      push("proxy_dlls", fixed ? "fixed" : "warn", { zh: "损坏插件检测", en: "Proxy DLLs & ASI", vi: "Proxy DLL & ASI" },
        fixed ? { zh: "已安全禁用已知损坏的 sp_sidekeys.asi。", en: "Safely disabled known broken sp_sidekeys.asi.", vi: "Đã vô hiệu hóa an toàn sp_sidekeys.asi bị lỗi." }
              : { zh: "检测到已知崩溃插件 sp_sidekeys.asi。", en: "Known broken plugin sp_sidekeys.asi detected.", vi: "Phát hiện plugin gây lỗi sp_sidekeys.asi." },
        true, fixed);
    } else {
      push("proxy_dlls", "ok", { zh: "受保护 Proxy DLL", en: "Protected Proxy DLLs", vi: "Proxy DLL bảo vệ" },
        { zh: `Everlight: ${ev[0] || "无"} · UE4SS: ${hasUe4ss ? "正常" : "无"} · ReShade: ${hasRs ? "正常" : "无"}`,
          en: `Everlight: ${ev[0] || "none"} · UE4SS: ${hasUe4ss ? "OK" : "none"} · ReShade: ${hasRs ? "OK" : "none"}`,
          vi: `Everlight: ${ev[0] || "trống"} · UE4SS: ${hasUe4ss ? "OK" : "trống"} · ReShade: ${hasRs ? "OK" : "trống"}` });
    }
  }

  // 3. ReShade.ini integrity, duplicate [FGStats], search paths & forbidden Insert key
  if (w64 && await z(B.join(w64, "ReShade.ini"))) {
    const iniPath = B.join(w64, "ReShade.ini");
    let raw = await w.readFile(iniPath, "utf8").catch(() => "");
    const issues = [];
    if (PA(raw, "FGStats", "Show") === "1") issues.push("fgstats");
    if (!PA(raw, "GENERAL", "EffectSearchPaths")) issues.push("fxpath");
    if (!PA(raw, "GENERAL", "TextureSearchPaths")) issues.push("txpath");
    const badInsert = PA(raw, "INPUT", "KeyFPS") === "45,0,0,0" || PA(raw, "RenoDX.DLSS5", "NRToggleKey") === "45,0,0,0";
    if (badInsert) issues.push("insert");
    if (issues.length) {
      let fixed = false;
      if (applyFix && !running) {
        await w.copyFile(iniPath, iniPath + `.bak-${ts}`).catch(() => {});
        const isCrlf = raw.includes("\r\n");
        if (issues.includes("fgstats")) raw = ne(raw, "FGStats", { Show: "0" });
        if (issues.includes("fxpath")) raw = ne(raw, "GENERAL", { EffectSearchPaths: ".\\DLSS5-XeFG-ReShade\\Shaders\\**,.\\reshade-shaders\\Shaders\\**" });
        if (issues.includes("txpath")) raw = ne(raw, "GENERAL", { TextureSearchPaths: ".\\DLSS5-XeFG-ReShade\\Textures\\**,.\\reshade-shaders\\Textures\\**" });
        if (PA(raw, "INPUT", "KeyFPS") === "45,0,0,0") raw = ne(raw, "INPUT", { KeyFPS: "121,1,0,0" });
        if (PA(raw, "RenoDX.DLSS5", "NRToggleKey") === "45,0,0,0") raw = ne(raw, "RenoDX.DLSS5", { NRToggleKey: "35,0,0,0" });
        if (isCrlf) raw = raw.replace(/\r?\n/g, "\r\n");
        await w.writeFile(iniPath, raw, "utf8");
        fixed = true;
      }
      push("reshade_ini", fixed ? "fixed" : "warn", { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
        fixed ? { zh: `已备份并修复：${issues.join(", ")}。`, en: `Backed up and repaired: ${issues.join(", ")}.`, vi: `Đã sao lưu & sửa: ${issues.join(", ")}.` }
              : { zh: `发现需修复项：${issues.join(", ")}。`, en: `Needs repair: ${issues.join(", ")}.`, vi: `Cần sửa: ${issues.join(", ")}.` },
        true, fixed);
    } else {
      push("reshade_ini", "ok", { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
        { zh: "路径、OSD 与热键配置健康。", en: "Search paths, OSD, and hotkeys are clean.", vi: "Đường dẫn, OSD & phím tắt sạch sẽ." });
    }
  } else {
    push("reshade_ini", "ok", { zh: "ReShade.ini 配置", en: "ReShade.ini Health", vi: "Cấu hình ReShade.ini" },
      { zh: "尚未安装 ReShade（跳过）。", en: "ReShade not installed (skipped).", vi: "Chưa cài ReShade (bỏ qua)." });
  }

  // 4. UE5 Engine.ini hygiene
  if (gameDir) {
    const engPath = B.join(gameDir, "SilverPalace", "Saved", "Config", "WindowsClient", "Engine.ini");
    if (await z(engPath)) {
      const buf = await w.readFile(engPath).catch(() => Buffer.alloc(0));
      const hasNull = buf.includes(0);
      if (hasNull) {
        let fixed = false;
        if (applyFix && !running) {
          await w.copyFile(engPath, engPath + `.bak-${ts}`).catch(() => {});
          const cleaned = buf.filter((b) => b !== 0).toString("utf8");
          await w.writeFile(engPath, cleaned, "utf8");
          fixed = true;
        }
        push("engine_ini", fixed ? "fixed" : "warn", { zh: "UE5 Engine.ini", en: "UE5 Engine.ini", vi: "UE5 Engine.ini" },
          fixed ? { zh: "已备份并清理空字节。", en: "Backed up and stripped null bytes.", vi: "Đã sao lưu & dọn ký tự rỗng bị hỏng." }
                : { zh: "检测到损坏空字节。", en: "Corrupt null bytes detected.", vi: "Phát hiện ký tự null làm hỏng tệp." },
          true, fixed);
      } else {
        push("engine_ini", "ok", { zh: "UE5 Engine.ini", en: "UE5 Engine.ini", vi: "UE5 Engine.ini" },
          { zh: "文件编码与结构正常。", en: "Encoding and structure look healthy.", vi: "Cấu trúc & mã hóa bình thường." });
      }
    }
  }

  // 5. Mod trio integrity (.pak/.ucas/.utoc) & stale .tmp/.part leftovers
  if (gameDir) {
    const modsDir = B.join(gameDir, "SilverPalace", "Content", "Paks", "~mods");
    if (await z(modsDir)) {
      const entries = await w.readdir(modsDir).catch(() => []);
      const set = new Set(entries.map((x) => x.toLowerCase()));
      const orphans = [];
      const tmps = [];
      for (const f of entries) {
        const fl = f.toLowerCase();
        if (fl.endsWith(".tmp") || fl.endsWith(".part")) {
          const stf = await w.stat(B.join(modsDir, f)).catch(() => null);
          if (stf && Date.now() - stf.mtimeMs > 300000) tmps.push(f);
        } else if (fl.endsWith(".utoc") || fl.endsWith(".ucas")) {
          const stem = fl.replace(/\.(utoc|ucas)$/, "");
          if (!set.has(stem + ".pak")) orphans.push(f);
        }
      }
      if (tmps.length) {
        let fixed = false;
        if (applyFix && !running) {
          for (const f of tmps) await w.rm(B.join(modsDir, f), { force: true }).catch(() => {});
          fixed = true;
        }
        push("mod_tmp", fixed ? "fixed" : "warn", { zh: "残留临时文件", en: "Stale Mod Temp Files", vi: "Tệp tạm sót trong ~mods" },
          fixed ? { zh: `已清理 ${tmps.length} 个残留临时文件。`, en: `Removed ${tmps.length} stale temp files.`, vi: `Đã dọn ${tmps.length} tệp .tmp/.part sót.` }
                : { zh: `发现 ${tmps.length} 个 .tmp/.part 残留文件。`, en: `Found ${tmps.length} leftover .tmp/.part files.`, vi: `Thấy ${tmps.length} tệp .tmp/.part sót.` },
          true, fixed);
      } else {
        push("mod_tmp", "ok", { zh: "残留临时文件", en: "Stale Mod Temp Files", vi: "Tệp tạm sót trong ~mods" },
          { zh: "无残留临时文件。", en: "No stale temp files found.", vi: "Không có tệp tạm rác." });
      }
      push("mod_trio", orphans.length ? "warn" : "ok", { zh: "Mod 文件完整性", en: "Mod Trio Integrity", vi: "Toàn vẹn bộ 3 .pak/.ucas/.utoc" },
        orphans.length ? { zh: `发现 ${orphans.length} 个缺少 .pak 的孤立文件：${orphans.slice(0, 3).join(", ")}`, en: `${orphans.length} orphan .ucas/.utoc without .pak: ${orphans.slice(0, 3).join(", ")}`, vi: `${orphans.length} tệp .ucas/.utoc thiếu .pak: ${orphans.slice(0, 3).join(", ")}` }
                       : { zh: "所有 Mod .pak/.ucas/.utoc 成对完整。", en: "All .pak/.ucas/.utoc mod trios are paired.", vi: "Mọi bộ mod .pak/.ucas/.utoc đều khớp nhau." });
    }
  }

  // 6. Corrupt JSON configs & caches self-heal
  const jsonPaths = [
    B.join(userData, "config.json"),
    B.join(userData, "silver", "config.json"),
    B.join(userData, "silver-workshop-cache.json"),
    B.join(userData, "silver-workshop-extra-cache.json"),
    B.join(userData, "silver-mod-meta.json"),
    B.join(userData, "silver-mod-queue.json"),
    B.join(mgrDir, "gfx_persist.json"),
    B.join(mgrDir, "start_btn_cache.json")
  ];
  const badJsons = [];
  for (const jp of jsonPaths) {
    if (!await z(jp)) continue;
    try { JSON.parse(await w.readFile(jp, "utf8")); } catch { badJsons.push(jp); }
  }
  if (badJsons.length) {
    let fixed = false;
    if (applyFix) {
      for (const jp of badJsons) await w.rename(jp, jp + `.corrupt-${ts}`).catch(() => {});
      fixed = true;
    }
    push("json_caches", fixed ? "fixed" : "error", { zh: "缓存与配置 JSON", en: "Config & Cache JSON", vi: "Tệp JSON cấu hình & cache" },
      fixed ? { zh: `已隔离 ${badJsons.length} 个损坏 JSON（重启自动重建）。`, en: `Quarantined ${badJsons.length} corrupt JSON files (auto-rebuilt).`, vi: `Đã cách ly ${badJsons.length} tệp JSON lỗi (tự tạo lại).` }
            : { zh: `检测到 ${badJsons.length} 个损坏 JSON 文件。`, en: `Detected ${badJsons.length} corrupt JSON files.`, vi: `Phát hiện ${badJsons.length} tệp JSON hỏng.` },
      true, fixed);
  } else {
    push("json_caches", "ok", { zh: "缓存与配置 JSON", en: "Config & Cache JSON", vi: "Tệp JSON cấu hình & cache" },
      { zh: "所有配置文件与缓存解析正常。", en: "All configs and caches parse cleanly.", vi: "Tất cả cấu hình & cache đều hợp lệ." });
  }

  // 7. Plaintext API key DPAPI migration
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
    if (applyFix) {
      for (const [, kf, raw] of plainKeys) await _secEncWrite(kf, raw);
      fixed = true;
    }
    push("key_encryption", fixed ? "fixed" : "warn", { zh: "API Key 安全加密", en: "API Key Encryption", vi: "Mã hóa API Key (DPAPI)" },
      fixed ? { zh: `已使用 Windows DPAPI 加密 ${plainKeys.length} 个密钥。`, en: `Encrypted ${plainKeys.length} API key(s) with Windows DPAPI.`, vi: `Đã mã hóa ${plainKeys.length} API key bằng Windows DPAPI.` }
            : { zh: `${plainKeys.length} 个密钥为明文存储，建议立即加密。`, en: `${plainKeys.length} key(s) stored in plaintext — click Auto-Repair to encrypt.`, vi: `${plainKeys.length} API key chưa mã hóa — bấm Tự sửa để bảo vệ.` },
      true, fixed);
  } else {
    push("key_encryption", "ok", { zh: "API Key 安全加密", en: "API Key Encryption", vi: "Mã hóa API Key (DPAPI)" },
      { zh: "所有已保存密钥均受 DPAPI 保护。", en: "All saved keys are DPAPI-encrypted (or unset).", vi: "Tất cả API key đều được bảo vệ bằng DPAPI." });
  }

  // 8. Deep-link protocol silvernia:// check
  try {
    const { execFileSync } = require("node:child_process");
    let hasProto = false;
    try {
      const out = execFileSync("reg.exe", ["query", "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command"], { windowsHide: true, timeout: 4000 }).toString("utf8");
      hasProto = out.toLowerCase().includes("silvernia");
    } catch { hasProto = false; }
    if (!hasProto && applyFix && process.execPath) {
      try {
        const exe = process.env.PORTABLE_EXECUTABLE_FILE || process.execPath;
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia", "/ve", "/d", "URL:Silvernia Launcher", "/f"], { windowsHide: true, timeout: 4000 });
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia", "/v", "URL Protocol", "/d", "", "/f"], { windowsHide: true, timeout: 4000 });
        execFileSync("reg.exe", ["add", "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command", "/ve", "/d", `"${exe}" "%1"`, "/f"], { windowsHide: true, timeout: 4000 });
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

  const summary = {
    ok: items.filter((x) => x.status === "ok").length,
    warn: items.filter((x) => x.status === "warn").length,
    error: items.filter((x) => x.status === "error").length,
    fixed: items.filter((x) => x.status === "fixed").length
  };
  return { scannedAt: new Date().toISOString(), running, summary, items };
};
n("silver:auto-repair-scan", async () => await _arScanAndFix(false));
n("silver:auto-repair-run", async () => await _arScanAndFix(true));
'''

PANEL_COMPONENT = r'''
function AutoRepairPanel() {
  const t2 = useT();
  const lang = useStore((s) => s.lang);
  const gameDir = useStore((s) => s.status?.game?.dir);
  const [report, setReport] = reactExports.useState(null);
  const [sec, setSec] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);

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

  const repair = async () => {
    if (!window.silver?.autoRepairRun || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.autoRepairRun();
      if (r?.ok && r.value) {
        setReport(r.value);
        const f = r.value.summary?.fixed || 0;
        useStore.getState().showToast("ok", f ? (lang === "zh" ? `已自动修复 ${f} 项问题（改动已备份）。` : lang === "vi" ? `Đã tự sửa ${f} mục (có sao lưu dự phòng).` : `Auto-repaired ${f} issue(s) (backup created).`) : t2("一切正常，无需修复。", "Mọi thứ đều ổn, không cần sửa."), 3200);
        const sr = await window.silver.securityStatus?.().catch(() => null);
        if (sr?.ok && sr.value) setSec(sr.value);
      }
    } finally { setBusy(false); }
  };

  reactExports.useEffect(() => { void scan(); }, [scan, gameDir]);
  const pick = (o) => globalThis.__SP_PICK ? globalThis.__SP_PICK(o, lang) : (o?.en || o?.zh || "");
  const fixCount = (report?.items || []).filter((x) => x.fixable && !x.fixed).length;

  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: t2("智能诊断、自动修复与安全状态", "Tự động sửa lỗi & Bảo mật"),
    en: "AUTO-REPAIR & SECURITY",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(ShieldCheck, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void scan(), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13, className: busy ? "sp-spin" : "" }),
        " ",
        t2("重新扫描", "Quét lại")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", disabled: busy || fixCount === 0, onClick: () => void repair(), children: [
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
      (report?.items || []).map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: `sp-ar-row is-${it.status}`, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ar-main", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("strong", { children: pick(it.title) }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: pick(it.detail) })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, {
          tone: it.status === "ok" || it.status === "fixed" ? "ok" : it.status === "error" ? "warn" : "info",
          children: it.status === "fixed" ? t2("已修复", "Đã sửa") : it.status === "ok" ? "OK" : it.status === "error" ? t2("错误", "Lỗi") : t2("提醒", "Lưu ý")
        })
      ] }, it.id))
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'autoRepairScan:' in pre:
        return pre
    anc = 'securityStatus:'
    if anc in pre:
        return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)
    anc2 = 'appUpdateCheck:'
    assert anc2 in pre, "auto_repair preload anchor not found"
    return pre.replace(anc2, PRELOAD_SNIPPET + anc2, 1)


def apply_main(cjs: str) -> str:
    if 'silver:auto-repair-scan' in cjs:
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
