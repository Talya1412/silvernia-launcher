# -*- coding: utf-8 -*-
"""1-Click GitHub Star corner button + Liquid Glass Thank-You Popup.

- Places a single sleek Star icon button in the TitleBar top-right corner.
- Checks real starred state on mount via DPAPI-encrypted github-token.txt (if saved)
  OR the user's sanctioned local `gh` CLI session (never scrapes/steals credentials).
- When the user explicitly clicks the Star icon:
  - Stars Talya1412/silvernia-launcher immediately via PAT or `gh api -X PUT user/starred/...`.
  - Falls back to opening the GitHub repo page if unauthenticated.
  - Fills the star gleaming liquid gold with a sparkle burst and opens a Thank-You popup!
"""

PRELOAD_SNIPPET = (
    'ghStarStatus:()=>s("silver:gh-star-status"),'
    'ghStarRepo:()=>s("silver:gh-star-repo"),'
)

MAIN_HANDLERS = r'''
const _ghStarRepo = "Talya1412/silvernia-launcher";
const _ghStarStateFile = () => B.join(m.app.getPath("userData"), "silvernia-star.json");
const _ghTokenFile = () => B.join(m.app.getPath("userData"), "github-token.txt");
const _ghHasGhAuth = () => {
  try {
    const { execFileSync } = require("node:child_process");
    execFileSync("gh", ["auth", "status"], { windowsHide: true, timeout: 4000, stdio: "ignore" });
    return true;
  } catch { return false; }
};
const _ghStarGet = async () => {
  const local = await _arReadJsonSafe(_ghStarStateFile()).catch(() => null);
  const pat = await _secEncRead(_ghTokenFile()).catch(() => "");
  if (pat) {
    try {
      const r = await fetch(`https://api.github.com/user/starred/${_ghStarRepo}`, {
        headers: { "Authorization": `Bearer ${pat}`, "Accept": "application/vnd.github+json", "User-Agent": `SilverniaLauncher/${m.app.getVersion()}` }
      });
      if (r.status === 204) return { starred: true, method: "pat", canDirect: true };
      if (r.status === 404) return { starred: false, method: "pat", canDirect: true };
    } catch {}
  }
  if (_ghHasGhAuth()) {
    try {
      const { execFileSync } = require("node:child_process");
      execFileSync("gh", ["api", `user/starred/${_ghStarRepo}`], { windowsHide: true, timeout: 5000, stdio: "ignore" });
      return { starred: true, method: "gh", canDirect: true };
    } catch (err) {
      const st = err?.status;
      return { starred: false, method: "gh", canDirect: true, status: st || 404 };
    }
  }
  return { starred: !!local?.starred, method: "browser", canDirect: false };
};
n("silver:gh-star-status", async () => await _ghStarGet());
n("silver:gh-star-repo", async () => {
  const pat = await _secEncRead(_ghTokenFile()).catch(() => "");
  if (pat) {
    try {
      const r = await fetch(`https://api.github.com/user/starred/${_ghStarRepo}`, {
        method: "PUT",
        headers: { "Authorization": `Bearer ${pat}`, "Accept": "application/vnd.github+json", "Content-Length": "0", "User-Agent": `SilverniaLauncher/${m.app.getVersion()}` }
      });
      if (r.status === 204 || r.status === 304) {
        await w.writeFile(_ghStarStateFile(), JSON.stringify({ starred: true, at: new Date().toISOString(), method: "pat" }), "utf8").catch(() => {});
        return { ok: true, starred: true, method: "pat" };
      }
    } catch {}
  }
  if (_ghHasGhAuth()) {
    try {
      const { execFileSync } = require("node:child_process");
      execFileSync("gh", ["api", "-X", "PUT", `user/starred/${_ghStarRepo}`], { windowsHide: true, timeout: 8000, stdio: "ignore" });
      await w.writeFile(_ghStarStateFile(), JSON.stringify({ starred: true, at: new Date().toISOString(), method: "gh" }), "utf8").catch(() => {});
      return { ok: true, starred: true, method: "gh" };
    } catch {}
  }
  try { await m.shell.openExternal(`https://github.com/${_ghStarRepo}`); } catch {}
  await w.writeFile(_ghStarStateFile(), JSON.stringify({ starred: false, openedAt: new Date().toISOString(), method: "browser" }), "utf8").catch(() => {});
  return { ok: true, starred: false, method: "browser", opened: true };
});
'''

STAR_COMPONENT = r'''
function SpGitHubStarBtn() {
  const lang = useStore$1((s) => s.lang);
  const [starred, setStarred] = reactExports.useState(false);
  const [busy, setBusy] = reactExports.useState(false);
  const [burst, setBurst] = reactExports.useState(false);
  const [modal, setModal] = reactExports.useState(null);

  reactExports.useEffect(() => {
    window.silver?.ghStarStatus?.().then((r) => {
      if (r?.ok && r.value?.starred) setStarred(true);
    }).catch(() => {});
  }, []);

  reactExports.useEffect(() => {
    if (!modal) return;
    const onKey = (e) => { if (e.key === "Escape") setModal(null); };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [modal]);

  const onClick = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const r = await window.silver?.ghStarRepo?.();
      if (r?.ok && r.value) {
        if (r.value.starred) {
          setStarred(true);
          setBurst(true);
          setTimeout(() => setBurst(false), 750);
          setModal({ direct: true, method: r.value.method });
        } else {
          setModal({ direct: false, method: r.value.method });
        }
      }
    } finally {
      setBusy(false);
    }
  };

  const tip = starred
    ? (lang === "zh" ? "已在 GitHub 点亮星标" : lang === "vi" ? "Đã tặng sao trên GitHub" : "Starred on GitHub")
    : (lang === "zh" ? "一键给 Silvernia Launcher 点星" : lang === "vi" ? "Tặng sao GitHub cho Silvernia Launcher" : "Star Silvernia Launcher on GitHub");

  return /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, {
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
        type: "button",
        className: `sp-star-btn ${starred ? "is-starred" : ""} ${burst ? "is-burst" : ""}`,
        title: tip,
        "aria-label": tip,
        disabled: busy,
        onClick: () => void onClick(),
        children: /* @__PURE__ */ jsxRuntimeExports.jsx(Star, { size: 13, fill: starred ? "currentColor" : "none" })
      }),
      modal && /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
        className: "sp-star-backdrop",
        role: "dialog",
        "aria-modal": "true",
        onClick: () => setModal(null),
        children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
          className: "sp-star-modal",
          onClick: (e) => e.stopPropagation(),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-star-hero", children: /* @__PURE__ */ jsxRuntimeExports.jsx(Star, { size: 30, fill: "currentColor" }) }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: modal.direct
              ? (lang === "zh" ? "感谢你的星标支持！" : lang === "vi" ? "Cảm ơn bạn rất nhiều!" : "Thank you for the Star!")
              : (lang === "zh" ? "已打开 GitHub 页面" : lang === "vi" ? "Đã mở trang GitHub" : "GitHub Page Opened") }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("p", { children: modal.direct
              ? (lang === "zh"
                  ? "已为你直接给 Talya1412/silvernia-launcher 点亮 GitHub 星标。你的支持让项目变得更好！"
                  : lang === "vi"
                    ? "Đã tặng sao ngay lập tức cho Talya1412/silvernia-launcher trên GitHub. Cảm ơn bạn đã ủng hộ dự án!"
                    : "Starred Talya1412/silvernia-launcher on GitHub! Your support keeps this project going.")
              : (lang === "zh"
                  ? "尚未检测到本机 GitHub 登录，已为你打开仓库页面。点击右上角 Star 即可支持我们！"
                  : lang === "vi"
                    ? "Chưa thấy đăng nhập GitHub trên máy nên mình đã mở trang repo. Nhấn nút Star ở góc phải để ủng hộ nhé!"
                    : "No local GitHub login was found, so we opened the repository. Click Star in the top-right corner to support us!") }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-star-actions", children:
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-star-ok",
                onClick: () => setModal(null),
                children: lang === "zh" ? "太好了" : lang === "vi" ? "Đóng" : "Done"
              })
            })
          ]
        })
      })
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'ghStarRepo:' in pre:
        return pre
    anc = 'agentBridgeStatus:'
    assert anc in pre, "github_star preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if 'silver:gh-star-repo' in cjs:
        return cjs
    anc = 'n("silver:security-status",'
    assert anc in cjs, "github_star main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function SpGitHubStarBtn(' not in js:
        anc = 'function TitleBar() {'
        assert anc in js, "github_star TitleBar anchor not found"
        js = js.replace(anc, STAR_COMPONENT.replace("\n", nl) + anc, 1)
    if 'SpGitHubStarBtn, {}' not in js:
        tb_idx = js.find('function TitleBar() {')
        sw_anc = '/* @__PURE__ */ jsxRuntimeExports.jsx(SpLangSwitcher, {}),'
        si = js.find(sw_anc, tb_idx)
        assert si > tb_idx, "github_star SpLangSwitcher anchor not found"
        js = js[:si] + '/* @__PURE__ */ jsxRuntimeExports.jsx(SpGitHubStarBtn, {}),' + nl + '      ' + js[si:]
    return js
