# -*- coding: utf-8 -*-
"""Clipboard via main-process IPC (renderer permissions stay denied) and click-to-copy game paths."""

PRELOAD_SNIPPET = 'clipboardWrite:e=>s("silver:clipboard-write",e),'

MAIN_HANDLERS = (
    'n("silver:clipboard-write",async o=>{const v=g.z.string().min(1).max(8192).parse(o);'
    'return m.clipboard.writeText(v),{ok:!0}});'
)

COPY_HELPERS = r'''async function copyText(text) {
  try {
    const r = await window.silver?.clipboardWrite?.(text);
    if (r?.ok) return true;
  } catch {
  }
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
  }
  try {
    const el = document.createElement("textarea");
    el.value = text;
    el.style.position = "fixed";
    el.style.opacity = "0";
    document.body.appendChild(el);
    el.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(el);
    return ok;
  } catch {
    return false;
  }
}
async function spCopy(text, okMsg) {
  const ok = await copyText(text);
  const lang = useStore.getState().lang;
  useStore.getState().showToast(ok ? "ok" : "warn", ok ? okMsg : globalThis.__SP_TR(lang, "无法复制。", "Không sao chép được."), 2400);
  return ok;
}
function SpPathCopy({ path, className, empty }) {
  const t2 = useT();
  const [done, setDone] = reactExports.useState(false);
  const timer = reactExports.useRef();
  reactExports.useEffect(() => () => clearTimeout(timer.current), []);
  if (!path) return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className, children: /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: empty }) });
  const copy = async () => {
    if (!await spCopy(path, t2("已复制路径", "Đã sao chép đường dẫn"))) return;
    setDone(true);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setDone(false), 1200);
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `${className} sp-copy-path`, "data-ugc": true, title: `${path}\n${t2("点击复制", "Nhấp để sao chép")}`, "aria-label": `${t2("复制路径", "Sao chép đường dẫn")}: ${path}`, onClick: () => void copy(), children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: path }),
    /* @__PURE__ */ jsxRuntimeExports.jsx(done ? Check : Copy, { size: 12, className: done ? "sp-copy-ico is-done" : "sp-copy-ico", "aria-hidden": true })
  ] });
}
'''

OLD_PATH = '/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "h-path", title: status.game?.exe, children: /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: status.game?.exe ?? t2("尚未选择游戏", "Chưa chọn game") }) }),'
NEW_PATH = '/* @__PURE__ */ jsxRuntimeExports.jsx(SpPathCopy, { path: status.game?.exe, className: "h-path", empty: t2("尚未选择游戏", "Chưa chọn game") }),'
OLD_LAUNCHER = '/* @__PURE__ */ jsxRuntimeExports.jsx("span", { title: status.launcher?.exe, children: status.launcher?.exe ?? t2("未匹配，请选择 Launcher.exe", "Chọn tệp Launcher.exe") })'
NEW_LAUNCHER = 'status.launcher?.exe ? /* @__PURE__ */ jsxRuntimeExports.jsx(SpPathCopy, { path: status.launcher.exe, className: "sp-launcher-path" }) : /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: t2("未匹配，请选择 Launcher.exe", "Chọn tệp Launcher.exe") })'


def apply_preload(pre: str) -> str:
    if 'clipboardWrite:' in pre:
        return pre
    anc = 'securityStatus:'
    assert anc in pre, "clipboard preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if 'silver:clipboard-write' in cjs:
        return cjs
    anc = 'n("silver:security-status",'
    assert anc in cjs, "clipboard main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function spCopy(' not in js:
        start = js.index('async function copyText(text) {')
        end = js.index('function shortDate(str) {', start)
        js = js[:start] + COPY_HELPERS.replace("\n", nl) + js[end:]
    for old, new in ((OLD_PATH, NEW_PATH), (OLD_LAUNCHER, NEW_LAUNCHER)):
        if new not in js:
            assert js.count(old) == 1, f"clipboard path anchor not found: {old[:60]}"
            js = js.replace(old, new, 1)
    return js
