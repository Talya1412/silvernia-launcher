import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as fs from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { upgradeAboutVersion } from './about-version-upgrade.mjs';

const old = String.raw`status?.version.replace(/\.0$/, "") ?? "1.7.6.11"`;
const marker = 'className: "about-sub", children: [';
const block = eol => [
  marker,
  '          "v",',
  '          ' + old + ',',
  '          " · Silvernia Launcher · ",',
].join(eol);

test('original About expression demonstrably truncates and mislabels builds', () => {
  assert.equal(runInNewContext(old, { status: { version: '2.0.0' } }), '2.0');
  assert.equal(runInNewContext(old, { status: undefined }), '1.7.6.11');
  for (const status of [{}, { version: null }, { version: 2 }, { version: [] }]) {
    assert.throws(() => runInNewContext(old, { status }), /replace/i);
  }
});

for (const eol of ['\n', '\r\n']) {
  test('new About expression is exact, independent of status, and preserves ' + JSON.stringify(eol), () => {
    const fixture = 'unaltered: ' + old + eol + block(eol) + eol + 'END';
    const out = upgradeAboutVersion(fixture, '2.0.0');
    assert.equal(out, fixture.replace(block(eol), block(eol).replace(old, '"2.0.0"')));
    assert.equal(upgradeAboutVersion(out, '2.0.0'), out);
    const expression = out.slice(out.indexOf(marker)).split(eol)[2].trim().slice(0, -1);
    for (const status of [undefined, null, {}, { version: null }, { version: [] },
      { version: '' }, { version: '1.7.6.11' }, { version: '2.0.0' }]) {
      assert.equal(runInNewContext(expression, { status }), '2.0.0');
    }
  });
}

test('unambiguous verified build metadata includes release suffixes as written', () => {
  const version = '2.1.0-rc.1+build.3';
  assert.ok(upgradeAboutVersion(block('\n'), version).includes(JSON.stringify(version)));
});

test('unknown or invalid manifest version fails closed; never fabricates a version', () => {
  for (const version of [null, undefined, '', 'foo', '1.0', '2.0.0.0', '01.0.0',
    '2.0.0" );', '2.0.0\n', '2.0.0+' + 'x'.repeat(100)]) {
    assert.throws(() => upgradeAboutVersion(block('\n'), version), /build version/);
  }
});

test('missing, ambiguous, changed or stale renderer anchor fails closed', () => {
  for (const fixture of ['none', block('\n') + '\n' + block('\n'),
    block('\n').replace(old, 'somethingElse()'),
    upgradeAboutVersion(block('\n'), '2.1.0')]) {
    assert.throws(() => upgradeAboutVersion(fixture, '2.0.0'), /About/);
  }
});

// Optional exact authorized local reference; read only the ASAR header and two
// bounded members. Never start the application, renderer or native actions.
const ref = process.env.SILVERNIA_ABOUT_ASAR;
test('pinned Electron renderer changes only the verified About expression', { skip: !ref }, () => {
  const fd = fs.openSync(ref, 'r');
  try {
    function read(n, pos) {
      assert(Number.isSafeInteger(n) && n > 0 && n <= 16 * 1024 ** 2);
      assert(Number.isSafeInteger(pos) && pos >= 0);
      const b = Buffer.alloc(n);
      assert.equal(fs.readSync(fd, b, 0, n, pos), n);
      return b;
    }
    const h = read(16, 0), off = 8 + h.readUInt32LE(4);
    const meta = JSON.parse(read(h.readUInt32LE(12), 16));
    function member(name) {
      const entry = name.split('/').reduce((d, k) => d.files[k], meta);
      return read(entry.size, off + Number(entry.offset));
    }
    assert.equal(JSON.parse(member('package.json')).version, '1.7.6.11');
    const src = member('out/renderer/assets/index-BKBZt0e8.js');
    assert.equal(createHash('sha256').update(src).digest('hex'),
      '846a62145202c428bcc8627d50cfe0cd302951b14e68d56600f6fed1803bda0a');
    const text = src.toString('utf8');
    const out = upgradeAboutVersion(text, '2.0.0');
    const eol = '\r\n';
    assert.equal(out, text.replace(block(eol), block(eol).replace(old, '"2.0.0"')));
    assert.equal(upgradeAboutVersion(out, '2.0.0'), out);
  } finally { fs.closeSync(fd); }
});

test('About build version rejects zero-padded numeric first prerelease identifiers', () => {
  for (const version of ['2.0.0-0', '2.0.0-01a', '2.0.0-01-x', '2.0.0+01']) {
    assert.ok(upgradeAboutVersion(block('\n'), version).includes(JSON.stringify(version)));
  }
  for (const version of ['2.0.0-00', '2.0.0-01', '2.0.0-01.rc1', '2.0.0-01+build.01']) {
    assert.throws(() => upgradeAboutVersion(block('\n'), version), /build version/);
  }
});

test('About build version rejects zero-padded numeric later prerelease identifiers', () => {
  for (const version of ['2.0.0-rc.0', '2.0.0-rc.alpha01', '2.0.0-rc.01alpha', '2.0.0-rc.1+00.01']) {
    assert.ok(upgradeAboutVersion(block('\r\n'), version).includes(JSON.stringify(version)));
  }
  for (const version of ['2.0.0-rc.01', '2.0.0-a.b.00', '2.0.0-a.01.b+001']) {
    assert.throws(() => upgradeAboutVersion(block('\r\n'), version), /build version/);
  }
});
