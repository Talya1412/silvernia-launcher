import { modTools } from './mod-tools.mjs';
import { polish } from './polish.mjs';
import { viToolsUi } from './vitools-ui.mjs';
import { notebook } from './notebook.mjs';
import { workshop } from './workshop.mjs';

// Silvernia 2.0 redesign — renderer transforms (REDESIGN_SPEC.md section 0).
// Exact-anchor surgery on the packed renderer bundle, same pattern as
// tools/status-chips-i18n.mjs: every anchor must match exactly once,
// otherwise the bundle drifted and the build must stop.
// Composition: redesign(source) = pages(home(shell(source))).

export function once(s, a, b) {
  if (s.split(a).length !== 2) throw Error('Renderer anchor drift: ' + a.slice(0, 80));
  return s.replace(a, () => b);
}

// the packed bundle uses CRLF — anchors are authored with \n and adapted
function eolOf(s) {
  return s.includes('\r\n') ? '\r\n' : '\n';
}
function adapt(s, anchor) {
  const eol = eolOf(s);
  const lf = anchor.replace(/\r\n/g, '\n');
  return eol === '\n' ? lf : lf.replace(/\n/g, eol);
}
function onceE(s, a, b) {
  return once(s, adapt(s, a), adapt(s, b));
}

function present(s, a) {
  if (!s.includes(a)) throw Error('Renderer anchor drift: ' + a.slice(0, 80));
}

// ---------------- shell: sidebar nav groups ----------------
// Spec 3: (no caption) home, mods — ĐỒ HỌA/画面/Graphics: frame, filters,
// presets — CÔNG CỤ/工具/Tools: keys, sptools, wikivn — HỆ THỐNG/系统/System:
// diag, restore, update — pinned at the bottom: about + the collapse toggle.
const SHELL_ORIGINAL = `    return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "silver-view sp-shell", children: /* @__PURE__ */ jsxRuntimeExports.jsx("nav", { className: \`sidebar nav \${collapsed ? "is-collapsed" : ""}\`, "aria-label": t2("主导航", "Điều hướng chính"), children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-scroll", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-cap-row", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-cap", children: t2("导航", "DANH MỤC") }),
          toggle
        ] }),
        withIcons(PRIMARY_NAV).map(item22)
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-sep", "aria-hidden": "true", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-cap", children: t2("系统", "HỆ THỐNG") }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("i", { className: "nav-sep-line" })
        ] }),
        withIcons(SYSTEM_NAV).map(item22)
      ] })
    ] }) }) });`;

function navSep(zh, vi) {
  return `/* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-sep", "aria-hidden": "true", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-cap", children: t2("${zh}", "${vi}") }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("i", { className: "nav-sep-line" })
        ] }),`;
}

const SHELL_REPLACEMENT = `    return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "silver-view sp-shell", children: /* @__PURE__ */ jsxRuntimeExports.jsx("nav", { className: \`sidebar nav \${collapsed ? "is-collapsed" : ""}\`, "aria-label": t2("主导航", "Điều hướng chính"), children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-scroll", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "nav-group", children:
        withIcons(["home", "mods"].map((id) => NAV.find((nv) => nv.page === id))).map(item22)
      }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        ${navSep('画质', 'ĐỒ HỌA')}
        withIcons(["frame", "filters", "presets"].map((id) => NAV.find((nv) => nv.page === id))).map(item22)
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        ${navSep('工具', 'CÔNG CỤ')}
        withIcons(["keys", "sptools", "wikivn"].map((id) => NAV.find((nv) => nv.page === id))).map(item22)
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        ${navSep('系统', 'HỆ THỐNG')}
        withIcons(["diag", "restore", "update"].map((id) => NAV.find((nv) => nv.page === id))).map(item22)
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group nav-bottom", children: [
        withIcons(NAV.filter((nv) => nv.page === "about")).map(item22),
        toggle
      ] })
    ] }) }) });`;

export function shell(source) {
  // NAV table drives every group; it must still carry exactly the spec's ids.
  present(source, '{ page: "home", zh: "开始游戏", en: "Chơi"');
  present(source, '{ page: "about", zh: "关于", en: "Giới thiệu"');
  // en overlay is keyed by the zh argument of t2: 画质->GRAPHICS and
  // 系统->SYSTEM already exist, 工具 does not — inject it exactly once.
  let out = onceE(source, 'globalThis.__SP_EN={', 'globalThis.__SP_EN={"二分排查进行中 — 打开工具页":"Bisect in progress — open the tools tab","当前状态不允许变更。":"Changes are not allowed in the current state.","至少需要启用两个受管 Mod 才能二分。":"At least two enabled managed mods are required to bisect.","启用清单与排查不一致":"Enable list does not match the bisect","只恢复开始前的快照；不会应用任何新清单。":"Only the snapshot from before the start is restored; no new list is applied.","恢复快照":"Restore snapshot","存档的排查会话无法读取，已保留原样。确认放弃后才能重新开始。":"The stored bisect session is unreadable and was left untouched. Confirm discarding it before starting over.","放弃存档会话":"Discard stored session","会话属于另一个 Mod 库或游戏目录。请切回原来的库后再继续；此处不会做任何更改。":"This session belongs to another mod library or game folder. Switch back to the original library to continue — nothing will be changed here.","当前启用清单与排查轮不一致。只能确认恢复快照，不能继续作答。":"The current enable list does not match the bisect round. Only a confirmed snapshot restore is possible; answering is blocked.","本轮启用：":"Enabled this round: ","通过逐半开关已启用的 Mod，定位导致崩溃的那一个。每轮结束后请在游戏里复现，然后回来回答。":"Toggle halves of the enabled mods round by round to find the one causing the crash. After each round, test in the game, then come back and answer.","筛选条件":"Filters","工具":"TOOLS","SPF 管理":"SPF management","崩溃二分排查":"Crash bisect","开始二分排查":"Start bisect","停止二分排查？":"Stop the bisect?","停止并恢复":"Stop and restore","不再崩溃":"No longer crashes","仍然崩溃":"Still crashes","关闭 SPF":"Disable SPF","启用 SPF":"Enable SPF","移除 SPF":"Remove SPF","移除 SPF？":"Remove SPF?","移除":"Remove","安装 SPF（.asi / .zip）":"Install SPF (.asi / .zip)","将卸载 SPF.asi 并清理数据文件，你的 spf.ini 配置会保留。":"This removes SPF.asi and cleans data files; your spf.ini settings are kept.","将恢复开始前的启用清单。":"The enable list from before the start will be restored.","已安装":"Installed","未安装":"Not installed","外部安装（只读）":"Externally installed (read-only)","嫌疑 Mod：":"Suspect mod: ","关闭嫌疑 Mod":"Disable suspect mod","原始启用清单已恢复。":"Original enable list restored.","恢复并清除":"Restore and clear","清除结果":"Clear result","排查会话已过期":"Bisect session is stale","会话与当前 Mod 库不匹配，需要确认恢复。":"Session no longer matches the current mod library; confirm restore.","Mod 库已变化。恢复快照并清除会话？":"The mod library changed. Restore the snapshot and clear the session?","无法确定单一 Mod —— 可能存在组合冲突，也不一定与 Mod 无关。":"No single mod could be isolated — an interaction is possible, and mods are not necessarily unrelated.","当前没有已启用的受管 Mod。":"No managed mods are currently enabled.","游戏运行中，变更暂不可用。":"Changes are unavailable while the game is running.","需要已选择游戏目录且游戏未运行。":"Requires a selected game folder with the game not running.","请启动游戏尝试复现崩溃，然后回答：":"Launch the game, try to reproduce the crash, then answer:","验证轮：仅剩一个嫌疑。":"Verification round: one suspect remains.","第 ":"Round "," 轮：已启用 ":": enabled "," 个候选 Mod。":" of candidate mods.","Mod 启动与设置":"Mod launch & settings","7 天内更新":"Updated in 7 days","重试图片":"Retry image","重试加载图片":"Retry loading image","Mod 笔记本":"Mod notebook","搜索名称 / 标签 / 备注":"Search name / tags / notes","状态过滤":"Status filter","全部":"All","没有受管 Mod。":"No managed mods.","没有匹配的 Mod。":"No matching mods.","加载更多（剩余 ":"Load more (","笔记存储不可用：":"Notes storage unavailable: ","标签（逗号分隔，最多 8 个）":"Tags (comma separated, max 8)","快捷键备注（最多 160 字）":"Hotkey notes (max 160 chars)","标签与快捷键":"Tags & hotkeys","检测到外部 Mod 文件夹：":"External mod folders detected: ","可能与 MODULUS 等外部工具共用，冲突并非必然，但请留意重复加载。":"They may be shared with external tools such as MODULUS — not necessarily a conflict, but watch for duplicate loading.","搜索笔记":"Search notes","Mod 标签":"Mod tags","启动时自动检查更新":"Check for updates on start","叠加层点击穿透":"Overlay click-through","显示英文原文":"Show original English text","显示历史记录":"Show history","加粗叠加层字体":"Bold overlay font","ViTools 偏好设置":"ViTools preferences","保存前请先关闭 ViTools；更改后重启 ViTools 生效。语音与标记请在下方「工具」中打开应用操作。":"Close ViTools before saving; restart ViTools afterwards. Open the app from the Tools row below for voice and markers.","读取中…":"Loading…","已保存 — 重启 ViTools 后生效。":"Saved — restart ViTools to apply.","保存中…":"Saving…","保存":"Save","重新加载":"Reload","动画":"Motion","动画强度":"Motion level","完整":"Full","减弱":"Reduced","关闭":"Off",');
  return onceE(out, SHELL_ORIGINAL, SHELL_REPLACEMENT);
}

// ---------------- home: brand cleanup ----------------
// Spec 4: remove the kicker, the "THE SILVER PALACE · RESHADE DLSS5" line,
// the ornament and the intro sentence; title + one row of status tags stay.
const HOME_KICK = `    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "h-kick", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("i", { className: "h-kick-dot", "aria-hidden": "true" }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [
        "SILVER PALACE · ",
        t2("画面工具箱", "Công cụ đồ họa")
      ] })
    ] }),
`;
const HOME_EN_ORN_INTRO = `    /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "h-en", children: "THE SILVER PALACE · RESHADE DLSS5" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx(OrnLine, { className: "h-orn" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "h-intro", children: t2("ReShade DLSS5 画质增强 · 滤镜暗房", "ReShade DLSS5 · Bộ lọc màu") }),
`;

export function home(source) {
  let out = onceE(source, HOME_KICK, '');
  out = onceE(out, HOME_EN_ORN_INTRO, '');
  // the layout columns the CSS sizes must still exist
  present(out, 'className: "home-left"');
  present(out, 'className: "home-right"');
  return out;
}

// ---------------- pages: real structural transforms ----------------
// Spec 5 mods tab: filter facets hide behind a "Bộ lọc" disclosure button
// whose expanded state persists in the workspace prefs blob.
const FILTER_ROW_END = "children: name2 }, i)) })\n            ] }),\n            /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"sp-facets\"";
const FILTER_ROW_REPLACEMENT = "children: name2 }, i)) }),\n              jsxRuntimeExports.jsx(Btn$1, { size: \"sm\", \"aria-expanded\": !!prefs.facetsOpen, onClick: () => save({ facetsOpen: !prefs.facetsOpen }), children: t2(\"筛选条件\", \"Bộ lọc\") + \" (\" + Object.values(selectedTags).filter(Boolean).length + \")\" })\n            ] }),\n            prefs.facetsOpen && /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"sp-facets\"";

// Spec 5 diagnostics: ok rows collapse into a native <details>; everything
// else keeps rendering exactly where it did. The row renderer is extracted
// into the renderItem parameter of an IIFE so keys/behavior are unchanged.
const DIAG_ROWS = "shown.map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: `sp-ar-row is-${it.status}`, children: [\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-main\", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"strong\", { children: pick(it.title) }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"span\", { children: pick(it.detail) })\n        ] }),\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-actions\", children: [\n          it.fixable && !it.fixed && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: \"sm\", variant: \"gold\", disabled: busy, onClick: () => void repair({ only: [it.id] }), children: lang === \"zh\" ? \"修复\" : lang === \"vi\" ? \"Sửa\" : \"Fix\" }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, {\n            tone: it.status === \"ok\" || it.status === \"fixed\" ? \"ok\" : it.status === \"error\" ? \"warn\" : \"info\",\n            children: it.status === \"fixed\" ? t2(\"已修复\", \"Đã sửa\") : it.status === \"ok\" ? \"OK\" : it.status === \"error\" ? t2(\"错误\", \"Lỗi\") : t2(\"提醒\", \"Lưu ý\")\n          })\n        ] })\n      ] }, it.id)),";
const DIAG_ROWS_REPLACEMENT = "((renderItem) => [\n      shown.filter((it) => it.status !== \"ok\").map(renderItem),\n      shown.some((it) => it.status === \"ok\") && jsxRuntimeExports.jsxs(\"details\", { className: \"ember-ok\", children: [\n        jsxRuntimeExports.jsx(\"summary\", { children: shown.filter((it) => it.status === \"ok\").length + \" OK\" }),\n        shown.filter((it) => it.status === \"ok\").map(renderItem)\n      ] }),\n    ])((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: `sp-ar-row is-${it.status}`, children: [\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-main\", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"strong\", { children: pick(it.title) }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"span\", { children: pick(it.detail) })\n        ] }),\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-actions\", children: [\n          it.fixable && !it.fixed && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: \"sm\", variant: \"gold\", disabled: busy, onClick: () => void repair({ only: [it.id] }), children: lang === \"zh\" ? \"修复\" : lang === \"vi\" ? \"Sửa\" : \"Fix\" }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, {\n            tone: it.status === \"ok\" || it.status === \"fixed\" ? \"ok\" : it.status === \"error\" ? \"warn\" : \"info\",\n            children: it.status === \"fixed\" ? t2(\"已修复\", \"Đã sửa\") : it.status === \"ok\" ? \"OK\" : it.status === \"error\" ? t2(\"错误\", \"Lỗi\") : t2(\"提醒\", \"Lưu ý\")\n          })\n        ] })\n      ] }, it.id)),";

// Spec 5 about: the legacy AboutPage renders through the Azur <main> path even
// in silver mode (light panel over the ember wallpaper). Route about through
// SilverContent instead and give it a silver component reusing the exact same
// copy and links, with Panel$1/Btn$1 in place of the Azur widgets.
const ABOUT_EXCLUSION = 'isSilver && page !== "games" && page !== "about" ?';
const SILVER_PAGES_TAIL = 'update: SilverUpdatePage\n};';

// SilverAboutPage is derived from the already-transformed AboutPage at build
// time, so the footer version (rewritten by upgradeFooterVersion in the same
// pipeline) and the copy always track upstream instead of freezing a version.
const ABOUT_FN_START = 'function AboutPage() {';
const ABOUT_FN_END = 'const art = (name2)';

export function silverAboutFrom(source) {
  if (source.split(ABOUT_FN_START).length !== 2 || source.split(ABOUT_FN_END).length !== 2) {
    throw Error('Renderer anchor drift: AboutPage');
  }
  const start = source.indexOf(ABOUT_FN_START);
  const end = source.indexOf(ABOUT_FN_END);
  if (end < start) throw Error('Renderer anchor drift: AboutPage');
  return source
    .slice(start, end)
    .replace('function AboutPage() {', 'function SilverAboutPage$ember() {')
    .replace(/jsxRuntimeExports\.jsxs\(Panel,/g, 'jsxRuntimeExports.jsxs(Panel$1,')
    .replace(/jsxRuntimeExports\.jsx\(Panel,/g, 'jsxRuntimeExports.jsx(Panel$1,')
    .replace(/jsxRuntimeExports\.jsxs\(Btn,/g, 'jsxRuntimeExports.jsxs(Btn$1,')
    .replace(/jsxRuntimeExports\.jsx\(Btn,/g, 'jsxRuntimeExports.jsx(Btn$1,');
}

export function pages(source) {
  // mods workspace filter disclosure
  let out = onceE(source, FILTER_ROW_END, FILTER_ROW_REPLACEMENT);
  // diagnostics ok-group collapse
  out = onceE(out, DIAG_ROWS, DIAG_ROWS_REPLACEMENT);
  // about routing + registration + component
  present(out, ABOUT_EXCLUSION);
  out = onceE(out, ABOUT_EXCLUSION, 'isSilver && page !== "games" ?');
  out = onceE(out, SILVER_PAGES_TAIL, 'update: SilverUpdatePage,\n  about: SilverAboutPage$ember\n};');
  out = onceE(out, 'const silverPages = {', silverAboutFrom(out) + '\nconst silverPages = {');
  // drift validation for the shapes the CSS depends on
  present(out, 'mod-grid');
  return out;
}

// ---------------- vfx: run the ember canvas only on Home ----------------
// Section 2: the boot self-schedule is replaced by a reconcile loop keyed off
// the ember-page event (dispatched by SilverContent on every page change),
// visibility and reduced-motion. Off Home the canvas is hidden and the RAF
// loop fully stops instead of burning no-op frames.
const VFX_BOOT = 'raf = requestAnimationFrame(tick);\n      window.__spSetVfx = (on) => { enabled = !!on; try { localStorage.setItem("sp_vfx", enabled ? "on" : "off"); } catch {} syncBtn(); };';
const VFX_RECONCILE = 'const reconcile = () => { const active = enabled && !reduce() && !document.hidden && !!document.querySelector(".home-screen"); if (active && !raf) raf = requestAnimationFrame(tick); if (!active && raf) { cancelAnimationFrame(raf); raf = 0; ctx.clearRect(0, 0, w, h); } cv.hidden = !active; };\n      window.addEventListener("ember-page", reconcile);\n      document.addEventListener("visibilitychange", reconcile);\n      matchMedia("(prefers-reduced-motion: reduce)").addEventListener("change", reconcile);\n      reconcile();\n      window.__spSetVfx = (on) => { enabled = !!on; try { localStorage.setItem("sp_vfx", enabled ? "on" : "off"); } catch {} syncBtn(); reconcile(); };';
const PAGE_EFFECT_ANCHOR = '  }, [isWeb, page, visited]);\n  if (!isWeb && !silverPages[page]) return null;';
const PAGE_EFFECT_REPLACEMENT = '  }, [isWeb, page, visited]);\n  reactExports.useEffect(() => { window.dispatchEvent(new Event("ember-page")); }, [page]);\n  if (!isWeb && !silverPages[page]) return null;';

export function vfx(source) {
  let out = onceE(source, VFX_BOOT, VFX_RECONCILE);
  out = onceE(out, PAGE_EFFECT_ANCHOR, PAGE_EFFECT_REPLACEMENT);
  // cold-start correctness without timers: when Home mounts (and when it
  // unmounts) the page event re-fires so reconcile sees the real DOM.
  out = onceE(out, 'function HomePage$1() {', 'function HomePage$1() {\n  const homeReady = useStore(s=>!!s.status);\n  reactExports.useEffect(()=>{window.dispatchEvent(new Event("ember-page"));return ()=>window.dispatchEvent(new Event("ember-page"));},[homeReady]);');
  return out;
}

export function redesign(source) {
  return polish(viToolsUi(notebook(workshop(modTools(pages(home(shell(vfx(source)))))))));
}
