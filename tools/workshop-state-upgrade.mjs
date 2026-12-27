import { createHash } from 'node:crypto';

const oldStart = 'function spDetailParts(data, tab, desc)';
const newStart = 'const spDetailRecord = (v)';
const end = 'function WorkshopDetail(props)';
const expectedHashes = [
  'de7bc9590485e04455c4fec0cef8447a88cb724fb93c3d19dd891a9bd4c62bf3', // packed 1.7.6.11
  '6d7d69d0176911b6cd79216d981db7b5972607d7edf54240a69e7b140ddd4706', // exact previous state patch
  '671b283399249ac26c4184c5c0c314f28eb8660f1f4a64046301a47438a2753d', // exact previous media patch
  '9a9b7b6a6dce618258820b14ec255637cf0ede4e7af184d311eb3cee3b6b22c0', // exact previous accessibility patch
  'fe37e6459d04f4b76267f080cb64be5ffbc176ea78617bf08f770b10a2f89a54', // exact committed fallback patch
  '885a36df58cd18b943e586a404197914ba1aea7172c8f57614daf21f57c73edd', // exact committed cache patch
  '0d42b8be46f700a16699def3615eb8905003be346d305e198e4a6c8f74522a1a', // exact committed thumbnail patch
  'd28ae964ebb20afa1261e62e2bf53d6ab1fcd486ed0b234df505e0f8b4085da2'  // exact committed cancellation patch
];
const canon = (s) => s.replace(/\r\n/g, '\n').trim();

export function upgradeWorkshopDetailState(renderer, template) {
  const oldAt = renderer.indexOf(oldStart);
  if (oldAt < 0) return renderer;
  const newAt = renderer.indexOf(newStart);
  const at = newAt < 0 ? oldAt : newAt;
  const stop = renderer.indexOf(end, oldAt);
  const templateAt = template.indexOf(newStart);
  if (stop < 0 || templateAt < 0 || renderer.indexOf(oldStart, oldAt + oldStart.length) >= 0) {
    throw new Error('Unrecognized packed workshop detail layout');
  }
  const current = canon(renderer.slice(at, stop)), expected = canon(template.slice(templateAt));
  if (current === expected) return renderer;
  if (!expectedHashes.includes(createHash('sha256').update(current).digest('hex'))) {
    throw new Error('Unknown packed workshop detail state; review its changes first');
  }
  const eol = renderer.slice(at, stop).includes('\r\n') ? '\r\n' : '\n';
  return renderer.slice(0, at) + expected.replace(/\n/g, eol) + eol + renderer.slice(stop);
}
