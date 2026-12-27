import { createHash } from 'node:crypto';

const startMarker = 'function parseAnnouncementsPayload(raw) {';
const before = 'd839f1cefb7081b963c39700e8ec8d66b9c2bef6c172c4e8cc8b16a04bcab5f3';
const after = 'fe8dc10b066df7649261499994cfc68d96e1661d010f67b29e96e9dda6ee0070';
const digest = s => createHash('sha256').update(s.replace(/\r\n/g, '\n')).digest('hex');

// A rejected entry must not reserve its id. Only move the existing seen-set
// update, after all existing content checks; do not change the admission rules.
export function upgradeAnnouncementDedupe(renderer) {
  const i = renderer.indexOf(startMarker);
  if (i < 0) return renderer;
  const j = renderer.indexOf('\n}', i);
  if (j < 0 || renderer.indexOf(startMarker, i + startMarker.length) >= 0)
    throw new Error('Unrecognized announcements parser layout');
  const body = renderer.slice(i, j + 2);
  const hash = digest(body);
  if (hash === after) return renderer;
  if (hash !== before) throw new Error('Unrecognized announcements parser; review before upgrading');
  const fixed = body.replace(/^    seen2\.add\(id\);\r?\n/m, '')
    .replace(/^(    if \(!content && images2\.length === 0 && codes\.length === 0\) continue;)(\r?\n)/m,
      (_, guard, nl) => guard + nl + '    seen2.add(id);' + nl);
  if (digest(fixed) !== after) throw new Error('Unexpected announcements parser migration result');
  return renderer.slice(0, i) + fixed + renderer.slice(j + 2);
}
