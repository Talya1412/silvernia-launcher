// tiny authored mock fixture — minimal fragments carrying the exact transform anchors.
// fidelity to the packed bundle is enforced at prepare-assets time (exact-once guards).
export const navEntries = "{ page: \"home\", zh: \"开始游戏\", en: \"Chơi\"";
export const navAbout = "{ page: \"about\", zh: \"关于\", en: \"Giới thiệu\"";
export const spEn = "globalThis.__SP_EN={";
export const shellBlock = "    return /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"silver-view sp-shell\", children: /* @__PURE__ */ jsxRuntimeExports.jsx(\"nav\", { className: `sidebar nav ${collapsed ? \"is-collapsed\" : \"\"}`, \"aria-label\": t2(\"主导航\", \"Điều hướng chính\"), children: /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"nav-scroll\", children: [\n      /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"nav-group\", children: [\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"nav-cap-row\", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"span\", { className: \"nav-cap\", children: t2(\"导航\", \"DANH MỤC\") }),\n          toggle\n        ] }),\n        withIcons(PRIMARY_NAV).map(item22)\n      ] }),\n      /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"nav-group\", children: [\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"nav-sep\", \"aria-hidden\": \"true\", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"span\", { className: \"nav-cap\", children: t2(\"系统\", \"HỆ THỐNG\") }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"i\", { className: \"nav-sep-line\" })\n        ] }),\n        withIcons(SYSTEM_NAV).map(item22)\n      ] })\n    ] }) }) });";
export const homeKick = "    /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"h-kick\", children: [\n      /* @__PURE__ */ jsxRuntimeExports.jsx(\"i\", { className: \"h-kick-dot\", \"aria-hidden\": \"true\" }),\n      /* @__PURE__ */ jsxRuntimeExports.jsxs(\"span\", { children: [\n        \"SILVER PALACE · \",\n        t2(\"画面工具箱\", \"Công cụ đồ họa\")\n      ] })\n    ] }),\n    /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"h-en\", children: \"THE SILVER PALACE · RESHADE DLSS5\" }),\n    /* @__PURE__ */ jsxRuntimeExports.jsx(OrnLine, { className: \"h-orn\" }),\n    /* @__PURE__ */ jsxRuntimeExports.jsx(\"p\", { className: \"h-intro\", children: t2(\"ReShade DLSS5 画质增强 · 滤镜暗房\", \"ReShade DLSS5 · Bộ lọc màu\") }),\n";
export const homeLeft = "className: \"home-left\"";
export const homeRight = "className: \"home-right\"";
export const filterRow = "children: name2 }, i)) })\n            ] }),\n            /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"sp-facets\"";
export const diagRows = "shown.map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: `sp-ar-row is-${it.status}`, children: [\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-main\", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"strong\", { children: pick(it.title) }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(\"span\", { children: pick(it.detail) })\n        ] }),\n        /* @__PURE__ */ jsxRuntimeExports.jsxs(\"div\", { className: \"sp-ar-actions\", children: [\n          it.fixable && !it.fixed && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: \"sm\", variant: \"gold\", disabled: busy, onClick: () => void repair({ only: [it.id] }), children: lang === \"zh\" ? \"修复\" : lang === \"vi\" ? \"Sửa\" : \"Fix\" }),\n          /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, {\n            tone: it.status === \"ok\" || it.status === \"fixed\" ? \"ok\" : it.status === \"error\" ? \"warn\" : \"info\",\n            children: it.status === \"fixed\" ? t2(\"已修复\", \"Đã sửa\") : it.status === \"ok\" ? \"OK\" : it.status === \"error\" ? t2(\"错误\", \"Lỗi\") : t2(\"提醒\", \"Lưu ý\")\n          })\n        ] })\n      ] }, it.id)),";
export const aboutExclusion = "isSilver && page !== \"games\" && page !== \"about\" ?";
export const silverPagesHead = "const silverPages = {";
export const silverPagesTail = "update: SilverUpdatePage\n};";
export const aboutFn = "function AboutPage() {\n  const t2 = useT$1();\n  return /* @__PURE__ */ jsxRuntimeExports.jsx(\"div\", { className: \"page\", children: /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel, { title: t2(\"关于\", \"Giới thiệu\"), children: [\n    /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn, { onClick: () => void 0, children: [\"link\"] })\n  ] }) });\n}\n";
export const aboutFnEnd = "const art = (name2)";
export const modGrid = "mod-grid";
export const vfxBoot = "raf = requestAnimationFrame(tick);\n      window.__spSetVfx = (on) => { enabled = !!on; try { localStorage.setItem(\"sp_vfx\", enabled ? \"on\" : \"off\"); } catch {} syncBtn(); };";
export const pageEffect = "  }, [isWeb, page, visited]);\n  if (!isWeb && !silverPages[page]) return null;";
export const workspaceHead = "function Workspace({ storageKey }) {";
export const tabsTail = "    { id: \"2\", label: t2(\"Mod 启动与设置\", \"Trình nạp mod\"), icon: /* @__PURE__ */ jsxRuntimeExports.jsx(SlidersHorizontal, { size: 14 }) }\n  ];";
export const tabBranch = " : tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [";
export const disabledLine = "const disabled = !!useStore((s) => s.busy) || !root;";
export const playAnchor = "variant: \"gold\", disabled: disabled || running2, onClick: () => void launchWithMods2()";
export const queueBanner = "/* @__PURE__ */ jsxRuntimeExports.jsx(ModQueueBanner, { onApplied: () => void change({ action: \"list\" }) }),";
export const hbTitle = 'className: `h-title ${lang !== "zh" ? "is-en" : ""}`, children: t2("白银之城", "Silver Palace")';
export const lpLabel = 'children: status.running ? t2("游戏运行中", "Game đang chạy") : t2("启动白银之城", "Chơi Silver Palace")';
export const tbFn = 'function TitleBar() {';
export const tbSub = 'children: "SILVER PALACE · MFG 6×"';
export const toastLine = 'jsxRuntimeExports.jsx("div", { className: "sp-toast", children: toast.text })';
export const mainJsx = 'jsxRuntimeExports.jsx(Component, {})';
export const vfxBootEnd = `    };
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot, { once: true })`;
export const liveState = 'const setLiveWallpaper = useStore((s) => s.setLiveWallpaper);';
export const toggleOpen = `/* @__PURE__ */ jsxRuntimeExports.jsxs(
      "button",
      {
        type: "button",
        role: "switch",
        "aria-checked": liveWallpaper2`;
export const framePageFn = 'function FramePage$1() {';
export const tienIchRow = `jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "Tiện ích"`;
export const pakFn = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {';
export const pakRowClose = '        mod.name + ":" + (mod.note ?? "")\n      ) }),';
export const wsStageStart = 'className: "wd-stage", children: gallery.length ?';
export const wsStageEnd = '}, item.url)) })\n          ] })\n        ] }) : /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-missing", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(ImageOff, { size: 36 }),\n          t2("暂无预览图", "Chưa có ảnh")\n        ] }) })';
export const wsSortState = 'const [popular, sort] = reactExports.useState(false);';
export const wsFilter = '(!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all")';
export const wsDeps = '[entries, onlyUpdates, badges, target, query, popular]';
export const wsReset = 'reactExports.useEffect(() => { setVisibleCount(24); }, [sourceFilter, target, query, onlyUpdates, popular]);';
export const wsSeg = 'onClick: () => sort(!!i), children: label }, i)) })';
export const sparkHandler = `window.addEventListener("pointermove", (ev) => {
        const dx = ev.clientX - mx, dy = ev.clientY - my;`;
export const workshopFiltered = `const filtered = onlyUpdates || sourceFilter !== "all" || target !== "all" || !!query.trim();
  const clear = () => {
    setOnlyUpdates(false);
    setSourceFilter("all");
    filter("all");
    search("");
  };`;
export const burstHandler = `window.addEventListener("pointerdown", (ev) => {
        if (!enabled || reduce()) return;
        const cta = ev.target.closest("button");`;
export const sceneryFn = `function Scenery$1() {
  const animated = useStore((s) => s.liveWallpaper);
  const page = useStore((s) => s.page);`;
export const homePageFn = `function HomePage$1() {
  const status = useStore((s) => s.status);`;
