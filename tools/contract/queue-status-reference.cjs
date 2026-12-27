// Only read an authorized local ASAR; execute three pinned method bodies over
// in-memory process and queue doubles. No real process enumeration or queue operation occurs.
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
const reader=slice(src,'const _wsReadQueue=',',_wsStopQueueWatcher=','a9d49d46bc8908815b6eb62b683f4157009b0d88269d9b0e8edf8094cabcf49f');
const handler=slice(src,'n("silver:mod-queue-get",','),n("silver:mod-queue-remove"','301b0091edb6934f68bb958e8edee5d31bf7dc40f0bf3f30cd36cb476633d647');
const q=slice(src,'async function qS(t){','async function _S(','0cb084b5b179312c7e4d68abdec759ee636da5790481a1fd1e46c2c471966b7e',true);
const data=[{modName:'b',enabled:true,extra:'fixture'},{modName:'a',enabled:false}];
const out={};
(async()=>{
 for(const [name,a,r,g,queue,error] of [
   ['idle',false,false,false,[],false],['applying',true,false,false,data,false],
   ['restarting',false,true,false,data,false],['both',true,true,false,[],false],
   ['game_only',false,false,true,[],false],['nonarray',false,false,false,{},false],
   ['probe_error',true,false,false,data,true]
 ]){
   const opts={_wsQueueFile:'fixture/queue.json',_wsReadJson:async p=>{assert.equal(p,'fixture/queue.json');return queue;},
      _wsQueueApplying:a,_wsQueueRestarting:r,t:{core:{deps:{processes:'synthetic'}}},$i:'synthetic',
      Ie:async p=>{assert.equal(p,'synthetic');if(error)throw Error('fake offline');return g;},
      Error,ya:async()=>false,p:class SyntheticError extends Error{},Zl:()=>false};
   const api=vm.runInNewContext('(()=>{const _wsReadQueue='+reader+';return {wrap:'+q+',handler:'+handler+'}})()',opts,{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
   const v=JSON.parse(JSON.stringify(await api.wrap(api.handler)));
   assert.deepEqual(v,{ok:true,value:{items:Array.isArray(queue)?queue:[],applying:a||r,gameRunning:error?false:g}});
   out[name]=v;
 }
 console.log(JSON.stringify({version:'1.7.6.11',cases:out},null,2));
})().catch(e=>{console.error(e.message);process.exitCode=1;});
