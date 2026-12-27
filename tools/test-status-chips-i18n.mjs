import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { upgradeStatusChipsI18n } from './status-chips-i18n.mjs';

const header = 'const t2 = (zh, vi) => globalThis.__SP_TR(lang, zh, vi);\n';
const chipsOriginal = [
  'status.lowLatency ? "Độ trễ thấp" : null,',
  'status.fastBoot ? "FastBoot" : null,',
  'status.rayTracing ? "RT Bật" : status.rayTracing === false ? "RT Tắt" : null,',
  'status.mfgAddon && status.mfgPatched ? "Đã vá VRAM" : null',
].join('\n');
const fixture = header + 'const meta = [\n' + chipsOriginal + '\n].filter(Boolean);';

test('wraps all three vietnamese chip literals in t2()', () => {
  const out = upgradeStatusChipsI18n(fixture);
  assert.ok(out.includes('t2("低延迟", "Độ trễ thấp")'));
  assert.ok(out.includes('t2("光追开", "RT Bật")'));
  assert.ok(out.includes('t2("光追关", "RT Tắt")'));
  assert.ok(out.includes('t2("显存已解锁", "Đã vá VRAM")'));
  // no raw chip literal survives outside a t2 call
  assert.ok(!out.includes('? "Độ trễ thấp"'));
  assert.ok(!out.includes('? "RT Bật"'));
  assert.ok(!out.includes('? "RT Tắt"'));
  assert.ok(!out.includes('? "Đã vá VRAM"'));
});

test('idempotent on already-upgraded input', () => {
  const once = upgradeStatusChipsI18n(fixture);
  const twice = upgradeStatusChipsI18n(once);
  assert.equal(twice, once);
});

test('the wrapped expressions evaluate through the real translator shape', () => {
  // zh input renders zh; en falls through the table; vi falls back to the vi arg
  const table = { '低延迟': 'Low latency' };
  const sandbox = {
    lang: 'en',
    globalThis: {},
  };
  sandbox.globalThis.__SP_TR = (lang, zh, vi) => (lang === 'zh' ? zh : lang === 'vi' ? vi : table[zh] || vi);
  const out = upgradeStatusChipsI18n(fixture);
  const expr = /status\.lowLatency \? (t2\([^)]+\)) : null/.exec(out)[1];
  const result = runInNewContext('(' + expr + ')', { t2: (zh, vi) => sandbox.globalThis.__SP_TR('en', zh, vi) });
  assert.equal(result, 'Low latency');
});

test('rejects ambiguous or missing chip expressions', () => {
  assert.throws(() => upgradeStatusChipsI18n(header + 'nothing here'));
  assert.throws(() => upgradeStatusChipsI18n(fixture + '\n' + chipsOriginal));
});

test('rejects a renderer without the t2 translator', () => {
  assert.throws(() => upgradeStatusChipsI18n('const meta = [\n' + chipsOriginal + '\n];'));
});
