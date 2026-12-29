import { test } from 'node:test';
import assert from 'node:assert/strict';
import { packImport, packSwitch$ember } from './pack-import.mjs';

const fixture = `async function spfInvoke$ember(action, payload) {}
function SpModTools$ember() {
  return [
    // ---------------- bisect panel ----------------
  ];
}`;

test('exact-once panel transform handles both line endings and fails on drift', () => {
  for (const eol of ['\n', '\r\n']) {
    const original = fixture.replaceAll('\n', eol);
    const result = packImport(original);
    assert.doesNotThrow(() => new Function(result));
    assert.equal(result.split('silver:pack-import').length, 2);
    if (eol === '\r\n') assert.doesNotMatch(result, /(?<!\r)\n/);
    assert.throws(() => packImport(original + original), /anchor drift/);
    assert.throws(() => packImport(original.replace('bisect', 'changed')), /anchor drift/);
  }
});

test('saved switch keeps unrelated mods and guards against changed or missing members', () => {
  const a = {name:'A', stem:'a', sizeBytes:1}, b = {name:'B', stem:'b', sizeBytes:2};
  const bundle = {members:[a,b]};
  const mods = {library:'temp', items:[{...a, enabled:true}, b, {name:'other',enabled:true}, {name:'inactive'}]};
  assert.deepEqual(packSwitch$ember(mods,bundle,true), {
    action:'preset', library:'temp', expected:['A','other'], pak:['A','B','other']
  });
  assert.deepEqual(packSwitch$ember(mods,bundle,false).pak,['other']);
  for (const patch of [{queue:[{}]}, {library:''}, {items:[a]}, {items:[a,a,b]}, {items:[a,{...b, stem:'other'}]}, {items:[a,{...b, sizeBytes:3}]}]) {
    assert.equal(packSwitch$ember({...mods,...patch},bundle,true), null);
  }
});
