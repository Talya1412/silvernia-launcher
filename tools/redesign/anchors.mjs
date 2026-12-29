// Shared exact-once, CRLF-aware replacement helper for all renderer transforms.
// Anchor drift (zero or multiple matches) must stop the build, never pass silently.
export function onceEol(s, a, b) {
  const eol = s.includes('\r\n') ? '\r\n' : '\n';
  const norm = (x) => x.replace(/\r\n/g, '\n');
  const aa0 = norm(a), bb0 = norm(b);
  const aa = eol === '\n' ? aa0 : aa0.replace(/\n/g, eol);
  const bb = eol === '\n' ? bb0 : bb0.replace(/\n/g, eol);
  if (s.split(aa).length !== 2) throw Error('Renderer anchor drift: ' + aa.slice(0, 80));
  return s.replace(aa, () => bb);
}
