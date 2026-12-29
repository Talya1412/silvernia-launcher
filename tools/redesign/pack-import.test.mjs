import { test } from 'node:test';
import assert from 'node:assert/strict';
import { completePakSets$ember, installRequest$ember, packImport, packSwitch$ember } from './pack-import.mjs';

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

test('group switch is offered only for multiple complete PAK sets', () => {
  const pak = path => ({path, size:1});
  const complete = [
    {name:'A', files:[pak('a.pak')]},
    {name:'B', files:[pak('b.pak'), pak('b.ucas'), pak('b.utoc')]}
  ];
  assert.equal(completePakSets$ember({sets:complete}), true);
  for (const sets of [
    complete.slice(0, 1),
    [{name:'A', files:[pak('a.pak')]}, {name:'B', files:[pak('b.ucas')]}],
    [{name:'A', files:[pak('a.pak')]}, {name:'B', files:[pak('b.pak'), pak('c.pak')]}],
    [{name:'A', files:[pak('a.pak')]}, {name:'B', files:[pak('b.pak'), pak('b.ucas')]}]
  ]) assert.equal(completePakSets$ember({sets}), false);
});

test('install request is always the separate-mode shape and fails closed on invalid input', () => {
  const review = {
    token:'token', library:'library', sets:[
      {name:'A', files:[{path:'a.pak', size:1}]},
      {name:'B', files:[{path:'b.pak', size:1}]}
    ]
  };
  assert.deepEqual(installRequest$ember(review), {action:'install', token:'token', approved:true});
  assert.equal(installRequest$ember({...review, token:''}), null);
  assert.equal(installRequest$ember({...review, library:''}), null);
  assert.equal(installRequest$ember(null), null);
  const result = packImport(fixture);
  assert.equal(result.includes('groupMode'), false, 'renderer never requests physical merge');
});

test('transform explains separate import, group switch and confirmation before install', () => {
  const result = packImport(fixture);
  const escapeRegExp = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  for (const text of [
    'Nhập + lưu công tắc nhóm', 'Import + save switch', '导入并保存组合开关',
    'Bật nhóm', 'Enable all', '全部启用', 'Tắt nhóm', 'Disable all', '全部禁用',
    'Xác nhận nhập gói mod', 'Confirm mod pack import', '确认导入整合包'
  ]) assert.match(result, new RegExp(escapeRegExp(text)));
  for (const removed of ['Hợp nhất thành một mod', 'Merge into one mod', '合并为一个模组'])
    assert.equal(result.includes(removed), false);
});
