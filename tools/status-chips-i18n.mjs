// The sp-adv-meta status chips on the DLSS5 page rendered hardcoded vietnamese
// literals in every locale ("Độ trễ thấp" / "RT Bật" / "RT Tắt" / "Đã vá VRAM").
// The translation table already carries the entries — the chips just never went
// through t2(). Wrap them like every other label in the bundle.
const pairs = [
  {
    old: 'status.lowLatency ? "Độ trễ thấp" : null',
    next: 'status.lowLatency ? t2("低延迟", "Độ trễ thấp") : null',
  },
  {
    old: 'status.rayTracing ? "RT Bật" : status.rayTracing === false ? "RT Tắt" : null',
    next: 'status.rayTracing ? t2("光追开", "RT Bật") : status.rayTracing === false ? t2("光追关", "RT Tắt") : null',
  },
  {
    old: 'status.mfgAddon && status.mfgPatched ? "Đã vá VRAM" : null',
    next: 'status.mfgAddon && status.mfgPatched ? t2("显存已解锁", "Đã vá VRAM") : null',
  },
];

function countOf(text, needle) {
  let n = 0;
  let i = 0;
  for (;;) {
    const at = text.indexOf(needle, i);
    if (at < 0) return n;
    n++;
    i = at + needle.length;
  }
}

export function upgradeStatusChipsI18n(renderer) {
  let out = renderer;
  for (const { old, next } of pairs) {
    const olds = countOf(out, old);
    const news = countOf(out, next);
    if (olds === 1 && news === 0) {
      out = out.replace(old, next);
    } else if (olds === 0 && news === 1) {
      // already upgraded — idempotent pass-through
    } else {
      throw new Error('Unrecognized or ambiguous status chip expression; review the packed renderer: ' + old.slice(0, 60));
    }
  }
  // t2 must be defined before the chips render in module order — the chips live
  // deep inside the app components while t2 is a module-level const used by every
  // component around them, so the reference is always in scope. Guard anyway:
  if (!out.includes('const t2 = (zh, vi) =>')) {
    throw new Error('t2 translator not found; review the packed renderer');
  }
  return out;
}
