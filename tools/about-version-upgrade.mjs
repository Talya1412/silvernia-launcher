// Display-only version for the About panel of the pinned legacy renderer.
// The runtime status may still be loading or malformed; it is not the source
// of truth for the version of the application being built.
const marker = 'className: "about-sub", children: [';
const old = String.raw`status?.version.replace(/\.0$/, "") ?? "1.7.6.11"`;
const nextLabel = '          " · Silvernia Launcher · ",';

function anchor(expression, eol) {
  return [
    marker,
    '          "v",',
    '          ' + expression + ',',
    nextLabel,
  ].join(eol);
}

export function upgradeAboutVersion(renderer, appVersion) {
  // The Tauri manifest supplies a build version, not renderer/user data.
  const versionMatch = typeof appVersion === 'string' && appVersion.length <= 64 &&
    /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(appVersion);
  // Only all-numeric prerelease identifiers forbid leading zeros.
  if (!versionMatch || versionMatch[1]?.split('.').some(id => /^0\d+$/.test(id))) {
    throw new Error('Missing or invalid About build version');
  }
  const start = renderer.indexOf(marker);
  if (start < 0 || renderer.indexOf(marker, start + marker.length) >= 0) {
    throw new Error('Unrecognized or ambiguous About panel; review the packed renderer');
  }
  const eol = renderer.startsWith('\r\n', start + marker.length) ? '\r\n' : '\n';
  const from = anchor(old, eol);
  const to = anchor(JSON.stringify(appVersion), eol);
  // Idempotent for the same build, but never substitute an unknown layout.
  if (renderer.startsWith(to, start)) return renderer;
  if (!renderer.startsWith(from, start)) {
    throw new Error('Unrecognized About version expression; review the packed renderer');
  }
  return renderer.slice(0, start) + to + renderer.slice(start + from.length);
}
