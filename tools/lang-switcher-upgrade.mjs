import { createHash } from 'node:crypto';

const marker = 'function SpLangSwitcher() {';
const legacySha = '554135e2775a76ab06d58d7a5ab1725b156acde7d73dcd6b58b4563a7fc145d8';
const canonical = (s) => s.replace(/\r\n/g, '\n').trim();

// Only replace the known, top-level title-bar language switcher. Refuse
// unknown/ambiguous input instead of modifying unrelated renderer code.
export function upgradeLangSwitcher(renderer, template) {
  const start = renderer.indexOf(marker);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}', start);
  if (end < 0 || renderer.indexOf(marker, start + marker.length) >= 0) {
    throw new Error('Unrecognized language switcher layout');
  }
  const from = renderer.slice(start, end + 2);
  const current = canonical(from), target = canonical(template);
  if (!target.startsWith(marker) || !target.endsWith('\n}')) throw new Error('Invalid language switcher template');
  if (current === target) return renderer;
  if (createHash('sha256').update(current).digest('hex') !== legacySha) {
    throw new Error('Unrecognized language switcher; review before upgrading');
  }
  const nl = from.includes('\r\n') ? '\r\n' : '\n';
  return renderer.slice(0, start) + target.replace(/\n/g, nl) + renderer.slice(end + 2);
}
