import { createHash } from 'node:crypto';

const signature = 'function accountDate(value, lang) {';
const oldLine = 'return new Date(local).toLocaleDateString(lang === "zh" ? "zh-CN" : "vi-VN");';
const priorLine = 'return new Date(local).toLocaleDateString(globalThis.__SP_LOC(lang));';
const newLine = 'return new Date(local).toLocaleDateString(typeof globalThis.__SP_LOC === "function" ? globalThis.__SP_LOC(lang) : lang === "zh" ? "zh-CN" : "vi-VN");';
const legacyHash = '4542419901c208da4b3b886ebc9b4f962104bcd5470d09e0fc27883d03313dcc';

// Do not rewrite date parsing or change another formatter with similar text.
export function upgradeAccountDateLocale(renderer) {
  const start = renderer.indexOf(signature);
  if (start < 0) return renderer;
  const end = renderer.indexOf('\n}',start);
  if (end < 0 || renderer.indexOf(signature,start + signature.length) >= 0)
    throw new Error('Unrecognized account date formatter layout');
  const body = renderer.slice(start,end+2);
  const legacy = body.replace(newLine,oldLine).replace(priorLine,oldLine).replace(/\r\n/g,'\n');
  if (createHash('sha256').update(legacy).digest('hex') !== legacyHash)
    throw new Error('Unrecognized account date formatter; review before upgrading');
  if (body.includes(newLine)) return renderer;
  return renderer.slice(0,start) + body.replace(body.includes(priorLine) ? priorLine : oldLine,newLine) + renderer.slice(end+2);
}
