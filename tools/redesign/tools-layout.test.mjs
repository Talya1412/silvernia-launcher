import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { toolsLayout } from './tools-layout.mjs';

const source = `function before() {}
function SpModTools$ember({ mods }) {
  const jx = jsxRuntimeExports;
  return jx.jsxs(jsxRuntimeExports.Fragment, { children: [
    // ---------------- SPF panel ----------------
    jx.jsx(Panel$1, {}, "spf")
  ] });
}
`;

test('toolsLayout inserts one localized jump bar at the start of Mod Tools render', () => {
  const out = toolsLayout(source);
  assert.ok(out.indexOf('function SpToolsNav$ember()') < out.indexOf('function SpModTools$ember('));
  assert.ok(out.indexOf('jx.jsx(SpToolsNav$ember, {}, "sp-tools-nav"),') < out.indexOf('// ---------------- SPF panel ----------------'));
  for (const text of ['笔记', 'Sổ tay', 'Notes', '检查', 'Kiểm tra', 'Review', '整合包', 'Gói', 'Packs', '助手', 'Trợ lý', 'Assistant', '二分', 'Phân tách', 'Bisect', '加载器', 'Bộ nạp', 'Loader', '备份', 'Sao lưu', 'Backup']) {
    assert.ok(out.includes(text), text);
  }
  for (const id of ['notebook', 'review', 'packs', 'assistant', 'spf', 'bisect', 'loader', 'backup']) {
    assert.ok(out.includes(`id: '${id}'`), id);
  }
  assert.match(out, /MutationObserver/);
  assert.match(out, /prefers-reduced-motion: reduce/);
  assert.match(out, /panel\.focus\(\{ preventScroll: true \}\)/);
});

test('toolsLayout follows CRLF and fails closed on missing or duplicate anchors', () => {
  const crlf = toolsLayout(source.replaceAll('\n', '\r\n'));
  assert.doesNotMatch(crlf, /(?<!\r)\n/);
  assert.throws(() => toolsLayout(''), /anchor drift/);
  assert.throws(() => toolsLayout(source + source), /anchor drift/);
  assert.throws(() => toolsLayout(toolsLayout(source)), /Duplicate tools layout transform/);
});

test('jump-bar stylesheet is scoped and carries compact overflow guards', () => {
  const css = readFileSync(new URL('../../app/redesign/tools-layout.css', import.meta.url), 'utf8');
  assert.match(css, /\.silver-mode \.silver-view \.sp-tools-nav/);
  assert.match(css, /flex-wrap: wrap/);
  assert.match(css, /1024x648/);
  assert.match(css, /1280x800/);
  assert.match(css, /@media \(max-width: 1100px\), \(max-height: 700px\)/);
  assert.match(css, /@media \(max-width: 1280px\) and \(max-height: 820px\)/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.doesNotMatch(css, /(^|\n)\s*(html|body|:root)\s*[{,]/);
  assert.doesNotMatch(css, /overflow-x:\s*(auto|scroll|hidden)/);
});
