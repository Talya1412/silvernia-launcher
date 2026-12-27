// Verify the exact v1 schema and the malformed note display path (pure JS).
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict');
const path=require('node:path'), sha=x=>require('node:crypto').createHash('sha256').update(x).digest('hex');
const [asar,zodDir] = process.argv.slice(2);
const zod = require(path.join(path.resolve(zodDir),'index.cjs'));
assert.equal(JSON.parse(fs.readFileSync(path.join(zodDir,'package.json'),'utf8')).version,'4.4.3');
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'preset-display-meta-cases.json'),'utf8'));
const fd=fs.openSync(asar,'r');
let schema, displayNote;
try{
 function at(n,p){assert(Number.isSafeInteger(n)&&n>0&&n<=16*1024**2);assert(Number.isSafeInteger(p)&&p>=0);const b=Buffer.alloc(n);assert.equal(fs.readSync(fd,b,0,n,p),n);return b;}
 const h=at(16,0), m=JSON.parse(at(h.readUInt32LE(12),16)),off=8+h.readUInt32LE(4);
 const entry=n=>{const e=n.split('/').reduce((d,k)=>d.files[k],m);return at(e.size,off+Number(e.offset)).toString('utf8')};
 assert.equal(JSON.parse(entry('package.json')).version,'1.7.6.11');
 const t=entry('out/main/index.cjs').replace(/\r\n/g,'\n');
 const start=t.indexOf('vr=g.z.object({schemaVersion:g.z.literal(1),product:g.z.literal("silverpalace-preset")'),end=t.indexOf(';function _a',start);
 assert(start>=0&&end>start);assert(t.includes('NE=g.z.enum(["full","dlss5"])'));
 const exact=t.slice(start+3,end);
 assert.equal(sha(exact),'eeecc2f71e448f4621d9e74637738f131adda3e46b2b183e8a9253cf55b908d8');
 schema=vm.runInNewContext('('+exact+')',{g:zod,NE:zod.z.enum(['full','dlss5'])},{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
 const r=entry('out/renderer/assets/index-BKBZt0e8.js').replace(/\r\n/g,'\n');
 const a=r.indexOf('globalThis.__SP_TR = function (lang, zh, vi) {'),b=r.indexOf('  };',a);
 assert(a>=0&&b>a);const tr=r.slice(a,b+4);
 assert.equal(sha(tr),'137ca7388bfeebf7e6c78d1bc7bdae47d0258bc04845da9b4898a5916eed0fd8');
 assert(r.includes('if (typeof key !== "string" || !key) return undefined;'));
 assert(r.includes('const presetDisplayNote = (p) => globalThis.__SP_TR(lang, p.note ?? "", p.noteEn ?? p.note ?? "");'));
 assert(r.includes('className: "pr-d-note", children: presetDisplayNote(selected)'));
 // Non-string input always returns undefined from the actual lookup guard;
 // supply a recording guard rather than executing translations or UI code.
 displayNote=vm.runInNewContext(tr+'; (p)=>globalThis.__SP_TR("vi", p.note ?? "", p.noteEn ?? p.note ?? "")',
 {lookup:(_lang,key)=>{assert.notEqual(typeof key,'string');return undefined;}},{timeout:1000,contextCodeGeneration:{strings:false,wasm:false}});
}finally{fs.closeSync(fd)}
const result=[];
for(const c of cases){
 const p={schemaVersion:1,product:'silverpalace-preset',kind:'dlss5',name:'fixture',createdAt:'2026-01-01T00:00:00.000Z',updatedAt:'2026-01-01T00:00:00.000Z',dlss5:{},...c.patch};
 const parsed=schema.safeParse(p);
 assert.equal(parsed.success,c.accepted,c.caseName);
 result.push({caseName:c.caseName,accepted:parsed.success});
}
const objectNote=cases.find(c=>c.caseName==='note_object').patch.note;
const child=displayNote({note:objectNote});
assert.equal(child,objectNote);assert.equal(typeof child,'object');assert.equal(Array.isArray(child),false);
console.log(JSON.stringify({version:'1.7.6.11',zod:'4.4.3',malformedObjectNoteWouldYieldNonrenderableObject:true,cases:result},null,2));
