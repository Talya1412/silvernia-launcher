import { onceEol } from './anchors.mjs';
// Section A — polish pass: VI game title, toast accessibility/placement,
// motion system (full/reduced/off with a home-screen selector), launch sweep.
// Every edit is exact-once guarded; anchor drift throws.


// ---- VI game title in HomeBrand hero (h1.h-title anchor is unique; the
// workshop h2 uses different surroundings and must NOT change) ----
const HB_ANCHOR = 'className: `h-title ${lang !== "zh" ? "is-en" : ""}`, children: t2("白银之城", "Silver Palace")';
const HB_REPL = 'className: `h-title ${lang !== "zh" ? "is-en" : ""}`, children: lang === "vi" ? "Bạch Ngân Chi Thành" : t2("白银之城", "Silver Palace")';

// ---- LaunchPlate button label (running state preserved) ----
const LP_ANCHOR = 'children: status.running ? t2("游戏运行中", "Game đang chạy") : t2("启动白银之城", "Chơi Silver Palace")';
const LP_REPL = 'children: status.running ? t2("游戏运行中", "Game đang chạy") : lang === "vi" ? "Chơi Bạch Ngân Chi Thành" : t2("启动白银之城", "Chơi Silver Palace")';

// ---- TitleBar brand sub — brandLang is not otherwise in scope ----
const TB_FN = 'function TitleBar() {';
const TB_FN_REPL = 'function TitleBar() {\n  const brandLang = useStore((s) => s.lang);';
const TB_SUB = 'children: "SILVER PALACE · MFG 6×"';
const TB_SUB_REPL = 'children: brandLang === "vi" ? "Bạch Ngân Chi Thành · MFG 6×" : "SILVER PALACE · MFG 6×"';

// ---- toast accessibility ----
const TOAST_ANCHOR = 'jsxRuntimeExports.jsx("div", { className: "sp-toast", children: toast.text })';
const TOAST_REPL = 'jsxRuntimeExports.jsx("div", { className: "sp-toast", role: "status", "aria-live": "polite", children: toast.text })';

// ---- keyed page for entry motion ----
const MAIN_ANCHOR = 'jsxRuntimeExports.jsx(Component, {})';
const MAIN_REPL = 'jsxRuntimeExports.jsx(Component, {}, page)';

// ---- motion boot: set dataset before first render + expose setter ----
// injected at the end of the vfx script block — the module evaluates long
// before the React root render, satisfying the before-first-render requirement.
const VFX_BOOT_ANCHOR = '    };' + '\n' + '    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot, { once: true })';
const MOTION_BOOT = `    };
    // motion mode boot — runs before the React root render. System
     // reduced-motion always wins at the CSS level regardless of this value.
     globalThis.__spMotion = (() => {
       const KEY = "silvernia.motion.v1";
       const read = () => { try { const v = localStorage.getItem(KEY); return v === "reduced" || v === "off" ? v : "full"; } catch { return "full"; } };
       const apply = (m) => { document.documentElement.dataset.motion = m; };
       apply(read());
       const set = (m) => {
         const v = m === "reduced" || m === "off" ? m : "full";
         try { localStorage.setItem(KEY, v); } catch {}
         apply(v);
         window.dispatchEvent(new Event("ember-page"));
       };
       return { read, set };
     })();
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot, { once: true })`;

// ---- vfx reconcile: the ambient canvas runs in full motion mode only ----
const RECONCILE_ANCHOR = 'const active = enabled && !reduce() && !document.hidden && !!document.querySelector(".home-screen");';
const RECONCILE_REPL = 'const active = enabled && !reduce() && document.documentElement.dataset.motion === "full" && !document.hidden && !!document.querySelector(".home-screen");';

// ---- spark/tilt pointermove guard: hidden canvas or non-full mode — no run ----
const SPARK_ANCHOR = 'window.addEventListener("pointermove", (ev) => {\n        const dx = ev.clientX - mx, dy = ev.clientY - my;';
const SPARK_REPL = 'window.addEventListener("pointermove", (ev) => {\n        if (cv.hidden || document.documentElement.dataset.motion !== "full") return;\n        const dx = ev.clientX - mx, dy = ev.clientY - my;';

// ---- pointerdown spark burst guard: same hidden/full-mode gate ----
const BURST_ANCHOR = 'window.addEventListener("pointerdown", (ev) => {\n        if (!enabled || reduce()) return;';
const BURST_REPL = 'window.addEventListener("pointerdown", (ev) => {\n        if (!enabled || reduce()) return;\n        if (cv.hidden || document.documentElement.dataset.motion !== "full") return;';

// ---- live wallpaper: pause off-home/hidden/reduced/non-full without touching
// the stored live preference ----
const SCENERY_ANCHOR = 'function Scenery$1() {\n  const animated = useStore((s) => s.liveWallpaper);';
const SCENERY_REPL = 'function Scenery$1() { const livePref = useStore((s) => s.liveWallpaper); const motionOK = () => !document.hidden && !matchMedia("(prefers-reduced-motion: reduce)").matches && document.documentElement.dataset.motion === "full"; const [allowed, setAllowed] = reactExports.useState(motionOK); reactExports.useEffect(() => { const mq = matchMedia("(prefers-reduced-motion: reduce)"); const sync = () => setAllowed(motionOK()); sync(); window.addEventListener("ember-page", sync); document.addEventListener("visibilitychange", sync); mq.addEventListener("change", sync); return () => { window.removeEventListener("ember-page", sync); document.removeEventListener("visibilitychange", sync); mq.removeEventListener("change", sync); }; }, []); const animated = livePref && allowed;';

// ---- motion selector inside h-credits, before the live-wallpaper toggle ----
const TOGGLE_OPEN = '/* @__PURE__ */ jsxRuntimeExports.jsxs(\n      "button",\n      {\n        type: "button",\n        role: "switch",\n        "aria-checked": liveWallpaper2';
const MOTION_SELECTOR = `/* @__PURE__ */ jsxRuntimeExports.jsxs(
      "label",
      {
        className: "h-motion",
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: t2("动画", "Chuyển động") }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("select", {
            "aria-label": t2("动画强度", "Mức chuyển động"),
            value: motionMode,
            onChange: (e) => { setMotionMode(e.target.value); globalThis.__spMotion?.set(e.target.value); },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "full", children: t2("完整", "Đầy đủ") }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "reduced", children: t2("减弱", "Giảm") }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "off", children: t2("关闭", "Tắt") })
            ]
          })
        ]
      }
    ),
    `;

// selector state next to the live-wallpaper state in HomeCredits
const LIVE_STATE = 'const setLiveWallpaper = useStore((s) => s.setLiveWallpaper);';
const LIVE_STATE_REPL = LIVE_STATE + '\n  const [motionMode, setMotionMode] = reactExports.useState(() => globalThis.__spMotion?.read?.() ?? "full");';

export function polish(source) {
  let out = source;
  out = onceEol(out, HB_ANCHOR, HB_REPL);
  out = onceEol(out, LP_ANCHOR, LP_REPL);
  out = onceEol(out, TB_FN, TB_FN_REPL);
  out = onceEol(out, TB_SUB, TB_SUB_REPL);
  out = onceEol(out, TOAST_ANCHOR, TOAST_REPL);
  out = onceEol(out, MAIN_ANCHOR, MAIN_REPL);
  out = onceEol(out, VFX_BOOT_ANCHOR, MOTION_BOOT);
  out = onceEol(out, RECONCILE_ANCHOR, RECONCILE_REPL);
  out = onceEol(out, SPARK_ANCHOR, SPARK_REPL);
  out = onceEol(out, BURST_ANCHOR, BURST_REPL);
  out = onceEol(out, SCENERY_ANCHOR, SCENERY_REPL);
  out = onceEol(out, LIVE_STATE, LIVE_STATE_REPL);
  out = onceEol(out, TOGGLE_OPEN, MOTION_SELECTOR + TOGGLE_OPEN);
  return out;
}
