import { onceEol } from './anchors.mjs';
// Section B renderer — ViPreferences$ember panel injected into the FramePage
// viCfg section, before the Tiện ích row. Five projected ViTools booleans,
// strict expected/changes save through silver:vi-preferences[-save].
// Exact-once guarded; anchor drift throws.


const FP_ANCHOR = 'function FramePage$1() {';

// component definition — hoisted function declaration at module top level.
const COMPONENT = `function ViPreferences$ember({ viRemote, locked }) {
  const t2 = useT();
  const FIELDS = [
    ["autoCheck", t2("启动时自动检查更新", "Tự kiểm tra cập nhật khi mở")],
    ["clickThrough", t2("叠加层点击穿透", "Click xuyên qua overlay")],
    ["showSource", t2("显示英文原文", "Hiện văn bản gốc (EN)")],
    ["history", t2("显示历史记录", "Hiện lịch sử")],
    ["bold", t2("加粗叠加层字体", "Chữ đậm overlay")]
  ];
  const [prefs, setPrefs] = reactExports.useState(null);
  const [snapshot, setSnapshot] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [err, setErr] = reactExports.useState(null);
  const [notice, setNotice] = reactExports.useState(null);
  const ipc = async (channel, payload) => {
    const v = await window.__TAURI__.core.invoke("ipc", { channel, args: [payload ?? {}] });
    const val = v && typeof v === "object" && "value" in v ? v.value : v;
    const e = v && v.ok === false ? v.error : val && val.error ? val.error : null;
    if (e) throw new Error(typeof e === "string" ? e : e.message || String(e));
    return val;
  };
  // raw core errors are English technical strings — map the known ones to
  // localized friendly copy and fall back to a generic localized message.
  const friendly = (raw) => {
    const m = String(raw || "");
    const t = (zh, vi) => t2(zh, vi);
    if (/changed externally/.test(m)) return t("设置被其他程序修改 — 请重新加载后重试。", "Tùy chọn vừa bị đổi bên ngoài — hãy tải lại rồi thử lại.");
    if (/reparse/.test(m)) return t("配置路径不安全，已拒绝访问。", "Đường dẫn cấu hình không an toàn — đã từ chối truy cập.");
    if (/invalid JSON|not an object|không hợp lệ/.test(m)) return t("ViTools 配置文件无效 — 未做任何更改。", "Tệp cấu hình ViTools không hợp lệ — chưa thay đổi gì.");
    if (/unreadable|write failed/.test(m)) return t("无法读写 ViTools 配置 — 请先关闭 ViTools。", "Không đọc/ghi được cấu hình ViTools — hãy đóng ViTools trước.");
    if (/game.*running|đang chạy/i.test(m)) return t("游戏运行中无法修改。", "Không thể đổi khi game đang chạy.");
    return t("无法保存 ViTools 偏好设置。", "Không lưu được tùy chọn ViTools.");
  };
  const genRef = reactExports.useRef(0);
  const load = async () => {
    const gen = ++genRef.current;
    setBusy(true);
    setErr(null);
    try {
      const val = await ipc("silver:vi-preferences");
      if (gen !== genRef.current) return;
      const p = val && val.preferences && typeof val.preferences === "object" ? val.preferences : {};
      setPrefs(p);
      setSnapshot(p);
      setNotice(null);
    } catch (e2) {
      if (gen !== genRef.current) return;
      setErr(friendly(e2.message || String(e2)));
    } finally {
      if (gen === genRef.current) setBusy(false);
    }
  };
  reactExports.useEffect(() => {
    void load();
    return () => { genRef.current += 1; };
  }, []);
  const dirty = prefs && snapshot && FIELDS.some(([k]) => typeof prefs[k] === "boolean" && prefs[k] !== snapshot[k]);
  const save = async () => {
    if (!prefs || !snapshot || busy || locked) return;
    const changes = {};
    for (const [k] of FIELDS) {
      if (typeof prefs[k] === "boolean" && prefs[k] !== snapshot[k]) changes[k] = prefs[k];
    }
    if (!Object.keys(changes).length) return;
    setBusy(true);
    setErr(null);
    try {
      const val = await ipc("silver:vi-preferences-save", { expected: snapshot, changes });
      const p = val && val.preferences && typeof val.preferences === "object" ? val.preferences : {};
      setPrefs(p);
      setSnapshot(p);
      setNotice(t2("已保存 — 重启 ViTools 后生效。", "Đã lưu — khởi động lại ViTools để áp dụng."));
    } catch (e2) {
      setErr(friendly(e2.message || String(e2)));
    } finally {
      setBusy(false);
    }
  };
  const ver = viRemote && viRemote.app && viRemote.app.version ? viRemote.app.version : null;
  const notes = viRemote && viRemote.app && viRemote.app.notes ? viRemote.app.notes : null;
  return jsxRuntimeExports.jsxs("div", { className: "vi-prefs-ember", children: [
    jsxRuntimeExports.jsxs("div", { className: "vi-prefs-head", children: [
      jsxRuntimeExports.jsx("b", { children: t2("ViTools 偏好设置", "Tùy chọn ViTools") }),
      ver ? jsxRuntimeExports.jsx("span", { className: "tag", title: notes || void 0, children: "app " + ver }) : null
    ] }),
    jsxRuntimeExports.jsx("p", { className: "vi-prefs-note", children: t2("保存前请先关闭 ViTools；更改后重启 ViTools 生效。语音与标记请在下方「工具」中打开应用操作。", "Hãy đóng ViTools trước khi lưu; khởi động lại ViTools sau khi đổi. Mở ứng dụng trong mục Tiện ích bên dưới cho giọng đọc & đánh dấu.") }),
    prefs === null && !err ? jsxRuntimeExports.jsx("p", { className: "vi-prefs-note", children: busy ? t2("读取中…", "Đang đọc…") : "…" }) : null,
    prefs ? jsxRuntimeExports.jsx("div", { className: "vi-prefs-grid", children: FIELDS.map(([k, label]) =>
      jsxRuntimeExports.jsxs("label", { className: "vi-prefs-item", children: [
        jsxRuntimeExports.jsx("input", {
          type: "checkbox",
          checked: prefs[k] === true,
          disabled: busy || locked || typeof prefs[k] !== "boolean",
          onChange: (e) => setPrefs((p) => ({ ...p, [k]: e.target.checked }))
        }),
        jsxRuntimeExports.jsx("span", { children: label })
      ] }, k)
    ) }) : null,
    err ? jsxRuntimeExports.jsx("p", { className: "vi-prefs-err", role: "alert", children: err }) : null,
    notice ? jsxRuntimeExports.jsx("p", { className: "vi-prefs-ok", role: "status", children: notice }) : null,
    jsxRuntimeExports.jsxs("div", { className: "vi-prefs-actions", children: [
      jsxRuntimeExports.jsx(Btn$1, { size: "sm", disabled: busy || locked || !dirty, onClick: () => void save(), children: busy ? t2("保存中…", "Đang lưu…") : t2("保存", "Lưu") }),
      jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: busy || locked, onClick: () => void load(), children: t2("重新加载", "Tải lại") })
    ] })
  ] });
}

function FramePage$1() {`;

const ROW_ANCHOR = 'jsxRuntimeExports.jsx(\n                Row$1,\n                {\n                  title: "Tiện ích"';
const ROW_REPL = 'jsxRuntimeExports.jsx(ViPreferences$ember, { viRemote, locked: locked || viCfgBusy }),\n              jsxRuntimeExports.jsx(\n                Row$1,\n                {\n                  title: "Tiện ích"';

export function viToolsUi(source) {
  let out = onceEol(source, FP_ANCHOR, COMPONENT);
  out = onceEol(out, ROW_ANCHOR, ROW_REPL);
  return out;
}
