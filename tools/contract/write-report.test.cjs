'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),crypto=require('node:crypto');
const {spawnSync}=require('node:child_process');
const {newRun,archivedReportPath,atomicJson,finishReport,verifyReport,exitForVerdict}=require('./write-report.cjs');

function tmp(t) {
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'sln-report-unit-'));
 t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
 return root;
}
function input(t,patch={}){
 const root=tmp(t),run=newRun(), report={name:'case-a',compare:{returnEqual:true}};
 return {report,run,name:'case-a',verdict:'MATCH',fixtureMutated:false,keep:false,
  workReport:path.join(root,'local.json'),archiveReport:path.join(root,'archive','case-a-report.json'),
  cleanup:()=>{},clock:()=>new Date('2026-01-01T00:00:00Z').toISOString(),...patch};
}
function verify(opts,id=opts.run.id,execution={status:0}){
 return verifyReport(opts.archiveReport,{id,name:opts.name,execution});
}
function failingIo(method,fn){
 return new Proxy(fs,{get(t,k){if(k===method)return fn;return t[k];}});
}

test('final report carries the result of final mutation validation, not a provisional MATCH',t=>{
 const opts=input(t,{fixtureMutated:true});
 const final=finishReport(opts);
 assert.equal(final.verdict,'ERR');assert.equal(final.code,2);
 const check=verify(opts,opts.run.id,{status:2});
 assert.equal(check.report.fixtureMutated,true);assert.equal(check.verdict,'ERR');
 assert.throws(()=>verify(opts),/disagrees/);
});
test('cleanup failure cannot publish MATCH even when comparison was green',t=>{
 const opts=input(t,{cleanup:()=>{throw Object.assign(Error('fabricated'),{code:'EPERM'});}});
 const done=finishReport(opts), saved=JSON.parse(fs.readFileSync(done.target));
 assert.equal(done.code,2);assert.equal(saved.verdict,'ERR');assert.equal(saved.cleanupFailed,true);
 assert.equal(saved.cleanupErrorCode,'EPERM');
});
test('archive not published until cleanup succeeds',t=>{
 const opts=input(t);
 let cleaned=false;
 opts.cleanup=()=>{assert.equal(fs.existsSync(opts.archiveReport),false);cleaned=true;};
 const done=finishReport(opts);assert.equal(cleaned,true);assert.equal(done.target,opts.archiveReport);
 assert.equal(verify(opts).verdict,'MATCH');
});
test('an explicit ALLOWED outcome still has the legacy exit status',t=>{
 const opts=input(t,{verdict:'ALLOWED'});
 const done=finishReport(opts);
 assert.equal(done.code,1);assert.equal(verify(opts,opts.run.id,{status:1}).verdict,'ALLOWED');
});
test('ordinary DIFF, ERR, and ERROR exit codes are fail-closed',()=>{
 assert.equal(exitForVerdict('DIFF'),1);assert.equal(exitForVerdict('ERR'),2);assert.equal(exitForVerdict('ERROR'),2);
 assert.throws(()=>exitForVerdict('__proto__'),/unknown/);
});
test('KEEP writes local destination and does not clean up',t=>{
 const opts=input(t,{keep:true,cleanup:()=>{throw Error('unexpected cleanup')}});
 const done=finishReport(opts);assert.equal(done.target,opts.workReport);
 assert.equal(fs.existsSync(opts.archiveReport),false);
 assert.equal(verifyReport(done.target,{id:opts.run.id,name:opts.name,execution:{status:0}}).verdict,'MATCH');
});
test('successful rerun publishes an entirely new document and rejects prior run identity',t=>{
 const opts=input(t);
 finishReport(opts);
 const later={...opts,run:newRun(),report:{name:opts.name}};
 finishReport(later);assert.equal(verify(later).report.run.id,later.run.id);
 assert.throws(()=>verify(opts),/stale/);
 assert.deepEqual(fs.readdirSync(path.dirname(opts.archiveReport)),[path.basename(opts.archiveReport)]);
});
test('partial temp write failure leaves prior complete document untouched',t=>{
 const root=tmp(t),target=path.join(root,'report.json');
 atomicJson(target,{old:true});
 const io=failingIo('writeFileSync',(fd,body)=>{fs.writeFileSync(fd,'{"half');throw Error('fake disk full');});
 assert.throws(()=>atomicJson(target,{new:true},io),/disk full/);
 assert.deepEqual(JSON.parse(fs.readFileSync(target)),{old:true});
 assert.deepEqual(fs.readdirSync(root),['report.json']);
});
test('failed atomic rename leaves prior complete document untouched and removes owned temp',t=>{
 const root=tmp(t),target=path.join(root,'report.json');atomicJson(target,{old:true});
 const io=failingIo('renameSync',()=>{throw Error('fabricated rename failure');});
 assert.throws(()=>atomicJson(target,{new:true},io),/rename failure/);
 assert.deepEqual(JSON.parse(fs.readFileSync(target)),{old:true});assert.deepEqual(fs.readdirSync(root),['report.json']);
});
test('failure to create temp does not remove another file',t=>{
 const root=tmp(t),target=path.join(root,'report.json');
 atomicJson(target,{old:true});
 let unlinks=0;
 const io=new Proxy(fs,{get(t,k){if(k==='openSync')return()=>{throw Error('fabricated create failure')};
   if(k==='unlinkSync')return()=>{unlinks++};return t[k];}});
 assert.throws(()=>atomicJson(target,{new:true},io),/create failure/);assert.equal(unlinks,0);
});
test('verification rejects legacy unversioned and malformed reports',t=>{
 const opts=input(t);fs.mkdirSync(path.dirname(opts.archiveReport));
 atomicJson(opts.archiveReport,{name:opts.name,verdict:'MATCH'});
 assert.throws(()=>verify(opts),/stale/);
 fs.writeFileSync(opts.archiveReport,'{"partial');
 assert.throws(()=>verify(opts),SyntaxError);
});
test('wrong scenario, unknown schema/unfinished status and inconsistent exit fail validation',t=>{
 const opts=input(t);finishReport(opts);
 const valid=JSON.parse(fs.readFileSync(opts.archiveReport));
 for(const bad of [{...valid,name:'case-b'},{...valid,run:{...valid.run,schema:999}},
   {...valid,run:{...valid.run,completedAt:undefined}}]){
   atomicJson(opts.archiveReport,bad);assert.throws(()=>verify(opts),/stale/);
 }
 atomicJson(opts.archiveReport,{...valid,fixtureMutated:true});
 assert.throws(()=>verify(opts),/despite final failure/);
 atomicJson(opts.archiveReport,valid);
 assert.throws(()=>verify(opts,opts.run.id,{status:2}),/disagrees/);
});
test('unsafe names and run IDs are refused for archival path or verification',()=>{
 for(const n of ['../x','..','.','a/b','a\\b','C:\\tmp','a'.repeat(129)]) assert.throws(()=>archivedReportPath('x',n),/scenario name/);
 assert.throws(()=>newRun('arbitrary'),/run ID/);
});
test('owned synthetic child exits normally with same run ID',t=>{
 const opts=input(t);
 const modulePath=path.join(__dirname,'write-report.cjs'), data=JSON.stringify({name:opts.name,run:{...opts.run,completedAt:new Date().toISOString()},verdict:'MATCH'});
 fs.mkdirSync(path.dirname(opts.archiveReport));
 const child=spawnSync(process.execPath,['-e',
 'require(process.argv[1]).atomicJson(process.argv[2],JSON.parse(process.argv[3]));',
 modulePath,opts.archiveReport,data],{encoding:'utf8',timeout:10000,windowsHide:true});
 assert.equal(child.status,0);assert.equal(verify(opts,opts.run.id,child).verdict,'MATCH');
});
test('owned synthetic child that hangs after publishing cannot be graded a pass',t=>{
 const opts=input(t);
 const modulePath=path.join(__dirname,'write-report.cjs'),
 data=JSON.stringify({name:opts.name,run:{...opts.run,completedAt:new Date().toISOString()},verdict:'MATCH'});
 fs.mkdirSync(path.dirname(opts.archiveReport));
 const child=spawnSync(process.execPath,['-e',
 'require(process.argv[1]).atomicJson(process.argv[2],JSON.parse(process.argv[3]));setInterval(()=>{},1000);',
 modulePath,opts.archiveReport,data],{encoding:'utf8',timeout:1200,killSignal:'SIGKILL',windowsHide:true});
 assert.equal(child.error?.code,'ETIMEDOUT');assert.equal(fs.existsSync(opts.archiveReport),true);
 assert.throws(()=>verify(opts,opts.run.id,child),/not a normal exit/);
});
test('owned synthetic failed child that never published cannot reuse a successful old run',t=>{
 const opts=input(t);finishReport(opts);
 const child=spawnSync(process.execPath,['-e','process.exit(2)'],{encoding:'utf8',timeout:10000,windowsHide:true});
 assert.equal(child.status,2);assert.throws(()=>verify(opts,crypto.randomUUID(),child),/stale/);
});

test('non-JSON root and circular documents never replace existing report',t=>{
 const root=tmp(t),target=path.join(root,'report.json');
 atomicJson(target,{old:true});const circular={};circular.self=circular;
 for(const input of [undefined,circular])assert.throws(()=>atomicJson(target,input));
 assert.deepEqual(JSON.parse(fs.readFileSync(target)),{old:true});
});
test('invalid JSON verdict types and noncanonical completion timestamps fail',t=>{
 assert.throws(()=>exitForVerdict(['MATCH']),/unknown/);
 const opts=input(t); finishReport(opts);
 const old=JSON.parse(fs.readFileSync(opts.archiveReport));
 atomicJson(opts.archiveReport,{...old,run:{...old.run,completedAt:'2026-01-01'}});
 assert.throws(()=>verify(opts),/incomplete/);
});
test('canonical run verification rejects conflicting explicit legacy run identity',t=>{
 const opts=input(t);finishReport(opts);const valid=JSON.parse(fs.readFileSync(opts.archiveReport));
 const conflicting=opts.run.id.replace(/^./,opts.run.id[0]==='a'?'b':'a');
 for(const runId of [conflicting,'not-a-run-id',null,{}]){
  atomicJson(opts.archiveReport,{...valid,runId});
  assert.throws(()=>verify(opts),/stale|incomplete/);
 }
});
test('canonical run verification still accepts an absent or exactly agreeing legacy identity',t=>{
 const opts=input(t);finishReport(opts);const valid=JSON.parse(fs.readFileSync(opts.archiveReport));
 for(const runId of [undefined,opts.run.id]){
  atomicJson(opts.archiveReport,{...valid,runId});
  assert.equal(verify(opts).verdict,'MATCH');
 }
});
