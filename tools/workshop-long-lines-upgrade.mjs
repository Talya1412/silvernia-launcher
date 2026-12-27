import { createHash } from 'node:crypto';

const oldMarker = 'async function spTranslateLines(';
const newMarker = 'const SP_TRANSLATION_LIMIT =';
const lineEnd = 'function spHtmlUnits(html)';
const linePriors = [
  '1967e2dc51ef06bba9fa65504d17d1feda6535c6bb2843304a7c574084e2b73d', // packed 1.7.6.11
  '05a5dca91c466cc0560e4ae886a31583524671f74d3c5df5a7f7f27c4a3df119', // previous long-line fix
  'bcd6b94152302bc5f4361e8a97debd4f8a37d5811cc9cb7bfb951b700187f25e'  // previous cancellation fix
];
const textStart = 'async function spTranslateText(';
const textPriors = ['707df500c59cb798db4a5975a0716576b72d1705e100ddeae20c0cef4e2a1836'];
const assemblyStart = 'async function spTranslateParts(';
const assemblyEnd = 'const SP_RICH_TAGS =';
const assemblyPriors = ['2384802092efbb6c7cb2fb300691f11540c1785090998ff59c403a10bac8d78f'];
const canon = (s) => s.replace(/\r\n/g, '\n').trim();

function replaceKnown(renderer, template, old, start, end, priors) {
  const oldAt = renderer.indexOf(old), newAt = renderer.indexOf(start);
  const at = newAt < 0 ? oldAt : newAt;
  const stop = renderer.indexOf(end, oldAt);
  const ta = template.indexOf(start), tb = template.indexOf(end, ta);
  if (oldAt < 0 || stop < 0 || ta < 0 || tb < 0 || renderer.indexOf(old, oldAt + old.length) >= 0) {
    throw new Error('Unrecognized packed workshop translation helper layout');
  }
  const current = canon(renderer.slice(at, stop)), expected = canon(template.slice(ta, tb));
  if (current === expected) return renderer;
  if (!priors.includes(createHash('sha256').update(current).digest('hex'))) {
    throw new Error('Unknown packed translation helper; review upstream changes first');
  }
  const eol = renderer.slice(at, stop).includes('\r\n') ? '\r\n' : '\n';
  return renderer.slice(0, at) + expected.replace(/\n/g, eol) + eol + renderer.slice(stop);
}

// Used after markup migration, which removes the old SP_BLOCK_TAGS.
export function upgradeWorkshopLongLines(renderer, template) {
  if (!renderer.includes(lineEnd)) return renderer;
  renderer = replaceKnown(renderer, template, oldMarker, newMarker, lineEnd, linePriors);
  renderer = replaceKnown(renderer, template, textStart, textStart, newMarker, textPriors);
  return replaceKnown(renderer, template, assemblyStart, assemblyStart, assemblyEnd, assemblyPriors);
}
