import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as fs from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { upgradeFooterVersion } from './footer-version-upgrade.mjs';

const classicExpression = String.raw`status?.version.replace(/\.0$/, "") ?? "1.6"`;
const silverExpression = 's.' + classicExpression;
const classicOld = '      version: ' + classicExpression + ',';
const silverOld = '  const version2 = useStore$1((s) => ' + silverExpression + ');';
const statuses = [undefined, {version: '2.0.0'}, {}, {version: null}, {version: 12}, {version: ''}];
const fixture = eol => [
  'UNRELATED ' + classicExpression,
  'function Footer() {',
  '  return {',
  classicOld,
  '  };',
  '}',
  'function SilverFooter() {',
  silverOld,
  '  return version2;',
  '}',
  'function App() {',
  '  return null;',
  '}',
].join(eol);
const expected = (text, version) => text
  .replace(classicOld, '      version: ' + JSON.stringify(version) + ',')
  .replace(silverOld, '  const version2 = useStore$1((s) => ' + JSON.stringify(version) + ');');

test('both legacy footer expressions fail the verified build label for all six status shapes', () => {
  for (const status of statuses) {
    for (const [expr, context] of [[classicExpression, {status}], [silverExpression, {s: {status}}]]) {
      assert.throws(() => assert.equal(runInNewContext(expr, context), '2.0.0'));
    }
  }
});

for (const eol of ['\n', '\r\n']) {
  test('both footer labels use the exact build version and preserve ' + JSON.stringify(eol), () => {
    const text = fixture(eol), out = upgradeFooterVersion(text, '2.0.0');
    assert.equal(out, expected(text, '2.0.0'));
    assert.equal(upgradeFooterVersion(out, '2.0.0'), out);
    const classic = out.split(eol).find(l => l.startsWith('      version: ')).slice('      version: '.length, -1);
    const silver = out.split(eol).find(l => l.startsWith('  const version2 = ')).slice('  const version2 = '.length, -1);
    for (const status of statuses.concat([null, {version:'1.7.6.11'}])) {
      assert.equal(runInNewContext(classic, {status}), '2.0.0');
      let calls = 0;
      assert.equal(runInNewContext(silver, {useStore$1: selector => { ++calls; return selector({status}); }}), '2.0.0');
      assert.equal(calls, 1);
    }
  });
}

test('release suffixes remain intact', () => {
  const version = '2.1.0-rc.1+build.3', text = fixture('\n');
  assert.equal(upgradeFooterVersion(text, version), expected(text, version));
});

test('missing, duplicate, out-of-order or unrecognized exact marker or version line fails closed', () => {
  const text = fixture('\n');
  for (const v of [
    text.replace('function Footer() {','function Other() {'),
    text + '\nfunction Footer() {\n}',
    text.replace('function Footer() {','function SilverFooter() {').replace('function SilverFooter() {', 'function X() {'),
    text.replace(classicOld, classicOld + '\n' + classicOld),
    text.replace(silverOld,silverOld + ' // changed'),
    text.replace('      version: ' + classicExpression, '      version: otherValue'),
    text.replace(classicOld, '      version: "2.0.0",'),
    expected(text, '2.1.0'),
  ]) assert.throws(() => upgradeFooterVersion(v, '2.0.0'), /footer/i);
});

test('invalid manifest version never fabricates a label', () => {
  for (const v of [null, undefined, '', '1.6', '2.0.0.0', '2.0.0\n', '01.1.1', '2.0.0"' ]) {
    assert.throws(() => upgradeFooterVersion(fixture('\n'), v), /build version/);
  }
});

// Optional pinned local reference: bounded reads of the header and two members.
const ref = process.env.SILVERNIA_FOOTER_ASAR;
test('authorized pinned legacy renderer changes exactly two footer label expressions', {skip: !ref}, () => {
  const fd = fs.openSync(ref, 'r');
  try {
    function read(n, pos) {
      assert(Number.isSafeInteger(n) && n > 0 && n <= 16 * 1024 ** 2);
      assert(Number.isSafeInteger(pos) && pos >= 0);
      const b = Buffer.alloc(n);
      assert.equal(fs.readSync(fd,b,0,n,pos),n);
      return b;
    }
    const h = read(16,0), off=8+h.readUInt32LE(4);
    const meta = JSON.parse(read(h.readUInt32LE(12),16));
    function member(name) {
      const v=name.split('/').reduce((d,k)=>d.files[k],meta);
      return read(v.size,off+Number(v.offset));
    }
    assert.equal(JSON.parse(member('package.json')).version,'1.7.6.11');
    const buf=member('out/renderer/assets/index-BKBZt0e8.js');
    assert.equal(createHash('sha256').update(buf).digest('hex'),
      '846a62145202c428bcc8627d50cfe0cd302951b14e68d56600f6fed1803bda0a');
    const text=buf.toString('utf8');
    const out=upgradeFooterVersion(text,'2.0.0');
    assert.equal(out,expected(text,'2.0.0'));
    assert.equal(upgradeFooterVersion(out,'2.0.0'),out);
  } finally {fs.closeSync(fd);}
});

test('Footer build version rejects zero-padded numeric first prerelease identifiers', () => {
  for (const version of ['2.0.0-0', '2.0.0-01a', '2.0.0-01-x', '2.0.0+01']) {
    assert.ok(upgradeFooterVersion(fixture('\n'), version).includes(JSON.stringify(version)));
  }
  for (const version of ['2.0.0-00', '2.0.0-01', '2.0.0-01.rc1', '2.0.0-01+build.01']) {
    assert.throws(() => upgradeFooterVersion(fixture('\n'), version), /build version/);
  }
});

test('Footer build version rejects zero-padded numeric later prerelease identifiers', () => {
  for (const version of ['2.0.0-rc.0', '2.0.0-rc.alpha01', '2.0.0-rc.01alpha', '2.0.0-rc.1+00.01']) {
    assert.ok(upgradeFooterVersion(fixture('\r\n'), version).includes(JSON.stringify(version)));
  }
  for (const version of ['2.0.0-rc.01', '2.0.0-a.b.00', '2.0.0-a.01.b+001']) {
    assert.throws(() => upgradeFooterVersion(fixture('\r\n'), version), /build version/);
  }
});
