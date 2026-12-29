import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { performancePass } from './performance.mjs';

const bundle = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const preview = existsSync(bundle) && readFileSync(bundle, 'utf8');
const lf = preview && preview.replace(/\r\n/g, '\n');
const output = lf && performancePass(lf);
const integration = { skip: !output && 'requires generated preview.3 fixture' };

for (const eol of ['\n', '\r\n']) {
  test(`preview.3 ${eol.length === 1 ? 'LF' : 'CRLF'} stays valid ESM`, integration, () => {
    const input = lf.replaceAll('\n', eol);
    const result = performancePass(input);
    assert.ok(result === output.replaceAll('\n', eol));
    const check = spawnSync(process.execPath, ['--input-type=module', '--check'], {
      input: result, encoding: 'utf8'
    });
    assert.equal(check.status, 0, check.error?.message ?? check.stderr);
  });
}

test('only scenery requests live media; keep static, list and drag behavior', integration, () => {
  assert.ok(!output.includes('preload2(liveWallpaper)'));
  assert.ok(output.includes('preload2(staticWallpaper)'));
  assert.ok(output.includes('const animated = livePref && allowed && !liveFailed;'));
  assert.ok(output.includes('src: isHome && animated ? liveWallpaper : staticWallpaper,'));
  assert.ok(output.includes('onError: isHome && animated ? () => setLiveFailed(true) : void 0,'));
  const asyncImages = s => s.split('decoding: "async"').length - 1;
  assert.equal(asyncImages(output) - asyncImages(lf), 5);
  assert.ok(output.includes('loading: mod === selected ? "eager" : "lazy", decoding: "async", alt: "", draggable: false'));
  assert.throws(() => performancePass(output), /anchor drift/);
  assert.throws(() => performancePass(lf + '\n' + lf), /anchor drift/);
});

test('poll sleeps while hidden, resumes once per burst and keeps one timer', integration, () => {
  const start = output.indexOf('let lastRefresh = -Infinity;');
  const end = output.indexOf('document.addEventListener("visibilitychange", onVisible)', start);
  assert.ok(start > 0 && end > start);
  const setup = new Function('window', 'document', 'performance', 'refreshGame',
    'let timer;\n' + output.slice(start, end) + 'return onVisible;');
  const timers = new Set();
  const win = {
    setInterval(fn, ms) {
      assert.equal(ms, 5000);
      const id = { fn };
      timers.add(id);
      return id;
    },
    clearInterval: id => timers.delete(id)
  };
  const doc = { hidden: true };
  let calls = 0, now = 0;
  const sync = setup(win, doc, { now: () => now }, () => calls++);
  assert.equal(timers.size, 0);
  doc.hidden = false;
  sync();
  now += 10;
  sync();
  assert.equal(calls, 1);
  assert.equal(timers.size, 1);
  now += 5000;
  const [timer] = timers;
  timer.fn();
  assert.equal(calls, 2);
  doc.hidden = true;
  sync();
  assert.equal(timers.size, 0);
  now += 5000;
  timer.fn();
  assert.equal(calls, 2);
});
