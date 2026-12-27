function ScreenshotManagerPanel({ modsList }) {
  const load = reactExports.useCallback(async () => {
    if (!window.silver?.screenshotsList) return;
    const r = await window.silver.screenshotsList().catch(() => null);
    if (r?.ok && r.value) setItems(Array.isArray(r.value.items) ? r.value.items : []);
  }, []);
  reactExports.useEffect(() => { void load(); }, [load]);
}
