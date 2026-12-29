import assert from 'node:assert/strict';
import test from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { redesign, shell, home, pages, vfx, once, silverAboutFrom } from './index.mjs';
import { modTools, bisectStart, advance, roundTarget, sameNames, sessionState, validSession } from './mod-tools.mjs';
import * as F from './fixture-fragments.mjs';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

function fixture(eol = '\n') {
  const joined = [
    F.navEntries,
    F.navAbout,
    F.spEn,
    F.shellBlock,
    'function HomeBrand({ status }) {',
    F.homeKick,
    F.homeLeft,
    F.homeRight,
    F.filterRow,
    F.diagRows,
    F.aboutExclusion,
    F.silverPagesHead,
    F.silverPagesTail,
    F.aboutFn,
    F.aboutFnEnd,
    F.modGrid,
    F.vfxBoot,
    F.pageEffect,
    F.workspaceHead,
    F.tabsTail,
    F.tabBranch,
    F.disabledLine,
    F.playAnchor,
    F.queueBanner,
  ].join('\n');
  return eol === '\n' ? joined : joined.replace(/\n/g, eol);
}

test('once() throws on drift (zero or two matches)', () => {
  assert.throws(() => once('nothing here', 'anchor', 'x'), /anchor drift/i);
  assert.throws(() => once('anchor anchor', 'anchor', 'x'), /anchor drift/i);
  assert.equal(once('one anchor here', 'anchor', 'X'), 'one X here');
});

test('shell regroups nav ids into the spec groups in ordered-map order', () => {
  const out = shell(fixture());
  assert.ok(out.includes('["home", "mods"].map((id) => NAV.find'));
  assert.ok(out.includes('["frame", "filters", "presets"].map((id) => NAV.find'));
  assert.ok(out.includes('["keys", "sptools", "wikivn"].map((id) => NAV.find'));
  assert.ok(out.includes('["diag", "restore", "update"].map((id) => NAV.find'));
  assert.ok(out.includes('nav-group nav-bottom'));
  const bottomAt = out.indexOf('nav-group nav-bottom');
  assert.ok(out.indexOf('toggle', bottomAt) > bottomAt, 'toggle inside bottom group');
  const seq = ['["home", "mods"]', '["frame", "filters", "presets"]', '["keys", "sptools", "wikivn"]', '["diag", "restore", "update"]', 'nv.page === "about"']
    .map((x) => out.indexOf(x));
  for (let i = 1; i < seq.length; i++) assert.ok(seq[i] > seq[i - 1], 'group order preserved');
  assert.ok(!out.includes('withIcons(PRIMARY_NAV).map(item22)'));
});

test('shell emits bilingual captions and injects the missing en overlay entry', () => {
  const out = shell(fixture());
  assert.ok(out.includes('t2("画质", "ĐỒ HỌA")'));
  assert.ok(out.includes('t2("工具", "CÔNG CỤ")'));
  assert.ok(out.includes('t2("系统", "HỆ THỐNG")'));
  assert.ok(out.includes('"工具":"TOOLS"'));
});

test('home strips kicker, english line, ornament and intro', () => {
  const out = home(fixture());
  assert.ok(!out.includes('h-kick'));
  assert.ok(!out.includes('THE SILVER PALACE · RESHADE DLSS5'));
  assert.ok(!out.includes('h-orn'));
  assert.ok(!out.includes('h-intro'));
});

test('pages adds the filter disclosure button and gates facets', () => {
  const out = pages(fixture());
  assert.ok(out.includes('facetsOpen'));
  assert.ok(out.includes('prefs.facetsOpen &&'));
  assert.ok(out.includes('Bộ lọc'));
});

test('pages collapses diagnostics ok rows into details, preserving renderItem keys', () => {
  const out = pages(fixture());
  assert.ok(out.includes('ember-ok'));
  assert.ok(out.includes('renderItem'));
  assert.ok(!out.includes('shown.map((it) =>'), 'raw shown.map replaced');
  assert.ok(out.includes('shown.filter((it) => it.status === "ok").map(renderItem)'));
  assert.ok(out.includes('] }, it.id)'), 'key argument preserved');
});

test('pages routes about into the silver shell', () => {
  const out = pages(fixture());
  assert.ok(out.includes('function SilverAboutPage$ember'));
  assert.ok(out.includes('about: SilverAboutPage$ember'));
  assert.ok(!out.includes('page !== "about"'));
  // silver widgets substituted, azur ones gone from the silver about
  const silver = silverAboutFrom(fixture());
  assert.ok(!/jsxRuntimeExports\.jsxs?\(Panel,/.test(silver));
  assert.ok(!/jsxRuntimeExports\.jsxs?\(Btn,/.test(silver));
  assert.ok(silver.includes('Panel$1'));
  assert.ok(silver.includes('Btn$1'));
});

test('vfx reconciles the ember canvas with the page', () => {
  const out = vfx(fixture());
  assert.ok(out.includes('reconcile'));
  assert.ok(out.includes('cv.hidden = !active'));
  assert.ok(out.includes('ember-page'));
  assert.ok(out.includes('document.querySelector(".home-screen")'));
  assert.ok(out.includes('window.dispatchEvent(new Event("ember-page"))'));
});

test('modTools injects the wrench tab, branch and component', () => {
  const out = modTools(fixture());
  assert.ok(out.includes('Wrench'));
  assert.ok(out.includes('SpModTools$ember'));
  assert.ok(out.includes('tab === 3'));
  assert.ok(out.includes('silver:spf-'));
  assert.ok(out.includes('bisectStart'));
});

test('drift in any anchor makes the whole redesign throw', () => {
  assert.throws(() => redesign(fixture().replace('sp-facets', 'spXfacets')), /anchor drift/i);
  assert.throws(() => redesign(fixture().replace('shown.map((it) =>', 'shown.map((zz) =>')), /anchor drift/i);
  assert.throws(() => redesign(fixture().replace('silverPages', 'silverXages')), /anchor drift/i);
  assert.throws(() => redesign(fixture().replace('__spSetVfx', '__spXetVfx')), /anchor drift/i);
  assert.throws(() => redesign(fixture().replace('SlidersHorizontal', 'SlidersXorizontal')), /anchor drift/i);
});

test('transforms survive CRLF bundles', () => {
  const crlf = redesign(fixture('\r\n'));
  assert.ok(crlf.includes('nav-group nav-bottom'));
  assert.ok(crlf.includes('ember-ok'));
  assert.ok(crlf.includes('\r\n'));
});

// ---------------- bisect pure logic ----------------

test('bisect halves even sets on bad/good answers', () => {
  const original = ['a', 'b', 'c', 'd'];
  let s = bisectStart(original, '/root', 'lib');
  assert.deepEqual(s.active, ['a', 'b'], 'ceil half first');
  assert.equal(s.phase, 'splitting');
  s = advance(s, true); // culprit inside active
  assert.deepEqual(s.candidates, ['a', 'b']);
  assert.deepEqual(s.active, ['a']);
  assert.equal(s.phase, 'splitting');
  s = advance(s, true);
  assert.equal(s.phase, 'verifying');
  assert.deepEqual(s.candidates, ['a']);
  s = advance(s, true);
  assert.equal(s.phase, 'done');
  assert.equal(s.result, 'suspect');
});

test('bisect good answers take the complement, odd sets round up', () => {
  const original = ['a', 'b', 'c', 'd', 'e'];
  let s = bisectStart(original, '/root', 'lib');
  assert.deepEqual(s.active, ['a', 'b', 'c']);
  s = advance(s, false); // culprit in complement {d,e}
  assert.deepEqual(s.candidates, ['d', 'e']);
  assert.deepEqual(s.active, ['d']);
  s = advance(s, false); // culprit in complement of {d} within {d,e} -> {e}
  assert.equal(s.phase, 'verifying');
  assert.deepEqual(s.candidates, ['e']);
  s = advance(s, false); // verify: no crash with only suspect on -> inconclusive
  assert.equal(s.result, 'inconclusive');
});

test('roundTarget is the active subset until done', () => {
  let s = bisectStart(['a', 'b', 'c'], '/root', 'lib');
  assert.deepEqual(roundTarget(s), ['a', 'b']);
  s = advance(s, true);
  assert.deepEqual(roundTarget(s), ['a']);
  s = advance(s, true);
  assert.deepEqual(roundTarget(s), ['a'], 'verifying still enables the suspect');
  s = advance(s, true);
  assert.equal(roundTarget(s), null);
});

test('empty complement terminates inconclusive instead of looping', () => {
  let s = bisectStart(['a'], '/root', 'lib');
  assert.equal(s.phase, 'verifying', 'single candidate goes straight to verify');
  s = advance({ ...bisectStart(['a', 'b'], '/r', 'l'), phase: 'splitting' }, false);
  // complement of first-half {a} within {a,b} is {b} -> verify b
  assert.equal(s.phase, 'verifying');
  assert.deepEqual(s.candidates, ['b']);
});

test('real generated bundle transforms cleanly when present', () => {
  const uiDir = path.join(repoRoot, 'app', 'ui', 'assets');
  if (!fs.existsSync(uiDir)) return;
  const bundle = fs.readdirSync(uiDir).find((f) => /^index-.*\.js$/.test(f));
  if (!bundle) return;
  const src = fs.readFileSync(path.join(uiDir, bundle), 'utf8');
  if (src.includes('nav-group nav-bottom')) {
    assert.throws(() => redesign(src), /anchor drift/i);
    return;
  }
  const out = redesign(src);
  assert.ok(out.includes('nav-group nav-bottom'));
  assert.ok(!out.includes('withIcons(PRIMARY_NAV).map(item22)'));
});

test('sameNames exact set equality incl duplicates', async () => {
  const { sameNames } = await import('./mod-tools.mjs');
  assert.ok(sameNames(['a', 'b'], ['b', 'a']));
  assert.ok(!sameNames(['a'], ['a', 'b']));
  assert.ok(!sameNames(['a', 'a'], ['a', 'b']));
  assert.ok(!sameNames(['a'], ['b']));
  assert.ok(!sameNames(null, ['a']));
});

test('sessionState idle/foreign/ready/stale transitions', async () => {
  const { sessionState, bisectStart } = await import('./mod-tools.mjs');
  const mods = {
    library: 'fp1',
    items: [
      { name: 'a', enabled: true }, { name: 'b', enabled: true },
      { name: 'c', enabled: true }, { name: 'd', enabled: false },
    ],
  };
  assert.equal(sessionState(null, 'root', mods), 'idle');
  const s = bisectStart(['a', 'b', 'c'], 'root', 'fp1');
  // live == original (a,b,c) but round expects active (a,b) -> stale
  assert.equal(sessionState(s, 'root', mods), 'stale');
  // apply the round: only active enabled -> ready
  const mods2 = { library: 'fp1', items: [
    { name: 'a', enabled: true }, { name: 'b', enabled: true },
    { name: 'c', enabled: false }, { name: 'd', enabled: false },
  ] };
  assert.equal(sessionState(s, 'root', mods2), 'ready');
  // wrong root / wrong library / missing snapshot names -> foreign
  assert.equal(sessionState(s, 'other', mods2), 'foreign');
  assert.equal(sessionState(s, 'root', { ...mods2, library: 'fp2' }), 'foreign');
  assert.equal(sessionState(s, 'root', { library: 'fp1', items: [{ name: 'x', enabled: true }] }), 'foreign');
  // done sessions compare against the original set
  const done = { ...s, phase: 'done' };
  assert.equal(sessionState(done, 'root', { library: 'fp1', items: [
    { name: 'a', enabled: true }, { name: 'b', enabled: true }, { name: 'c', enabled: true },
  ] }), 'ready');
});
