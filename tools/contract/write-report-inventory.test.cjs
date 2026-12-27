'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),crypto=require('node:crypto');
const {spawnSync}=require('node:child_process');
const {inventory,expectedFromScenarios,validateManifest}=require('./write-report-inventory.cjs');
const uuid=()=>crypto.randomUUID(), schema=scenarios=>({schema:1,scenarios});
const expected=(name,runId=uuid())=>({name,channel:'synthetic:return',runId});
function tmp(t){
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'sln-inventory-unit-'));
 t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));return dir;
}
function report(e,extra={}){
 return {name:e.name,channel:e.channel,run:{schema:1,id:e.runId,completedAt:'2026-12-26T00:00:00.000Z'},
  verdict:'MATCH',compare:{returnEqual:true,eventsEqual:true,treeDiffCount:0,treeDiffs:[]},...extra};
}
function write(dir,name,doc,suffix=null){fs.writeFileSync(path.join(dir,name+(suffix?'.'+suffix:'')+'-report.json'),JSON.stringify(doc));}
function diff(){return{returnEqual:false,eventsEqual:true,treeDiffCount:0,treeDiffs:[]};}
function row(r,name){return r.rows.find(x=>x.name===name);}
test('all exact expected identities verified, explicit allowed remains accepted',t=>{
 const d=tmp(t),a=expected('alpha'),b=expected('beta');
 write(d,a.name,report(a));write(d,b.name,report(b,{verdict:'ALLOWED',allowReason:'documented',compare:diff()}));
 const r=inventory(schema([b,a]),d);
 assert.equal(r.exitCode,0);assert.equal(r.coverage.verifiedScenarios,2);assert.deepEqual(r.coverage.verifiedVerdicts,{ALLOWED:1,MATCH:1});
 assert.deepEqual(r.rows.map(x=>x.name),['alpha','beta']);
});
test('verified difference cannot become full pass',t=>{
 const d=tmp(t),a=expected('alpha');write(d,a.name,report(a,{verdict:'DIFF',compare:diff()}));
 const r=inventory(schema([a]),d);assert.equal(r.exitCode,1);assert.equal(row(r,a.name).status,'VERIFIED_DIFF');
});
test('one archived result is not coverage of all expected scenarios',t=>{
 const d=tmp(t),a=expected('a'),b=expected('b'),c=expected('c');write(d,a.name,report(a));
 const r=inventory(schema([a,b,c]),d);
 assert.equal(r.exitCode,2);assert.equal(r.coverage.locatedScenarios,1);assert.equal(r.coverage.verifiedScenarios,1);
 assert.equal(row(r,b.name).status,'MISSING');assert.equal(row(r,c.name).status,'MISSING');
});
test('legacy report without run metadata is not current proof',t=>{
 const d=tmp(t),a=expected('a'),doc=report(a);delete doc.run;write(d,a.name,doc);
 const r=inventory(schema([a]),d);assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'LEGACY');
 assert.deepEqual(row(r,a.name).observedVerdicts,{MATCH:1});
});
test('well-formed report without externally expected ID stays unverified',t=>{
 const d=tmp(t),a=expected('a');
 write(d,a.name,report(a));
 const r=inventory(schema([{name:a.name,channel:a.channel}]),d);
 assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'UNVERIFIED');assert.equal(r.coverage.withoutExpectedRunId,1);
});
test('two different IDs without an expected identity never choose a latest pass',t=>{
 const d=tmp(t),a=expected('a'),older=expected('a');
 write(d,a.name,report(a));write(d,a.name,report(older),older.runId);
 const r=inventory(schema([{name:a.name}]),d);
 assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'UNVERIFIED_MULTIPLE');
});
test('stale archive different run ID is not proof of requested run',t=>{
 const d=tmp(t),a=expected('a'),old=expected('a');write(d,a.name,report(old));
 const r=inventory(schema([a]),d);assert.equal(row(r,a.name).status,'STALE');assert.equal(r.exitCode,2);
});
test('verified exact expected run can coexist with explicit distinct history',t=>{
 const d=tmp(t),a=expected('a'),old=expected('a');
 write(d,a.name,report(a));write(d,a.name,report(old),old.runId);
 const r=inventory(schema([a]),d);assert.equal(r.exitCode,0);assert.equal(row(r,a.name).staleReports,1);
});
test('duplicated run ID in primary and history copies prevents claiming pass',t=>{
 const d=tmp(t),a=expected('a');
 write(d,a.name,report(a));write(d,a.name,report(a),a.runId);
 const r=inventory(schema([a]),d);assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'DUPLICATE_ID');
 assert.equal(r.coverage.distinctDuplicateRunIds,1);
});
test('same run ID attached to different expected scenarios is ambiguous',t=>{
 const d=tmp(t),a=expected('alpha'),b=expected('beta');
 write(d,a.name,report(a));write(d,b.name,report({...b,runId:a.runId}));
 const r=inventory(schema([a,b]),d);assert.equal(r.exitCode,2);
 assert.equal(row(r,a.name).status,'DUPLICATE_ID');assert.equal(row(r,b.name).status,'DUPLICATE_ID');
});
test('malformed identity, filename suffix, stale timestamps and channel mismatches fail',t=>{
 const d=tmp(t),a=expected('a');
 const variants=[
  {...report(a),run:{schema:1,id:'not-a-uuid',completedAt:'2026-12-26T00:00:00.000Z'}},
  {...report(a),run:{...report(a).run,completedAt:'2026-12-26'}},
  {...report(a),run:{...report(a).run,schema:9}},
  {...report(a),name:'other'},
  {...report(a),channel:'synthetic:other'}
 ];
 for(const doc of variants){write(d,a.name,doc);const r=inventory(schema([a]),d);assert.equal(row(r,a.name).status,'MALFORMED');assert.equal(r.exitCode,2);}
 write(d,a.name,report(a));write(d,a.name,report(a),uuid());
 const r=inventory(schema([a]),d);assert.equal(r.exitCode,2);assert.ok(['DUPLICATE_ID','MALFORMED'].includes(row(r,a.name).status));
});
test('invalid JSON, invalid UTF-8 and broken archive candidate filename not accepted',t=>{
 const d=tmp(t),a=expected('a'),primary=path.join(d,'a-report.json');
 for(const bytes of [Buffer.from('{"partial'),Buffer.concat([Buffer.from(JSON.stringify(report(a)).slice(0,-1)),Buffer.from(', "extra":"'),Buffer.from([0x80]),Buffer.from('"}')])]){
  fs.writeFileSync(primary,bytes);assert.equal(row(inventory(schema([a]),d),'a').status,'MALFORMED');
 }
 write(d,a.name,report(a));write(d,a.name,report(a),'invalid-history-suffix');
 assert.equal(row(inventory(schema([a]),d),'a').status,'MALFORMED');
});
test('contradictory MATCH, false ALLOWED and incomplete snapshot metadata rejected',t=>{
 const d=tmp(t),a=expected('a');
 for(const extra of [
  {compare:diff()},{verdict:'DIFF'},{verdict:'ALLOWED',compare:diff()},
  {compare:{...report(a).compare,snapshotAudit:{issueCount:1}}},
  {compare:{...report(a).compare,treeDiffCount:3}},
  {fixtureMutated:true},{cleanupFailed:true}
 ]){write(d,a.name,report(a,extra));const r=inventory(schema([a]),d);assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'MALFORMED');}
});
test('valid terminal error proves an observed run, not parity pass',t=>{
 const d=tmp(t),a=expected('a');
 write(d,a.name,report(a,{verdict:'ERROR',fixtureMutated:true}));
 const r=inventory(schema([a]),d);assert.equal(r.coverage.verifiedScenarios,1);
 assert.deepEqual(r.coverage.verifiedVerdicts,{ERR:1});assert.equal(r.exitCode,2);
});
test('metadata-only inventory excludes private fields and does not open unrelated candidates',t=>{
 const d=tmp(t),a=expected('a');
 write(d,a.name,report(a,{args:'VERY_PRIVATE_CONFIG',sides:{electron:{config:'C:/private/synthetic-path'}}}));
 fs.writeFileSync(path.join(d,'unrelated-report.json'),'malformed');
 const opened=[],io=new Proxy(fs,{get(target,key){if(key==='openSync')return (...args)=>{opened.push(path.basename(args[0]));return target.openSync(...args);};return target[key];}});
 const r=inventory(schema([a]),d,io),encoded=JSON.stringify(r);
 assert.equal(r.exitCode,0);assert.deepEqual(opened,['a-report.json']);
 assert.equal(r.coverage.ignoredReportFiles,1);assert.ok(!encoded.includes('VERY_PRIVATE_CONFIG'));assert.ok(!encoded.includes('synthetic-path'));
});
test('special candidate paths are not followed or opened',t=>{
 const d=tmp(t),a=expected('a');fs.mkdirSync(path.join(d,'a-report.json'));
 assert.equal(row(inventory(schema([a]),d),'a').status,'MALFORMED');
});
test('invalid manifest inputs, ambiguous names and duplicate expected IDs are rejected',()=>{
 for(const doc of [
  schema([]),schema([{name:'../a'}]),schema([{name:'a'},{name:'A'}]),schema([{name:'x',runId:'abc'}]),
  schema([{name:'a',runId:'9e76ba02-3027-4eb1-ab7c-2e746f9c45d7'},{name:'b',runId:'9E76BA02-3027-4EB1-AB7C-2E746F9C45D7'}])
 ])assert.throws(()=>validateManifest(doc));
});
test('scenario directory mode extracts only name and channel and accepts explicit prefix',t=>{
 const d=tmp(t);
 fs.writeFileSync(path.join(d,'x-one.json'),JSON.stringify({name:'x-one',channel:'safe:return',fixture:'not retained'}));
 fs.writeFileSync(path.join(d,'other.json'),'not parsed because prefix excludes');
 const exp=expectedFromScenarios(d,'x-');
 assert.deepEqual(exp,schema([{name:'x-one',channel:'safe:return'}]));
});
test('overlapping expected names and archived suffixes resolved correctly',t=>{
 const d=tmp(t),a=expected('group'),b=expected('group.longer');
 write(d,a.name,report(a));write(d,b.name,report(b),b.runId);
 const r=inventory(schema([a,b]),d);assert.equal(r.exitCode,0);assert.equal(r.coverage.verifiedScenarios,2);
});
test('CLI emits JSON only and returns fail-closed coverage exit codes',t=>{
 const d=tmp(t),a=expected('a'),manifest=path.join(d,'expected.json'),script=path.join(__dirname,'write-report-inventory.cjs');
 fs.writeFileSync(manifest,JSON.stringify(schema([a])));
 const run=()=>spawnSync(process.execPath,[script,'--manifest',manifest,'--reports',d],{encoding:'utf8',timeout:10000,windowsHide:true});
 let c=run();assert.equal(c.status,2);assert.equal(JSON.parse(c.stdout).coverage.verifiedScenarios,0);
 write(d,a.name,report(a,{verdict:'DIFF',compare:diff()}));c=run();assert.equal(c.status,1);
 write(d,a.name,report(a));c=run();assert.equal(c.status,0);
});

test('legacy top-level ID is not a valid canonical run record',t=>{
 const d=tmp(t),a=expected('a'),raw=report(a);raw.runId=a.runId;delete raw.run;
 write(d,a.name,raw);assert.equal(row(inventory(schema([a]),d),'a').status,'MALFORMED');
});
test('over-limit synthetic candidate rejected without opening',t=>{
 const d=tmp(t),a=expected('a'),p=path.join(d,'a-report.json');fs.writeFileSync(p,'{}');
 fs.truncateSync(p,32*1024*1024+1);
 let opened=false;const io=new Proxy(fs,{get(target,key){if(key==='openSync')return(...args)=>{opened=true;return target.openSync(...args);};return target[key];}});
 const r=inventory(schema([a]),d,io);assert.equal(opened,false);assert.equal(r.exitCode,2);
 assert.equal(row(r,a.name).status,'MALFORMED');
});
test('unstable metadata during read is not credited',t=>{
 const d=tmp(t),a=expected('a');write(d,a.name,report(a));let calls=0;
 const io=new Proxy(fs,{get(target,key){if(key==='fstatSync')return (...args)=>{const st=target.fstatSync(...args);calls++;
   return calls===2?Object.assign(st,{mtimeMs:st.mtimeMs+1}):st;};return target[key];}});
 const r=inventory(schema([a]),d,io);assert.equal(row(r,a.name).status,'MALFORMED');
});
test('inventory explicitly distinguishes archive metadata from process proof',t=>{
 const d=tmp(t),a=expected('a');write(d,a.name,report(a));
 const r=inventory(schema([a]),d);assert.equal(r.verificationScope,'ARCHIVE_METADATA_ONLY_NO_PROCESS_EXIT');
 assert.deepEqual(r.coverage.observedArchiveRecordVerdicts,{MATCH:1});
});

test('provided audit must be a record, not a falsy value pretending the check is absent',t=>{
 const d=tmp(t),a=expected('mock');
 for(const snapshotAudit of [null,false,0,'',[],{}, {issueCount:-1},{issueCount:'0'}]){
   const compare={...report(a).compare,snapshotAudit};write(d,a.name,report(a,{compare}));
   const r=inventory(schema([a]),d);
   assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'MALFORMED');
   assert.deepEqual(row(r,a.name).malformedReasons,{INCOMPLETE_SNAPSHOT:1});
 }
});
test('provided audit cannot hide samples or per-stage issues behind a lower total',t=>{
 const d=tmp(t),a=expected('mock');
 for(const snapshotAudit of [
  {issueCount:0,issues:[{kind:'synthetic'}]},{issueCount:0,issues:'synthetic'},
  {issueCount:0,stages:{left:{issues:1}}},{issueCount:0,stages:[]},
  {issueCount:0,stages:{left:{issues:-1}}},
  {issueCount:1,stages:{left:{issues:1},right:{issues:1}}}
 ]){
  const compare={...report(a).compare,snapshotAudit};
  // ERR permits nonzero totals, not internally contradictory metadata.
  write(d,a.name,report(a,{compare,verdict:'ERROR'}));const r=inventory(schema([a]),d);
  assert.equal(row(r,a.name).status,'MALFORMED');assert.deepEqual(row(r,a.name).malformedReasons,{INCOMPLETE_SNAPSHOT:1});
 }
});
test('absent legacy, compact, and truncated but consistent audit summaries remain readable',t=>{
 const d=tmp(t),a=expected('mock');
 for(const [snapshotAudit,verdict,status] of [
  [undefined,'MATCH','VERIFIED_MATCH'],[{issueCount:0},'MATCH','VERIFIED_MATCH'],
  [{issueCount:0,issues:[],stages:{left:{entries:1,issues:0}}},'MATCH','VERIFIED_MATCH'],
  [{issueCount:27,issues:[{kind:'synthetic'}],stages:{listed:{issues:1}}},'ERROR','VERIFIED_ERR']
 ]){
  const compare={...report(a).compare,snapshotAudit};write(d,a.name,report(a,{compare,verdict}));
  assert.equal(row(inventory(schema([a]),d),a.name).status,status);
 }
});

test('off-manifest archives do not repeatedly case-fold every expected scenario',()=>{
 // A deterministic operation budget, not a wall-clock assertion; no files
 // are opened. Each scenario needs only a constant number of case folds.
 const n=512,manifest=schema(Array.from({length:n},(_,i)=>({name:'lookup-synthetic-'+i})));
 const entries=Array.from({length:n},(_,i)=>({name:'ignored-synthetic-'+i+'-report.json'}));
 const lower=String.prototype.toLowerCase;let scenarioFolds=0,result;
 try{
   String.prototype.toLowerCase=function(){
     if(String(this).startsWith('lookup-synthetic-'))scenarioFolds++;
     return lower.call(this);
   };
   result=inventory(manifest,'unused-mock-directory',{readdirSync:()=>entries,
     openSync(){assert.fail('off-manifest file must not be opened');}});
 }finally{String.prototype.toLowerCase=lower;}
 assert.equal(result.coverage.ignoredReportFiles,n);
 assert.equal(result.coverage.expectedScenarios,n);
 assert.ok(scenarioFolds<=n*5,`repeated case folding: ${scenarioFolds}`);
});
test('an exact dotted name takes priority over another scenario archive suffix',t=>{
 const dir=tmp(t),a=expected('sample'),b=expected(a.name+'.'+a.runId);
 write(dir,a.name,report(a));write(dir,b.name,report(b));
 const r=inventory(schema([a,b]),dir);
 assert.equal(r.coverage.verifiedScenarios,2);
 assert.equal(row(r,a.name).candidateReports,1);assert.equal(row(r,b.name).candidateReports,1);
 assert.equal(r.coverage.distinctDuplicateRunIds,0);
});
test('longest dotted scenario prefix owns malformed and case-mismatched archive suffixes',t=>{
 const dir=tmp(t),a=expected('group'),b=expected('group.detail'),c=expected('group.detail.more');
 for(const e of [a,b,c])write(dir,e.name,report(e));
 write(dir,c.name,report(c),'invalid.suffix');
 fs.writeFileSync(path.join(dir,'GROUP.detail.'+uuid()+'-report.json'),'not opened');
 const r=inventory(schema([a,b,c]),dir);
 assert.equal(row(r,a.name).status,'VERIFIED_MATCH');
 for(const e of [b,c]){
  assert.equal(row(r,e.name).status,'MALFORMED');
  assert.equal(row(r,e.name).candidateReports,2);
  assert.deepEqual(row(r,e.name).malformedReasons,{INVALID_FILENAME:1});
 }
});

test('the longest legal scenario name still recognizes its exact history delimiter',()=>{
 const name='s'.repeat(128),id=uuid();
 const files=[{name:name+'.'+id+'-report.json',isFile:()=>false}];
 const r=inventory(schema([{name}]),'unused-mock-directory',{readdirSync:()=>files});
 assert.equal(row(r,name).candidateReports,1);
 assert.equal(row(r,name).status,'MALFORMED');
 assert.deepEqual(row(r,name).malformedReasons,{NOT_REGULAR_FILE:1});
});

test('canonical archive metadata rejects contradictory explicit legacy run identity',t=>{
 const d=tmp(t),a=expected('mock'),bad=a.runId.replace(/^./,a.runId[0]==='a'?'b':'a');
 for(const runId of [bad,'not-a-run-id',null,{}]){
  write(d,a.name,report(a,{runId}));const r=inventory(schema([a]),d);
  assert.equal(r.exitCode,2);assert.equal(row(r,a.name).status,'MALFORMED');
  assert.deepEqual(row(r,a.name).malformedReasons,{INVALID_RUN_ID_OR_COMPLETION:1});
 }
});
test('canonical archive metadata accepts an absent or exactly agreeing legacy identity',t=>{
 const d=tmp(t),a=expected('mock');
 for(const runId of [undefined,a.runId]){
  write(d,a.name,report(a,{runId}));const r=inventory(schema([a]),d);
  assert.equal(r.exitCode,0);assert.equal(row(r,a.name).status,'VERIFIED_MATCH');
 }
});
