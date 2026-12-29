import { onceEol } from './anchors.mjs';

// 1.7.7 Workshop public links. Never forward catalog URLs, webview location,
// signed links, or another catalog's synthetic IDs to a browser.
function modulusPage(mod) {
  const home = "https://modulus.top/mods/";
  if (mod === undefined) return home;
  if (!mod) return null;
  if ((mod.catalogSource ?? "modulus") !== "modulus" ||
      mod.gameId !== "silver-palace" || !Number.isSafeInteger(mod.id) || mod.id <= 0) return null;
  return home + "?mod=" + mod.id;
}

function ModulusButton({ mod }) {
  const lang = useStore((s) => s.lang);
  const url = modulusPage(mod);
  if (!url) return null;
  const label = mod
    ? lang === "zh" ? "在 MODULUS 查看" : lang === "vi" ? "Xem trên MODULUS" : "View on MODULUS"
    : lang === "zh" ? "登录 MODULUS" : lang === "vi" ? "Đăng nhập MODULUS" : "Sign in to MODULUS";
  return jsxRuntimeExports.jsx("button", {
    type: "button", className: "modulus-access", title: label,
    onClick: (e) => {
      e.stopPropagation();
      openInAppSite("modulus", url);
    },
    children: label
  });
}

// Preserve Silver's download manager without mounting WorkshopAccess's
// native account dialog or starting its account checks.
function SilverWorkshopWeb({ children, root }) {
  const [manager, setManager] = reactExports.useState(false);
  const game = "silver-palace";
  return jsxRuntimeExports.jsxs(Access.Provider, {
    value: { game, root, manage: () => setManager(true) },
    children: [
      manager && jsxRuntimeExports.jsx(DownloadManager, { game, root, close: () => setManager(false) }),
      children
    ]
  });
}

function ModulusAccount() {
  const ctx = reactExports.useContext(Access);
  return jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
    ctx && jsxRuntimeExports.jsx(DownloadButton, { game: ctx.game, onClick: ctx.manage }),
    jsxRuntimeExports.jsx(ModulusButton, {})
  ] });
}

function ModulusBar({ landing, goTo }) {
  const lang = useStore((s) => s.lang);
  const text = (zh, vi, en) => lang === "zh" ? zh : lang === "vi" ? vi : en;
  const home = modulusPage();
  // The system browser has a separate session. Only reopen the public
  // landing page requested by the user, never a redirect from the website.
  const id = Number(/^https:\/\/modulus\.top\/mods\/\?mod=([1-9]\d{0,15})$/.exec(landing)?.[1]);
  const page = Number.isSafeInteger(id) ? home + "?mod=" + id : home;
  return jsxRuntimeExports.jsxs("div", { className: "sp-web-bar modulus-bar", children: [
    jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access", onClick: () => openSilverWorkshop(page === home ? "all" : id),
      children: text("返回工坊", "Về kho mod", "Back to Workshop")
    }),
    jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access", onClick: () => goTo(home), children: "modulus.top"
    }),
    jsxRuntimeExports.jsx("span", { children: text(
      "仅在官网登录。此标签页仅供浏览。下载请在浏览器中单独登录，权限由网站决定。不会自动安装。",
      "Chỉ đăng nhập trên trang chính thức. Thẻ này chỉ để xem. Để tải, đăng nhập riêng trong trình duyệt. Quyền tải do trang web quyết định. Không tự cài đặt.",
      "Sign in only on the official site. This tab is for browsing. To download, sign in separately in your browser. Site permissions apply. No automatic install."
    ) }),
    jsxRuntimeExports.jsx("button", {
      type: "button", className: "modulus-access", title: page, onClick: () => spOpenUrl(page),
      children: page === home
        ? text("在浏览器中打开工坊", "Mở kho mod trong trình duyệt", "Open Workshop in browser")
        : text("在浏览器中打开原作品", "Mở mod ban đầu trong trình duyệt", "Open original mod in browser")
    })
  ] });
}

export function modulusAccess(source) {
  let out = source;
  function replace(a, b) { out = onceEol(out, a, b); }
  const helpers = [modulusPage, ModulusButton, SilverWorkshopWeb, ModulusAccount, ModulusBar].join('\n');
  replace('const SP_WEB_SITES = {', `${helpers}
const SP_WEB_SITES = {
  modulus: { title: "MODULUS", homeUrl: modulusPage(), quick: [], more: [] },`);
  replace('urls: { sptools: SP_WEB_SITES.sptools.homeUrl,', 'urls: { modulus: modulusPage(), sptools: SP_WEB_SITES.sptools.homeUrl,');
  replace('const isWeb = page === "sptools" || page === "wikivn";',
    'const isWeb = page === "modulus" || page === "sptools" || page === "wikivn";');
  // Unmount on exit instead of keeping an authenticated page hidden.
  const pane = '(visited.wikivn || page === "wikivn") &&';
  replace(pane, `page === "modulus" && jsxRuntimeExports.jsx(SilverWebPane, { site: "modulus", active: true }, "modulus"),
    ${pane}`);
  const bar = `/* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
        className: "sp-web-bar",`;
  replace(bar, `site === "modulus" ? jsxRuntimeExports.jsx(ModulusBar, { landing: reqUrl, goTo }) : ${bar}`);
  replace(`partition: "persist:silvernia-web",
            allowpopups: "true",`, `partition: site === "modulus" ? "modulus" : "persist:silvernia-web",
            allowpopups: site === "modulus" ? void 0 : "true",`);
  replace('jsxRuntimeExports.jsx(WorkshopAccess, { silver: true, root, disabled: disabled || running2,',
    'jsxRuntimeExports.jsx(SilverWorkshopWeb, { root,');
  replace(`jsxRuntimeExports.jsx(AccountButton, {}),
      feed?.state`, `jsxRuntimeExports.jsx(ModulusAccount, {}),
      feed?.state`);
  replace('type: "button", onClick: () => open2(), children: [', `type: "button",
                onClick: () => modulusPage(mod) ? spOpenUrl(modulusPage(mod)) : open2(), children: [`);
  const detail = '\n              (mod.gbModUrl || mod.nexusModId) && /* @__PURE__ */ jsxRuntimeExports.jsx(DirectModBtn, { mod, detail: true }),';
  replace(detail, `\n              jsxRuntimeExports.jsx(ModulusButton, { mod }),${detail}`);
  const card = 'jsxRuntimeExports.jsx(DirectModBtn, { mod, detail }),';
  replace(card, `${card}
    jsxRuntimeExports.jsx(ModulusButton, { mod }),`);
  replace('!detail && !isInstalled && !sources2.length && !(mod.gbModUrl || mod.nexusModId)',
    '!modulusPage(mod) && !detail && !isInstalled && !sources2.length && !(mod.gbModUrl || mod.nexusModId)');
  return out;
}
