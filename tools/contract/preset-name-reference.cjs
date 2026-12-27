// Hash-pinned v1.7.6.11 preset schema: validate synthetic JSON only.
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict');
const path=require('node:path'), sha=x=>require('node:crypto').createHash('sha256').update(x).digest('hex');
const [asar,zodDir] = process.argv.slice(2);
const zod = require(path.join(path.resolve(zodDir),'index.cjs'));
assert.equal(JSON.parse(fs.readFileSync(path.join(zodDir,'package.json'),'utf8')).version,'4.4.3');
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'preset-name-cases.json'),'utf8'));
const fd=fs.openSync(asar,'r');
let schema;
try{
 function at(n,p){assert(Number.isSafeInteger(n)&&n>0&&n<=16*1024**2);assert(Number.isSafeInteger(p)&&p>=0); const b=Buffer.alloc(n);assert.equal(fs.readSync(fd,b,0,n,p),n);return b;}
 const h=at(16,0), m=JSON.parse(at(h.readUInt32LE(12),16)), off=8+h.readUInt32LE(4);
 const entry=n=>{const e=n.split('/').reduce((d,k)=>d.files[k],m);return at(e.size,off+Number(e.offset)).toString('utf8')};
 assert.equal(JSON.parse(entry('package.json')).version,'1.7.6.11');
 const t=entry('out/main/index.cjs').replace(/\r\n/g,'\n');
 const start=t.indexOf('vr=g.z.object({schemaVersion:g.z.literal(1),product:g.z.literal("silverpalace-preset")');
 const end=t.indexOf(';function _a',start);assert(start>=0&&end>start);
 assert(t.includes('NE=g.z.enum(["full","dlss5"])'));
 const exact=t.slice(start+3,end);
 assert.equal(sha(exact),'eeecc2f71e448f4621d9e74637738f131adda3e46b2b183e8a9253cf55b908d8');
 schema=vm.runInNewContext('('+exact+')',{g:zod,NE:zod.z.enum(['full','dlss5'])},{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
}finally{fs.closeSync(fd)}
const result=[];
for(const c of cases){
 const raw={schemaVersion:1,product:'silverpalace-preset',kind:'dlss5',name:c.name,createdAt:'2026-02-01T00:00:00.000Z',updatedAt:'2026-02-01T00:00:00.000Z',dlss5:{}};
 const parsed=schema.safeParse(raw), actual=parsed.success?parsed.data.name:null;assert.equal(actual,c.expected,c.caseName);
 result.push({caseName:c.caseName,valid:parsed.success,name:actual});
}
console.log(JSON.stringify({version:'1.7.6.11',zod:'4.4.3',cases:result},null,2));
