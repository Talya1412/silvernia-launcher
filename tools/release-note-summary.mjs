import { createHash } from 'node:crypto';

const marker = 'function releaseNotesSummary(notes, lang) {';
const knownSha = '7a2a0b1a5dd54b2d3e638b14bf23fdcd21ab9979d1bc271f1c469ef1ab027729';
const oldLine = String.raw`    const line = raw.trim().replace(/^[#\-*•·\d.)\s]+/, "").trim();`;
const previousLine = String.raw`    const line = raw.trim().replace(/^(?:(?:#{1,6}|[-+*]|\d{1,9}[.)])(?:\s+|$)|[•·]\s*)+/, "").trim();`;
const newLine = String.raw`    const line = (/^ {0,3}#{1,6}[ \t]/.test(raw) ? raw.replace(/[ \t]#+[ \t]*\r?$/, "") : raw).trim().replace(/^(?:(?:#{1,6}|[-+*]|\d{1,9}[.)])(?:\s+|$)|[•·]\s*)+/, "").trim();`;
const oldReturn = '    if (line) return line;';
const newReturn = String.raw`    if (line && !/^(?:[.#*•·)\s-]+|(?:_\s*){3,})$/.test(line)) return line;`;

// Only migrate the verified passive release-note preview; unknown inputs are
// never rewritten just because a similarly named helper or regex is present.
export function upgradeReleaseNotesSummary(renderer) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0)
    throw new Error('Unrecognized release-notes summary layout');
  const body = renderer.slice(start, end + 2);
  const prior = body.replace(newLine, () => oldLine).replace(previousLine, () => oldLine).replace(newReturn, () => oldReturn);
  const hash = s => createHash('sha256').update(s.replace(/\r\n/g, '\n')).digest('hex');
  if (hash(prior) !== knownSha) throw new Error('Unrecognized release-notes summary; review before upgrading');
  const canonical = prior.replace(oldLine, () => newLine).replace(oldReturn, () => newReturn);
  if (body === canonical) return renderer;
  const previous = prior.replace(oldLine, () => previousLine).replace(oldReturn, () => newReturn);
  if (body !== prior && body !== previous) throw new Error('Partially upgraded release-notes summary');
  return renderer.slice(0, start) + canonical + renderer.slice(end + 2);
}
