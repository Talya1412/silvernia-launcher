// i18n audit: node audit_i18n.cjs <patched bundle> [outdir]
const fs = require('fs');
const path = require('path');
const vm = require('vm');
let ts = null;
for (const id of ['typescript', path.join(process.env.APPDATA || '', 'npm/node_modules/typescript')]) {
  try { ts = require(id); break; } catch {}
}
if (!ts) { console.log('audit skipped: typescript is not installed'); process.exit(0); }

const [, , file, out] = process.argv;
const src = fs.readFileSync(file, 'utf8');
const head = src.indexOf('globalThis.__SP_EN=');
const tail = src.indexOf('globalThis.__SP_GUARD = function', head);
const end = src.indexOf('})();', tail) + 5;
if (head < 0 || tail < 0) throw new Error('i18n runtime not found in bundle');
const ctx = { navigator: { language: 'en' }, document: { documentElement: {} } };
vm.createContext(ctx);
vm.runInContext(src.slice(head, end), ctx);

const ignore = JSON.parse(fs.readFileSync(path.join(__dirname, 'audit_ignore.json'), 'utf8'))
  .map((r) => ({ ...r, re: new RegExp(r.re, r.flags || '') }));
const HAN = /[\u4e00-\u9fff]/;
const VI = /[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/i;
const ENGLISH = /\b(the|is|are|to|of|and|not|your|this|with|for|no|can|cannot|could|please|failed|was|were|from|after|before|when|has|have)\b.*\b[a-z]{2,}|\b[a-z]{2,}\b.*\b(the|is|are|to|of|and|not|your|this|with|for|can|cannot|could|please|failed|was|were|from|after|before|when|has|have)\b/i;
const sf = ts.createSourceFile('x.js', src, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const txt = (n) => {
  if (ts.isStringLiteralLike(n)) return n.text;
  if (ts.isTemplateExpression(n)) {
    let s = n.head.text;
    n.templateSpans.forEach((p, i) => (s += '{' + i + '}' + p.literal.text));
    return s;
  }
  return null;
};
const sample = (s) => s.replace(/\{\d+\}/g, '7');
const parts = (n) => {
  if (ts.isParenthesizedExpression(n)) return parts(n.expression);
  if (ts.isConditionalExpression(n)) return [...parts(n.whenTrue), ...parts(n.whenFalse)];
  if (ts.isBinaryExpression(n)) return [...parts(n.left), ...parts(n.right)];
  return txt(n) != null ? [n] : [];
};
const line = (n) => sf.getLineAndCharacterOfPosition(n.getStart()).line + 1;
const miss = { en: {}, vi: {}, src: {}, han: {} };
const ignored = {};
const seen = new Set();
const skip = (keys, at) => {
  const hit = ignore.find((r) => keys.some((k) => r.re.test(k)));
  if (!hit) return false;
  (ignored[hit.reason] = ignored[hit.reason] || []).push([keys[0].slice(0, 200), at]);
  return true;
};

const pair = (a, b) => {
  const za = parts(a), vb = parts(b);
  const mark = (n) => { seen.add(n); ts.forEachChild(n, mark); };
  mark(a);
  mark(b);
  const many = za.length === vb.length ? za.map((x, i) => [x, vb[i]]) : za.map((x) => [x, vb[0]]);
  for (const [x, y] of many) {
    const z = txt(x), v = y ? txt(y) : z;
    if (!HAN.test(z) && !VI.test(z) && !VI.test(v)) continue;
    const zs = sample(z), vs = sample(v);
    if (skip([z, v], line(x))) continue;
    const en = ctx.__SP_TR('en', zs, vs);
    if (HAN.test(en) || VI.test(en)) miss.en[z] = [v, line(x)];
    const vi = ctx.__SP_TR('vi', zs, vs);
    if (HAN.test(vi) || (!VI.test(vi) && (ENGLISH.test(vi) || (process.env.AUDIT_STRICT && /[a-z]{2,} [a-z]{2,}/.test(vi))))) miss.vi[z] = [v, line(x)];
    const zh = ctx.__SP_TR('zh', zs, vs);
    if (VI.test(zh)) miss.src[z] = [v, line(x)];
  }
};

function visit(n) {
  if ((ts.isCallExpression(n) || ts.isNewExpression(n)) && n.arguments?.length >= 2) {
    const call = n.expression.getText();
    const args = call === 'globalThis.__SP_TR' ? n.arguments.slice(1) : n.arguments;
    for (let i = 0; i + 1 < args.length; i++) {
      const a = parts(args[i]), b = parts(args[i + 1]);
      if (a.length && b.length && a.some((x) => HAN.test(txt(x))) && !b.some((x) => HAN.test(txt(x)))) { pair(args[i], args[i + 1]); break; }
    }
  }
  if (ts.isObjectLiteralExpression(n)) {
    const g = (k) => n.properties.find((p) => ts.isPropertyAssignment(p) && (p.name.text === k))?.initializer;
    const z = g('zh') || g('zh-CN'), e = g('en') || g('en-US'), v = g('vi');
    if (z && (e || v)) pair(z, v || e);
  }
  if (ts.isArrayLiteralExpression(n) && n.elements.length === 2) {
    const [a, b] = n.elements.map((e) => parts(e)[0]);
    if (a && b && HAN.test(txt(a)) && !HAN.test(txt(b)) && /[A-Za-z]{3,} [A-Za-z]{2,}/.test(txt(b))) pair(n.elements[0], n.elements[1]);
  }
  ts.forEachChild(n, visit);
}
visit(sf);

const threeWay = (n) => {
  for (let c = n; c.parent; c = c.parent) {
    const p = c.parent;
    if (ts.isConditionalExpression(p) && c !== p.condition && /=== "(vi|zh)"/.test(p.condition.getText())) return true;
  }
  return false;
};

(function leaf(n) {
  const t = ts.isStringLiteralLike(n) || ts.isTemplateExpression(n) ? txt(n) : null;
  if (t != null && !threeWay(n) && !seen.has(n) && t.length < 600 && n.getStart() > end && (HAN.test(t) || VI.test(t)) && !(ts.isPropertyAssignment(n.parent) && n.parent.name === n)) {
    const s = sample(t);
    if (!skip([t], line(n))) {
      const at = [n.parent.getText().slice(0, 100).replace(/\s+/g, ' '), line(n)];
      if (HAN.test(t)) {
        if (HAN.test(ctx.__SP_TR('en', s, s)) || HAN.test(ctx.__SP_TR('vi', s, s))) miss.han[t] = at;
      } else if (VI.test(ctx.__SP_TR('en', s, s)) || VI.test(ctx.__SP_TR('zh', s, s))) miss.src[t] = at;
    }
  }
  ts.forEachChild(n, leaf);
})(sf);

let total = 0;
for (const k of Object.keys(miss)) total += Object.keys(miss[k]).length;
if (out) {
  fs.mkdirSync(out, { recursive: true });
  for (const k of Object.keys(miss)) fs.writeFileSync(`${out}/${k}.json`, JSON.stringify(miss[k], null, 1));
  fs.writeFileSync(`${out}/ignored.json`, JSON.stringify(ignored, null, 1));
}
console.log(`${path.basename(file)}: unresolved en=${Object.keys(miss.en).length} vi=${Object.keys(miss.vi).length} src=${Object.keys(miss.src).length} han=${Object.keys(miss.han).length} ignored=${Object.values(ignored).reduce((a, b) => a + b.length, 0)}`);
process.exit(total ? 1 : 0);
