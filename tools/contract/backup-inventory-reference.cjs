// Only read an authorized local ASAR; execute four pinned method bodies over
// an in-memory filesystem double. No package, UI, snapshot write, restore or delete is executed.
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict');
const sha=x=>require('node:crypto').createHash('sha256').update(x).digest('hex');
function main(path) {
 const fd=fs.openSync(path,'r');
 try {
  const read=(n,pos)=>{assert(Number.isSafeInteger(n)&&n>0&&n<=16*1024**2);assert(Number.isSafeInteger(pos)&&pos>=0);const b=Buffer.alloc(n);assert.equal(fs.readSync(fd,b,0,n,pos),n);return b;};
  const h=read(16,0),off=8+h.readUInt32LE(4),meta=JSON.parse(read(h.readUInt32LE(12),16));
  const member=n=>n.split('/').reduce((d,k)=>d.files[k],meta);
  const data=n=>{const e=member(n);return read(e.size,off+Number(e.offset)).toString('utf8')};
  assert.equal(JSON.parse(data('package.json')).version,'1.7.6.11');
  return data('out/main/index.cjs').replace(/\r\n/g,'\n');
 } finally{fs.closeSync(fd);}
}
function slice(src,start,end,digest,includeStart=false) {
 const idx=src.indexOf(start);assert(idx>=0&&idx===src.lastIndexOf(start));
 const a=idx+(includeStart?0:start.length);const b=src.indexOf(end,idx+start.length);assert(b>a);
 const result=src.slice(a,b);assert.equal(sha(result),digest,'source changed: review first');return result;
}
const src=main(process.argv[2]);
const idOk=slice(src,'_bkIdOk=',',_bkTargets=', '340865a4b5c6a0cc4f6e9dd1cfb88b19e67ef7e300f6ac1da19bc02a7a071370');
const list=slice(src,'_bkList=',';n("silver:backup-list"', '19ea112a9c548a9605ee1230825106d63cdbdd900ba22f218118fabc63ff2d91');
const handler=slice(src,'n("silver:backup-list",','),n("silver:backup-create"','96cffadcf6cbd7bb43321eb41f1975e731cc45a09aa1d5c443ad33cbb6fb0aa2');
const q=slice(src,'async function qS(t){','async function _S(','0cb084b5b179312c7e4d68abdec759ee636da5790481a1fd1e46c2c471966b7e',true);
const base='fixture/snapshots';
let exists=false;const old={id:'backup-zzzzzz',label:'old',createdAt:'2026-03-01T00:00:00.000Z',fileCount:2,totalBytes:9,files:[]},recent={...old,id:'backup-aaaaaa',label:'new',createdAt:'2026-03-07T00:00:00.000Z'};
const data=new Map([[base+'/'+old.id+'/manifest.json',old],[base+'/'+recent.id+'/manifest.json',recent],[base+'/backup-broken/manifest.json',null],[base+'/backup-noid00/manifest.json',{label:'no id'}]]);
let reads=[];
const api=vm.runInNewContext('(()=>{const _bkIdOk='+idOk+',_bkList='+list+';return {wrap:'+q+',handler:'+handler+'}})()',
{_bkRoot:base,B:{join:(...args)=>args.join('/')}, gA:async p=>{assert.equal(p,base);return exists;},
w:{readdir:async (d,opts)=>{assert.equal(d,base);assert(opts.withFileTypes);return [old.id,recent.id,'backup-broken','backup-noid00','bad-name','backup-a_file'].map(name=>({name,isDirectory:()=>name!=='backup-a_file'}));}},
_wsReadJson:async(p,fallback)=>{reads.push(p);return data.get(p)??fallback;},Error,ya:async()=>false,p:class Dummy extends Error{},Zl:()=>false},
{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
(async()=>{
 const capture=async()=>JSON.parse(JSON.stringify(await api.wrap(api.handler)));
 const missing=await capture();assert.deepEqual(missing,{ok:true,value:{ok:true,dir:base,items:[]}});assert.equal(reads.length,0);
 exists=true;const full=await capture();assert.deepEqual(full,{ok:true,value:{ok:true,dir:base,items:[recent,old]}});assert.equal(reads.length,4);
 console.log(JSON.stringify({version:'1.7.6.11',missing,full,simulatedManifestReads:reads.length},null,2));
})().catch(e=>{console.error(e.message);process.exitCode=1;});
