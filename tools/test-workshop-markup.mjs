import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { upgradeWorkshopMarkup } from './workshop-markup-upgrade.mjs';

const ui = readFileSync(process.env.SILVERNIA_TEST_UI_SOURCE ?? new URL('../toolbox/workshop_detail_ui.js', import.meta.url), 'utf8');
const a = ui.indexOf('const SP_BLOCK_TAGS = new Set(');
const start = a === -1 ? ui.indexOf('function spHtmlUnits(html)') : a;
const helper = ui.slice(start, ui.indexOf('async function spTranslateParts', start));
function text(value) { return { nodeType: 3, textContent: value }; }
function element(name, props, ...children) {
  const node = {
    nodeType: 1, tagName: name.toUpperCase(), attrs: { ...props }, childNodes: children,
    querySelector() { return null; },
    insertBefore(child, ref) { this.childNodes.splice(this.childNodes.indexOf(ref), 0, child); child.parentNode = this; },
    get textContent() { return this.childNodes.map((c) => c.textContent).join(''); },
    get innerHTML() { return this.childNodes.map(serialize).join(''); }
  };
  for (const child of children) {
    child.parentNode = node;
    child.remove = () => {
      const parent = child.parentNode;
      parent.childNodes.splice(parent.childNodes.indexOf(child), 1);
      child.parentNode = undefined;
    };
  }
  return node;
}
function serialize(n) {
  if (n.nodeType === 3) return n.textContent.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
  const tag = n.tagName.toLowerCase();
  const attrs = Object.entries(n.attrs).map(([k, v]) => ` ${k}="${v}"`).join('');
  return `<${tag}${attrs}>${n.innerHTML}</${tag}>`;
}
function units(...children) {
  const body = element('body', {}, ...children);
  class DOMParser { parseFromString() { return { body, createTextNode: text }; } }
  return { body, translation: runInNewContext(`${helper}\nspHtmlUnits('synthetic')`, { DOMParser }) };
}

test('translating a guide preserves link destination, formatting, and surrounding text', () => {
  const link = element('a', { href: '#guide' }, text('guide'));
  const bold = element('strong', {}, text('now'));
  const { body, translation } = units(element('p', {}, text('  Read '), link, text(' '), bold, text('!')));
  const words = { Read: 'Đọc', guide: 'hướng dẫn', now: 'ngay' };
  translation.apply(Array.from(translation.texts, (word) => words[word] ?? 'dịch toàn bộ'));
  assert.equal(body.innerHTML, '<p>  Đọc <a href="#guide">hướng dẫn</a> <strong>ngay</strong>!</p>');
  assert.ok(link.parentNode && bold.parentNode);
});

test('keeps nested excluded content, attributes and markup-like translations as text', () => {
  const { body, translation } = units(
    element('p', {}, text('Title'), element('em', {}, element('code', {}, text('KeepCode')))),
    element('pre', {}, text('Do not translate')), element('img', { alt: 'KeepAttr' })
  );
  assert.deepEqual(Array.from(translation.texts), ['Title']);
  translation.apply(['<b>Tiêu đề</b>']);
  assert.equal(body.innerHTML, '<p>&lt;b&gt;Tiêu đề&lt;/b&gt;<em><code>KeepCode</code></em></p><pre>Do not translate</pre><img alt="KeepAttr"></img>');
});

test('unchanged, empty and missing translations preserve original whitespace', () => {
  const { body, translation } = units(
    element('span', {}, text('  keep   text ')),
    element('em', {}, text('missing')), text(' keep me ')
  );
  const before = body.innerHTML;
  translation.apply(['keep text', '']);
  assert.equal(body.innerHTML, before);
});

test('packaged helper upgrade is idempotent, ignores unrelated sources and refuses unknown changes', () => {
  assert.equal(upgradeWorkshopMarkup(ui, ui), ui);
  assert.equal(upgradeWorkshopMarkup('const unrelated = 1;', ui), 'const unrelated = 1;');
  const unknown = ui.replace('function spHtmlUnits(html) {', 'function spHtmlUnits(html) { /* upstream edit */');
  assert.throws(() => upgradeWorkshopMarkup(unknown, ui), /Unknown packed/);
});
