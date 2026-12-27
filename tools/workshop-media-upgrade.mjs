import { createHash } from 'node:crypto';

const blocks = [
  ['function spBbcodeToHtml(input)', 'function spPlainHtml(', ['308e1ad6bb86cf066926d26144ea83352e158d35598707e02305e4cee8f4e58e', '02e3e77bc42316b97868ba952552d7fa0dc15740066fa03fa05cae74129985c9', '7334b9000dce63362a917ca7ff70ac7da90599bce1f7cf6c8af68ac535c9d375']],
  ['function spPlainHtml(', 'function spBodyHtml(', ['388e551a304ba387892967c88b27cbaf7ac6a0b8d396c8230e8e1eda4fa3eb62', '733f6689fa27b986173648e1754e6c51a000eeb42a121e6d84ad4ce933c87f28']],
  ['const SP_RICH_TAGS =', 'function spCollectionEn(', ['00bfb32dbfd629851489a1c9d7926988894ad4899d814ca0c005a2769f2fa243', 'c14acefcf83164dbe2b6fd5389acd9b7a33b0a942bfc7eff3a67ea1eca7bd0bd', '6f81e78402d96efdfd14b94edc09b20146da29fc0e2710d01b500fd1a12061c8']]
];
const canon = (s) => s.replace(/\r\n/g, '\n').trim();

export function upgradeWorkshopMedia(renderer, template) {
  if (!renderer.includes('function spHtmlUnits(html)')) return renderer;
  for (const [start, end, hashes] of blocks) {
    const a = renderer.indexOf(start), b = renderer.indexOf(end, a);
    const ta = template.indexOf(start), tb = template.indexOf(end, ta);
    if (a < 0 || b < 0 || ta < 0 || tb < 0 || renderer.indexOf(start, a + start.length) >= 0) {
      throw new Error('Unrecognized packed workshop media layout');
    }
    const current = canon(renderer.slice(a, b)), expected = canon(template.slice(ta, tb));
    if (current === expected) continue;
    if (!hashes.includes(createHash('sha256').update(current).digest('hex'))) {
      throw new Error('Unknown packed workshop media source; review its changes before upgrading');
    }
    const eol = renderer.slice(a, b).includes('\r\n') ? '\r\n' : '\n';
    renderer = renderer.slice(0, a) + expected.replace(/\n/g, eol) + eol + renderer.slice(b);
  }
  return renderer;
}
