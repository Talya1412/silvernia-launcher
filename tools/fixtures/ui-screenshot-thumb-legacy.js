function ScreenshotManagerPanel({ modsList }) {
  reactExports.useEffect(() => {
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
  }, [open, items]);
  return thumbs[it.name] ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: thumbs[it.name], alt: it.name, }) : null;
}
