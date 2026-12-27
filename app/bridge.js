"use strict";
(function () {
  const TAURI = window.__TAURI__;
  const chanListeners = new Map();
  const filePaths = new Map();
  window.__spFilePaths = filePaths;

  function dispatchChannel(channel, payload) {
    const ls = chanListeners.get(channel);
    if (!ls) return;
    for (const fn of [...ls]) {
      try { fn({ sender: null, frameId: 0 }, payload); } catch (e) { console.error(e); }
    }
  }
  TAURI.event.listen("ipc-event", (ev) => {
    const p = ev.payload || {};
    if (p.channel) dispatchChannel(p.channel, p.payload);
  });

  const electronShim = {
    ipcRenderer: {
      invoke: async (channel, ...args) => {
        let v;
        try {
          v = await TAURI.core.invoke("ipc", { channel, args });
        } catch (e) {
          if (Array.isArray(window.__ctInvokes)) {
            try {
              window.__ctInvokes.push({
                channel,
                args: [],
                ok: false,
                error: "rejected",
                message: String((e && e.message) || e).slice(0, 300)
              });
            } catch {}
          }
          throw e;
        }
        // harness observability: dormant unless the click-through pre-creates
        // window.__ctInvokes (never present in production).
        if (Array.isArray(window.__ctInvokes)) {
          try {
            window.__ctInvokes.push({
              channel,
              args: JSON.parse(JSON.stringify(args ?? null, (k, x) => typeof x === "string" && x.length > 200 ? x.slice(0, 200) + "…" : x)),
              ok: !(v && typeof v === "object" && v.ok === false),
              error: v && typeof v === "object" && v.ok === false ? ((v.error && (v.error.code || JSON.stringify(v.error))) || "unknown") : undefined,
              message: v && typeof v === "object" && v.ok === false ? (v.error && v.error.message) : undefined,
            });
          } catch (e) {}
        }
        // backend zod-validation sentinel -> the same rejection ipcRenderer raises
        // in Electron when the main-process handler throws (zod parse errors).
        const sentinel = (v && typeof v === "object")
          ? (typeof v.__spInvokeError === "string" ? v.__spInvokeError
            : (v.value && typeof v.value === "object" && typeof v.value.__spInvokeError === "string" ? v.value.__spInvokeError : null))
          : null;
        if (sentinel) {
          throw new Error("Error invoking remote method '" + channel + "': " + sentinel);
        }
        return v;
      },
      on: (channel, fn) => {
        if (!chanListeners.has(channel)) chanListeners.set(channel, new Set());
        chanListeners.get(channel).add(fn);
      },
      removeListener: (channel, fn) => {
        const s = chanListeners.get(channel);
        if (s) s.delete(fn);
      },
      send: (channel, ...args) => {
        TAURI.core.invoke("ipc", { channel, args }).catch(() => {});
      },
    },
    contextBridge: {
      exposeInMainWorld: (key, value) => {
        try {
          Object.defineProperty(window, key, { value, writable: false, configurable: false, enumerable: true });
        } catch (e) { console.error("expose failed", key, e); }
      },
    },
    webUtils: {
      getPathForFile: (f) => filePaths.get(f) || "",
    },
  };

  function shimRequire(name) {
    if (name === "electron") return electronShim;
    throw new Error("require not available: " + name);
  }
  const isOverlayWindow = (() => {
    try { return TAURI.window.getCurrentWindow().label === "mod-overlay"; } catch (e) { return false; }
  })();
  const shimProcess = {
    argv: isOverlayWindow ? ["--game=silver", "--edition=silver", "--mod-overlay"] : ["--game=silver", "--edition=silver"],
    platform: "win32",
    env: {},
  };

  const runPreload = function (require, process, module, exports) {
/*__PRELOAD_SOURCE__*/
  };
  runPreload(shimRequire, shimProcess, {}, {});

  // ---- drag regions: .titlebar / .so-bar act as window drag areas ----
  const NODRAG = "button,input,a,select,textarea,[role=button],.titlebar-actions,.fusion-switch,.sw-icon,.sp-lang-dd,.sp-lang-btn,.tb-btn,[data-no-drag]";
  function dragTarget(ev) {
    const bar = ev.target && ev.target.closest && ev.target.closest(".titlebar,.so-bar");
    if (!bar) return null;
    if (ev.target.closest(NODRAG)) return null;
    return bar;
  }
  document.addEventListener("mousedown", (ev) => {
    if (ev.button !== 0) return;
    if (!dragTarget(ev)) return;
    ev.preventDefault();
    TAURI.window.getCurrentWindow().startDragging().catch(() => {});
  });
  document.addEventListener("dblclick", (ev) => {
    if (!dragTarget(ev)) return;
    if (ev.target.closest(NODRAG)) return;
    TAURI.window.getCurrentWindow().toggleMaximize().catch(() => {});
  });

  // ---- native file drag-drop: map File objects to real paths ----
  function synthDrop(type, paths, x, y) {
    const dt = new DataTransfer();
    const files = [];
    for (const p of paths || []) {
      const name = p.split(/[\/]/).pop() || p;
      const f = new File([], name);
      filePaths.set(f, p);
      files.push(f);
    }
    try { for (const f of files) dt.items.add(f); } catch (e) {}
    const ev = new DragEvent(type, { bubbles: true, cancelable: true, clientX: x || 0, clientY: y || 0 });
    Object.defineProperty(ev, "dataTransfer", { value: dt });
    const target = document.elementFromPoint(x || 1, y || 1) || document.body;
    target.dispatchEvent(ev);
    if (type === "drop") setTimeout(() => { for (const f of files) filePaths.delete(f); }, 60000);
  }
  TAURI.window.getCurrentWindow().onDragDropEvent((ev) => {
    const p = ev.payload || {};
    const pos = p.position || {};
    const dpr = window.devicePixelRatio || 1;
    const cx = (pos.x || 0) / dpr, cy = (pos.y || 0) / dpr;
    if (p.type === "enter" || p.type === "over") synthDrop("dragover", p.paths, cx, cy);
    else if (p.type === "drop") { synthDrop("dragenter", p.paths, cx, cy); synthDrop("drop", p.paths, cx, cy); }
    else if (p.type === "leave" || p.type === "cancel") synthDrop("dragleave", [], cx, cy);
  });

  // ---- webview element shim backed by tauri child webviews ----
  const origCreate = document.createElement.bind(document);
  let webviewSeq = 0;
  const webviews = new Map();
  function fire(el, type, props) {
    const ev = new Event(type);
    if (props) for (const k in props) ev[k] = props[k];
    el.dispatchEvent(ev);
  }
  TAURI.event.listen("webtab-event", (ev) => {
    const p = ev.payload || {};
    const rec = webviews.get(p.id);
    if (!rec) return;
    if (p.kind === "start") fire(rec.el, "did-start-loading");
    else if (p.kind === "stop") fire(rec.el, "did-stop-loading");
    else if (p.kind === "nav") { rec.curUrl = p.url; fire(rec.el, "did-navigate", { url: p.url }); fire(rec.el, "did-navigate-in-page", { url: p.url }); }
  });
  function fakeWebview() {
    const el = origCreate("div");
    const id = "webtab-" + (++webviewSeq);
    const rec = { el, id, curUrl: "", visible: false, lastRect: null, navUrl: null };
    webviews.set(id, rec);
    el.style.display = "block";
    el.loadURL = (u) => {
      rec.navUrl = u;
      rec.curUrl = u;
      if (rec.created) {
        TAURI.core.invoke("webtab_navigate", { id, url: u }).catch((e) => fire(el, "did-fail-load", { errorDescription: String(e) }));
      } else {
        sync();
      }
    };
    el.getURL = () => rec.curUrl;
    el.goBack = () => TAURI.core.invoke("webtab_go", { id, action: "back" }).catch(() => {});
    el.goForward = () => TAURI.core.invoke("webtab_go", { id, action: "forward" }).catch(() => {});
    el.reload = () => TAURI.core.invoke("webtab_go", { id, action: "reload" }).catch(() => {});
    el.stop = () => TAURI.core.invoke("webtab_go", { id, action: "stop" }).catch(() => {});
    el.canGoBack = () => TAURI.core.invoke("webtab_can_go_back", { id }).catch(() => false);
    el.canGoForward = () => Promise.resolve(false);
    el.executeJavaScript = (code) => TAURI.core.invoke("webtab_eval", { id, script: String(code) }).then(() => undefined);
    el.setAttribute2 = el.setAttribute;
    const origSet = el.setAttribute.bind(el);
    el.setAttribute = (k, v) => {
      if (k === "src") { rec.navUrl = String(v); sync(); }
      origSet(k, v);
    };
    Object.defineProperty(el, "src", {
      get() { return rec.navUrl || ""; },
      set(v) { rec.navUrl = String(v); sync(); },
    });
    el.setAttribute("src", rec.navUrl || "");
    function rect() {
      const r = el.getBoundingClientRect();
      let vis = el.isConnected && r.width > 2 && r.height > 2;
      if (vis) {
        const cx = r.x + r.width / 2, cy = r.y + r.height / 2;
        const top = document.elementFromPoint(cx, cy);
        if (top && top !== el && !el.contains(top)) {
          let covered = true;
          for (const dx of [0.25, 0.5, 0.75]) {
            for (const dy of [0.25, 0.5, 0.75]) {
              const t2 = document.elementFromPoint(r.x + r.width * dx, r.y + r.height * dy);
              if (!t2 || t2 === el || el.contains(t2)) { covered = false; break; }
            }
            if (!covered) break;
          }
          if (covered) vis = false;
        }
      }
      return { x: r.x, y: r.y, w: r.width, h: r.height, vis };
    }
    let creating = false;
    async function sync() {
      const rr = rect();
      const same = rec.lastRect && Math.abs(rec.lastRect.x - rr.x) < 0.5 && Math.abs(rec.lastRect.y - rr.y) < 0.5 && Math.abs(rec.lastRect.w - rr.w) < 0.5 && Math.abs(rec.lastRect.h - rr.h) < 0.5 && rec.lastRect.vis === rr.vis;
      rec.visible = rr.vis;
      const url = rec.navUrl;
      if (!rr.vis && !rec.lastRect) return;
      if (same && url === rec.lastUrl) return;
      rec.lastRect = rr;
      try {
        if (rec.created) {
          if (url && url !== rec.lastUrl) {
            rec.lastUrl = url;
            await TAURI.core.invoke("webtab_navigate", { id, url }).catch((e) => fire(el, "did-fail-load", { errorDescription: String(e) }));
          }
          await TAURI.core.invoke("webtab_bounds", { id, x: rr.x, y: rr.y, w: rr.w, h: rr.h, visible: rr.vis }).catch(() => {});
          return;
        }
        if (!url) return;
        rec.lastUrl = url;
        await TAURI.core.invoke("webtab_ensure", { id, url, x: rr.x, y: rr.y, w: rr.w, h: rr.h, visible: rr.vis });
        rec.created = true;
      } catch (e) {
        console.error("webtab ensure failed", e);
        fire(el, "did-fail-load", { errorDescription: String(e) });
      }
    }
    rec.sync = sync;
    const iv = setInterval(() => {
      if (!el.isConnected) {
        clearInterval(iv);
        TAURI.core.invoke("webtab_destroy", { id }).catch(() => {});
        webviews.delete(id);
        return;
      }
      sync();
    }, 400);
    if (window.ResizeObserver) {
      try { new ResizeObserver(() => sync()).observe(el); } catch (e) {}
    }
    return el;
  }
  document.createElement = function (tag, opts) {
    if (String(tag).toLowerCase() === "webview") return fakeWebview();
    return origCreate(tag, opts);
  };
})();
