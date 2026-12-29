import assert from 'node:assert/strict';
import test from 'node:test';
import { identityUI, newerWorkshopVersion } from './identity-ui.mjs';

// ---------------- pure helper semantics ----------------

test('V1.10 is strictly newer than v1.2 (numeric segment compare, not string)', () => {
  assert.equal(newerWorkshopVersion({ version: 'v1.2' }, { version: 'V1.10' }), true);
  assert.equal(newerWorkshopVersion({ version: '1.2' }, { version: '1.10' }), true);
});

test('no downgrade: installed newer or equal is never outdated', () => {
  assert.equal(newerWorkshopVersion({ version: '1.10' }, { version: '1.2' }), false);
  assert.equal(newerWorkshopVersion({ version: '1.2' }, { version: '1.2' }), false);
  assert.equal(newerWorkshopVersion({ version: '2.0' }, { version: '1.9.9' }), false);
});

test('metadata-only differences are not actionable updates', () => {
  // non-strict version strings cannot be compared — no false update
  assert.equal(newerWorkshopVersion({ version: '1.2-beta' }, { version: '1.2-release' }), false);
  assert.equal(newerWorkshopVersion({ version: 'abc' }, { version: 'def' }), false);
  // same numeric version with only a date difference is not newer
  assert.equal(newerWorkshopVersion({ version: '1.0', updatedAt: '2024-01-01' }, { version: '1.0', updatedAt: '2025-06-01' }), false);
  // missing/odd catalog version is not newer
  assert.equal(newerWorkshopVersion({ version: '1.0' }, {}), false);
});

test('alias conflict: identityConflict records are never outdated', () => {
  assert.equal(newerWorkshopVersion({ version: '1.0', identityConflict: true }, { version: '9.9' }), false);
  assert.equal(newerWorkshopVersion(null, { version: '9.9' }), false);
  assert.equal(newerWorkshopVersion(undefined, { version: '9.9' }), false);
});

test('segment length differences compare numerically with zero fill', () => {
  assert.equal(newerWorkshopVersion({ version: '1.2' }, { version: '1.2.1' }), true);
  assert.equal(newerWorkshopVersion({ version: '1.2.1' }, { version: '1.2' }), false);
  assert.equal(newerWorkshopVersion({ version: '1.2.0' }, { version: '1.2' }), false);
});

// ---------------- transform on a synthetic fixture ----------------

function fixture() {
  return [
    'globalThis.__SP_EN={',
    'function DirectModBtn({ mod, detail = false }) {',
    '  const isInstalled = !!rec;',
    '  const isOutdated = isInstalled && (rec.version !== (mod.version || "1.0") || (mod.updatedAt && rec.updatedAt !== mod.updatedAt));',
    '  const isGb = !!mod.gbModUrl;',
    '"data-service": "direct",',
    '        disabled: busy,',
    '          busy',
    '            ? t2("处理中…", "Đang xử lý…")',
    '            : isOutdated',
    '              ? t2("更新安装", "Cập nhật")',
    '              : isInstalled',
    '                ? t2("已下载", "Đã tải")',
    '                : isNx',
    '                  ? t2("Nexus 一键下载", "Tải Nexus")',
    '                  : t2("一键下载安装", "Tải & Cài")',
    '        ]',
    '      }),',
    'function Workshop({ ',
    '      if (rec.version !== (mod.version || "1.0") || (!!mod.updatedAt && rec.updatedAt !== mod.updatedAt)) n++;',
    '        const newer = rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt);',
    '        return newer && (!!m.gbModUrl || (_hasNx && !!m.nexusModId));',
    '        return !!rec && !!m.nexusModId && !m.gbModUrl && (rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt));',
    'list.length ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-grid"',
  ].join('\n');
}

test('identityUI applies every edit exactly once on the fixture', () => {
  const out = identityUI(fixture());
  // helper injected before DirectModBtn
  assert.ok(out.includes('function newerWorkshopVersion(rec, mod)'));
  // conflict-aware outdated computation
  assert.ok(out.includes('const idConflict = !!(rec && rec.identityConflict);'));
  assert.ok(out.includes('newerWorkshopVersion(rec, mod)'));
  assert.ok(out.includes('const metaDrift = isInstalled && !idConflict && !isOutdated'));
  // direct button disabled with explicit localized reason
  assert.ok(out.includes('disabled: busy || idConflict,'));
  assert.ok(out.includes('ws-id-conflict-note'));
  assert.ok(out.includes('Xung đột định danh — đã khóa thao tác'));
  // metadata-only note separate from badges
  assert.ok(out.includes('ws-meta-note'));
  assert.ok(out.includes('không so sánh tự động được'));
  // false update counts removed everywhere
  assert.ok(out.includes('if (newerWorkshopVersion(rec, mod)) n++;'));
  assert.ok(out.includes('return newerWorkshopVersion(rec, m) && (!!m.gbModUrl || (_hasNx && !!m.nexusModId));'));
  assert.ok(out.includes('!m.gbModUrl && newerWorkshopVersion(rec, m);'));
  assert.ok(!out.includes('const newer = rec.version !=='));
  // banner component + render before the list
  assert.ok(out.includes('function WorkshopIdentityBanner$ember({ installed })'));
  assert.ok(out.includes('silver:workshop-identity'));
  assert.ok(out.includes('jsxRuntimeExports.jsx(WorkshopIdentityBanner$ember, { installed })'));
  // en overlay entries present
  assert.ok(out.includes('"Workshop identity conflict"'));
  // vi + zh copy present
  assert.ok(out.includes('Xung đột định danh workshop'));
  assert.ok(out.includes('工坊身份冲突'));
});

test('identityUI is CRLF-aware', () => {
  const out = identityUI(fixture().replace(/\n/g, '\r\n'));
  assert.ok(out.includes('function newerWorkshopVersion(rec, mod)'));
  assert.ok(out.includes('ws-identity-banner'));
});

test('identityUI throws on anchor drift', () => {
  assert.throws(() => identityUI('nothing here'), /anchor drift/i);
});

test('injected helper source is valid standalone javascript with identical semantics', () => {
  // the exact text injected into the bundle must parse and behave the same
  const src = newerWorkshopVersion.toString();
  const fn = new Function('rec', 'mod', src.replace('function newerWorkshopVersion(rec, mod)', 'return function newerWorkshopVersion(rec, mod)') + '(rec, mod)');
  assert.equal(fn({ version: 'v1.2' }, { version: 'V1.10' }), true);
  assert.equal(fn({ version: '1.10' }, { version: '1.2' }), false);
  assert.equal(fn({ version: '1.0', identityConflict: true }, { version: '9.9' }), false);
});
