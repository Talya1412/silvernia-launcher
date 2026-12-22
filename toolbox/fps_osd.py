# -*- coding: utf-8 -*-
"""Comprehensive in-game FPS overlay (ReShade 6.8.0 [OVERLAY], [STYLE], [INPUT]).

Replaces the legacy [FGStats]-only panel (unused on dlss5-nr v15.2.0.3000)
with direct, validated ReShade.ini read/write controls and a matching live preview.
"""

PRELOAD_SNIPPET = (
    'fpsOsdGet:()=>s("silver:fps-osd-get"),'
    'fpsOsdSet:e=>s("silver:fps-osd-set",e),'
)

MAIN_HANDLERS = r'''
const _fpsHexToRgba = (hex, alpha) => {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || "").trim());
  const r = m ? parseInt(m[1].slice(0, 2), 16) / 255 : 1;
  const g = m ? parseInt(m[1].slice(2, 4), 16) / 255 : 0.886275;
  const b = m ? parseInt(m[1].slice(4, 6), 16) / 255 : 0.611765;
  const a = Math.max(0.3, Math.min(1, Number.isFinite(Number(alpha)) ? Number(alpha) : 1));
  return `${r.toFixed(6)},${g.toFixed(6)},${b.toFixed(6)},${a.toFixed(6)}`;
};
const _fpsRgbaToHex = (val) => {
  const parts = String(val || "").split(",").map((x) => parseFloat(x.trim()));
  if (parts.length < 3 || parts.slice(0, 3).some((x) => !Number.isFinite(x))) return { hex: "#ffe29c", alpha: 1 };
  const toH = (v) => Math.max(0, Math.min(255, Math.round(v * 255))).toString(16).padStart(2, "0");
  const alpha = parts.length >= 4 && Number.isFinite(parts[3]) ? Math.max(0.3, Math.min(1, parts[3])) : 1;
  return { hex: `#${toH(parts[0])}${toH(parts[1])}${toH(parts[2])}`, alpha: Math.round(alpha * 100) / 100 };
};
const _fpsNormKey = (spec, fallback = "0,0,0,0") => {
  const s = String(spec ?? "").trim();
  if (!s) return "0,0,0,0";
  return /^\d{1,3},[01],[01],[01]$/.test(s) ? s : fallback;
};
const _fpsReadState = async (iniPath) => {
  const raw = await Ce(iniPath);
  const g = (sec, key) => PA(raw, sec, key);
  const col = _fpsRgbaToHex(g("STYLE", "ColFPSText"));
  const posRaw = parseInt(g("OVERLAY", "FPSPosition") ?? "0", 10);
  const scaleRaw = parseFloat(g("STYLE", "FPSScale") ?? "1");
  return {
    available: true,
    showFps: g("OVERLAY", "ShowFPS") === "1",
    showFrameTime: g("OVERLAY", "ShowFrameTime") === "1",
    showClock: g("OVERLAY", "ShowClock") === "1",
    clockFormat: g("OVERLAY", "ClockFormat") === "1" ? 1 : 0,
    position: Number.isFinite(posRaw) ? Math.max(0, Math.min(3, posRaw)) : 0,
    noFontScaling: g("OVERLAY", "NoFontScaling") === "1",
    showPresetName: g("OVERLAY", "ShowPresetName") === "1",
    showPresetTransition: g("OVERLAY", "ShowPresetTransitionMessage") === "1",
    showScreenshotMsg: g("OVERLAY", "ShowScreenshotMessage") !== "0",
    fpsScale: Number.isFinite(scaleRaw) ? Math.max(0.6, Math.min(2.5, Math.round(scaleRaw * 100) / 100)) : 1,
    textColor: col.hex,
    textAlpha: col.alpha,
    keyFps: _fpsNormKey(g("INPUT", "KeyFPS"), "0,0,0,0"),
    keyFrametime: _fpsNormKey(g("INPUT", "KeyFrametime"), "0,0,0,0"),
    presetPath: String(g("GENERAL", "PresetPath") || "").split(/[\\/]/).pop() || ""
  };
};
n("silver:fps-osd-get", async () => {
  const st = await t.core.status();
  if (!st?.game?.dir) return { ok: true, available: false, running: !!st?.running };
  const iniPath = B.join(UA(st.game.dir).binDir, "ReShade.ini");
  if (!await z(iniPath)) return { ok: true, available: false, running: !!st?.running };
  const data = await _fpsReadState(iniPath);
  return { ok: true, running: !!st.running, ...data };
});
n("silver:fps-osd-set", async (patch) => {
  const st = await t.core.status();
  if (!st?.game?.dir) throw new Error("Hãy chọn thư mục game trước.");
  if (st.running) throw new Error("Hãy thoát game trước khi lưu để ReShade không ghi đè ReShade.ini.");
  const iniPath = B.join(UA(st.game.dir).binDir, "ReShade.ini");
  if (!await z(iniPath)) throw new Error("Chưa thấy ReShade.ini. Hãy cài ReShade DLSS5 trước.");
  const p = patch && typeof patch === "object" ? patch : {};
  const cur = await _fpsReadState(iniPath);
  const next = {
    showFps: typeof p.showFps === "boolean" ? p.showFps : cur.showFps,
    showFrameTime: typeof p.showFrameTime === "boolean" ? p.showFrameTime : cur.showFrameTime,
    showClock: typeof p.showClock === "boolean" ? p.showClock : cur.showClock,
    clockFormat: p.clockFormat === 1 || p.clockFormat === 0 ? p.clockFormat : cur.clockFormat,
    position: Number.isInteger(p.position) ? Math.max(0, Math.min(3, p.position)) : cur.position,
    noFontScaling: typeof p.noFontScaling === "boolean" ? p.noFontScaling : cur.noFontScaling,
    showPresetName: typeof p.showPresetName === "boolean" ? p.showPresetName : cur.showPresetName,
    showPresetTransition: typeof p.showPresetTransition === "boolean" ? p.showPresetTransition : cur.showPresetTransition,
    showScreenshotMsg: typeof p.showScreenshotMsg === "boolean" ? p.showScreenshotMsg : cur.showScreenshotMsg,
    fpsScale: Number.isFinite(Number(p.fpsScale)) ? Math.max(0.6, Math.min(2.5, Math.round(Number(p.fpsScale) * 100) / 100)) : cur.fpsScale,
    textColor: /^#?[0-9a-f]{6}$/i.test(String(p.textColor || "")) ? (String(p.textColor).startsWith("#") ? String(p.textColor).toLowerCase() : "#" + String(p.textColor).toLowerCase()) : cur.textColor,
    textAlpha: Number.isFinite(Number(p.textAlpha)) ? Math.max(0.3, Math.min(1, Math.round(Number(p.textAlpha) * 100) / 100)) : cur.textAlpha,
    keyFps: p.keyFps !== undefined ? _fpsNormKey(p.keyFps, cur.keyFps) : cur.keyFps,
    keyFrametime: p.keyFrametime !== undefined ? _fpsNormKey(p.keyFrametime, cur.keyFrametime) : cur.keyFrametime
  };
  let text = await w.readFile(iniPath, "utf8");
  const isCrlf = text.includes("\r\n");
  text = ne(text, "OVERLAY", {
    ShowFPS: next.showFps ? "1" : "0",
    ShowFrameTime: next.showFrameTime ? "1" : "0",
    ShowClock: next.showClock ? "1" : "0",
    ClockFormat: String(next.clockFormat),
    FPSPosition: String(next.position),
    NoFontScaling: next.noFontScaling ? "1" : "0",
    ShowPresetName: next.showPresetName ? "1" : "0",
    ShowPresetTransitionMessage: next.showPresetTransition ? "1" : "0",
    ShowScreenshotMessage: next.showScreenshotMsg ? "1" : "0"
  });
  text = ne(text, "STYLE", {
    FPSScale: next.fpsScale.toFixed(6),
    ColFPSText: _fpsHexToRgba(next.textColor, next.textAlpha)
  });
  text = ne(text, "INPUT", {
    KeyFPS: next.keyFps,
    KeyFrametime: next.keyFrametime
  });
  text = ne(text, "FGStats", { Show: "0" });
  if (isCrlf) text = text.replace(/\r?\n/g, "\r\n");
  await w.writeFile(iniPath, text, "utf8");
  return { ok: true, running: false, ...next, presetPath: cur.presetPath };
});
'''

PANEL_COMPONENT = r'''
const _SP_FPS_COLORS = [
  { hex: "#ffe29c", name: "Vàng Silvernia" },
  { hex: "#f6eedb", name: "Trắng ngà" },
  { hex: "#7ee2ac", name: "Xanh ngọc" },
  { hex: "#7ec8ff", name: "Xanh băng" },
  { hex: "#ff9b70", name: "Cam lửa" }
];
const _SP_FPS_DEFAULT = {
  available: false,
  running: false,
  showFps: true,
  showFrameTime: true,
  showClock: false,
  clockFormat: 0,
  position: 1,
  noFontScaling: false,
  showPresetName: false,
  showPresetTransition: true,
  showScreenshotMsg: true,
  fpsScale: 1,
  textColor: "#ffe29c",
  textAlpha: 1,
  keyFps: "121,1,0,0",
  keyFrametime: "0,0,0,0",
  presetPath: ""
};
function _spHexToCssRgba(hex, alpha) {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ""));
  const r = m ? parseInt(m[1].slice(0, 2), 16) : 255;
  const g = m ? parseInt(m[1].slice(2, 4), 16) : 226;
  const b = m ? parseInt(m[1].slice(4, 6), 16) : 156;
  return `rgba(${r},${g},${b},${Math.max(0.3, Math.min(1, Number(alpha) || 1))})`;
}
function ReShadeFpsOsdPanel({ status, locked, dlssReady }) {
  const [osd, setOsd] = reactExports.useState(_SP_FPS_DEFAULT);
  const [saving, setSaving] = reactExports.useState(false);
  const [savedAt, setSavedAt] = reactExports.useState(0);
  const load = reactExports.useCallback(() => {
    if (!window.silver?.fpsOsdGet) return;
    window.silver.fpsOsdGet().then((r) => {
      if (r?.ok && r.value) setOsd((prev) => ({ ...prev, ...r.value }));
    }).catch(() => {});
  }, []);
  reactExports.useEffect(() => { load(); }, [load, status?.game?.dir, status?.dlss5]);
  const disabled = locked || !dlssReady || saving || !osd.available;
  const update = async (patch, note) => {
    if (disabled || !window.silver?.fpsOsdSet) return;
    setSaving(true);
    try {
      const r = await window.silver.fpsOsdSet(patch);
      if (r?.ok && r.value) {
        setOsd((prev) => ({ ...prev, ...r.value }));
        setSavedAt(Date.now());
        if (note) useStore.getState().showToast("ok", note, 2400);
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || "Không lưu được cấu hình FPS.", 3200);
      }
    } catch (err) {
      useStore.getState().showToast("warn", err?.message || "Không lưu được cấu hình FPS.", 3200);
    } finally {
      setSaving(false);
    }
  };
  const presetMode = !osd.showFrameTime && !osd.showClock && !osd.showPresetName ? 2 : (osd.showClock || osd.showPresetName ? 0 : 1);
  const applyMode = (m) => {
    if (m === 0) return void update({ showFps: true, showFrameTime: true, showClock: true, showPresetName: true }, "Đã áp dụng kiểu FPS Đầy đủ.");
    if (m === 1) return void update({ showFps: true, showFrameTime: true, showClock: false, showPresetName: false }, "Đã áp dụng kiểu FPS Gọn.");
    return void update({ showFps: true, showFrameTime: false, showClock: false, showPresetName: false }, "Đã áp dụng kiểu FPS Tối giản.");
  };
  const s = status?.settings || {};
  const estFps = (status?.mfgAddon && s.mfgUnlock) ? 58 * (s.mfgMultiplier ?? 6) : s.frameGen ? 58 * (s.fgMultiplier || 2) : 58;
  const estMs = (1000 / Math.max(1, estFps)).toFixed(2);
  const fgTextColor = _spHexToCssRgba(osd.textColor, osd.textAlpha);
  const scaleCss = Math.max(0.75, Math.min(1.5, osd.fpsScale || 1));
  const oppCorner = osd.position === 0 ? "corner-3" : osd.position === 1 ? "corner-2" : osd.position === 2 ? "corner-1" : "corner-0";
  const keyBadge = osd.keyFps && osd.keyFps !== "0,0,0,0" ? keyLabel(parseKeySpec(osd.keyFps)) : "Chưa gán";
  const isDefault = osd.position === 1 && osd.fpsScale === 1 && osd.textColor === "#ffe29c" && osd.textAlpha === 1 && osd.showFps && osd.showFrameTime && !osd.showClock && !osd.showPresetName;
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Hiển thị FPS trong game",
    en: "RESHADE 6.8 OSD",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Gauge, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      savedAt > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { className: "sp-fps-saved", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Check, { size: 12 }),
        " Đã lưu"
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
        size: "sm",
        variant: "obsidian",
        disabled: disabled || isDefault,
        onClick: () => void update({
          showFps: true, showFrameTime: true, showClock: false, clockFormat: 0,
          position: 1, noFontScaling: false, showPresetName: false,
          showPresetTransition: true, showScreenshotMsg: true,
          fpsScale: 1, textColor: "#ffe29c", textAlpha: 1,
          keyFps: "121,1,0,0", keyFrametime: "0,0,0,0"
        }, "Đã đặt lại hiển thị FPS mặc định (Ctrl+F10)."),
        children: [/* @__PURE__ */ jsxRuntimeExports.jsx(RotateCcw, { size: 12 }), " Mặc định"]
      })
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "overlay-grid sp-fps-grid", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-col", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
            title: "Hiện FPS khi khởi chạy",
            hint: "Ghi thẳng vào ReShade.ini [OVERLAY] — chạy thật trong game (không còn dùng [FGStats] cũ).",
            children: /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: osd.showFps, disabled, onChange: (showFps) => void update({ showFps }) })
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
            title: "Kiểu hiển thị nhanh",
            children: /* @__PURE__ */ jsxRuntimeExports.jsx(Segmented$1, {
              value: presetMode,
              disabled,
              onChange: applyMode,
              options: [
                { value: 0, label: "Đầy đủ" },
                { value: 1, label: "Gọn" },
                { value: 2, label: "Tối giản" }
              ]
            })
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
            title: "Góc hiển thị",
            children: /* @__PURE__ */ jsxRuntimeExports.jsx(Segmented$1, {
              value: osd.position,
              disabled,
              onChange: (position) => void update({ position }),
              options: [
                { value: 0, label: "Trên trái" },
                { value: 1, label: "Trên phải" },
                { value: 2, label: "Dưới trái" },
                { value: 3, label: "Dưới phải" }
              ]
            })
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
            title: "Cỡ chữ FPS (FPSScale)",
            children: /* @__PURE__ */ jsxRuntimeExports.jsx(Segmented$1, {
              value: [0.8, 1, 1.25, 1.5, 2].reduce((best, v) => Math.abs(v - osd.fpsScale) < Math.abs(best - osd.fpsScale) ? v : best, 1),
              disabled,
              onChange: (fpsScale) => void update({ fpsScale }),
              options: [
                { value: 0.8, label: "0.8×" },
                { value: 1, label: "1.0×" },
                { value: 1.25, label: "1.25×" },
                { value: 1.5, label: "1.5×" },
                { value: 2, label: "2.0×" }
              ]
            })
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
            title: "Màu & độ mờ chữ",
            children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-style-row", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-fps-swatches", children: _SP_FPS_COLORS.map((c) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                disabled,
                title: c.name,
                "aria-label": c.name,
                className: "sp-fps-swatch" + (osd.textColor.toLowerCase() === c.hex ? " on" : ""),
                style: { background: c.hex },
                onClick: () => void update({ textColor: c.hex })
              }, c.hex)) }),
              /* @__PURE__ */ jsxRuntimeExports.jsx(Segmented$1, {
                value: [1, 0.85, 0.65, 0.45].reduce((best, v) => Math.abs(v - osd.textAlpha) < Math.abs(best - osd.textAlpha) ? v : best, 1),
                disabled,
                onChange: (textAlpha) => void update({ textAlpha }),
                options: [
                  { value: 1, label: "100%" },
                  { value: 0.85, label: "85%" },
                  { value: 0.65, label: "65%" },
                  { value: 0.45, label: "45%" }
                ]
              })
            ] })
          })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-preview-col", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "lead small sp-fps-prev-head", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Xem trước trực tiếp" }),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { className: "sp-fps-key-pill", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Keyboard, { size: 11 }),
              " ",
              keyBadge
            ] })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "osd-preview sp-fps-preview", children: [
            (osd.showFps || osd.showFrameTime || osd.showClock || osd.showPresetName) ? /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
              className: `osd-chip sp-fps-chip corner-${osd.position}`,
              style: { color: fgTextColor, transform: `scale(${scaleCss})`, transformOrigin: osd.position === 0 ? "top left" : osd.position === 1 ? "top right" : osd.position === 2 ? "bottom left" : "bottom right" },
              children: [
                osd.showClock && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-fps-line", children: osd.clockFormat === 1 ? "21:45:18" : "21:45" }),
                osd.showFps && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-main", children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx("b", { style: { color: fgTextColor }, children: estFps }),
                  " fps"
                ] }),
                osd.showFrameTime && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-fps-line", children: `${estMs} ms` }),
                osd.showPresetName && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-fps-line sp-fps-preset", children: osd.presetPath || "Disabled.ini" })
              ]
            }) : /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-fps-off", children: "Đã tắt lớp phủ — bấm phím tắt để bật trong game" }),
            (osd.showPresetTransition || osd.showScreenshotMsg) && /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
              className: `sp-fps-toast ${oppCorner}`,
              children: osd.showScreenshotMsg ? "Đã chụp ảnh màn hình" : "Đã chuyển bộ lọc"
            })
          ] })
        ] })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-toggles", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill" + (osd.showFrameTime ? " on" : ""), onClick: () => void update({ showFrameTime: !osd.showFrameTime }), children: "Thời gian khung hình (ms)" }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", disabled, className: "sp-web-pill" + (osd.showClock ? " on" : ""), onClick: () => void update({ showClock: !osd.showClock }), children: [/* @__PURE__ */ jsxRuntimeExports.jsx(Clock, { size: 12 }), osd.showClock ? (osd.clockFormat === 1 ? " Đồng hồ (HH:MM:SS)" : " Đồng hồ (HH:MM)") : " Đồng hồ"] }),
        osd.showClock && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill on", onClick: () => void update({ clockFormat: osd.clockFormat === 1 ? 0 : 1 }), children: osd.clockFormat === 1 ? "Đổi sang HH:MM" : "Hiện giây" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill" + (osd.showPresetName ? " on" : ""), onClick: () => void update({ showPresetName: !osd.showPresetName }), children: "Tên bộ lọc" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill" + (osd.showPresetTransition ? " on" : ""), onClick: () => void update({ showPresetTransition: !osd.showPresetTransition }), children: "Báo đổi bộ lọc" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill" + (osd.showScreenshotMsg ? " on" : ""), onClick: () => void update({ showScreenshotMsg: !osd.showScreenshotMsg }), children: "Báo chụp ảnh" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", disabled, className: "sp-web-pill" + (osd.noFontScaling ? " on" : ""), onClick: () => void update({ noFontScaling: !osd.noFontScaling }), children: "Cố định DPI" })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-fps-keys", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
          title: "Phím bật/tắt FPS trong game",
          hint: "Mặc định Ctrl+F10 (tránh F1–F7, F8–F12 & Insert).",
          children: /* @__PURE__ */ jsxRuntimeExports.jsx(KeyCapture$1, {
            value: osd.keyFps === "0,0,0,0" ? "" : osd.keyFps,
            allowEmpty: true,
            emptyLabel: "Chưa gán",
            onChange: (spec) => void update({ keyFps: spec || "0,0,0,0" }, spec ? "Đã đổi phím bật/tắt FPS." : "Đã bỏ phím bật/tắt FPS.")
          })
        }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
          title: "Phím bật/tắt Frametime (tùy chọn)",
          hint: "Để trống nếu không cần. Dùng Backspace để xóa phím.",
          children: /* @__PURE__ */ jsxRuntimeExports.jsx(KeyCapture$1, {
            value: osd.keyFrametime === "0,0,0,0" ? "" : osd.keyFrametime,
            allowEmpty: true,
            emptyLabel: "Chưa gán",
            onChange: (spec) => void update({ keyFrametime: spec || "0,0,0,0" }, spec ? "Đã đổi phím bật/tắt Frametime." : "Đã bỏ phím bật/tắt Frametime.")
          })
        })
      ] })
    ]
  });
}
'''


def apply_preload(pre: str) -> str:
    if 'fpsOsdGet:' in pre:
        return pre
    anc = 'geminiKeySet:e=>s("silver:gemini-key-set",e),'
    assert anc in pre, "fps_osd preload anchor not found"
    return pre.replace(anc, anc + PRELOAD_SNIPPET, 1)


def apply_main(cjs: str) -> str:
    if 'silver:fps-osd-get' in cjs:
        return cjs
    anc = 'n("silver:proxy-dll-status",'
    assert anc in cjs, "fps_osd main anchor not found"
    return cjs.replace(anc, MAIN_HANDLERS.strip() + '\n' + anc, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function ReShadeFpsOsdPanel(' not in js:
        anc = 'function FramePage$1()'
        if anc not in js:
            anc = 'function AdvancedBootProxyPanel('
        assert anc in js, "fps_osd component anchor not found"
        js = js.replace(anc, PANEL_COMPONENT.replace("\n", nl) + anc, 1)

    start_marker = '/* @__PURE__ */ jsxRuntimeExports.jsx(Panel$1, { title: t2("游戏内帧率浮窗 (OSD)", "Hiển thị FPS trong game")'
    if start_marker in js:
        si = js.index(start_marker)
        end_anchor = 'const MINE$1 = "__mine";'
        ei = js.index(end_anchor, si)
        # Keep the closing "    ] })\n  ] });\n}\n" of FramePage$1 right before MINE$1
        tail_close = js.rfind('    ] })', si, ei)
        assert tail_close > si, "fps_osd FramePage$1 close anchor not found"
        rep = '/* @__PURE__ */ jsxRuntimeExports.jsx(ReShadeFpsOsdPanel, { status, locked, dlssReady })' + nl
        js = js[:si] + rep + js[tail_close:]
    return js
