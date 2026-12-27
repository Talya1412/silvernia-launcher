import { createHash } from 'node:crypto';

const marker = 'function Sidebar() {';
const before = 'f674ca6d19d3042d186a7a362fb6bfb8f141ff9099199a7c674839381e622d3a';
const after = '8a262a72545ae6efeefc72d21ec9d41a34497d37ecfc6c239a4dfcae12ba7b1c';
const digest = s => createHash('sha256').update(s.replace(/\r\n/g, '\n')).digest('hex');

// Passive current-page semantics for the two existing navigation layouts.
// This never changes an action handler, routing decision, visibility, or label.
export function upgradeSidebarCurrentPage(renderer) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0)
    throw new Error('Unrecognized sidebar layout');
  const body = renderer.slice(start, end + 2);
  const old = digest(body);
  if (old === after) return renderer;
  if (old !== before) throw new Error('Unrecognized sidebar component; review before upgrading');
  const updated = body.replace(/^([ \t]*)"aria-label": t2\(zh, en\),(\r?\n)/gm,
    (_, spaces, nl) => spaces + '"aria-label": t2(zh, en),' + nl +
      spaces + '"aria-current": page === id ? "page" : void 0,' + nl);
  if (digest(updated) !== after) throw new Error('Unexpected sidebar migration result');
  return renderer.slice(0, start) + updated + renderer.slice(end + 2);
}
