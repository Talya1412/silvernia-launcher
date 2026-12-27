'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const {compareIpcValues}=require('./write-ipc-values.cjs');
const normalize=v=>typeof v==='number'&&v>=1.6e12&&v<3e12 ? '<MS>' :
  (typeof v==='string'?v.replace(/\b1[6-9]\d{11}\b/g,'<MS>'):v);
const same=(a,b)=>compareIpcValues(a,b,'root-A','root-B',normalize).equal;
test('JSON member order is irrelevant at all object depths',()=>{
  assert.equal(same({a:1,b:[{x:4,y:9}]},{b:[{y:9,x:4}],a:1}),true);
});
test('event sequence remains positional',()=>{
  assert.equal(same([{ch:'progress'},{ch:'ready'}],[{ch:'ready'},{ch:'progress'}]),false);
});
test('same channel payloads in a different sequence remain different',()=>{
  assert.equal(same([{ch:'x',v:1},{ch:'x',v:2}],[{ch:'x',v:2},{ch:'x',v:1}]),false);
});
test('numeric byte counts and string identifiers in the timestamp range stay distinct',()=>{
  assert.equal(same({size:1700000000000},{size:1800000000000}),false);
  assert.equal(same({id:'1700000000000'},{id:'1800000000000'}),false);
  assert.equal(same(1700000000000,1800000000000),false);
});
test('known volatile fields still normalize within type',()=>{
  for (const key of ['addedAt','updatedAt','createdAt','installedAt','time','timestamp']) {
    assert.equal(same({[key]:1700000000000},{[key]:1800000000000}),true,key);
    assert.equal(same({[key]:'1700000000000'},{[key]:'1800000000000'}),true,key);
  }
});
test('epoch representations with different JSON wire types cannot match',()=>{
  assert.equal(same({size:1700000000000},{size:'1700000000000'}),false);
  assert.equal(same({time:1700000000000},{time:'1700000000000'}),false);
});
test('literal text identical to a displayed marker is not a timestamp',()=>{
  assert.equal(same({time:1700000000000},{time:'<MS:number>'}),false);
  assert.equal(same({time:'1700000000000'},{time:'<MS:string>'}),false);
});
test('key presence, nulls, and nested payload types remain significant',()=>{
  assert.equal(same({a:null},{}),false);
  assert.equal(same({a:[true]},{a:[1]}),false);
});
test('printed report stays valid JSON, including normalized timestamps',()=>{
  const c=compareIpcValues([{updatedAt:1700000000000},{id:'1700000000000'}],
    [{updatedAt:1800000000000},{id:'1700000000000'}],'a','b',normalize);
  assert.equal(c.equal,true);
  assert.deepEqual(JSON.parse(JSON.stringify(c)).left,[{updatedAt:'<MS:number>'},{id:'1700000000000'}]);
});
