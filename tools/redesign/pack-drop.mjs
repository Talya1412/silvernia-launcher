import { onceEol } from './anchors.mjs';

// Runs inside the Silver renderer. Never infer an import path from File.name,
// text/uri-list, a webtab message, or the browser's nonstandard File.path.
const runtime = String.raw`
function spPackText(vi, en, zh) {
  const lang = useStore.getState().lang;
  return lang === "zh" ? zh : lang === "en" ? en : vi;
}
function spPackReady() {
  const sp = useStore.getState(), shell = useStore$1.getState(), fusion = useFusion.getState();
  if (!fusion.silver || fusion.switching || !sp.status || sp.dialog || shell.dialog) return false;
  if (sp.busy || shell.busy || sp.applyingFilter || sp.savingSettings || sp.status.running) {
    sp.showToast("info", spPackText("Đóng game và đợi tác vụ hiện tại hoàn tất.", "Close the game and wait for the current task to finish.", "请关闭游戏并等待当前任务完成。"));
    return false;
  }
  return true;
}
async function spPackAction({ path, id }) {
  if (!spPackReady()) return;
  const download = !path;
  const filter = !download && (/\.sppatch$/i.test(path) || /^(reshade-filters|滤镜包)/i.test(path.split(/[\\/]/).pop()));
  const text = spPackText;
  const target = path || (id === "quality-rtx50" ? "RTX 50" : text("RTX 20–40 và GPU khác", "RTX 20–40 & other GPUs", "RTX 20–40 及其他显卡"));
  const kind = filter ? text("Bộ lọc", "Filter pack", "滤镜包") : text("Gói đồ họa GPU", "GPU quality pack", "显卡画质包");
  const action = download ? text("Tải gói", "Download pack", "下载画质包") : text("Nhập gói", "Import pack", "导入包");
  const answer = await useStore.getState().ask({
    tone: "question", title: "Silver Palace · " + kind,
    body: jsxRuntimeExports.jsx("span", { className: "sp-pack-confirm", children: target + "\n\n" + (download
      ? text("Tải và cài gói đồ họa này?", "Download and install this quality pack?", "下载并安装此画质包？")
      : text("Gói này có thể thay thế tệp hiện tại. Chỉ nhập từ nguồn đáng tin cậy.", "This pack may replace existing files. Only import from a trusted source.", "此包可能覆盖现有文件。请仅导入可信来源的文件。")) }),
    confirm: action, cancel: text("Hủy", "Cancel", "取消")
  });
  if (answer !== "confirm" || !spPackReady()) return;
  const result = await run(action + "…", () => download ? window.silver.downloadModule(id)
    : filter ? window.silver.filterImportPack(path) : window.silver.importModule(path));
  if (!result) return;
  if (filter) useStore.getState().setFilterStatus(result);
  useStore.getState().showToast("ok", kind + " · " + text("Đã cài đặt", "Installed", "已安装"));
  // Catalog revalidation is best effort, especially for offline file imports.
  if (filter) await Promise.allSettled([refreshFilters(true), checkFilters$1()]);
  else await Promise.allSettled([checkModules$1()]);
}
function spPackRequest(request) {
  void spPackAction(request).catch(() => {
    useStore.getState().showToast("info", spPackText("Không thể cài gói.", "Could not install the pack.", "无法安装此包。"));
  });
}
function spPackListen() {
  const view = window.__TAURI__?.webview?.getCurrentWebview();
  if (view?.label !== "main") return;
  const valid = path => typeof path === "string" && /^(?:[a-z]:[\\/]|\\\\|\/)/i.test(path) && /\.(sppack|sppatch)$/i.test(path);
  // app/bridge.js onDragDropEvent maps the native File objects to paths.
  // Capture before page-specific React preset/mod/background drop handlers.
  const capture = event => {
    if (!useFusion.getState().silver) return;
    const path = Array.from(event.dataTransfer?.files || [], file => window.silver.pathForFile(file)).find(valid);
    if (!path) return;
    event.preventDefault();
    event.stopPropagation();
    spPackRequest({ path });
  };
  window.addEventListener("drop", capture, true);
  let active = true;
  const overlay = view.listen("silver-pack-drop", event => {
    if (active && valid(event.payload)) spPackRequest({ path: event.payload });
  });
  return () => {
    active = false;
    window.removeEventListener("drop", capture, true);
    void overlay.then(off => off());
  };
}
`;

export function packDrop(source) {
  const app = 'function App() {\n  useGameServices();';
  let out = onceEol(source, app, runtime + 'function App() {\n  reactExports.useEffect(spPackListen, []);\n  useGameServices();');
  const aside = '/* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: "gold", children: status.gpuPack.active === "rtx50"';
  out = onceEol(out, aside, `!status.gpuPack.active ? jsxRuntimeExports.jsx(Pill$1, { tone: "warn", children: spPackText("Chưa tải gói", "No quality pack", "未下载画质包") }) : ${aside}`);
  const grid = '/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "gpu-pack-grid", children: ["rtx50", "rtx2040"].map((tier) => {';
  out = onceEol(out, grid, `jsxRuntimeExports.jsx("p", { className: "sp-pack-hint", children: spPackText(
            "Kéo thả tệp .sppack hoặc .sppatch vào cửa sổ Silver Palace để nhập.",
            "Drop a .sppack or .sppatch file anywhere in Silver Palace to import it.",
            "将 .sppack 或 .sppatch 文件拖入白银之城窗口即可导入。") }),
          ${grid}
            const installed = status.gpuPack.packs.some(pack => pack.tier === tier);
            const recommended = (status.gpuPack.detected === "rtx50" ? "rtx50" : "rtx2040") === tier;`);
  const badge = 'active2 ? /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: "ok", children: t2("使用中", "Đang dùng") })';
  out = onceEol(out, badge, `!installed ? jsxRuntimeExports.jsx(Pill$1, { tone: recommended ? "warn" : "idle", children: recommended
                  ? spPackText("Đề xuất", "Recommended", "本机推荐")
                  : spPackText("Chưa tải", "Not downloaded", "未下载") }) : ${badge}`);
  const button = '/* @__PURE__ */ jsxRuntimeExports.jsx("div", { children: /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: locked || active2, onClick: () => void pickTier(tier),';
  return onceEol(out, button, `!installed ? jsxRuntimeExports.jsx("div", { className: "sp-pack-download", children:
                jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: recommended ? "gold" : "obsidian",
                  disabled: !!busy2 || status.running, onClick: () => spPackRequest({ id: modId }),
                  children: [jsxRuntimeExports.jsx(Download, { size: 13 }), " ", spPackText("Tải gói", "Download pack", "下载画质包")]
                }) }) : ${button}`);
}
