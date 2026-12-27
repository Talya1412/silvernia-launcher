// Only read an authorized local ASAR; execute three pinned method bodies over
// an in-memory filesystem double. No package/UI/auto-updater is started.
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
const get=slice(src,'const _suReadPrefs = ',';\nn("silver:app-update-prefs-get"','f3e1b73fe4bbf925c5a0c3bc14d3e7635f644f0639365b4518eafc8ab1f985ef');
const set=slice(src,'n("silver:app-update-prefs-set", ',');\nn("silver:app-update-check"','558a7c919571f67e7b22f6152e6107340483d9cab46d87de87347bc8e9433cf1');
const q=slice(src,'async function qS(t){','async function _S(','0cb084b5b179312c7e4d68abdec759ee636da5790481a1fd1e46c2c471966b7e',true);
let store;let writes=0;
const path='fixture/silvernia-update.json';
const ctx={_suPrefsFile:()=>path,B:{dirname:p=>{assert.equal(p,path);return 'fixture';}},
 w:{readFile:async p=>{assert.equal(p,path);if(store===undefined)throw Error('missing');return store;},
 mkdir:async p=>assert.equal(p,'fixture'), writeFile:async(p,t)=>{assert.equal(p,path);store=t;++writes;}},
 Error,ya:async()=>false,p:class AppError extends Error{},Zl:()=>false};
const api=vm.runInNewContext('(()=>{const _suReadPrefs='+get+';return {get:_suReadPrefs,set:'+set+',wrap:'+q+'}})()',ctx,{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
(async()=>{
 const out={};
 async function check(key,fn,expected){
  const r=JSON.parse(JSON.stringify(await api.wrap(fn)));assert.deepEqual(r,{ok:true,value:expected});out[key]=r.value;
 }
 await check('default_missing',api.get,{autoCheck:true,autoDownload:false});assert.equal(writes,0);
 store='{"autoCheck":false,"autoDownload":true}';await check('existing_opt_out',api.get,{autoCheck:false,autoDownload:true});
 await check('disable_download',()=>api.set({autoDownload:false}),{autoCheck:false,autoDownload:false});
 await check('ignore_non_bool',()=>api.set({autoCheck:"on",autoDownload:"off"}),{autoCheck:false,autoDownload:false});
 await check('enable_check_only',()=>api.set({autoCheck:true}),{autoCheck:true,autoDownload:false});
 assert.deepEqual(JSON.parse(store),{autoCheck:true,autoDownload:false});
 store='{corrupt';await check('corrupt_no_legacy',api.get,{autoCheck:true,autoDownload:false});
 console.log(JSON.stringify({version:"1.7.6.11",cases:out,simulatedWrites:writes},null,2));
})().catch(e=>{console.error(e.message);process.exitCode=1});
