import { onceEol } from './anchors.mjs';
// Section C — workshop additions: per-image retry in SpWorkshopDetail and an
// "updated within 7 days" filter in the browse list. Exact-once guarded.


// pure helper — exported for tests, injected verbatim before Workspace by
// notebook.mjs (module-scope function declarations hoist across the module).
export function within7Days(iso, now) {
  if (typeof iso !== 'string' || !iso) return false;
  const t = Date.parse(iso);
  if (!Number.isFinite(t)) return false;
  const ref = typeof now === 'number' ? now : Date.now();
  if (t > ref) return false;
  return ref - t <= 7 * 24 * 60 * 60 * 1000;
}

// ---------------- 1. per-image retry in SpWorkshopDetail ----------------
// wrap the wd-stage children into an array carrying an always-rendered retry
// strip, so failed images can be restored one at a time even when ALL failed.
const RETRY_STRIP = `failed2.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "wd-retry-strip", children: failed2.map((url, fi) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
            type: "button",
            className: "wd-retry",
            "aria-label": t2("重试加载图片", "Thử tải lại ảnh") + " " + (fi + 1),
            onClick: () => {
              // rebuild the would-be gallery with only this url restored, then
              // select exactly its position — no timeout, no stale captures
              const remaining = failed2.filter((u) => u !== url);
              const next = spMergeImages([mod.imageUrl, ...(Array.isArray(mod.images) ? mod.images : [])], [...(data?.images || []), ...(origin?.images || []), ...inlineMedia], remaining);
              const pos = next.findIndex((i2) => spGalleryKey(i2.url) === spGalleryKey(url));
              reject(remaining);
              if (pos >= 0) setIndex(pos);
            },
            children: t2("重试图片", "Thử lại ảnh") + " " + (fi + 1)
          }, url)) }),`;

const STAGE_START = 'className: "wd-stage", children: gallery.length ?';
const STAGE_START_REPL = 'className: "wd-stage", children: [\n        ' + RETRY_STRIP + '\n        gallery.length ?';

// two parallel detail implementations share the wd-missing tail — the
// gallery variant is uniquely identified by its strip close `}, item.url)) })`.
const STAGE_END = '}, item.url)) })\n          ] })\n        ] }) : /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-missing", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(ImageOff, { size: 36 }),\n          t2("暂无预览图", "Chưa có ảnh")\n        ] }) })';
const STAGE_END_REPL = '}, item.url)) })\n          ] })\n        ] }) : /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-missing", children: [\n          /* @__PURE__ */ jsxRuntimeExports.jsx(ImageOff, { size: 36 }),\n          t2("暂无预览图", "Chưa có ảnh")\n        ] }) ] })';

// ---------------- 2. updated-in-7-days filter in the browse list ----------------
const SORT_STATE_ANCHOR = 'const [popular, sort] = reactExports.useState(false);';
const SORT_STATE_REPL = SORT_STATE_ANCHOR + '\n  const [recent7, setRecent7] = reactExports.useState(false);';

const FILTER_ANCHOR = '(!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all")';
const FILTER_REPL = '(!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all") && (!recent7 || within7Days(mod.updatedAt))';

const DEPS_ANCHOR = '[entries, onlyUpdates, badges, target, query, popular]';
const DEPS_REPL = '[entries, onlyUpdates, badges, target, query, popular, recent7]';

const RESET_ANCHOR = 'reactExports.useEffect(() => { setVisibleCount(24); }, [sourceFilter, target, query, onlyUpdates, popular]);';
const RESET_REPL = 'reactExports.useEffect(() => { setVisibleCount(24); }, [sourceFilter, target, query, onlyUpdates, popular, recent7]);';

// toggle next to the latest/downloads seg — the label is exact: it is the
// updatedAt timestamp within the last 7 days, not a weekly download count.
const SEG_ANCHOR = 'onClick: () => sort(!!i), children: label }, i)) })';
const SEG_REPL = 'onClick: () => sort(!!i), children: label }, i)) }),\n        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "ws-7d-toggle" + (recent7 ? " on" : ""), "aria-pressed": recent7, onClick: () => setRecent7((v) => !v), children: t2("7 天内更新", "Cập nhật trong 7 ngày") })';

// the clear-all control and the filtered-ness check must include recent7 —
// otherwise activating the 7d filter can never be cleared
const FILTERED_ANCHOR = 'const filtered = onlyUpdates || sourceFilter !== "all" || target !== "all" || !!query.trim();';
const FILTERED_REPL = 'const filtered = onlyUpdates || sourceFilter !== "all" || target !== "all" || !!query.trim() || recent7;';
const CLEAR_ANCHOR = 'const clear = () => {\n    setOnlyUpdates(false);\n    setSourceFilter("all");';
const CLEAR_REPL = 'const clear = () => {\n    setOnlyUpdates(false);\n    setSourceFilter("all");\n    setRecent7(false);';

const WS_ANCHOR = 'function Workspace({ storageKey }) {';

export function workshop(source) {
  // module-scope helper — function declarations hoist module-wide
  let out = onceEol(source, WS_ANCHOR, within7Days.toString() + '\n' + WS_ANCHOR);
  out = onceEol(out, STAGE_START, STAGE_START_REPL);
  out = onceEol(out, STAGE_END, STAGE_END_REPL);
  out = onceEol(out, SORT_STATE_ANCHOR, SORT_STATE_REPL);
  out = onceEol(out, FILTER_ANCHOR, FILTER_REPL);
  out = onceEol(out, DEPS_ANCHOR, DEPS_REPL);
  out = onceEol(out, RESET_ANCHOR, RESET_REPL);
  out = onceEol(out, FILTERED_ANCHOR, FILTERED_REPL);
  out = onceEol(out, CLEAR_ANCHOR, CLEAR_REPL);
  out = onceEol(out, SEG_ANCHOR, SEG_REPL);
  return out;
}
