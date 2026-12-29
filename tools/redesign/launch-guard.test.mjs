import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { launchGuard, launchPreload } from './launch-guard.mjs';

test('fast preload passes decisions and keeps original no-arg call', () => {
  const calls = [];
  const { fastLaunch } = runInNewContext(launchPreload('({fastLaunch:()=>s(a.fastLaunch)})'), {
    a: { fastLaunch: 'fast' }, s: (...args) => calls.push(args)
  });
  const decision = { action: 'launcherOnly', token: 'a'.repeat(64) };
  fastLaunch();
  fastLaunch(decision);
  assert.deepEqual(calls, [['fast'], ['fast', decision]]);
});

const bundle = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(bundle) && readFileSync(bundle, 'utf8');
const output = source && launchGuard(source);
const integration = { skip: !output && 'requires generated preview.3 fixture' };
test('packed module parses, anchors are exact once for either EOL', integration, () => {
  const check = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: output, encoding: 'utf8' });
  assert.equal(check.status, 0, check.stderr);
  for (const eol of ['\n', '\r\n']) {
    assert.equal(launchGuard(source.replace(/\r?\n/g, eol)), output.replace(/\r?\n/g, eol));
  }
  assert.throws(() => launchGuard(output), /anchor drift/);
});

const token = 'a'.repeat(64);
const labels = { vi: 'Kiểm tra', en: 'Check', zh: '检查' };
function fixture({ lang = 'vi', fast = true, answer, official = true, switchRoot = false }) {
  const calls = [], dialogs = [], busy = [];
  const state = {
    status: { game: { dir: 'synthetic' } }, lang,
    setBusy: label => busy.push(label),
    setFooter: message => { state.footer = message; },
    ask(dialog) {
      dialogs.push(dialog);
      if (switchRoot) state.status.game.dir = 'other';
      return answer;
    }
  };
  let tick;
  function bridge(route, decision) {
    calls.push([route, decision]);
    state.progress = { launchStage: 'mods' };
    tick();
    if (!decision) return { value: { gameWarning: { official, token, title: labels, detail: labels } } };
    return { value: decision.action === 'launcherOnly' ? { launcherOnly: true } : { panelKey: '' } };
  }
  const guarded = runInNewContext(output.slice(output.indexOf('function guardedLaunch('), output.indexOf('async function launchGame(')) + '\nguardedLaunch', {
    useStore: { getState: () => state }, run: async (_, fn) => (await fn()).value,
    setInterval: fn => { tick = fn; }, clearInterval() {}, setTimeout, clearTimeout,
    window: { silver: { launch: d => bridge('normal', d), fastLaunch: d => bridge('fast', d) } }
  });
  return { request: guarded('synthetic', fast), state, calls, dialogs, busy };
}

test('back, invalid extra and switched selection never send a second IPC', integration, async () => {
  for (const options of [{ answer: 'cancel' }, { official: false, answer: 'extra' }, { answer: 'confirm', switchRoot: true }]) {
    const f = fixture(options);
    assert.equal(await f.request(), undefined);
    assert.equal(f.calls.length, 1);
  }
});

test('repair is launcher-only, localized and not game success', integration, async () => {
  for (const lang of Object.keys(labels)) {
    const f = fixture({ lang, answer: 'confirm' });
    assert.equal(await f.request(), undefined);
    assert.equal(f.dialogs[0].title, labels[lang]);
    assert.equal(f.calls[1][1].action, 'launcherOnly');
    assert.ok(f.state.footer);
    assert.match(f.busy[0], /Mod.* · \d+ s/);
  }
});

test('continue preserves route and carries confirmation through mod retry', integration, async () => {
  for (const fast of [false, true]) {
    const f = fixture({ fast, official: fast, answer: fast ? 'extra' : 'confirm' });
    assert.equal((await f.request()).panelKey, '');
    assert.equal(f.calls[1][1].action, 'continueGame');
    await f.request({ action: 'skip', token: 'b'.repeat(64) });
    assert.equal(f.calls[2][1].gameToken, token);
    assert.ok(f.calls.every(([route]) => route === (fast ? 'fast' : 'normal')));
  }
});
