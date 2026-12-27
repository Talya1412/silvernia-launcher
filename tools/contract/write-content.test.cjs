'use strict';
const test = require('node:test'), assert = require('node:assert/strict');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const {scrubCopyRoot, digestContent, changedContentDiff} = require('./write-content.cjs');
const one='C:\\work\\fixture.[a]+\\copy1',two='C:\\work\\fixture.[a]+\\copy2';
const dg=(value,root=one)=>digestContent(Buffer.isBuffer(value)?value:Buffer.from(value),root,
  (s,r)=>scrubCopyRoot(s,r).replace(/\b1[6-9]\d{11}\b/g,'<MS>'));

test('ordinary path, only working root is normalized',()=>{
  assert.equal(scrubCopyRoot(one+'\\game\\x',one),'<C>\\game\\x');
  assert.equal(dg(one+'\\game',one),dg(two+'\\game',two));
});
test('case-insensitive Windows root with forward and JSON-escaped path',()=>{
  const mixed=one.toUpperCase()+'\\game';
  assert.equal(scrubCopyRoot(JSON.stringify({x:mixed}),one),'{"x":"<C>\\\\game"}');
  assert.equal(scrubCopyRoot(mixed.replaceAll('\\','/'),one),'<C>/game');
});
test('external fixture and sibling prefix are not normalized away',()=>{
  assert.notEqual(dg(one+'-sibling\\a',one),dg(two+'-sibling\\a',two));
  assert.notEqual(dg(one+'\\game',one),dg('C:\\fixtures\\old-game',two));
  assert.equal(scrubCopyRoot('prefix'+one+'\\foo',one),'prefix'+one+'\\foo');
  assert.equal(scrubCopyRoot(one+' sibling\\foo',one),one+' sibling\\foo');
});
test('literal regex metacharacters and distinct suffixes',()=>{
  assert.equal(scrubCopyRoot(one,one),'<C>');
  assert.notEqual(dg(one+'\\q.dll',one),dg(two+'\\r.dll',two));
  const foreign=one.replace('.[a]+','Xaaaa');
  assert.equal(scrubCopyRoot(foreign+'\\x',one),foreign+'\\x');
});
test('UNC escaped and POSIX case-sensitive roots',()=>{
  const unc='\\\\share\\root\\copy',u=unc+'\\file';
  assert.equal(scrubCopyRoot(JSON.stringify(u),unc),'"<C>\\\\file"');
  assert.equal(scrubCopyRoot('/tmp/COPY/x','/tmp/copy'),'/tmp/COPY/x');
  assert.equal(scrubCopyRoot('/tmp/copy/x','/tmp/copy'),'<C>/x');
});
test('genuinely different malformed UTF-8 stays byte-different',()=>{
  assert.notEqual(dg(Buffer.from([65,128])),dg(Buffer.from([65,129])));
});
test('binary NUL anywhere prevents timestamp normalization',()=>{
  const value=Buffer.alloc(8193,0x78);
  assert.notEqual(dg(Buffer.concat([value,Buffer.from('\0stamp=1700000000000')])),
    dg(Buffer.concat([value,Buffer.from('\0stamp=1800000000000')])));
});
test('BOM is not discarded in content hashing',()=>{
  assert.notEqual(dg(Buffer.concat([Buffer.from([239,187,191]),Buffer.from('hello')])),dg('hello'));
});
test('valid text still honors existing volatile normalization',()=>{
  assert.equal(dg('stamp=1700000000000'),dg('stamp=1800000000000'));
});
function compare(t,a,b){
 const p=fs.mkdtempSync(path.join(os.tmpdir(),'sln-synthetic-diff-'));
 t.after(()=>fs.rmSync(p,{recursive:true,force:true}));
 const l=path.join(p,'l'),r=path.join(p,'r');fs.mkdirSync(l);fs.mkdirSync(r);
 for(const [root,bytes] of [[l,a],[r,b]]) if(bytes!==null) fs.writeFileSync(path.join(root,'a.dat'),bytes);
 return changedContentDiff({rel:'a.dat',sha:'1111111111111'},{rel:'a.dat',sha:'2222222222222'},l,r,s=>s);
}
test('byte-only mismatch is preserved regardless of lossy decoding',t=>{
 const d=compare(t,Buffer.from([65,128]),Buffer.from([65,129]));
 assert.equal(d.kind,'content-diff');assert.equal(d.diagnostic,'binary');
});
test('post-snapshot convergence cannot erase previously captured mismatch',t=>{
 const d=compare(t,'new','new');assert.equal(d.kind,'content-diff');assert.equal(d.diagnostic,'equal-on-reread');
});
test('failed diagnostic read cannot suppress a captured mismatch',t=>{
 const d=compare(t,'x',null);assert.equal(d.kind,'content-diff');assert.equal(d.diagnostic,'unavailable');
});
test('prefix-only differences report an actual offset, not minus one',t=>{
 const d=compare(t,'abc','abcx');assert.equal(d.normFirstDiff,3);assert.deepEqual(d.normLen,[3,4]);
});
test('first differing semantic character and previews shown',t=>{
 const d=compare(t,'abc','axc');assert.equal(d.normFirstDiff,1);assert.equal(d.n1snip,'abc');assert.equal(d.n2snip,'axc');
});
