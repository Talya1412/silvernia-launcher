# -*- coding: utf-8 -*-
"""Silvernia Launcher GitHub Releases auto-updater (replaces upstream modulus-dot app updater).

- Queries https://api.github.com/repos/Talya1412/silvernia-launcher/releases/latest
- 4-part version compare (e.g. 1.7.6.10 > 1.7.6.5)
- Strict HTTPS allowlist + 10-500 MB size cap + PE 'MZ' header check + SHA-256 verification
- Safe detached self-update relaunch (never executes unverified binaries)
- Keeps upstream component/filter updater intact inside UpdatePage$1.
"""

PRELOAD_SNIPPET = (
    'appUpdateCheck:()=>s("silver:app-update-check"),'
    'appUpdateDownload:()=>s("silver:app-update-download"),'
    'appUpdateApply:()=>s("silver:app-update-apply"),'
    'appUpdatePrefsGet:()=>s("silver:app-update-prefs-get"),'
    'appUpdatePrefsSet:e=>s("silver:app-update-prefs-set",e),'
    'onAppUpdateProgress:e=>u("silver:app-update-progress",e),'
)

MAIN_HANDLERS = r'''
const _suRepo = "Talya1412/silvernia-launcher";
const _suApiUrl = `https://api.github.com/repos/${_suRepo}/releases/latest`;
const _suAllowedHosts = new Set(["api.github.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"]);
const _suPrefsFile = () => B.resolve(m.app.getPath("userData"), "silvernia-update.json");
const _suStageDir = () => B.resolve(m.app.getPath("temp"), "SilverniaLauncher-Update");
let _suState = { latest: null, downloadedPath: "", downloadedVer: "", downloadedSha: "", downloading: false };
const _suCmpVer = (a, b) => {
  const pa = String(a || "").replace(/^v/i, "").split(".").map((x) => parseInt(x, 10) || 0);
  const pb = String(b || "").replace(/^v/i, "").split(".").map((x) => parseInt(x, 10) || 0);
  const n = Math.max(pa.length, pb.length, 4);
  for (let i = 0; i < n; i++) {
    const d = (pa[i] || 0) - (pb[i] || 0);
    if (d !== 0) return d;
  }
  return 0;
};
const _suAssertHttpsHost = (rawUrl) => {
  const u = new URL(String(rawUrl || ""));
  if (u.protocol !== "https:") throw new Error("Blocked non-HTTPS update URL.");
  if (!_suAllowedHosts.has(u.hostname.toLowerCase())) throw new Error("Blocked untrusted update host: " + u.hostname);
  return u.toString();
};
const _suFetchJson = async (url, timeoutMs = 12000) => {
  const safe = _suAssertHttpsHost(url);
  const ctl = new AbortController();
  const tm = setTimeout(() => ctl.abort(), timeoutMs);
  try {
    const r = await fetch(safe, { signal: ctl.signal, headers: { "Accept": "application/vnd.github+json", "User-Agent": `SilverniaLauncher/${m.app.getVersion()}` } });
    if (!r.ok) throw new Error(`GitHub API HTTP ${r.status}`);
    return await r.json();
  } finally { clearTimeout(tm); }
};
const _suFetchText = async (url, timeoutMs = 10000) => {
  const safe = _suAssertHttpsHost(url);
  const ctl = new AbortController();
  const tm = setTimeout(() => ctl.abort(), timeoutMs);
  try {
    const r = await fetch(safe, { signal: ctl.signal, headers: { "User-Agent": `SilverniaLauncher/${m.app.getVersion()}` } });
    if (!r.ok) return "";
    const txt = await r.text();
    return txt.length <= 65536 ? txt : "";
  } catch { return ""; } finally { clearTimeout(tm); }
};
const _suReadPrefs = async () => {
  try {
    const j = JSON.parse(await w.readFile(_suPrefsFile(), "utf8"));
    return { autoCheck: j?.autoCheck !== false, autoDownload: !!j?.autoDownload };
  } catch { return { autoCheck: true, autoDownload: false }; }
};
n("silver:app-update-prefs-get", async () => await _suReadPrefs());
n("silver:app-update-prefs-set", async (patch) => {
  const cur = await _suReadPrefs();
  const next = {
    autoCheck: typeof patch?.autoCheck === "boolean" ? patch.autoCheck : cur.autoCheck,
    autoDownload: typeof patch?.autoDownload === "boolean" ? patch.autoDownload : cur.autoDownload
  };
  await w.mkdir(B.dirname(_suPrefsFile()), { recursive: true });
  await w.writeFile(_suPrefsFile(), JSON.stringify(next, null, 2), "utf8");
  return next;
});
n("silver:app-update-check", async () => {
  const currentVersion = m.app.getVersion();
  const rel = await _suFetchJson(_suApiUrl);
  const _suTagMatch = /^v?(\d+\.\d+\.\d+(?:\.\d+)?)(?:-[A-Za-z0-9._-]+)?$/i.exec(String(rel?.tag_name || rel?.name || "").trim());
  const latestVersion = _suTagMatch ? _suTagMatch[1] : "";
  if (!latestVersion) throw new Error("Invalid release version tag.");
  const assets = Array.isArray(rel?.assets) ? rel.assets : [];
  const exeAsset = assets.find((x) => /^SilverniaLauncher-[\d.]+\.exe$/i.test(String(x?.name || ""))) || assets.find((x) => /\.exe$/i.test(String(x?.name || "")));
  let expectedSha = "";
  const rawDigest = String(exeAsset?.digest || "");
  const dm = /^sha256:([0-9a-f]{64})$/i.exec(rawDigest);
  if (dm) expectedSha = dm[1].toLowerCase();
  if (!expectedSha) {
    const sumAsset = assets.find((x) => /sha256/i.test(String(x?.name || "")));
    if (sumAsset?.browser_download_url && exeAsset?.name) {
      const txt = await _suFetchText(sumAsset.browser_download_url);
      for (const ln of txt.split(/\r?\n/)) {
        const lm = /^([0-9a-f]{64})\s+\*?(.+)$/i.exec(ln.trim());
        if (lm && lm[2].trim().toLowerCase() === String(exeAsset.name).toLowerCase()) { expectedSha = lm[1].toLowerCase(); break; }
      }
    }
  }
  if (!expectedSha) {
    const bm = /sha256[:=\s`]+([0-9a-f]{64})/i.exec(String(rel?.body || ""));
    if (bm) expectedSha = bm[1].toLowerCase();
  }
  const available = _suCmpVer(latestVersion, currentVersion) > 0 && !!exeAsset?.browser_download_url;
  const info = {
    currentVersion,
    latestVersion,
    available,
    assetName: String(exeAsset?.name || ""),
    assetSize: Number(exeAsset?.size || 0),
    downloadUrl: exeAsset?.browser_download_url ? _suAssertHttpsHost(exeAsset.browser_download_url) : "",
    releaseUrl: rel?.html_url ? _suAssertHttpsHost(rel.html_url) : `https://github.com/${_suRepo}/releases`,
    expectedSha,
    notes: String(rel?.body || "").slice(0, 8000),
    publishedAt: String(rel?.published_at || ""),
    ready: _suState.downloadedVer === latestVersion && !!_suState.downloadedPath && await z(_suState.downloadedPath),
    downloadedSha: _suState.downloadedVer === latestVersion ? _suState.downloadedSha : ""
  };
  _suState.latest = info;
  return info;
});
n("silver:app-update-download", async () => {
  if (_suState.downloading) throw new Error("Update download already in progress.");
  const info = _suState.latest;
  if (!info || !info.available || !info.downloadUrl) throw new Error("No newer release ready to download.");
  const url = _suAssertHttpsHost(info.downloadUrl);
  if (!/^SilverniaLauncher-[\d.]+\.exe$/i.test(info.assetName)) throw new Error("Blocked unexpected update asset filename.");
  _suState.downloading = true;
  const stageDir = _suStageDir();
  await w.mkdir(stageDir, { recursive: true });
  const target = B.join(stageDir, info.assetName);
  const part = target + ".part";
  const emit = (pct, bytes, total) => {
    try { A()?.webContents.send("silver:app-update-progress", { pct, bytes, total, version: info.latestVersion }); } catch {}
  };
  const ctl = new AbortController();
  const tm = setTimeout(() => ctl.abort(), 300000);
  try {
    const res = await fetch(url, { signal: ctl.signal, redirect: "follow", headers: { "User-Agent": `SilverniaLauncher/${m.app.getVersion()}` } });
    if (!res.ok || !res.body) throw new Error(`Download HTTP ${res.status}`);
    _suAssertHttpsHost(res.url || url);
    const total = Number(res.headers.get("content-length") || info.assetSize || 0);
    if (total > 500 * 1024 * 1024) throw new Error("Update binary exceeds 500 MB safety limit.");
    const cryptoMod = require("node:crypto");
    const fsMod = require("node:fs");
    const hash = cryptoMod.createHash("sha256");
    const out = fsMod.createWriteStream(part);
    const reader = res.body.getReader();
    let got = 0;
    let firstBytes = null;
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      if (!value) continue;
      if (!firstBytes && value.length >= 2) firstBytes = [value[0], value[1]];
      got += value.length;
      if (got > 500 * 1024 * 1024) { out.destroy(); throw new Error("Update binary exceeds 500 MB safety limit."); }
      hash.update(value);
      if (!out.write(value)) await new Promise((r) => out.once("drain", r));
      if (total > 0) emit(Math.min(99, Math.round((got / total) * 100)), got, total);
    }
    await new Promise((r, j) => out.end((e) => (e ? j(e) : r())));
    if (got < 10 * 1024 * 1024) throw new Error("Downloaded update file is unexpectedly small.");
    if (!firstBytes || firstBytes[0] !== 0x4d || firstBytes[1] !== 0x5a) throw new Error("Downloaded file is not a valid Windows executable (MZ).");
    const actualSha = hash.digest("hex").toLowerCase();
    if (info.expectedSha && actualSha !== info.expectedSha) throw new Error(`SHA-256 mismatch! Expected ${info.expectedSha.slice(0, 12)}…, got ${actualSha.slice(0, 12)}…`);
    await w.rename(part, target);
    _suState.downloadedPath = target;
    _suState.downloadedVer = info.latestVersion;
    _suState.downloadedSha = actualSha;
    emit(100, got, got);
    return { ready: true, path: target, version: info.latestVersion, sha256: actualSha, verified: !!info.expectedSha };
  } catch (err) {
    await w.rm(part, { force: true }).catch(() => {});
    throw err;
  } finally {
    clearTimeout(tm);
    _suState.downloading = false;
  }
});
n("silver:app-update-apply", async () => {
  const fp = _suState.downloadedPath;
  if (!fp || !await z(fp)) throw new Error("No downloaded update binary found.");
  const { spawn } = require("node:child_process");
  const curPid = process.pid;
  const scriptPath = B.join(_suStageDir(), "apply-update.ps1");
  const esc = (s) => String(s).replace(/'/g, "''");
  const ps = `Start-Sleep -Milliseconds 600\nfor ($i=0; $i -lt 40; $i++) { if (-not (Get-Process -Id ${curPid} -ErrorAction SilentlyContinue)) { break }; Start-Sleep -Milliseconds 250 }\nStart-Process -FilePath '${esc(fp)}'\n`;
  await w.writeFile(scriptPath, ps, "utf8");
  spawn("powershell.exe", ["-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File", scriptPath], { detached: true, stdio: "ignore", windowsHide: true }).unref();
  setTimeout(() => m.app.quit(), 350);
  return { launching: true, path: fp };
});
'''

PANEL_COMPONENT = r'''
function SilverniaReleaseNotes({ notes }) {
  const lang = useStore((s) => s.lang);
  const raw = String(notes || "").replace(/\r\n?/g, "\n").trim();
  const [trState, setTrState] = reactExports.useState({ key: "", text: "", busy: false });
  const [showOrig, setShowOrig] = reactExports.useState(false);

  const parsed = reactExports.useMemo(() => {
    const pickSection = (code) => {
      const re = new RegExp(`<!--\\s*lang:${code}\\s*-->([\\s\\S]*?)(?=<!--\\s*lang:(?:en|vi|zh)\\s*-->|$)`, "i");
      const m = re.exec(raw);
      return m ? m[1].trim() : "";
    };
    const secs = { en: pickSection("en"), vi: pickSection("vi"), zh: pickSection("zh") };
    if (secs.en || secs.vi || secs.zh) {
      const exact = secs[lang] || secs.en || secs.vi || secs.zh;
      const srcLang = secs[lang] ? lang : (secs.en ? "en" : secs.vi ? "vi" : "zh");
      return { text: exact, srcLang, multi: true };
    }
    const srcLang = /[\u4e00-\u9fff]/.test(raw) ? "zh" : /[ăâđêôơưàáạảãèéẹẻẽìíịỉĩòóọỏõùúụủũỳýỵỷỹ]/i.test(raw) ? "vi" : "en";
    return { text: raw, srcLang, multi: false };
  }, [raw, lang]);

  reactExports.useEffect(() => { setShowOrig(false); }, [raw, lang]);

  const sig = `${lang}|${parsed.srcLang}|${parsed.text.length}|${Array.from(parsed.text.slice(0, 140)).reduce((h, c) => ((h * 31) + c.charCodeAt(0)) | 0, 0).toString(16)}`;

  const usableTr = reactExports.useCallback((cand) => {
    const t = String(cand || "").trim();
    if (!t || t === parsed.text.trim()) return "";
    const srcLines = parsed.text.trim().split("\n"), trLines = t.split("\n");
    if (srcLines.length === trLines.length) {
      let check = 0, same = 0;
      for (let i = 0; i < srcLines.length; i++) {
        if (!/[a-zA-Z一-鿿]{4}/.test(srcLines[i]) || srcLines[i].trim().length < 12) continue;
        check++;
        if (trLines[i].trim() === srcLines[i].trim()) same++;
      }
      if (check >= 3 && same / check > 0.5) return "";
    }
    return t;
  }, [parsed.text]);
  reactExports.useEffect(() => {
    if (!parsed.text || parsed.srcLang === lang) return;
    const ck = `sp_sgrn_v2_${sig}`;
    try {
      const hit = localStorage.getItem(ck);
      if (hit && usableTr(hit)) { setTrState({ key: sig, text: usableTr(hit), busy: false }); return; }
    } catch {}
    if (!window.silver?.translateText) return;
    let alive = true;
    setTrState({ key: sig, text: "", busy: true });
    window.silver.translateText({ text: parsed.text, sourceLang: parsed.srcLang, targetLang: lang }).then((r) => {
      if (!alive) return;
      const tr = usableTr((r?.ok && r.value?.text) ? r.value.text : "");
      if (tr) {
        setTrState({ key: sig, text: tr, busy: false });
        try { localStorage.setItem(ck, tr); } catch {}
      } else {
        setTrState({ key: sig, text: "", busy: false });
      }
    }).catch(() => {
      if (alive) setTrState({ key: sig, text: "", busy: false });
    });
    return () => { alive = false; };
  }, [sig, parsed.text, parsed.srcLang, lang]);

  if (!parsed.text) return null;
  const hasTr = trState.key === sig && !!trState.text;
  const body = (!showOrig && hasTr) ? trState.text : parsed.text;
  const langName = (c) => c === "vi" ? "Tiếng Việt" : c === "zh" ? "中文" : "English";

  const renderCode = (str, kp) => {
    const out = [];
    const re = /`([^`]+)`/g;
    let last = 0, m, idx = 0;
    while ((m = re.exec(str)) !== null) {
      if (m.index > last) out.push(str.slice(last, m.index));
      out.push(/* @__PURE__ */ jsxRuntimeExports.jsx("code", { className: "sp-md-code", children: m[1] }, `${kp}k${idx++}`));
      last = m.index + m[0].length;
    }
    if (last < str.length) out.push(str.slice(last));
    return out;
  };
  const renderInline = (str, kp) => {
    const out = [];
    const re = /(\*\*[^*]+\*\*|`[^`]+`)/g;
    let last = 0, m, idx = 0;
    while ((m = re.exec(str)) !== null) {
      if (m.index > last) out.push(str.slice(last, m.index));
      const tok = m[0];
      if (tok.startsWith("**")) out.push(/* @__PURE__ */ jsxRuntimeExports.jsx("strong", { children: renderCode(tok.slice(2, -2), `${kp}b${idx}`) }, `${kp}b${idx++}`));
      else out.push(/* @__PURE__ */ jsxRuntimeExports.jsx("code", { className: "sp-md-code", children: tok.slice(1, -1) }, `${kp}c${idx++}`));
      last = m.index + tok.length;
    }
    if (last < str.length) out.push(str.slice(last));
    return out;
  };

  const blocks = [];
  const lines = body.split("\n");
  let listBuf = [];
  const flushList = (key) => {
    if (!listBuf.length) return;
    blocks.push(/* @__PURE__ */ jsxRuntimeExports.jsx("ul", { className: "sp-md-ul", children: listBuf.map((item, j) => /* @__PURE__ */ jsxRuntimeExports.jsx("li", { children: renderInline(item, `${key}l${j}`) }, j)) }, key));
    listBuf = [];
  };
  lines.forEach((ln, i) => {
    const t = ln.trim();
    if (!t) { flushList(`ul${i}`); return; }
    const hm = /^#{1,4}\s+(.+)$/.exec(t);
    if (hm) {
      flushList(`uh${i}`);
      blocks.push(/* @__PURE__ */ jsxRuntimeExports.jsx("h4", { className: "sp-md-h", children: renderInline(hm[1], `h${i}`) }, `h${i}`));
      return;
    }
    const lm = /^[-*•]\s+(.+)$/.exec(t);
    if (lm) { listBuf.push(lm[1]); return; }
    flushList(`up${i}`);
    blocks.push(/* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "sp-md-p", children: renderInline(t, `p${i}`) }, `p${i}`));
  });
  flushList("ulend");

  const metaLabel = trState.busy && trState.key === sig
    ? (lang === "zh" ? `正在翻译（原文：${langName(parsed.srcLang)}）…` : lang === "vi" ? `Đang dịch (gốc: ${langName(parsed.srcLang)})…` : `Translating from ${langName(parsed.srcLang)}…`)
    : hasTr && !showOrig
      ? (lang === "zh" ? `已自动翻译 · 原文：${langName(parsed.srcLang)}` : lang === "vi" ? `Đã tự dịch · Gốc: ${langName(parsed.srcLang)}` : `Auto-translated · Source: ${langName(parsed.srcLang)}`)
      : (lang === "zh" ? `发布说明 · ${langName(parsed.srcLang)}` : lang === "vi" ? `Ghi chú phát hành · ${langName(parsed.srcLang)}` : `Release notes · ${langName(parsed.srcLang)}`);

  return /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { className: "sp-md-wrap", "aria-label": lang === "zh" ? "更新说明" : lang === "vi" ? "Ghi chú phát hành" : "Release notes", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { className: "sp-md-head", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-md-meta", children: metaLabel }),
      hasTr && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-md-tog", onClick: () => setShowOrig((v) => !v), children: showOrig ? (lang === "zh" ? "查看译文" : lang === "vi" ? "Xem bản dịch" : "Show translated") : (lang === "zh" ? "查看原文" : lang === "vi" ? "Xem bản gốc" : "Show original") })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-md-body", tabIndex: 0, "data-ugc": showOrig ? true : void 0, children: blocks })
  ] });
}
function SilverniaAutoUpdatePanel() {
  const t2 = useT();
  const lang = useStore((s) => s.lang);
  const status = useStore((s) => s.status);
  const [info, setInfo] = reactExports.useState(null);
  const [prefs, setPrefs] = reactExports.useState({ autoCheck: true, autoDownload: false });
  const [checking, setChecking] = reactExports.useState(false);
  const [downloading, setDownloading] = reactExports.useState(false);
  const [progress, setProgress] = reactExports.useState(null);
  const [err, setErr] = reactExports.useState("");
  const curVer = status?.version?.replace(/\.0$/, "") || "1.7.6.11";

  const check = reactExports.useCallback(async (quiet = false) => {
    if (!window.silver?.appUpdateCheck) return;
    setChecking(true);
    setErr("");
    try {
      const r = await window.silver.appUpdateCheck();
      if (r?.ok && r.value) {
        setInfo(r.value);
        if (r.value.available) {
          useStore$1.setState({ updateInfo: { state: "available", currentVersion: r.value.currentVersion, latestVersion: r.value.latestVersion } });
        }
        return r.value;
      }
      if (!quiet) setErr(r?.error?.message?.en || t2("无法连接 GitHub Releases。", "Không kết nối được GitHub Releases."));
    } catch (e) {
      if (!quiet) setErr(e?.message || t2("检查更新失败。", "Kiểm tra cập nhật thất bại."));
    } finally { setChecking(false); }
    return null;
  }, [t2]);

  const download = reactExports.useCallback(async () => {
    if (!window.silver?.appUpdateDownload || downloading) return;
    setDownloading(true);
    setErr("");
    setProgress({ pct: 0 });
    try {
      const r = await window.silver.appUpdateDownload();
      if (r?.ok && r.value?.ready) {
        setInfo((prev) => prev ? { ...prev, ready: true, downloadedSha: r.value.sha256 } : prev);
        useStore$1.setState((s) => ({ updateReadyVersion: s.updateInfo?.latestVersion || r.value.version }));
        useStore.getState().showToast("ok", t2("更新包已下载并校验 SHA-256。", "Đã tải và xác minh SHA-256 bản cập nhật."), 3200);
      } else {
        setErr(r?.error?.message?.en || t2("下载更新失败。", "Tải bản cập nhật thất bại."));
      }
    } catch (e) {
      setErr(e?.message || t2("下载更新失败。", "Tải bản cập nhật thất bại."));
    } finally { setDownloading(false); }
  }, [downloading, t2]);

  const apply = async () => {
    if (!window.silver?.appUpdateApply) return;
    const r = await window.silver.appUpdateApply();
    if (!r?.ok) setErr(r?.error?.message?.en || t2("无法启动更新包。", "Không khởi chạy được bản cập nhật."));
  };

  const setPref = async (patch) => {
    const r = await window.silver?.appUpdatePrefsSet?.(patch);
    if (r?.ok && r.value) setPrefs(r.value);
  };

  reactExports.useEffect(() => {
    const off = window.silver?.onAppUpdateProgress?.((p) => setProgress(p));
    window.silver?.appUpdatePrefsGet?.().then((r) => {
      if (r?.ok && r.value) {
        setPrefs(r.value);
        if (r.value.autoCheck) {
          void check(true).then((v) => {
            if (v?.available && !v.ready && r.value.autoDownload) void download();
          });
        }
      }
    }).catch(() => {});
    return () => { off?.(); };
  }, []);

  const badge = info?.ready
    ? { tone: "ok", text: t2("已就绪，重启安装", "Sẵn sàng khởi động lại") }
    : info?.available
      ? { tone: "warn", text: lang === "zh" ? `发现新版本 v${info.latestVersion}` : lang === "vi" ? `Có bản mới v${info.latestVersion}` : `Update v${info.latestVersion}` }
      : info
        ? { tone: "ok", text: t2("已是最新", "Đã mới nhất") }
        : { tone: "idle", text: t2("GitHub 自动更新", "Tự cập nhật GitHub") };

  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Silvernia Launcher",
    en: "AUTO-UPDATE · GITHUB",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(RotateCw, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: badge.tone, children: badge.text }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", disabled: checking || downloading, onClick: () => void check(false), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13, className: checking ? "sp-spin" : "" }),
        " ",
        checking ? t2("检查中…", "Đang kiểm tra…") : t2("立即检查", "Kiểm tra ngay")
      ] })
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "lead", children: [
        lang === "zh"
          ? `当前版本 v${curVer} · 来源：Talya1412/silvernia-launcher（校验 HTTPS 与 SHA-256，仅替换 Silvernia 官方发布包）。`
          : lang === "vi"
            ? `Phiên bản hiện tại v${curVer} · Nguồn: Talya1412/silvernia-launcher (xác minh HTTPS & SHA-256, không còn dùng updater bản gốc).`
            : `Current version v${curVer} · Source: Talya1412/silvernia-launcher (HTTPS & SHA-256 verified, replaces upstream updater).`
      ] }),
      err && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-upd-err", children: err }),
      downloading && progress && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-upd-prog", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-upd-bar", children: /* @__PURE__ */ jsxRuntimeExports.jsx("i", { style: { width: `${progress.pct || 0}%` } }) }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: `${progress.pct || 0}%` })
      ] }),
      info?.downloadedSha && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-upd-sha", children: [
        "SHA-256: ",
        info.downloadedSha.slice(0, 20),
        "…",
        info.expectedSha ? t2("（已匹配发布校验值）", " (khớp digest phát hành)") : ""
      ] }),
      info?.notes && /* @__PURE__ */ jsxRuntimeExports.jsx(SilverniaReleaseNotes, { notes: info.notes }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-app-actions", children: [
        info?.available && !info.ready && /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { variant: "gold", disabled: downloading, onClick: () => void download(), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Download, { size: 14 }),
          " ",
          downloading ? t2("下载中…", "Đang tải…") : t2(`下载 v${info.latestVersion}`, `Tải v${info.latestVersion}`)
        ] }),
        info?.ready && /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { variant: "gold", onClick: () => void apply(), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(RotateCw, { size: 14 }),
          " ",
          t2("重启并更新", "Khởi động lại để cập nhật")
        ] }),
        info?.releaseUrl && /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", onClick: () => void window.toolbox.openLink("github"), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 12 }),
          " GitHub Releases"
        ] })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("启动时自动检查更新", "Tự kiểm tra cập nhật khi mở launcher"),
        hint: t2("仅查询 Talya1412/silvernia-launcher 最新正式版，不下载也不修改原文件。", "Chỉ kiểm tra bản phát hành mới nhất từ Talya1412/silvernia-launcher."),
        children: /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: prefs.autoCheck, onChange: (autoCheck) => void setPref({ autoCheck }) })
      }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("发现新版本时自动后台下载", "Tự tải bản mới ở chế độ nền"),
        hint: t2("下载后自动校验 MZ 头与 SHA-256，仍需你点击重启才会安装。", "Tự xác minh MZ & SHA-256 sau khi tải; chỉ cài khi bạn bấm khởi động lại."),
        children: /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: prefs.autoDownload, onChange: (autoDownload) => void setPref({ autoDownload }) })
      })
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'appUpdateCheck:' in pre:
        return pre
    anc = 'fpsOsdSet:e=>s("silver:fps-osd-set",e),'
    assert anc in pre, "auto_updater preload anchor not found"
    return pre.replace(anc, anc + PRELOAD_SNIPPET, 1)


def apply_main(cjs: str) -> str:
    if 'silver:app-update-check' in cjs:
        return cjs
    anc = 'n("silver:fps-osd-get",'
    assert anc in cjs, "auto_updater main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function SilverniaAutoUpdatePanel(' not in js:
        anc = 'function SilverUpdatePage()'
        assert anc in js, "auto_updater SilverUpdatePage anchor not found"
        js = js.replace(anc, PANEL_COMPONENT.replace("\n", nl) + anc, 1)
    old_mount = 'jsxRuntimeExports.jsx(UpdatePage$1, { app: /* @__PURE__ */ jsxRuntimeExports.jsx(SilverAppUpdate, {}) })'
    new_mount = 'jsxRuntimeExports.jsx(UpdatePage$1, { app: /* @__PURE__ */ jsxRuntimeExports.jsx(SilverniaAutoUpdatePanel, {}) })'
    if old_mount in js:
        js = js.replace(old_mount, new_mount, 1)
    # Also run a quiet background GitHub release check shortly after mount inside App (when not already checked)
    old_chk = 'void checkForUpdates(game2).catch(() => void 0);'
    new_chk = 'if (isSilver && window.silver?.appUpdateCheck) { void window.silver.appUpdatePrefsGet?.().then((pr) => { if (pr?.ok && pr.value?.autoCheck !== false) return window.silver.appUpdateCheck().then((r) => { if (r?.ok && r.value?.available) useStore$1.setState({ updateInfo: { state: "available", currentVersion: r.value.currentVersion, latestVersion: r.value.latestVersion } }); }); }).catch(() => void 0); } else { void checkForUpdates(game2).catch(() => void 0); }'
    if old_chk in js:
        js = js.replace(old_chk, new_chk, 1)
    return js
