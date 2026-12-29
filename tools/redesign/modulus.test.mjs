import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { runInNewContext } from 'node:vm';
import { modulusAccess } from './modulus.mjs';

const file = process.env.SILVERNIA_MODULUS_BUNDLE ?? new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(file) && readFileSync(file, 'utf8');
const ui = source && (source.includes('function ModulusBar(') ? source : modulusAccess(source));
const home = 'https://modulus.top/mods/';
const mod = { id: 11231, gameId: 'silver-palace', pageUrl: 'https://invalid.example/' };

test('preview.3: exact-once LF/CRLF and valid module; Silver uses no native account panel', { skip: !ui }, () => {
  const parsed = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: ui, encoding: 'utf8' });
  assert.equal(parsed.status, 0, parsed.stderr);
  assert.throws(() => modulusAccess(ui), /anchor drift/);
  if (source !== ui) {
    const lf = source.replaceAll('\r\n', '\n');
    assert.equal(modulusAccess(lf).replaceAll('\n', '\r\n'), modulusAccess(lf.replaceAll('\n', '\r\n')));
    assert.throws(() => modulusAccess(source + 'const SP_WEB_SITES = {'), /anchor drift/);
  }
  assert.doesNotMatch(ui, /WorkshopAccess, \{ silver: true/);
  assert.match(ui, /SilverWorkshopWeb, \{ root,/);
  assert.match(ui, /SilverWebPane, \{ site: "modulus", active: true/);
  assert.equal(ui.split('jsxRuntimeExports.jsx(ModulusButton, { mod })').length, 3);
});

// Execute only the pure helpers and components, never the renderer or the website.
const code = readFileSync(new URL('./modulus.mjs', import.meta.url), 'utf8');
const helpers = (ui || code).split('function modulusPage(')[1].split(ui ? 'const SP_WEB_SITES' : 'export function modulusAccess')[0];
function render(lang) {
  const calls = [];
  const node = (_, props) => props;
  const api = runInNewContext(`function modulusPage(${helpers}\n({modulusPage, ModulusButton, ModulusBar})`, {
    jsxRuntimeExports: { jsx: node, jsxs: node }, useStore: select => select({ lang }),
    openInAppSite: (...args) => calls.push(args),
    spOpenUrl: url => calls.push(url), openSilverWorkshop: focus => calls.push(focus),
  });
  return { ...api, calls };
}

test('only real Silver MODULUS IDs become public URLs', () => {
  const { modulusPage } = render('en');
  assert.equal(modulusPage(mod), home + '?mod=11231');
  for (const id of ['1', '3#x', '9&x=2', 0, -1, 1.5, NaN, 2 ** 53]) {
    assert.equal(modulusPage({ ...mod, id }), null);
  }
  for (const catalogSource of ['gamebanana', 'nexus', 'untrusted']) {
    assert.equal(modulusPage({ ...mod, catalogSource }), null);
  }
  assert.equal(modulusPage({ ...mod, gameId: 'other' }), null);
});

for (const [lang, label, limit] of [['vi', /Đăng nhập/, /Không tự/], ['en', /Sign in/, /No automatic/], ['zh', /登录/, /不会自动/]]) {
  test(`${lang}: explicit sign-in, public browser handoff and limitations`, () => {
    const { ModulusButton, ModulusBar, calls } = render(lang);
    const login = ModulusButton({});
    const view = ModulusButton({ mod });
    const event = { stopPropagation() {} };
    assert.match(login.children, label);
    assert.deepEqual(calls, []);
    login.onClick(event);
    view.onClick(event);
    assert.deepEqual(calls, [['modulus', home], ['modulus', home + '?mod=11231']]);
    for (const landing of [home + '?mod=11231', home + '?mod=3&x=2', 'custom://modulus.top', 'https://modulus.top/account']) {
      const bar = ModulusBar({ landing });
      assert.match(bar.children.find(x => x.type !== 'button').children, limit);
      const before = calls.length;
      bar.children.at(-1).onClick();
      assert.equal(calls.length, before + 1);
      assert.equal(calls.at(-1), landing === home + '?mod=11231' ? landing : home);
    }
  });
}

test('native app grants its launcher commands only to the local main view', () => {
  const cap = JSON.parse(readFileSync(new URL('../../app/capabilities/default.json', import.meta.url), 'utf8'));
  assert.deepEqual(cap.webviews, ['main']);
  assert.equal(cap.local, true);
  assert.equal(cap.remote, undefined);
});
