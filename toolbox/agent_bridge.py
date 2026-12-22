# -*- coding: utf-8 -*-
"""Secure Loopback-Only Agent Bridge for Silvernia Launcher.

Allows local AI agents (via silvernia-cli.exe or MCP stdio) to inspect status,
run Auto-Repair v2, check mods/graphics, navigate UI, and show notifications.

Security:
- Listens strictly on 127.0.0.1 (ephemeral port). Never binds 0.0.0.0.
- Fresh 256-bit CSPRNG bearer token per start, compared with crypto.timingSafeEqual.
- Host header validated against 127.0.0.1:<port> / localhost:<port> (blocks DNS rebinding).
- Zero CORS headers, 16 KB body limit, strict route/action allowlist, never returns API keys.
- Cleanly deletes agent-bridge.json on disable or app exit.
"""

PRELOAD_SNIPPET = (
    'agentBridgeStatus:()=>s("silver:agent-bridge-status"),'
    'agentBridgeSetEnabled:e=>s("silver:agent-bridge-set-enabled",e),'
    'onAgentCommand:e=>u("silver:agent-command",e),'
)

MAIN_HANDLERS = r'''
const _abStateFile = () => B.join(m.app.getPath("userData"), "agent-bridge.json");
const _abPrefsFile = () => B.join(m.app.getPath("userData"), "silvernia-agent.json");
let _abServer = null;
let _abInfo = { enabled: false, running: false, host: "127.0.0.1", port: 0, token: "", startedAt: "" };
const _abReadPrefs = async () => {
  try {
    const j = JSON.parse(await w.readFile(_abPrefsFile(), "utf8"));
    return { enabled: j?.enabled !== false };
  } catch { return { enabled: true }; }
};
const _abClearStateFile = async () => {
  await w.rm(_abStateFile(), { force: true }).catch(() => {});
};
const _abSafeEq = (a, b) => {
  const c = require("node:crypto");
  const ba = Buffer.from(String(a || ""), "utf8");
  const bb = Buffer.from(String(b || ""), "utf8");
  return ba.length === bb.length && ba.length > 0 && c.timingSafeEqual(ba, bb);
};
const _abAllowedPages = new Set(["home", "frame", "filters", "mods", "presets", "sptools", "wikivn", "keys", "diag", "restore", "update", "about"]);
const _abReadBody = (req) => new Promise((res, rej) => {
  let len = 0;
  const chunks = [];
  req.on("data", (ch) => {
    len += ch.length;
    if (len > 16384) { rej(new Error("Payload too large")); req.destroy(); return; }
    chunks.push(ch);
  });
  req.on("end", () => {
    const raw = Buffer.concat(chunks).toString("utf8").trim();
    if (!raw) { res({}); return; }
    try { res(JSON.parse(raw)); } catch { rej(new Error("Invalid JSON")); }
  });
  req.on("error", rej);
});
const _abJson = (res, code, obj) => {
  const body = JSON.stringify(obj);
  res.writeHead(code, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", "Content-Length": Buffer.byteLength(body) });
  res.end(body);
};
const _abStop = async () => {
  if (_abServer) {
    const srv = _abServer;
    _abServer = null;
    await new Promise((r) => srv.close(() => r()));
  }
  _abInfo = { enabled: false, running: false, host: "127.0.0.1", port: 0, token: "", startedAt: "" };
  await _abClearStateFile();
};
const _abStart = async () => {
  if (_abServer && _abInfo.running) return { enabled: true, running: true, host: _abInfo.host, port: _abInfo.port, startedAt: _abInfo.startedAt };
  const http = require("node:http");
  const crypto = require("node:crypto");
  const token = crypto.randomBytes(32).toString("hex");
  const srv = http.createServer(async (req, res) => {
    try {
      const host = String(req.headers.host || "").toLowerCase();
      const port = _abInfo.port;
      if (host !== `127.0.0.1:${port}` && host !== `localhost:${port}`) {
        return _abJson(res, 403, { ok: false, error: "Forbidden host header" });
      }
      const auth = String(req.headers.authorization || "");
      const given = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
      if (!_abSafeEq(given, _abInfo.token)) {
        return _abJson(res, 401, { ok: false, error: "Unauthorized" });
      }
      const u = new URL(req.url || "/", `http://127.0.0.1:${port}`);
      const route = `${req.method || "GET"} ${u.pathname}`;
      if (route === "GET /v1/health") {
        return _abJson(res, 200, { ok: true, version: m.app.getVersion(), pid: process.pid, host: "127.0.0.1", port });
      }
      if (route === "GET /v1/status") {
        const st = await t.core.status().catch(() => null);
        const cfg = await _arReadJsonSafe(B.join(m.app.getPath("userData"), "silver", "config.json"));
        const nx = await _secIsEncrypted(_wsNexusKeyFile);
        const gm = await _secIsEncrypted(B.resolve(m.app.getPath("userData"), "gemini-api-key.txt"));
        return _abJson(res, 200, {
          ok: true,
          version: m.app.getVersion(),
          lang: cfg?.lang || "en",
          gpuPack: cfg?.gpuPack || null,
          gameDir: st?.game?.dir || (cfg?.gameExe ? B.dirname(cfg.gameExe) : ""),
          running: !!st?.running,
          security: { cspStrict: true, sandboxEnabled: true, httpsOnly: true, sha256Updater: true, dpapiAvailable: !!m.safeStorage?.isEncryptionAvailable?.(), nexusKey: nx, geminiKey: gm },
          bridge: { host: "127.0.0.1", port, pid: process.pid }
        });
      }
      if (route === "GET /v1/doctor") {
        const rep = await _arScanAndFix(false);
        return _abJson(res, 200, { ok: true, report: rep });
      }
      if (route === "POST /v1/repair") {
        const body = await _abReadBody(req);
        const only = Array.isArray(body?.only) ? body.only.map((x) => String(x).slice(0, 40)).slice(0, 20) : undefined;
        const rep = await _arScanAndFix(true, { only, dryRun: !!body?.dryRun });
        return _abJson(res, 200, { ok: true, report: rep });
      }
      if (route === "POST /v1/config/backup") {
        const cfg = await _arReadJsonSafe(B.join(m.app.getPath("userData"), "silver", "config.json"));
        const saved = await _arSaveRollingBackup(cfg);
        return _abJson(res, 200, { ok: saved, path: _arLastGoodPath() });
      }
      if (route === "GET /v1/mods") {
        const inst = await _arReadJsonSafe(B.join(m.app.getPath("userData"), "silver-workshop-installed.json")) || {};
        const st = await t.core.status().catch(() => null);
        const gameDir = st?.game?.dir || "";
        const counts = { workshopInstalled: Object.keys(inst).length, auroraPaks: 0, spLocalPaks: 0, tildePaks: 0 };
        const countPaks = async (dir, depth = 0) => {
          if (depth > 3 || !await _arExists(dir)) return 0;
          let c = 0;
          for (const e of await w.readdir(dir, { withFileTypes: true }).catch(() => [])) {
            if (e.isDirectory()) c += await countPaks(B.join(dir, e.name), depth + 1);
            else if (e.isFile() && e.name.toLowerCase().endsWith(".pak")) c++;
          }
          return c;
        };
        if (gameDir) {
          counts.auroraPaks = await countPaks(B.join(gameDir, "SilverPalace", "Content", "Paks", "AuroraMods"));
          counts.spLocalPaks = await countPaks(B.join(gameDir, "SilverPalace", "Mods", "SpLocalContent", "Content", "Paks", "WindowsClient"));
          counts.tildePaks = await countPaks(B.join(gameDir, "SilverPalace", "Content", "Paks", "~mods"));
        }
        return _abJson(res, 200, { ok: true, counts, workshop: Object.entries(inst).map(([id, v]) => ({ id, modName: v?.modName || "", version: v?.version || "" })) });
      }
      if (route === "GET /v1/graphics") {
        const st = await t.core.status().catch(() => null);
        const gameDir = st?.game?.dir || "";
        const rsPath = gameDir ? B.join(UA(gameDir).binDir, "ReShade.ini") : "";
        const raw = rsPath && await z(rsPath) ? await w.readFile(rsPath, "utf8").catch(() => "") : "";
        return _abJson(res, 200, {
          ok: true,
          hasReshadeIni: !!raw,
          overlay: {
            showFps: PA(raw, "OVERLAY", "ShowFPS") === "1",
            showFrameTime: PA(raw, "OVERLAY", "ShowFrameTime") === "1",
            fpsPosition: Number(PA(raw, "OVERLAY", "FPSPosition") || 0),
            fpsScale: Number(PA(raw, "STYLE", "FPSScale") || 1),
          },
          dlss5: {
            neuralUplift: PA(raw, "RenoDX.DLSS5", "NeuralUplift") === "1",
            nrPasses: Number(PA(raw, "RenoDX.DLSS5", "NRPasses") || 2),
            nrToggleKey: PA(raw, "RenoDX.DLSS5", "NRToggleKey") || "35",
          },
          mfg: {
            enabled: PA(raw, "RenoDX.MFGUnlock", "Enabled") === "1",
            forceMultiplier: Number(PA(raw, "RenoDX.MFGUnlock", "ForceMultiplier") || 0),
            dynamicMfg: PA(raw, "RenoDX.MFGUnlock", "DynamicMFG") === "1",
          }
        });
      }
      if (route === "POST /v1/ui/navigate") {
        const body = await _abReadBody(req);
        const page = String(body?.page || "");
        if (!_abAllowedPages.has(page)) return _abJson(res, 400, { ok: false, error: "Invalid page" });
        try { A()?.webContents.send("silver:agent-command", { type: "navigate", page }); } catch {}
        return _abJson(res, 200, { ok: true, page });
      }
      if (route === "POST /v1/ui/toast") {
        const body = await _abReadBody(req);
        const tone = ["ok", "warn", "info"].includes(body?.tone) ? body.tone : "info";
        const message = String(body?.message || "").slice(0, 200);
        if (!message) return _abJson(res, 400, { ok: false, error: "Empty message" });
        try { A()?.webContents.send("silver:agent-command", { type: "toast", tone, message }); } catch {}
        return _abJson(res, 200, { ok: true, tone, message });
      }
      return _abJson(res, 404, { ok: false, error: "Unknown route" });
    } catch (err) {
      return _abJson(res, 500, { ok: false, error: String(err?.message || err).slice(0, 200) });
    }
  });
  await new Promise((res, rej) => {
    srv.once("error", rej);
    srv.listen(0, "127.0.0.1", () => res());
  });
  const addr = srv.address();
  const port = typeof addr === "object" && addr ? addr.port : 0;
  const startedAt = new Date().toISOString();
  _abServer = srv;
  _abInfo = { enabled: true, running: true, host: "127.0.0.1", port, token, startedAt };
  await w.mkdir(B.dirname(_abStateFile()), { recursive: true });
  await w.writeFile(_abStateFile(), JSON.stringify({ enabled: true, host: "127.0.0.1", port, token, pid: process.pid, version: m.app.getVersion(), startedAt }, null, 2), "utf8");
  return { enabled: true, running: true, host: "127.0.0.1", port, startedAt };
};
n("silver:agent-bridge-status", async () => {
  const prefs = await _abReadPrefs();
  return { enabled: prefs.enabled, running: _abInfo.running, host: _abInfo.host, port: _abInfo.port, startedAt: _abInfo.startedAt, stateFile: _abStateFile() };
});
n("silver:agent-bridge-set-enabled", async (flag) => {
  const on = !!flag;
  await w.mkdir(B.dirname(_abPrefsFile()), { recursive: true });
  await w.writeFile(_abPrefsFile(), JSON.stringify({ enabled: on }, null, 2), "utf8");
  if (on) return await _abStart();
  await _abStop();
  return { enabled: false, running: false, host: "127.0.0.1", port: 0, startedAt: "" };
});
m.app.on("will-quit", () => { try { require("node:fs").rmSync(_abStateFile(), { force: true }); } catch {} });
setTimeout(() => { _abReadPrefs().then((p) => { if (p.enabled) return _abStart(); }).catch(() => {}); }, 1100);
'''

PANEL_COMPONENT = r'''
function AgentBridgePanel() {
  const lang = useStore((s) => s.lang);
  const [st, setSt] = reactExports.useState({ enabled: false, running: false, host: "127.0.0.1", port: 0, stateFile: "" });
  const [busy, setBusy] = reactExports.useState(false);

  const load = reactExports.useCallback(async () => {
    const r = await window.silver?.agentBridgeStatus?.().catch(() => null);
    if (r?.ok && r.value) setSt(r.value);
  }, []);

  const toggle = async (next) => {
    if (!window.silver?.agentBridgeSetEnabled || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.agentBridgeSetEnabled(next);
      if (r?.ok && r.value) setSt((prev) => ({ ...prev, ...r.value }));
    } finally { setBusy(false); }
  };

  const copyCmd = async (txt, msg) => {
    try {
      await navigator.clipboard.writeText(txt);
      useStore.getState().showToast("ok", msg, 2400);
    } catch {}
  };

  reactExports.useEffect(() => {
    void load();
  }, [load]);

  const title = lang === "zh" ? "AI Agent 连接桥接 (CLI & MCP)" : lang === "vi" ? "Cầu nối AI Agent (CLI & MCP)" : "AI Agent Bridge (CLI & MCP)";
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title,
    en: "AGENT CLI · 127.0.0.1",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Cpu, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: st.running ? "ok" : "idle", children: st.running ? `127.0.0.1:${st.port}` : (lang === "zh" ? "已关闭" : lang === "vi" ? "Đang tắt" : "Offline") }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: !!st.enabled, disabled: busy, onChange: (v) => void toggle(v) })
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "lead", children: lang === "zh"
        ? "仅监听本地 127.0.0.1 随机端口，每次启动生成 256 位随机令牌（无 CORS，严禁泄露 API Key）。配合 silvernia-cli.exe 可直接以 CLI 或 MCP stdio 接入 AI Agent。"
        : lang === "vi"
          ? "Chỉ mở nội bộ 127.0.0.1 (cổng ngẫu nhiên + token 256-bit đổi mỗi lần mở, không CORS, không bao giờ lộ API key). Dùng kèm silvernia-cli.exe để kết nối AI agent qua CLI hoặc MCP stdio."
          : "Loopback-only 127.0.0.1 endpoint with a fresh 256-bit Bearer token per session (no CORS, never exposes API keys). Connects AI agents via silvernia-cli.exe (CLI or MCP stdio)." }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ab-cmds", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("code", { className: "sp-md-code", children: "silvernia-cli.exe status --json" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", onClick: () => void copyCmd("silvernia-cli.exe status --json", lang === "zh" ? "已复制 CLI 命令" : lang === "vi" ? "Đã sao chép lệnh CLI" : "Copied CLI command"), children: lang === "zh" ? "复制 CLI" : lang === "vi" ? "Copy CLI" : "Copy CLI" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("code", { className: "sp-md-code", children: "silvernia-cli.exe mcp" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", onClick: () => void copyCmd("silvernia-cli.exe mcp", lang === "zh" ? "已复制 MCP 命令" : lang === "vi" ? "Đã sao chép lệnh MCP" : "Copied MCP command"), children: lang === "zh" ? "复制 MCP" : lang === "vi" ? "Copy MCP" : "Copy MCP" })
      ] })
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'agentBridgeStatus:' in pre:
        return pre
    anc = 'securityStatus:'
    assert anc in pre, "agent_bridge preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if 'silver:agent-bridge-status' in cjs:
        return cjs
    anc = 'n("silver:security-status",'
    assert anc in cjs, "agent_bridge main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function AgentBridgePanel(' not in js:
        anc = 'function DiagPage$1()'
        assert anc in js, "agent_bridge DiagPage$1 anchor not found"
        js = js.replace(anc, PANEL_COMPONENT.replace("\n", nl) + anc, 1)
    if 'AgentBridgePanel, {}' not in js:
        anc_ar = '/* @__PURE__ */ jsxRuntimeExports.jsx(AutoRepairPanel, {}),'
        assert anc_ar in js, "agent_bridge AutoRepairPanel mount anchor not found"
        js = js.replace(anc_ar, anc_ar + nl + '    /* @__PURE__ */ jsxRuntimeExports.jsx(AgentBridgePanel, {}),', 1)
    # Register global onAgentCommand listener once in TitleBar so bridge navigate/toast work from ANY page!
    if 'globalThis.__SP_AB_BOUND' not in js:
        tb_anc = 'function TitleBar() {'
        if tb_anc in js:
            global_hook = (
                'function TitleBar() {' + nl
                + '  reactExports.useEffect(() => {' + nl
                + '    if (globalThis.__SP_AB_BOUND || !window.silver?.onAgentCommand) return;' + nl
                + '    globalThis.__SP_AB_BOUND = true;' + nl
                + '    const off = window.silver.onAgentCommand((cmd) => {' + nl
                + '      if (!cmd) return;' + nl
                + '      if (cmd.type === "navigate" && cmd.page) useStore$1.getState().setPage(cmd.page);' + nl
                + '      else if (cmd.type === "toast" && cmd.message) useStore.getState().showToast(cmd.tone || "info", cmd.message, 3200);' + nl
                + '    });' + nl
                + '    return () => { globalThis.__SP_AB_BOUND = false; off?.(); };' + nl
                + '  }, []);'
            )
            js = js.replace(tb_anc, global_hook, 1)
    return js
