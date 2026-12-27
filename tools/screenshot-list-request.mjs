const marker = 'function ScreenshotManagerPanel({ modsList }) {';
const before = `  const load = reactExports.useCallback(async () => {
    if (!window.silver?.screenshotsList) return;
    const r = await window.silver.screenshotsList().catch(() => null);
    if (r?.ok && r.value) setItems(Array.isArray(r.value.items) ? r.value.items : []);
  }, []);
  reactExports.useEffect(() => { void load(); }, [load]);`;
const after = `  const listRequest = reactExports.useRef(0);
  const load = reactExports.useCallback(async () => {
    const request = ++listRequest.current;
    if (!window.silver?.screenshotsList) return;
    const r = await window.silver.screenshotsList().catch(() => null);
    if (request === listRequest.current && r?.ok && r.value) setItems(Array.isArray(r.value.items) ? r.value.items : []);
  }, []);
  reactExports.useEffect(() => {
    void load();
    return () => { ++listRequest.current; };
  }, [load]);`;
const once = (src, part) => src.split(part).length === 2;

// Mount and open-triggered inventory reads can overlap. Give each existing
// request a generation, and invalidate pending results on panel unmount.
// No screenshot action, data shape, or call site is changed.
export function upgradeScreenshotListRequest(renderer) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0)
    throw new Error('Unrecognized screenshot list panel');
  const body = renderer.slice(start,end+2);
  const eol = body.startsWith(marker + '\r\n') ? '\r\n' : '\n';
  const old = before.replaceAll('\n',eol), fixed = after.replaceAll('\n',eol);
  if (once(body,fixed) && !body.includes(old)) return renderer;
  if (!once(body,old) || /\blistRequest\b/.test(body))
    throw new Error('Unrecognized screenshot list request; review before upgrading');
  return renderer.slice(0,start) + body.replace(old, () => fixed) + renderer.slice(end+2);
}
