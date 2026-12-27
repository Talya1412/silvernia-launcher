'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),crypto=require('node:crypto');
const {createSnapshotAudit,captureTree,snapshotVerdict}=require('./write-tree.cjs');
function make(t){
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'sln-synthetic-tree-'));
  t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
  return root;
}
function read(root,opts={}) {
  const audit=opts.audit || createSnapshotAudit();
  const out=captureTree({root,ignore:[],phase:'before',io:fs,normalize:s=>s,
    hash:p=>crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex'),...opts,audit});
  return {out,audit};
}
function denyIo(method) {
 return new Proxy(fs,{get(t,k){
   if(k===method)return()=>{throw Object.assign(new Error('synthetic denial'),{code:'EACCES'});};
   return t[k];
 }});
}
test('ordinary snapshots retain files/directories and per-phase counts',t=>{
 const dir=make(t);fs.mkdirSync(path.join(dir,'a'));fs.writeFileSync(path.join(dir,'a','ok'),'abc');
 const {out,audit}=read(dir);assert.equal(out.size,2);assert.equal(out.get('a/ok').size,3);
 assert.deepEqual(audit.stages.before,{entries:2,issues:0});assert.equal(snapshotVerdict(audit,'MATCH'),'MATCH');
});
test('two different file names mapping to one key are marked ambiguous',t=>{
 const dir=make(t);for(const c of ['a','b'])fs.writeFileSync(path.join(dir,'blob-'+c.repeat(64)+'.dat'),c);
 const {out,audit}=read(dir);assert.equal(out.size,1);assert.equal(audit.issueCount,1);
 const issue=audit.issues[0];assert.equal(issue.kind,'normalized-path-collision');assert.notEqual(issue.path,issue.other);
 for(const v of ['MATCH','DIFF','ALLOWED'])assert.equal(snapshotVerdict(audit,v),'ERROR');
});
test('colliding directories with distinct children are flagged',t=>{
 const dir=make(t);for(const n of ['stamp-1','stamp-2'])fs.mkdirSync(path.join(dir,n));
 const {audit}=read(dir,{normalize:s=>s.replace(/stamp-\d/g,'stamp-<T>')});
 assert.equal(audit.issues[0].kind,'normalized-path-collision');
});
test('missing or unreadable directory is not an empty complete snapshot',t=>{
 const dir=make(t);
 assert.equal(read(path.join(dir,'missing')).audit.issues[0].code,'ENOENT');
 const {audit}=read(dir,{io:denyIo('readdirSync')});assert.deepEqual(audit.issues[0],{phase:'before',kind:'directory-unreadable',path:'.',code:'EACCES'});
});
test('failed hashing or post-read stat is evidence of incomplete input',t=>{
 const dir=make(t);fs.writeFileSync(path.join(dir,'a.dat'),'abc');
 for(const opts of [{hash:()=>{throw Error('synthetic read error')}},{io:denyIo('statSync')}]) {
   const {out,audit}=read(dir,opts);assert.equal(out.size,0);assert.equal(audit.issueCount,1);assert.equal(audit.issues[0].kind,'file-unreadable');
 }
});
test('unsupported links are not followed or silently dropped',()=>{
 let reads=0;const fake={readdirSync:()=>[{name:'link',isFile:()=>false,isDirectory:()=>false}]};
 const {audit}=read('synthetic',{io:fake,hash:()=>{reads++;throw Error('unexpected target read')}});
 assert.equal(reads,0);assert.equal(audit.issues[0].kind,'unsupported-entry');
});
test('intentional ignored subtrees remain outside the snapshot',t=>{
 const root=make(t);fs.mkdirSync(path.join(root,'cache'));fs.writeFileSync(path.join(root,'cache','ignore'),'z');
 const {out,audit}=read(root,{ignore:['cache/']});assert.equal(out.size,0);assert.equal(audit.issueCount,0);
});
test('partial diagnostics are bounded, but total errors and phases are preserved',()=>{
 const dirent=i=>({name:'x'+i,isFile:()=>false,isDirectory:()=>false});
 const io={readdirSync:()=>Array.from({length:40},(_,i)=>dirent(i))};
 const audit=createSnapshotAudit();read('s',{io,audit,phase:'L'});read('s',{io,audit,phase:'R'});
 assert.equal(audit.issueCount,80);assert.equal(audit.issues.length,20);assert.equal(audit.stages.R.issues,40);
});
test('mixed synthetic file sets preserve all unique keys or explicitly flag every collision',t=>{
 const root=make(t), names=Array.from({length:96},(_,i)=>'item-'+i+'.json');
 for(const n of names)fs.writeFileSync(path.join(root,n),'{}');
 for(const buckets of [3,7,31,96]){
  const normalize=s=>s.replace(/item-(\d+)/,(_,i)=>'group-'+(Number(i)%buckets));
  const {out,audit}=read(root,{normalize});assert.equal(out.size,buckets);assert.equal(audit.issueCount,names.length-buckets);
  assert.equal(snapshotVerdict(audit,'MATCH'),buckets===96?'MATCH':'ERROR');
 }
});
