// Replay only the exact, hash-pinned v1.7.6.11 comparator over synthetic rows.
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict'), path=require('node:path');
const sha=x=>require('node:crypto').createHash('sha256').update(x).digest('hex');
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'preset-order-cases.json'),'utf8'));
const fd=fs.openSync(process.argv[2],'r'); let comparator;
try{
 function at(n,p){assert(Number.isSafeInteger(n)&&n>0&&n<=16*1024**2);assert(Number.isSafeInteger(p)&&p>=0); const b=Buffer.alloc(n);assert.equal(fs.readSync(fd,b,0,n,p),n);return b;}
 const h=at(16,0), m=JSON.parse(at(h.readUInt32LE(12),16)), off=8+h.readUInt32LE(4);
 const entry=n=>{const e=n.split('/').reduce((d,k)=>d.files[k],m);return at(e.size,off+Number(e.offset)).toString('utf8')};
 assert.equal(JSON.parse(entry('package.json')).version,'1.7.6.11');
 const t=entry('out/main/index.cjs').replace(/\r\n/g,'\n');
 const a=t.indexOf('const e=r=>r==="builtin"?0:r==="user"?1:2;A.sort('), b=t.indexOf(';const i=this.deps.game()',a);
 assert(a>=0 && b>a); comparator=t.slice(a,b);
 assert.equal(sha(comparator),'50d5153ace54e6ea81a6497c2bc8479f322fa0ec96378d0251006d2c057c1c0c');
}finally{fs.closeSync(fd)}
const results=[];
for(const c of cases){
 const v=vm.runInNewContext(comparator,{A:JSON.parse(JSON.stringify(c.input))},{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
 const ids=Array.from(v,x=>x.id);assert.deepEqual(ids,c.expected,c.caseName); results.push({caseName:c.caseName,ids});
}
console.log(JSON.stringify({version:'1.7.6.11',cases:results},null,2));
