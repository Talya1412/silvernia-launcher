'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),os=require('node:os'),path=require('node:path'),crypto=require('node:crypto');
const {spawnSync}=require('node:child_process');
const {inventory}=require('./write-report-inventory.cjs');
const {compareSnapshots}=require('./write-report-inventory-diff.cjs');
const uuid=()=>crypto.randomUUID();
function tmp(t){const root=fs.mkdtempSync(path.join(os.tmpdir(),'sln-diff-unit-'));t.after(()=>fs.rmSync(root,{recursive:true,force:true}));return root;}
function snapshot(t,records,ignoredFiles=0){
 const root=tmp(t),expected=[];
 for(const item of records){
   const id=item.id||uuid(),runId=item.expected===false?undefined:item.expectedId||id;
   expected.push({name:item.name,channel:'mock:return',runId});
   if(item.missing)continue;
   const verdict=item.verdict||'MATCH',isDiff=['DIFF','ALLOWED'].includes(verdict);
   const doc={name:item.name,channel:'mock:return',verdict,compare:{returnEqual:!isDiff,eventsEqual:true,treeDiffCount:0,treeDiffs:[]},
     allowReason:verdict==='ALLOWED'?'synthetic':'',run:{schema:1,id,completedAt:'2026-01-01T00:00:00.000Z'}};
   if(item.legacy)delete doc.run;
   if(item.malformed)doc.verdict='NONEXISTENT';
   fs.writeFileSync(path.join(root,item.name+'-report.json'),JSON.stringify(doc));
   if(item.history){
     const oldId=uuid(),old={...doc,run:{...doc.run,schema:1,id:oldId,completedAt:'2025-01-01T00:00:00.000Z'}};
     fs.writeFileSync(path.join(root,item.name+'.'+oldId+'-report.json'),JSON.stringify(old));
   }
   if(item.duplicate)fs.writeFileSync(path.join(root,item.name+'.'+id+'-report.json'),JSON.stringify(doc));
 }
 for(let i=0;i<ignoredFiles;i++)fs.writeFileSync(path.join(root,'not-in-manifest-'+i+'-report.json'),'never parsed');
 return inventory({schema:1,scenarios:expected},root);
}
const clone=x=>JSON.parse(JSON.stringify(x));
test('historical DIFF to MATCH changes observed archive only, not current identity coverage',t=>{
 const a=snapshot(t,[{name:'one',legacy:true,verdict:'DIFF',expected:false}]);
 const b=snapshot(t,[{name:'one',legacy:true,expected:false}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.assessment,'NOT_A_PARITY_VERDICT');
 assert.equal(r.common.before.archiveIdentityMatched,0);assert.equal(r.common.after.archiveIdentityMatched,0);
 assert.deepEqual(r.common.delta.observedArchiveRecordVerdicts,{DIFF:-1,MATCH:1});
 assert.equal(r.changed[0].beforeStatus,'LEGACY');assert.equal(r.changed[0].afterStatus,'LEGACY');
});
test('verified metadata transition never establishes shared run ID, build or process exit',t=>{
 const a=snapshot(t,[{name:'one',verdict:'DIFF'}]),b=snapshot(t,[{name:'one'}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.sameRunIdentityEstablished,false);assert.equal(r.sameBuildEstablished,false);assert.equal(r.processExitVerified,false);
 assert.deepEqual(r.common.delta.archiveIdentityVerdicts,{DIFF:-1,MATCH:1});
 assert.equal(r.statusTransitions['VERIFIED_DIFF -> VERIFIED_MATCH'],1);
});
test('added and removed scenarios separated from common cohort denominator',t=>{
 const a=snapshot(t,[{name:'a'},{name:'gone'}]),b=snapshot(t,[{name:'a'},{name:'new',legacy:true,expected:false}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.scenarioUniverseChanged,true);assert.deepEqual(r.added.map(x=>x.name),['new']);assert.deepEqual(r.removed.map(x=>x.name),['gone']);
 assert.equal(r.common.before.expectedScenarios,1);assert.equal(r.common.after.expectedScenarios,1);
 assert.equal(r.all.before.expectedScenarios,2);assert.equal(r.all.after.expectedScenarios,2);
 assert.equal(r.common.delta.archiveIdentityMatched,0);assert.equal(r.all.delta.archiveIdentityMatched,-1);
});
test('no common names gives zero common coverage without inventing parity',t=>{
 const r=compareSnapshots(snapshot(t,[{name:'a'}]),snapshot(t,[{name:'b'}]));
 assert.equal(r.common.before.expectedScenarios,0);assert.equal(r.common.after.expectedScenarios,0);
 assert.equal(r.unchangedCommonScenarios,0);assert.equal(r.assessment,'NOT_A_PARITY_VERDICT');
});
test('stale, legacy, unknown and missing status remain distinct',t=>{
 const a=snapshot(t,[{name:'a',expectedId:uuid()},{name:'b',expected:false},{name:'c',missing:true},{name:'d',legacy:true}]);
 const b=snapshot(t,[{name:'a'},{name:'b',missing:true},{name:'c',legacy:true},{name:'d',expected:false}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.statusTransitions['STALE -> VERIFIED_MATCH'],1);
 assert.equal(r.statusTransitions['UNVERIFIED -> MISSING'],1);
 assert.equal(r.statusTransitions['MISSING -> LEGACY'],1);
 assert.equal(r.statusTransitions['LEGACY -> UNVERIFIED'],1);
});
test('same metadata receives unchanged count, never implies a new run',t=>{
 const a=snapshot(t,[{name:'a'}]),r=compareSnapshots(a,clone(a));
 assert.equal(r.unchangedCommonScenarios,1);assert.equal(r.changed.length,0);
 assert.equal(r.sameRunIdentityEstablished,false);
});
test('historic extra record count does not increase exact scenario coverage',t=>{
 const id=uuid(),a=snapshot(t,[{name:'a',id}]),b=snapshot(t,[{name:'a',id,history:true}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.common.delta.archiveIdentityMatched,0);assert.equal(r.common.delta.candidateReports,1);
 assert.deepEqual(r.common.delta.observedArchiveRecordVerdicts,{MATCH:1});
 assert.equal(r.changed[0].counterDelta.staleReports,1);
});
test('expected-id presence change shown even if both archive statuses are LEGACY',t=>{
 const a=snapshot(t,[{name:'a',legacy:true}]),b=snapshot(t,[{name:'a',legacy:true,expected:false}]);
 const r=compareSnapshots(a,b);assert.equal(r.changed.length,1);
 assert.deepEqual(r.changed[0].expectedRunProvided,{before:true,after:false});
});
test('duplicates and malformed inputs stay classified as archive defects',t=>{
 const a=snapshot(t,[{name:'a',duplicate:true},{name:'b',malformed:true}]),b=snapshot(t,[{name:'a'},{name:'b',missing:true}]);
 const r=compareSnapshots(a,b);
 assert.equal(r.statusTransitions['DUPLICATE_ID -> VERIFIED_MATCH'],1);
 assert.equal(r.statusTransitions['MALFORMED -> MISSING'],1);
});
test('verified ERR distinct from verified MATCH and missing',t=>{
 const a=snapshot(t,[{name:'a',verdict:'ERROR'},{name:'b',missing:true}]),b=snapshot(t,[{name:'a'},{name:'b',verdict:'DIFF'}]);
 const r=compareSnapshots(a,b);
 assert.deepEqual(r.common.delta.archiveIdentityVerdicts,{DIFF:1,ERR:-1,MATCH:1});
});
test('forged summary coverage count rejected rather than trusted',t=>{
 const a=snapshot(t,[{name:'a'}]),b=clone(a);b.coverage.verifiedScenarios=0;
 assert.throws(()=>compareSnapshots(a,b),/snapshot/);
});
test('duplicate scenario names and unsafe names rejected',t=>{
 const a=snapshot(t,[{name:'a'}]);
 for(const bad of ['a','A','../secret']){
  const b=clone(a);b.rows.push({...b.rows[0],name:bad});
  assert.throws(()=>compareSnapshots(a,b),/snapshot/);
 }
});
test('contradictory status and internal record counts rejected',t=>{
 const a=snapshot(t,[{name:'a'}]);
 for(const update of [
  {expectedRunProvided:false},{candidateReports:0},{staleReports:1},
  {status:'LEGACY'},{observedVerdicts:{DIFF:1}},{malformedReports:1},{status:'UNVERIFIED'}
 ]){const b=clone(a);Object.assign(b.rows[0],update);assert.throws(()=>compareSnapshots(a,b),/snapshot/);}
});
test('forged status, invalid summary exit code and wrong scope rejected',t=>{
 const a=snapshot(t,[{name:'a'}]);
 for(const update of [{verificationScope:'LIVE_EXECUTION'},{exitCode:1},{schema:2},{error:'old error'}]){
  const b={...clone(a),...update};assert.throws(()=>compareSnapshots(a,b),/snapshot/);
 }
});
test('raw payload, paths and IDs present as extras never flow into output',t=>{
 const a=snapshot(t,[{name:'a'}]),b=clone(a);b.rows[0].privateConfig='C:/private-user-synthetic';b.runId='SENSITIVE_RUN_ID';b.rawReport={secret:'PRIVATE_PAYLOAD'};
 const dump=JSON.stringify(compareSnapshots(a,b));
 for(const value of ['C:/private-user-synthetic','SENSITIVE_RUN_ID','PRIVATE_PAYLOAD'])assert.ok(!dump.includes(value));
});
test('case-only renamed scenario not silently treated identical',t=>{
 const a=snapshot(t,[{name:'abc'}]),b=snapshot(t,[{name:'ABC'}]);
 const r=compareSnapshots(a,b);assert.equal(r.scenarioUniverseChanged,true);
 assert.equal(r.common.before.expectedScenarios,0);
});
test('insertion order of row and map keys does not alter computed comparison',t=>{
 const a=snapshot(t,[{name:'a',verdict:'DIFF'},{name:'b'}]),b=clone(a);
 b.rows.reverse();b.coverage.observedArchiveRecordVerdicts={MATCH:1,DIFF:1};
 const r=compareSnapshots(a,b);assert.equal(r.changed.length,0);assert.equal(r.unchangedCommonScenarios,2);
});
test('CLI valid historical comparison returns status 0 for valid input only',t=>{
 const root=tmp(t),a=path.join(root,'before.json'),b=path.join(root,'after.json');
 fs.writeFileSync(a,JSON.stringify(snapshot(t,[{name:'a',legacy:true}])));
 fs.writeFileSync(b,JSON.stringify(snapshot(t,[{name:'a',verdict:'DIFF'}])));
 const exec=spawnSync(process.execPath,[path.join(__dirname,'write-report-inventory-diff.cjs'),a,b],{encoding:'utf8',timeout:10000,windowsHide:true});
 assert.equal(exec.status,0);assert.equal(JSON.parse(exec.stdout).assessment,'NOT_A_PARITY_VERDICT');
});
test('CLI invalid or oversized snapshot is rejected without path disclosure',t=>{
 const root=tmp(t),a=path.join(root,'secret-synthetic.json'),b=path.join(root,'after.json');
 fs.writeFileSync(a,'{"partial');fs.writeFileSync(b,JSON.stringify(snapshot(t,[{name:'a'}])));
 const run=()=>spawnSync(process.execPath,[path.join(__dirname,'write-report-inventory-diff.cjs'),a,b],{encoding:'utf8',timeout:10000,windowsHide:true});
 let exec=run();assert.equal(exec.status,2);assert.ok(!exec.stdout.includes(root));
 fs.truncateSync(a,16*1024*1024+1);exec=run();assert.equal(exec.status,2);
});

test('observed records are partitioned into matched archive identity and other/unresolved',t=>{
 const a=snapshot(t,[{name:'a',history:true},{name:'b',legacy:true,verdict:'DIFF'},{name:'c',expected:false}]);
 const r=compareSnapshots(a,a).all.before;
 assert.deepEqual(r.archiveIdentityVerdicts,{MATCH:1});
 assert.deepEqual(r.observedArchiveRecordVerdicts,{DIFF:1,MATCH:3});
 assert.deepEqual(r.otherOrUnresolvedArchiveRecordVerdicts,{DIFF:1,MATCH:2});
 assert.equal(r.archiveIdentityUnmatched,2);
});
test('shared cohort transition counts cover exactly the common names',t=>{
 const before=snapshot(t,Array.from({length:32},(_,i)=>({name:'case-'+i,expected:i%3===0,legacy:i%4===0,missing:i%5===0})));
 const after=snapshot(t,Array.from({length:32},(_,j)=>{const i=j+10;return {name:'case-'+i,expected:i%2===0,legacy:i%7===0,missing:i%6===0};}));
 const r=compareSnapshots(before,after);
 assert.equal(r.common.before.expectedScenarios,22);
 assert.equal(Object.values(r.statusTransitions).reduce((a,b)=>a+b,0),22);
 assert.equal(r.unchangedCommonScenarios+r.changed.length,22);
 assert.equal(r.added.length,10);assert.equal(r.removed.length,10);
});
test('CLI rejects invalid UTF-8 instead of treating replacement bytes as JSON',t=>{
 const root=tmp(t),a=path.join(root,'before.json'),b=path.join(root,'after.json');
 const safe=Buffer.from(JSON.stringify(snapshot(t,[{name:'a'}])));
 const bad=Buffer.concat([safe.subarray(0,-1),Buffer.from(',"extra":"'),Buffer.from([0x80]),Buffer.from('"}')]);
 fs.writeFileSync(a,bad);fs.writeFileSync(b,safe);
 const r=spawnSync(process.execPath,[path.join(__dirname,'write-report-inventory-diff.cjs'),a,b],{encoding:'utf8',timeout:10000,windowsHide:true});
 assert.equal(r.status,2);
});

function forgeDuplicateCounts(input,counts){
 const s=clone(input);
 for(const r of s.rows){r.duplicateIdReports=counts[r.name];r.status='DUPLICATE_ID';}
 s.coverage.verifiedScenarios=0;s.coverage.verifiedVerdicts={};
 s.coverage.distinctDuplicateRunIds=1;s.coverage.statuses={DUPLICATE_ID:s.rows.length};s.exitCode=2;
 return s;
}
test('legacy records have no run IDs and cannot contribute duplicate IDs',t=>{
 const real=snapshot(t,[{name:'a',legacy:true,expected:false},{name:'b',legacy:true,expected:false}]);
 const forged=forgeDuplicateCounts(real,{a:1,b:1});
 assert.throws(()=>compareSnapshots(forged,forged),/snapshot/);
});
test('malformed records whose ID was never read cannot contribute duplicate IDs',t=>{
 const real=snapshot(t,[{name:'a',malformed:true,expected:false},{name:'b',malformed:true,expected:false}]);
 const forged=forgeDuplicateCounts(real,{a:1,b:1});
 for(const r of forged.rows)r.malformedReasons={UNREADABLE_JSON:1};
 assert.throws(()=>compareSnapshots(forged,forged),/snapshot/);
});
test('multiple valid records matching one expected run require all those duplicate counts',t=>{
 const real=snapshot(t,[{name:'a',history:true},{name:'b'}]);
 const forged=forgeDuplicateCounts(real,{a:1,b:1});
 // Pretend the historical record shares the expected ID, but undercount
 // duplicates: both valid a records must then be part of a duplicate group.
 forged.rows.find(r=>r.name==='a').staleReports=0;
 assert.throws(()=>compareSnapshots(forged,forged),/snapshot/);
});
test('legitimate duplicate records, including malformed metadata with a parsed ID, remain accepted',t=>{
 const id=uuid(),real=snapshot(t,[{name:'a',id},{name:'b',id,expectedId:uuid(),malformed:true}]);
 assert.equal(real.coverage.distinctDuplicateRunIds,1);
 const view=compareSnapshots(real,real);
 assert.equal(view.common.before.scenarioStatuses.DUPLICATE_ID,2);
 assert.equal(view.common.before.duplicateIdReports,2);
 const sameScenario=snapshot(t,[{name:'a',duplicate:true}]);
 assert.equal(compareSnapshots(sameScenario,sameScenario).common.before.duplicateIdReports,2);
});
test('files outside the manifest affect archive-wide counts, not scenario outcomes',t=>{
 const before=snapshot(t,[{name:'alpha',legacy:true,expected:false}],2);
 const after=snapshot(t,[{name:'alpha',legacy:true,expected:false}],1);
 const r=compareSnapshots(before,after);
 assert.deepEqual(r.archiveWideCounters,{
   before:{ignoredReportFiles:2,distinctDuplicateRunIds:0},
   after:{ignoredReportFiles:1,distinctDuplicateRunIds:0},
   delta:{ignoredReportFiles:-1,distinctDuplicateRunIds:0}
 });
 assert.equal(r.changed.length,0);assert.equal(r.unchangedCommonScenarios,1);
 assert.equal(r.common.delta.candidateReports,0);assert.equal(r.sameBuildEstablished,false);
});
test('changed duplicate-ID grouping remains visible with identical per-scenario counters',t=>{
 const first=uuid(),second=uuid(),names=['alpha','beta','gamma','delta'];
 const make=ids=>snapshot(t,names.map((name,i)=>({name,id:ids[i],expected:false})));
 const before=make([first,first,first,first]),after=make([first,first,second,second]);
 assert.deepEqual(before.rows,after.rows);
 const r=compareSnapshots(before,after);
 assert.equal(r.archiveWideCounters.before.distinctDuplicateRunIds,1);
 assert.equal(r.archiveWideCounters.after.distinctDuplicateRunIds,2);
 assert.equal(r.archiveWideCounters.delta.distinctDuplicateRunIds,1);
 assert.equal(r.common.delta.duplicateIdReports,0);assert.equal(r.changed.length,0);
 assert.equal(r.unchangedCommonScenarios,4);assert.equal(r.assessment,'NOT_A_PARITY_VERDICT');
 assert.equal(r.sameRunIdentityEstablished,false);assert.equal(r.processExitVerified,false);
});
test('archive-wide counters omit unknown coverage fields and are never attributed to common scenarios',t=>{
 const before=snapshot(t,[{name:'alpha'}],2),after=snapshot(t,[{name:'beta'}],2);
 before.coverage.privateField='SYNTHETIC_IGNORED_DATA';
 const r=compareSnapshots(before,after);
 assert.deepEqual(r.archiveWideCounters.delta,{ignoredReportFiles:0,distinctDuplicateRunIds:0});
 assert.ok(!JSON.stringify(r).includes('SYNTHETIC_IGNORED_DATA'));
 for(const key of Object.keys(r.archiveWideCounters.before)){
   assert.ok(!Object.hasOwn(r.common.before,key));assert.ok(!Object.hasOwn(r.common.after,key));
 }
});
