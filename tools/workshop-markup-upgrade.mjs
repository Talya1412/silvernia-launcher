import { createHash } from 'node:crypto';
import { upgradeWorkshopLongLines } from './workshop-long-lines-upgrade.mjs';
import { upgradeWorkshopMedia } from './workshop-media-upgrade.mjs';
import { upgradeWorkshopDetailState } from './workshop-state-upgrade.mjs';

// The input renderer comes from a versioned local package. Do not overwrite
// changes from an unknown upstream version merely because the function is named alike.
const marker = 'function spHtmlUnits(html)';
const endMarker = 'async function spTranslateParts';
const oldPrefix = 'const SP_BLOCK_TAGS = new Set(';
const oldHash = '70a915b48bbeb96e6c1c90b75200858d094e8a8293677af52308df9e90e5da85';
const canonical = (s) => s.replace(/\r\n/g, '\n').trim();
function block(s) {
  const start = s.indexOf(marker);
  const end = s.indexOf(endMarker, start);
  if (start < 0 || end < 0 || s.indexOf(marker, start + marker.length) >= 0) {
    throw new Error('Unrecognized workshop translation helper layout');
  }
  const prefix = s.lastIndexOf(oldPrefix, start);
  const begin = prefix >= 0 && !s.slice(prefix, start).trimEnd().includes('\n') ? prefix : start;
  return { begin, end, body: canonical(s.slice(begin, end)) };
}
export function upgradeWorkshopMarkup(renderer, template) {
  if (!renderer.includes(marker)) return renderer;
  const target = block(renderer);
  const expected = block(template).body;
  if (target.body === expected) return renderer;
  if (createHash('sha256').update(target.body).digest('hex') !== oldHash) {
    throw new Error('Unknown packed workshop translation helper; update the source or review its changes first');
  }
  const eol = renderer.slice(target.begin, target.end).includes('\r\n') ? '\r\n' : '\n';
  return renderer.slice(0, target.begin) + expected.replace(/\n/g, eol) + eol + renderer.slice(target.end);
}

export function upgradeWorkshopRenderer(renderer, template) {
  return upgradeWorkshopDetailState(upgradeWorkshopMedia(upgradeWorkshopLongLines(upgradeWorkshopMarkup(renderer, template), template), template), template);
}
