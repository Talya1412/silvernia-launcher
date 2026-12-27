const marker = 'function ScreenshotManagerPanel({ modsList }) {';
const oldEffect = `  reactExports.useEffect(() => {
    if (!open || !window.silver?.screenshotThumb) return;
    let alive = true;
    (async () => {
      for (const it of items.slice(0, 24)) {
        if (!alive || thumbs[it.name]) continue;
        const r = await window.silver.screenshotThumb(it.name).catch(() => null);
        if (alive && r?.ok && r.value?.dataUrl) setThumbs((p) => ({ ...p, [it.name]: r.value.dataUrl }));
      }
    })();
    return () => { alive = false; };
  }, [open, items]);`;
const newEffect = `  const thumbKey = (it) => JSON.stringify([it.name, it.size, it.mtimeMs]);
  reactExports.useEffect(() => {
    if (!open || !window.silver?.screenshotThumb) return;
    const visible = items.slice(0, 24);
    const keep = new Set(visible.map(thumbKey));
    setThumbs((p) => Object.keys(p).every((k) => keep.has(k)) ? p : Object.fromEntries(Object.entries(p).filter(([k]) => keep.has(k))));
    let alive = true;
    (async () => {
      for (const it of visible) {
        if (!alive) break;
        const key = thumbKey(it);
        if (thumbs[key]) continue;
        const r = await window.silver.screenshotThumb(it.name).catch(() => null);
        if (alive && r?.ok && r.value?.dataUrl) setThumbs((p) => ({ ...p, [key]: r.value.dataUrl }));
      }
    })();
    return () => { alive = false; };
  }, [open, items]);`;
const oldImage = 'thumbs[it.name] ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: thumbs[it.name], alt: it.name,';
const newImage = 'thumbs[thumbKey(it)] ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: thumbs[thumbKey(it)], alt: it.name,';
const once = (src, part) => src.split(part).length === 2;

// Upgrade exactly the verified preview effect and image lookup, allowing
// locale/metadata changes elsewhere in the panel and preserving all actions.
export function upgradeScreenshotThumbnailCache(renderer) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0)
    throw new Error('Unrecognized screenshot thumbnail panel');
  const body = renderer.slice(start, end + 2);
  const nl = body.startsWith(marker + '\r\n') ? '\r\n' : '\n';
  const before = oldEffect.replaceAll('\n', nl);
  const after = newEffect.replaceAll('\n', nl);
  const legacy = once(body,before) && once(body,oldImage) && !/\bthumbKey\b/.test(body) && !body.includes(newImage);
  const fixed = once(body,after) && once(body,newImage) && !body.includes(before) && !body.includes(oldImage);
  if (fixed) return renderer;
  if (!legacy) throw new Error('Unrecognized screenshot thumbnail cache; review before upgrading');
  return renderer.slice(0,start) + body.replace(before, () => after).replace(oldImage, () => newImage) + renderer.slice(end + 2);
}
