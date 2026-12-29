import { onceEol } from './anchors.mjs';
// preview.4 — workshop identity-conflict UI.
// Real symptom: workshop IDs 11211 and 11226 share the same modName folder,
// one of them pointing at the wrong PegasusSkins folder. The backend marks
// ambiguous records with rec.identityConflict = true and answers the
// silver:workshop-identity channel with { ok:true, issues:[{id,name,reason}] }.
// Exact-once guarded; anchor drift throws.

// pure helper — exported for tests, injected verbatim before DirectModBtn
// (module-scope function declarations hoist across the bundle module).
// strict numeric versioning only: anything not matching v?\d+(\.\d+)*
// is not comparable, conflicts are never outdated, never a downgrade.
export function newerWorkshopVersion(rec, mod) {
  if (!rec || rec.identityConflict) return false;
  const parse = (v) => /^v?\d+(?:\.\d+)*$/i.test(String(v).trim()) ? String(v).trim().replace(/^v/i, '').split('.').map(Number) : null;
  const a = parse(rec.version), b = parse(mod.version);
  if (!a || !b) return false;
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const diff = (b[i] || 0) - (a[i] || 0);
    if (diff) return diff > 0;
  }
  return false;
}

// ---------------- en overlay entries (keyed by zh string) ----------------
const EN_ENTRIES = '"工坊身份冲突":"Workshop identity conflict","以下已安装 Mod 的工坊身份无法确定归属 — 已禁用相关自动操作，请手动核对。":"The workshop identity of these installed mods cannot be determined — automatic actions are disabled; please verify manually.","无法验证工坊身份 — 请检查库":"Cannot verify workshop identity — please check the library","身份冲突 — 已禁用操作":"Identity conflict — actions disabled","工坊身份冲突 — 无法确定对应 Mod，请手动核对":"Workshop identity conflict — the correct mod cannot be determined, please verify manually","版本信息有变化但无法自动比较 — 请手动确认":"Metadata changed but not auto-comparable — please verify manually",';

// ---------------- 1. DirectModBtn ----------------
const BTN_FN = 'function DirectModBtn({ mod, detail = false }) {';

const OUTDATED_LINE = 'const isOutdated = isInstalled && (rec.version !== (mod.version || "1.0") || (mod.updatedAt && rec.updatedAt !== mod.updatedAt));';
const OUTDATED_REPL = 'const idConflict = !!(rec && rec.identityConflict);\n  const isOutdated = isInstalled && !idConflict && newerWorkshopVersion(rec, mod);\n  const metaDrift = isInstalled && !idConflict && !isOutdated && (rec.version !== (mod.version || "1.0") || (!!mod.updatedAt && rec.updatedAt !== mod.updatedAt));';

// the direct install/update button becomes explicitly disabled on conflict
const DIRECT_DISABLED = '"data-service": "direct",\n        disabled: busy,';
const DIRECT_DISABLED_REPL = '"data-service": "direct",\n        disabled: busy || idConflict,\n        title: idConflict ? t2("工坊身份冲突 — 无法确定对应 Mod，请手动核对", "Xung đột định danh workshop — không xác định được đúng mod, hãy kiểm tra thủ công") : void 0,';

// inline notes after the direct button: explicit conflict reason (disabled
// actionable state) and a separate muted metadata-only note that never looks
// like an actionable update badge
const BTN_END = ': t2("一键下载安装", "Tải & Cài")\n        ]\n      }),';
const BTN_END_REPL = ': t2("一键下载安装", "Tải & Cài")\n        ]\n      }),\n      idConflict && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "ws-id-conflict-note", role: "note", style: { display: "inline-flex", alignItems: "center", gap: "4px", padding: "3px 7px", borderRadius: "6px", fontSize: "11px", fontWeight: 600, background: "rgba(214,72,72,0.16)", border: "1px solid rgba(214,72,72,0.5)", color: "#ffb4b4" }, children: t2("身份冲突 — 已禁用操作", "Xung đột định danh — đã khóa thao tác") }),\n      metaDrift && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "ws-meta-note", role: "note", style: { display: "inline-flex", alignItems: "center", gap: "4px", padding: "3px 7px", borderRadius: "6px", fontSize: "11px", fontWeight: 500, background: "rgba(255,255,255,0.05)", border: "1px solid rgba(255,255,255,0.14)", color: "rgba(235,226,208,0.66)" }, children: t2("版本信息有变化但无法自动比较 — 请手动确认", "Thông tin phiên bản khác nhưng không so sánh tự động được — hãy kiểm tra thủ công") }),';

// ---------------- 2. false update counts ----------------
// browse-list outdated count: strict numeric compare only, conflicts excluded
const COUNT_LINE = 'if (rec.version !== (mod.version || "1.0") || (!!mod.updatedAt && rec.updatedAt !== mod.updatedAt)) n++;';
const COUNT_REPL = 'if (newerWorkshopVersion(rec, mod)) n++;';

// auto-update scan: never auto-update on a date-only or non-numeric difference
const AUTO_FILTER = 'const newer = rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt);\n        return newer && (!!m.gbModUrl || (_hasNx && !!m.nexusModId));';
const AUTO_FILTER_REPL = 'return newerWorkshopVersion(rec, m) && (!!m.gbModUrl || (_hasNx && !!m.nexusModId));';

// manual nexus warning scan: same strict comparison
const NX_FILTER = 'return !!rec && !!m.nexusModId && !m.gbModUrl && (rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt));';
const NX_FILTER_REPL = 'return !!rec && !!m.nexusModId && !m.gbModUrl && newerWorkshopVersion(rec, m);';

// ---------------- 3. Workshop identity banner ----------------
const WS_FN = 'function Workshop({ ';

const BANNER_COMPONENT = `function WorkshopIdentityBanner$ember({ installed }) {
  const t2 = useT();
  const [issues, setIssues] = reactExports.useState(null);
  reactExports.useEffect(() => {
    let dead = false;
    (async () => {
      try {
        const v = await window.__TAURI__.core.invoke("ipc", { channel: "silver:workshop-identity", args: [{}] });
        const val = v && typeof v === "object" && "value" in v ? v.value : v;
        const list = val && Array.isArray(val.issues) ? val.issues : null;
        // failure sentinel false: invalid payload or any issue without a real id
        const bad = !list || list.some((it) => !it || it.id == null || String(it.id) === "");
        if (!dead) setIssues(bad ? false : list);
      } catch {
        if (!dead) setIssues(false);
      }
    })();
    return () => { dead = true; };
  }, []);
  if (issues === false) {
    return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "ws-identity-banner", role: "alert", style: { margin: "0 0 10px", padding: "10px 12px", borderRadius: "10px", background: "rgba(214,72,72,0.12)", border: "1px solid rgba(214,72,72,0.45)", color: "#ffd7d7", fontSize: "12px", lineHeight: 1.5 }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: t2("工坊身份冲突", "Xung đột định danh workshop") }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("p", { style: { margin: "4px 0 0", opacity: 0.9 }, children: t2("无法验证工坊身份 — 请检查库", "Không thể xác minh định danh workshop — hãy kiểm tra thư viện") })
    ] });
  }
  if (!issues || !issues.length) return null;
  // scoped through the installed map: an issue matters here only when the
  // conflicted id or folder name is actually installed locally
  const scoped = issues.filter((it) => {
    if (!it || it.id == null) return false;
    if (installed && installed[String(it.id)]) return true;
    const nm = String(it.name || "").toLowerCase();
    return !!nm && !!installed && Object.values(installed).some((r) => r && String(r.modName || "").toLowerCase() === nm);
  });
  if (!scoped.length) return null;
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "ws-identity-banner", role: "alert", style: { margin: "0 0 10px", padding: "10px 12px", borderRadius: "10px", background: "rgba(214,72,72,0.12)", border: "1px solid rgba(214,72,72,0.45)", color: "#ffd7d7", fontSize: "12px", lineHeight: 1.5 }, children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: t2("工坊身份冲突", "Xung đột định danh workshop") }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("p", { style: { margin: "4px 0 6px", opacity: 0.9 }, children: t2("以下已安装 Mod 的工坊身份无法确定归属 — 已禁用相关自动操作，请手动核对。", "Không xác định được đúng định danh workshop của các mod đã cài sau — các thao tác tự động đã bị khóa, hãy kiểm tra thủ công.") }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("ul", { style: { margin: 0, paddingInlineStart: "18px" }, children: scoped.map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs("li", { children: [
      "#" + String(it.id) + " · " + String(it.name || "?"),
      it.reason ? /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { opacity: 0.75 }, children: " — " + String(it.reason) }) : null
    ] }, String(it.id))) })
  ] });
}

function Workshop({ `;

// banner renders inside the workshop fragment right before the mod list
const LIST_START = 'list.length ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-grid"';
const LIST_START_REPL = '/* @__PURE__ */ jsxRuntimeExports.jsx(WorkshopIdentityBanner$ember, { installed }),\n    list.length ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-grid"';

export function identityUI(source) {
  // en overlay first — chains off the shell() injection, anchor stays intact
  let out = onceEol(source, 'globalThis.__SP_EN={', 'globalThis.__SP_EN={' + EN_ENTRIES);
  // strict-version helper, hoisted module-scope
  out = onceEol(out, BTN_FN, newerWorkshopVersion.toString() + '\n' + BTN_FN);
  // DirectModBtn: conflict-aware outdated state + disabled reason + meta note
  out = onceEol(out, OUTDATED_LINE, OUTDATED_REPL + `
  if (idConflict) return jsxRuntimeExports.jsx("span", {
    className: "ws-id-conflict-note", role: "note",
    title: t2("工坊身份冲突 — 无法确定对应 Mod，请手动核对", "Xung đột định danh workshop — không xác định được đúng mod, hãy kiểm tra thủ công"),
    children: t2("身份冲突 — 已禁用操作", "Xung đột định danh — đã khóa thao tác")
  });`);
  out = onceEol(out, DIRECT_DISABLED, DIRECT_DISABLED_REPL);
  out = onceEol(out, BTN_END, BTN_END_REPL);
  // no false update counts anywhere
  out = onceEol(out, COUNT_LINE, COUNT_REPL);
  out = onceEol(out, AUTO_FILTER, AUTO_FILTER_REPL);
  out = onceEol(out, NX_FILTER, NX_FILTER_REPL);
  // banner component + render before the list
  out = onceEol(out, WS_FN, BANNER_COMPONENT);
  out = onceEol(out, LIST_START, LIST_START_REPL);
  return out;
}
