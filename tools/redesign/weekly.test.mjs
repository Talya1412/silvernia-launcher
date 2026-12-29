import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { runInNewContext } from 'node:vm';
import { weekly, compareWeeklyHot, hasWeeklyDownloadCounts } from './weekly.mjs';
import { within7Days } from './workshop.mjs';

const rank = mods => {
  const weekly = hasWeeklyDownloadCounts(mods);
  return [...mods].sort((a, b) => compareWeeklyHot(a, b, weekly)).map(mod => mod.id);
};

test('eligibility, market pins/order, weekly score, timestamp, id', () => {
  const mods = [
    { id: 1, weeklyDownloadCount: 1000, marketHot: true, hotOrder: 1, downloadHotEligible: false },
    { id: 2, weeklyDownloadCount: 5, marketHot: true },
    { id: 3, weeklyDownloadCount: 2, marketHot: true, hotOrder: 3 },
    { id: 4, weeklyDownloadCount: 0, marketHot: true, hotOrder: 1 },
    { id: 5, weeklyDownloadCount: 7, updatedAt: '2025-01-01' },
    { id: 6, weeklyDownloadCount: 7, updatedAt: '2025-01-01' },
    { id: 7, weeklyDownloadCount: 7 },
    { id: 8, downloadCount: 2000 },
    { id: 9, weeklyDownloadCount: 8 }
  ];
  assert.deepEqual(rank(mods), [4, 3, 2, 9, 6, 5, 7, 8, 1]);
});

test('missing data falls back to lifetime; zero does not; recency is independent', () => {
  assert.equal(hasWeeklyDownloadCounts([]), false);
  for (const invalid of [Infinity, NaN, -1, null, '7']) {
    assert.equal(hasWeeklyDownloadCounts([{ weeklyDownloadCount: invalid }]), false);
  }
  const mods = [{ id: 1, downloadCount: 400 }, { id: 2, updatedAt: '2026-05-01' }];
  assert.deepEqual(rank(mods), [1, 2]);
  mods[1].weeklyDownloadCount = 0;
  assert.equal(hasWeeklyDownloadCounts(mods), true);
  assert.deepEqual(rank(mods), [2, 1]);
  mods[0].weeklyDownloadCount = 9;
  assert.deepEqual(rank(mods), [1, 2]);
  assert.deepEqual(rank(mods.filter(m => within7Days(m.updatedAt, Date.parse('2026-05-02')))), [2]);
});

// The packed UI is not checked in. A build can point at its preview.3
// intermediate, or exercise the installed output after regeneration.
const path = process.env.SILVERNIA_WEEKLY_BUNDLE ?? new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(path) ? readFileSync(path, 'utf8') : '';
const packed = source.includes('function WorkshopThumbnail(') ? source : source && weekly(source);
const integration = { skip: !source && 'packed UI not available' };

test('real bundle: parse, exact-once anchors, line endings and controls', integration, () => {
  const check = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: packed, encoding: 'utf8' });
  assert.equal(check.status, 0, check.stderr);
  assert.throws(() => weekly(packed), /anchor drift/);
  if (source !== packed) {
    const lf = source.replace(/\r\n/g, '\n');
    assert.equal(weekly(lf.replace(/\n/g, '\r\n')), weekly(lf).replace(/\n/g, '\r\n'));
    assert.throws(() => weekly(source + 'const [popular, sort] = reactExports.useState(false);'), /anchor drift/);
  }
  assert.match(packed, /sortMode === "weekly" \? compareWeeklyHot\(a, b, hasWeekly\)/);
  assert.match(packed, /!recent7 \|\| within7Days\(mod.updatedAt\)/);
  assert.match(packed, /onlyUpdates, sortMode, recent7\]/);
  assert.match(packed, /sortMode === "weekly" && !hasWeekly/);
  assert.equal(packed.split('jsxRuntimeExports.jsx(WorkshopThumbnail,').length - 1, 3);
});

test('real injected thumbnail: separate retry, stable URL, no retry loop or broken image', integration, () => {
  const jsx = (type, props, key) => ({ type, props, key });
  const state = [];
  let cursor;
  const render = runInNewContext(packed.slice(packed.indexOf('function weeklyText('), packed.indexOf('function hotWorkshopMods(')) + '\nWorkshopThumbnail', {
    jsxRuntimeExports: { jsx, jsxs: jsx, Fragment: 'fragment' },
    reactExports: { useState(initial) {
      const i = cursor++;
      return [state[i] ?? initial, value => { state[i] = value; }];
    } }
  });
  const imageUrl = 'https://example.invalid/photo?signature=x';
  function draw(lang = 'en') {
    cursor = 0;
    return render({ mod: { imageUrl }, title: 'Test', lang, render: image => image || 'fallback' }).props.children;
  }
  for (let attempt = 0; attempt <= 2; attempt++) {
    const [image, retry] = draw();
    assert.equal(image.key, attempt);
    assert.equal(image.props.src, imageUrl);
    assert.equal(retry, false);
    image.props.onError();
    const [fallback, button] = draw();
    assert.equal(fallback, 'fallback');
    if (attempt === 2) assert.equal(button, false);
    else {
      assert.equal(draw('vi')[1].props.children, 'Thử lại ảnh');
      assert.equal(draw('zh')[1].props.children, '重试图片');
      assert.equal(button.props['aria-label'], 'Retry image: Test');
      let stopped = false;
      button.props.onClick({ stopPropagation() { stopped = true; } });
      assert.ok(stopped);
    }
  }
});
