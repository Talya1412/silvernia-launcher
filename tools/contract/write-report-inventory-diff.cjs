'use strict';
const fs=require('node:fs');
const NAME=/^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
const VERDICTS=new Set(['MATCH','DIFF','ALLOWED','ERR']);
const STATUSES=new Set(['MISSING','DUPLICATE_ID','MALFORMED','STALE','LEGACY','UNVERIFIED','UNVERIFIED_MULTIPLE',
 ...[...VERDICTS].map(v=>'VERIFIED_'+v)]);
const REASONS=new Set(['IDENTITY_MISMATCH','INVALID_VERDICT','INCOMPLETE_COMPARISON','CONTRADICTORY_VERDICT','INCOMPLETE_SNAPSHOT',
 'CONTRADICTORY_FINAL_CHECK','MISSING_ALLOWANCE','INVALID_RUN_ID_OR_COMPLETION','FILENAME_RUN_ID_MISMATCH',
 'INVALID_FILENAME','NOT_REGULAR_FILE','UNREADABLE_JSON']);
const COUNTERS=['candidateReports','staleReports','legacyReports','malformedReports','duplicateIdReports'];
const MAX_BYTES=16*1024*1024;
const fail=()=>{throw Error('invalid inventory snapshot');};
const count=v=>Number.isSafeInteger(v)&&v>=0;
const mapObject=x=>x!==null&&typeof x==='object'&&!Array.isArray(x);
const sorted=m=>Object.fromEntries([...Object.entries(m)].sort(([a],[b])=>a.localeCompare(b,'en')));
function plus(a,b){const n=a+b;if(!Number.isSafeInteger(n))fail();return n;}
function addMap(target,source){for(const [k,v] of Object.entries(source))target[k]=plus(target[k]||0,v);}
function positiveMap(obj,allowed){
 if(!mapObject(obj))fail();
 const out={};
 for(const [k,v] of Object.entries(obj)){if(!allowed.has(k)||!count(v)||v===0)fail();out[k]=v;}
 return sorted(out);
}
function equalMap(a,b){return JSON.stringify(sorted(a))===JSON.stringify(sorted(b));}
const sum=obj=>Object.values(obj).reduce(plus,0);
const verified=status=>status.startsWith('VERIFIED_');

function cleanRow(raw) {
 if(!raw||typeof raw.name!=='string'||!NAME.test(raw.name)||typeof raw.expectedRunProvided!=='boolean'||!STATUSES.has(raw.status))
   fail();
 const r={name:raw.name,expectedRunProvided:raw.expectedRunProvided,status:raw.status};
 for(const field of COUNTERS){if(!count(raw[field]))fail();r[field]=raw[field];}
 r.observedVerdicts=positiveMap(raw.observedVerdicts,VERDICTS);
 r.malformedReasons=positiveMap(raw.malformedReasons,REASONS);
 const observed=sum(r.observedVerdicts), valid=observed-r.legacyReports;
 if(valid<0||plus(observed,r.malformedReports)!==r.candidateReports||
    sum(r.malformedReasons)!==r.malformedReports||r.duplicateIdReports>r.candidateReports||
    r.staleReports>valid||(!r.expectedRunProvided&&r.staleReports!==0))fail();
 // Legacy records and these early rejection reasons never carry a parsed ID.
 // Every valid record matching one expected ID must be counted if more than
 // one such record exists, even when other malformed records are present.
 const noIdMalformed=(r.malformedReasons.INVALID_FILENAME||0)+(r.malformedReasons.NOT_REGULAR_FILE||0)+
   (r.malformedReasons.UNREADABLE_JSON||0);
 if(r.duplicateIdReports>r.candidateReports-r.legacyReports-noIdMalformed)fail();
 const current=r.expectedRunProvided?valid-r.staleReports:0;
 if(current>1&&r.duplicateIdReports<current)fail();
 let status;
 if(!r.candidateReports)status='MISSING';
 else if(r.duplicateIdReports)status='DUPLICATE_ID';
 else if(r.malformedReports)status='MALFORMED';
 else if(r.expectedRunProvided){
   if(current===1) {
     if(!verified(r.status)||!r.observedVerdicts[r.status.slice(9)])fail();
     status=r.status;
   } else if(current>1)fail();
   else if(r.staleReports)status='STALE';
   else status='LEGACY';
 } else status=valid>1?'UNVERIFIED_MULTIPLE':valid===1?'UNVERIFIED':'LEGACY';
 if(status!==r.status)fail();
 return r;
}

function summarize(rows){
 const out={expectedScenarios:rows.length,locatedScenarios:0,archiveIdentityMatched:0,archiveIdentityUnmatched:0,withoutExpectedRunId:0,
  candidateReports:0,staleReports:0,legacyReports:0,malformedReports:0,duplicateIdReports:0,
  archiveIdentityVerdicts:{},observedArchiveRecordVerdicts:{},otherOrUnresolvedArchiveRecordVerdicts:{},scenarioStatuses:{}};
 for(const r of rows){
  out.locatedScenarios+=Number(r.candidateReports>0);
  out.archiveIdentityMatched+=Number(verified(r.status));
  out.archiveIdentityUnmatched+=Number(!verified(r.status));
  out.withoutExpectedRunId+=Number(!r.expectedRunProvided);
  for(const name of COUNTERS)out[name]=plus(out[name],r[name]);
  if(verified(r.status))addMap(out.archiveIdentityVerdicts,{[r.status.slice(9)]:1});
  addMap(out.observedArchiveRecordVerdicts,r.observedVerdicts);
  const unresolved={...r.observedVerdicts};
  if(verified(r.status)){const v=r.status.slice(9);unresolved[v]--;if(!unresolved[v])delete unresolved[v];}
  addMap(out.otherOrUnresolvedArchiveRecordVerdicts,unresolved);
  addMap(out.scenarioStatuses,{[r.status]:1});
 }
 for(const k of ['archiveIdentityVerdicts','observedArchiveRecordVerdicts','otherOrUnresolvedArchiveRecordVerdicts','scenarioStatuses'])out[k]=sorted(out[k]);
 return out;
}

function validated(snapshot) {
 if(!snapshot||snapshot.schema!==1||snapshot.verificationScope!=='ARCHIVE_METADATA_ONLY_NO_PROCESS_EXIT'||
     snapshot.error!==undefined||!Array.isArray(snapshot.rows)||!snapshot.rows.length||!mapObject(snapshot.coverage))fail();
 const names=new Set(),rows=[];
 for(const raw of snapshot.rows){
  const r=cleanRow(raw),key=r.name.toLowerCase();
  if(names.has(key))fail();
  names.add(key);rows.push(r);
 }
 rows.sort((a,b)=>a.name.localeCompare(b.name,'en'));
 const s=summarize(rows),c=snapshot.coverage;
 const known={expectedScenarios:s.expectedScenarios,locatedScenarios:s.locatedScenarios,verifiedScenarios:s.archiveIdentityMatched,
   withoutExpectedRunId:s.withoutExpectedRunId,candidateReports:s.candidateReports};
 for(const [k,v] of Object.entries(known))if(c[k]!==v)fail();
 if(!equalMap(positiveMap(c.verifiedVerdicts,VERDICTS),s.archiveIdentityVerdicts)||
    !equalMap(positiveMap(c.observedArchiveRecordVerdicts,VERDICTS),s.observedArchiveRecordVerdicts)||
    !equalMap(positiveMap(c.statuses,STATUSES),s.scenarioStatuses))fail();
 if(!count(c.ignoredReportFiles)||!count(c.distinctDuplicateRunIds)||
    c.distinctDuplicateRunIds>Math.floor(s.duplicateIdReports/2)||
    Boolean(c.distinctDuplicateRunIds)!==Boolean(s.duplicateIdReports))fail();
 const exit=s.archiveIdentityMatched!==s.expectedScenarios||s.archiveIdentityVerdicts.ERR?2:s.archiveIdentityVerdicts.DIFF?1:0;
 if(snapshot.exitCode!==exit)fail();
 return {rows,archiveWideCounters:{ignoredReportFiles:c.ignoredReportFiles,distinctDuplicateRunIds:c.distinctDuplicateRunIds}};
}

function deltaMap(a,b) {
 const out={};
 for(const key of new Set([...Object.keys(a),...Object.keys(b)])){
  const v=(b[key]||0)-(a[key]||0);if(v)out[key]=v;
 }
 return sorted(out);
}
function cohort(before,after) {
 const a=summarize(before),b=summarize(after),delta={};
 for(const k of Object.keys(a))delta[k]=typeof a[k]==='number'?b[k]-a[k]:deltaMap(a[k],b[k]);
 return {before:a,after:b,delta};
}
const minimal=r=>({name:r.name,status:r.status,expectedRunProvided:r.expectedRunProvided,candidateReports:r.candidateReports,
  observedArchiveRecordVerdicts:r.observedVerdicts});

function compareSnapshots(beforeSnapshot,afterSnapshot) {
 const {rows:before,archiveWideCounters:a}=validated(beforeSnapshot);
 const {rows:after,archiveWideCounters:b}=validated(afterSnapshot);
 // These counters are properties of the whole input archive. An ignored
 // file has no scenario; one duplicate ID can span multiple scenario rows.
 // Never assign their deltas to the shared cohort or to any verdict.
 const archiveWideCounters={before:a,after:b,delta:{
   ignoredReportFiles:b.ignoredReportFiles-a.ignoredReportFiles,
   distinctDuplicateRunIds:b.distinctDuplicateRunIds-a.distinctDuplicateRunIds
 }};
 const oldMap=new Map(before.map(x=>[x.name,x])),newMap=new Map(after.map(x=>[x.name,x]));
 const removed=before.filter(x=>!newMap.has(x.name)).map(minimal),added=after.filter(x=>!oldMap.has(x.name)).map(minimal);
 const oldShared=before.filter(x=>newMap.has(x.name)),newShared=oldShared.map(x=>newMap.get(x.name));
 const changed=[],transitions={};let unchangedCommonScenarios=0;
 for(const old of oldShared){
   const now=newMap.get(old.name),statusKey=old.status+' -> '+now.status;
   addMap(transitions,{[statusKey]:1});
   const counterDelta={};
   for(const k of COUNTERS)if(old[k]!==now[k])counterDelta[k]=now[k]-old[k];
   const observedArchiveRecordVerdictDelta=deltaMap(old.observedVerdicts,now.observedVerdicts),
     malformedReasonDelta=deltaMap(old.malformedReasons,now.malformedReasons);
   if(old.status===now.status&&old.expectedRunProvided===now.expectedRunProvided&&!Object.keys(counterDelta).length&&
      !Object.keys(observedArchiveRecordVerdictDelta).length&&!Object.keys(malformedReasonDelta).length) {
     unchangedCommonScenarios++;continue;
   }
   changed.push({name:old.name,beforeStatus:old.status,afterStatus:now.status,
     expectedRunProvided:{before:old.expectedRunProvided,after:now.expectedRunProvided},
     counterDelta,observedArchiveRecordVerdictDelta,malformedReasonDelta});
 }
 return {
   schema:1,scope:'ARCHIVE_INVENTORY_METADATA_DELTA_ONLY',assessment:'NOT_A_PARITY_VERDICT',
   sameRunIdentityEstablished:false,sameBuildEstablished:false,processExitVerified:false,
   archiveWideCounters,scenarioUniverseChanged:Boolean(added.length||removed.length),all:cohort(before,after),
   common:cohort(oldShared,newShared),added,removed,changed,unchangedCommonScenarios,
   statusTransitions:sorted(transitions)
 };
}

// The inputs must be saved inventory JSON, not raw reports. No path from the
// inputs is opened and no source snapshot is modified.
function readSnapshot(file) {
 const before=fs.lstatSync(file);
 if(!before.isFile()||before.isSymbolicLink()||before.size>MAX_BYTES)fail();
 const fd=fs.openSync(file,'r');
 try {
  const st=fs.fstatSync(fd),same=(a,b)=>a.dev===b.dev&&a.ino===b.ino&&a.size===b.size&&a.mtimeMs===b.mtimeMs;
  if(!st.isFile()||!same(before,st)||st.size>MAX_BYTES)fail();
  const buf=Buffer.alloc(st.size+1);let n=0;
  while(n<buf.length){const k=fs.readSync(fd,buf,n,buf.length-n,null);if(!k)break;n+=k;}
  if(n!==st.size||!same(st,fs.fstatSync(fd)))fail();
  return JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(buf.subarray(0,n)));
 }finally{fs.closeSync(fd);}
}
if(require.main===module){
 try{
   const [a,b,...rest]=process.argv.slice(2);if(!a||!b||rest.length)fail();
   console.log(JSON.stringify(compareSnapshots(readSnapshot(a),readSnapshot(b)),null,2));
   // Exit 0 means the two metadata snapshots were structurally comparable,
   // never that any app test passed.
   process.exitCode=0;
 }catch{console.log(JSON.stringify({schema:1,error:'invalid or unreadable inventory snapshots',assessment:'NOT_A_PARITY_VERDICT'}));process.exitCode=2;}
}
module.exports={compareSnapshots};
