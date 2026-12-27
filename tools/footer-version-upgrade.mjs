// Only the two application version labels in the pinned legacy footers.
// Use the verified build metadata instead of the asynchronously loaded status.
const marker1 = 'function Footer() {';
const marker2 = 'function SilverFooter() {';
const marker3 = 'function App() {';
const classicOld = String.raw`      version: status?.version.replace(/\.0$/, "") ?? "1.6",`;
const silverOld = String.raw`  const version2 = useStore$1((s) => s.status?.version.replace(/\.0$/, "") ?? "1.6");`;

function uniqueMarker(text, marker) {
  const i = text.indexOf(marker);
  if (i < 0 || text.indexOf(marker, i + marker.length) >= 0 ||
      (i > 0 && text[i - 1] !== '\n') ||
      !(text.startsWith('\n', i + marker.length) || text.startsWith('\r\n', i + marker.length))) {
    throw new Error('Unrecognized or ambiguous footer marker; review the packed renderer');
  }
  return i;
}

function linePosition(text, line) {
  const i = text.indexOf(line);
  if (i < 0) return -1;
  if (text.indexOf(line, i + line.length) >= 0 ||
      (i > 0 && text[i - 1] !== '\n') ||
      !(text.startsWith('\n', i + line.length) || text.startsWith('\r\n', i + line.length))) {
    throw new Error('Unrecognized or ambiguous footer version label');
  }
  return i;
}

function replaceLabel(block, oldLine, newLine) {
  const a = linePosition(block, oldLine);
  const b = linePosition(block, newLine);
  if (a >= 0 && b < 0) {
    return { original: true, text: block.slice(0, a) + newLine + block.slice(a + oldLine.length) };
  }
  if (a < 0 && b >= 0) return { original: false, text: block };
  throw new Error('Unrecognized footer version expression; review the packed renderer');
}

export function upgradeFooterVersion(renderer, appVersion) {
  const versionMatch = typeof appVersion === 'string' && appVersion.length <= 64 &&
    /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(appVersion);
  // Only all-numeric prerelease identifiers forbid leading zeros.
  if (!versionMatch || versionMatch[1]?.split('.').some(id => /^0\d+$/.test(id))) {
    throw new Error('Missing or invalid footer build version');
  }
  const a = uniqueMarker(renderer, marker1);
  const b = uniqueMarker(renderer, marker2);
  const c = uniqueMarker(renderer, marker3);
  if (!(a < b && b < c)) throw new Error('Unexpected footer marker order');
  const version = JSON.stringify(appVersion);
  const classic = replaceLabel(renderer.slice(a, b), classicOld,
    '      version: ' + version + ',');
  // Retain the existing selector hook and its position; change only its label.
  const silver = replaceLabel(renderer.slice(b, c), silverOld,
    '  const version2 = useStore$1((s) => ' + version + ');');
  if (classic.original !== silver.original) {
    throw new Error('Partially upgraded footer labels; review the packed renderer');
  }
  return renderer.slice(0, a) + classic.text + silver.text + renderer.slice(c);
}
