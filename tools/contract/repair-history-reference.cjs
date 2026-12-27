// Replay only the hash-pinned v1.7.6.11 read-only getter with fake fs. No repair, scan, export, or real log.
'use strict';
const fs = require('node:fs'), vm = require('node:vm'), assert = require('node:assert/strict'), path = require('node:path');
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'repair-history-cases.json'), 'utf8'));
const fd = fs.openSync(process.argv[2], 'r');
function at(size, off) {
  assert(Number.isSafeInteger(size) && size > 0 && size <= 16 * 1024**2);
  assert(Number.isSafeInteger(off) && off >= 0); const b=Buffer.alloc(size);
  assert.equal(fs.readSync(fd,b,0,size,off),size); return b;
}
let getter;
try {
  const h=at(16,0), head=JSON.parse(at(h.readUInt32LE(12),16)), dataOff=8+h.readUInt32LE(4);
  function entry(n){const e=n.split('/').reduce((d,k)=>d.files[k],head);return at(e.size,dataOff+Number(e.offset)).toString('utf8');}
  assert.equal(JSON.parse(entry('package.json')).version,'1.7.6.11');
  const code=entry('out/main/index.cjs').replace(/\r\n/g,'\n');
  const start=code.indexOf('n("silver:auto-repair-log"'), end=code.indexOf('\nn("silver:auto-repair-export"',start); assert(start>=0 && end>start);
  getter=code.slice(start,end);
  assert.equal(require('node:crypto').createHash('sha256').update(getter).digest('hex'), '6ba6eb05fae0ad1b95ee66fb2354b769f442405d63e400e7b391399907113edd');
} finally { fs.closeSync(fd); }
(async()=>{
  const result=[];
  for(const tc of cases){
    let handler; let calls=0;
    const sandbox={n:(name,fn)=>{assert.equal(name,'silver:auto-repair-log');handler=fn},_arLogPath:()=> 'fixture',
      w:{readFile:async(p,e)=>{assert.equal(p,'fixture');assert.equal(e,'utf8');calls++; if(tc.raw===null)throw new Error('missing'); return tc.raw;}}};
    new vm.Script(getter).runInNewContext(sandbox,{timeout:250}); const v=JSON.parse(JSON.stringify(await handler()));
    assert.equal(calls,1); assert.deepEqual(v,tc.expected); result.push({case:tc.name,returned:v.length});
  }
  console.log(JSON.stringify({version:'1.7.6.11',method:'silver:auto-repair-log',cases:result},null,2));
})().catch(e=>{console.error(e.message);process.exitCode=1});
