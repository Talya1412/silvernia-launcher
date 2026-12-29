import { onceEol } from './anchors.mjs';
// preview.5 — manual, consent-bound rollback panel for verified workshop updates.
// The backend channel is silver:restore-mod. This transform deliberately scans
// only when the user presses the button; no effect runs on mount.

const EN_ENTRIES = '"工坊更新回滚":"Workshop update rollback","只恢复已验证、未启用、未修改且完全离线的 Mod。备份或当前文件有改动时会拒绝操作。":"Only verified, disabled, unmodified and fully offline mods can be restored. Changed backups or current files are refused.","扫描可恢复备份":"Scan restorable backups","正在扫描…":"Scanning…","正在恢复…":"Restoring…","恢复":"Restore","尚未扫描。":"Not scanned yet.","没有找到工坊更新备份。":"No workshop update backups found.","扫描失败":"Scan failed","恢复失败":"Restore failed","已恢复":"Restored","无法恢复":"Cannot restore","当前":"Current","回滚到":"Roll back to","原因":"Reason","请先在 Mod 工具中扫描，确认后再恢复。恢复授权只可使用一次。":"Scan in Mod Tools first, then confirm. Restore consent is single-use.",';

const HELPERS = `async function invokeRestoreMod$sp(args) {
  const v = await window.__TAURI__.core.invoke("ipc", { channel: "silver:restore-mod", args: [args] });
  return v && typeof v === "object" && "value" in v ? v.value : v;
}

function RestoreModPanel$sp({ ask, disabled, change }) {
  const t2 = useT();
  const [view, setView] = reactExports.useState({ phase: "idle", rows: [], message: "" });
  const busy = view.phase === "scanning" || view.phase === "restoring";
  const scan = async () => {
    setView((v) => ({ ...v, phase: "scanning", message: "" }));
    try {
      const val = await invokeRestoreMod$sp({ action: "list" });
      if (val && val.ok && Array.isArray(val.backups)) {
        setView({ phase: "ready", rows: val.backups, message: "" });
      } else {
        setView({ phase: "error", rows: [], message: t2("扫描失败", "Quét thất bại") });
      }
    } catch {
      setView({ phase: "error", rows: [], message: t2("扫描失败", "Quét thất bại") });
    }
  };
  const restore = async (row) => {
    if (!row || !row.consent || busy || disabled) return;
    if (await ask({ tone: "warn", title: t2("工坊更新回滚", "Khôi phục bản mod trước"),
      body: row.modName + " · " + (row.currentVersion || "?") + " → " + (row.restoreVersion || "?"),
      confirm: t2("恢复", "Khôi phục"), cancel: t2("取消", "Hủy") }) !== "confirm") return;
    setView((v) => ({ ...v, phase: "restoring", message: "" }));
    try {
      const val = await invokeRestoreMod$sp({ action: "restore", backup: row.backup, consent: row.consent });
      if (val && val.ok && val.restored) {
        setView((v) => ({ ...v, phase: "ready", message: t2("已恢复", "Đã khôi phục") + " · " + String(val.modName || row.modName || row.modId) }));
        await change({ action: "list" });
        await scan();
      } else {
        setView((v) => ({ ...v, phase: "ready", message: t2("恢复失败", "Khôi phục thất bại") }));
      }
    } catch {
      setView((v) => ({ ...v, phase: "ready", message: t2("恢复失败", "Khôi phục thất bại") }));
    }
  };
  const rows = Array.isArray(view.rows) ? view.rows : [];
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { className: "sp-restore-mod-panel", "aria-labelledby": "sp-restore-mod-title", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-restore-mod-head", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { id: "sp-restore-mod-title", children: t2("工坊更新回滚", "Khôi phục bản cập nhật workshop") }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("p", { children: t2("只恢复已验证、未启用、未修改且完全离线的 Mod。备份或当前文件有改动时会拒绝操作。", "Chỉ khôi phục mod đã xác minh, đang tắt, không bị sửa và hoàn toàn ngoại tuyến. Thao tác bị từ chối nếu bản sao lưu hoặc tệp hiện tại thay đổi.") })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-restore-scan", disabled: busy, onClick: scan, children: view.phase === "scanning" ? t2("正在扫描…", "Đang quét…") : t2("扫描可恢复备份", "Quét bản sao lưu có thể khôi phục") })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "sp-restore-mod-hint", children: t2("请先在 Mod 工具中扫描，确认后再恢复。恢复授权只可使用一次。", "Hãy quét trong Công cụ Mod trước, xác nhận rồi mới khôi phục. Quyền khôi phục chỉ dùng được một lần.") }),
    view.message ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-restore-mod-message", role: "status", children: view.message }) : null,
    view.phase === "idle" ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-restore-mod-empty", children: t2("尚未扫描。", "Chưa quét.") }) : null,
    view.phase === "ready" && rows.length === 0 ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-restore-mod-empty", children: t2("没有找到工坊更新备份。", "Không tìm thấy bản sao lưu cập nhật workshop.") }) : null,
    rows.length ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-restore-mod-list", children: rows.map((row) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: row.restorable ? "sp-restore-mod-row" : "sp-restore-mod-row is-blocked", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-restore-mod-meta", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: String(row.modName || "Mod #" + row.modId) }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [
          t2("当前", "Hiện tại") + " " + String(row.currentVersion || "?") + " · " + t2("回滚到", "Khôi phục về") + " " + String(row.restoreVersion || "?")
        ] })
      ] }),
      row.restorable ? /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-restore-do", disabled: busy || disabled, onClick: () => restore(row), children: view.phase === "restoring" ? t2("正在恢复…", "Đang khôi phục…") : t2("恢复", "Khôi phục") }) : /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { className: "sp-restore-reason", children: [
        t2("无法恢复", "Không thể khôi phục"),
        row.reason ? /* @__PURE__ */ jsxRuntimeExports.jsx("small", { children: t2("原因", "Lý do") + ": " + String(row.reason) }) : null
      ] })
    ] }, String(row.backup || row.modId))) }) : null
  ] });
}

`;

export function restoreModPanel(source) {
  let out = onceEol(source, 'globalThis.__SP_EN={', 'globalThis.__SP_EN={' + EN_ENTRIES);
  const declaration = 'function SpModTools$ember(';
  out = onceEol(out, declaration, HELPERS + declaration);
  const anchor = '    jx.jsx(SpReview$ember, { root, disabled, running, change }, root),';
  return onceEol(out, anchor, anchor + `
    jx.jsx(RestoreModPanel$sp, { ask, change, disabled: disabled || running || inRound || queued || corrupt || spfBusy || bisectBusy }, "restore-" + root),`);
}
