const marker = 'function ScreenshotManagerPanel({ modsList }) {';
const oldDate = 'new Date(it.mtimeMs).toLocaleString("vi-VN")';
const newDate = 'new Date(it.mtimeMs).toLocaleString(globalThis.__SP_LOC?.(useStore.getState().lang) ?? "vi-VN")';
const oldLabel = "jsxRuntimeExports.jsx(\"span\", { style: { fontSize: \"11px\", color: \"rgba(235,226,208,0.8)\", overflow: \"hidden\", textOverflow: \"ellipsis\", whiteSpace: \"nowrap\" }, title: it.name, children: `${new Date(it.mtimeMs).toLocaleString(\"vi-VN\")} · ${(it.size / 1048576).toFixed(1)} MB` })";
const newLabel = oldLabel.replace(oldDate, newDate);

// Only touch this exact passive screenshot metadata element inside the named
// panel. Ignore similar formatting outside it and fail closed on markup drift.
export function upgradeScreenshotDateLocale(renderer) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0)
    throw new Error('Unrecognized screenshot gallery layout');
  const body = renderer.slice(start, end + 2);
  const oldCount = body.split(oldLabel).length - 1;
  const newCount = body.split(newLabel).length - 1;
  if (oldCount + newCount !== 1) throw new Error('Unrecognized screenshot metadata label');
  return oldCount === 0 ? renderer : renderer.slice(0, start) + body.replace(oldLabel, () => newLabel) + renderer.slice(end + 2);
}
