'use strict';
const {auditSupportsVerdict}=require('./write-audit-metadata.cjs');
const fs=require('node:fs'),path=require('node:path');
const SAFE_NAME=/^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
const UUID=/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/i;
const VERDICTS=new Set(['MATCH','DIFF','ALLOWED','ERR','ERROR']);
const CAP=32*1024*1024;
const validId=v=>typeof v==='string'&&UUID.test(v);
const validName=v=>typeof v==='string'&&SAFE_NAME.test(v);
const timestamp=v=>typeof v==='string'&&!Number.isNaN(Date.parse(v))&&new Date(v).toISOString()===v;
const errorVerdict=v=>v==='ERR'||v==='ERROR';

// Read at most the captured file size + one byte, reject unstable or special
// files. Never return the path or underlying I/O exception in the inventory.
function readJson(file,io=fs) {
 const before=io.lstatSync(file);
 if(!before.isFile() || before.isSymbolicLink() || before.size>CAP) throw Error('unreadable JSON');
 const fd=io.openSync(file,'r');
 try {
   const st=io.fstatSync(fd);
   const identity=(a,b)=>a.dev===b.dev&&a.ino===b.ino&&a.size===b.size&&a.mtimeMs===b.mtimeMs;
   if(!st.isFile() || !identity(before,st) || st.size>CAP) throw Error('unstable JSON');
   const buf=Buffer.alloc(st.size+1);
   let n=0;
   while(n<buf.length) {const k=io.readSync(fd,buf,n,buf.length-n,null);if(!k)break;n+=k;}
   if(n!==st.size || !identity(st,io.fstatSync(fd))) throw Error('unstable JSON');
   return JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(buf.subarray(0,n)));
 } finally {io.closeSync(fd);}
}

function validateManifest(manifest) {
 if(!manifest||manifest.schema!==1||!Array.isArray(manifest.scenarios)||manifest.scenarios.length===0)
   throw Error('nonempty schema-1 scenarios manifest required');
 const names=new Set(),ids=new Set(),out=[];
 for(const item of manifest.scenarios){
   if(!item||!validName(item.name)||names.has(item.name.toLowerCase())) throw Error('invalid or duplicate scenario name');
   names.add(item.name.toLowerCase());
   if(item.channel!==undefined&&(typeof item.channel!=='string'||!item.channel||/\s/.test(item.channel)))
     throw Error('invalid scenario channel');
   if(item.runId!==undefined&&item.runId!==null){
     if(!validId(item.runId)||ids.has(item.runId.toLowerCase())) throw Error('invalid or duplicate expected run ID');
     ids.add(item.runId.toLowerCase());
   }
   out.push({name:item.name,channel:item.channel,runId:item.runId||null});
 }
 return out.sort((a,b)=>a.name.localeCompare(b.name,'en'));
}

function expectedFromScenarios(directory,prefix='',io=fs) {
 if(typeof prefix!=='string')throw Error('invalid scenario prefix');
 const scenarios=[];
 for(const entry of io.readdirSync(directory,{withFileTypes:true})){
   if(!entry.name.toLowerCase().endsWith('.json')||!entry.name.startsWith(prefix))continue;
   if(!entry.isFile())throw Error('scenario manifest is not a regular file');
   const raw=readJson(path.join(directory,entry.name),io);
   if(!raw||!validName(raw.name)||raw.name+'.json'!==entry.name)throw Error('scenario filename and name differ');
   // Nothing else from the scenario is retained.
   scenarios.push({name:raw.name,channel:raw.channel});
 }
 return {schema:1,scenarios};
}

// Exact primary filenames, or explicit archived-history suffixes
// <scenario>.<UUID>-report.json. Find the longest expected scenario prefix
// for history files; other filenames are never opened.
function identifyFile(filename,byName){
 const end='-report.json';
 if(!filename.toLowerCase().endsWith(end))return null;
 const core=filename.slice(0,-end.length),lower=core.toLowerCase();
 if(byName.has(lower))return {expected:byName.get(lower),suffix:null,exact:core===byName.get(lower).name};
 // All expected names are at most 128 characters. Search only possible
 // prefix boundaries from longest to shortest; an unrelated filename is
 // no longer a linear scan of the entire expected-scenario manifest.
 for(let dot=lower.lastIndexOf('.',128);dot>0;dot=lower.lastIndexOf('.',dot-1)){
   const expected=byName.get(lower.slice(0,dot));
   if(expected)return {expected,suffix:core.slice(dot+1),exact:core.startsWith(expected.name+'.')};
 }
 return null;
}

function inspectMetadata(raw,expected,suffix) {
 const id=raw&&raw.run&&validId(raw.run.id)?raw.run.id:null;
 const invalid=reason=>({kind:'MALFORMED',reason,id});
 if(!raw||raw.name!==expected.name||typeof raw.channel!=='string'||!raw.channel||/\s/.test(raw.channel)||
     (expected.channel!==undefined&&raw.channel!==expected.channel))return invalid('IDENTITY_MISMATCH');
 if(!VERDICTS.has(raw.verdict))return invalid('INVALID_VERDICT');
 const err=errorVerdict(raw.verdict), c=raw.compare;
 if(!err||c!==undefined){
   if(!c||typeof c.returnEqual!=='boolean'||typeof c.eventsEqual!=='boolean'||
       !Number.isSafeInteger(c.treeDiffCount)||c.treeDiffCount<0||
       !Array.isArray(c.treeDiffs)||c.treeDiffs.length!==Math.min(80,c.treeDiffCount))
     return invalid('INCOMPLETE_COMPARISON');
   const match=c.returnEqual&&c.eventsEqual&&c.treeDiffCount===0;
   if(!err&&((raw.verdict==='MATCH')!==match))return invalid('CONTRADICTORY_VERDICT');
   if(!auditSupportsVerdict(c.snapshotAudit,err))return invalid('INCOMPLETE_SNAPSHOT');
 }
 if(!err&&(raw.fixtureMutated||raw.cleanupFailed))return invalid('CONTRADICTORY_FINAL_CHECK');
 if(raw.verdict==='ALLOWED'&&(typeof raw.allowReason!=='string'||!raw.allowReason.trim()))
   return invalid('MISSING_ALLOWANCE');
 const verdict=err?'ERR':raw.verdict;
 if(raw.run===undefined&&suffix===null&&raw.runId===undefined)return {kind:'LEGACY',id:null,verdict};
 if(!raw.run||raw.run.schema!==1||!id||(raw.runId!==undefined&&raw.runId!==id)||!timestamp(raw.run.completedAt))
   return invalid('INVALID_RUN_ID_OR_COMPLETION');
 if(suffix!==null&&suffix!==id)return invalid('FILENAME_RUN_ID_MISMATCH');
 return {kind:'VALID',id,verdict};
}

function inspectFile(directory,entry,match,io) {
 if(!match.exact||match.suffix!==null&&!validId(match.suffix))return {kind:'MALFORMED',reason:'INVALID_FILENAME',id:null};
 if(!entry.isFile())return {kind:'MALFORMED',reason:'NOT_REGULAR_FILE',id:null};
 try {return inspectMetadata(readJson(path.join(directory,entry.name),io),match.expected,match.suffix);}
 catch {return {kind:'MALFORMED',reason:'UNREADABLE_JSON',id:null};}
}
const tally=(list,key)=>Object.fromEntries([...list.reduce((m,x)=>{const k=key(x);m.set(k,(m.get(k)||0)+1);return m;},new Map())].sort(([a],[b])=>a.localeCompare(b,'en')));

function inventory(manifest,directory,io=fs) {
 const expected=validateManifest(manifest);
 const byName=new Map(expected.map(x=>[x.name.toLowerCase(),x]));
 const grouped=new Map(expected.map(x=>[x.name,[]]));
 let ignoredReportFiles=0;
 for(const entry of io.readdirSync(directory,{withFileTypes:true})){
   if(!entry.name.toLowerCase().endsWith('-report.json'))continue;
   const match=identifyFile(entry.name,byName);
   if(!match){ignoredReportFiles++;continue;}
   grouped.get(match.expected.name).push(inspectFile(directory,entry,match,io));
 }
 const all=[...grouped.values()].flat(), idFreq=new Map();
 for(const item of all)if(item.id){const k=item.id.toLowerCase();idFreq.set(k,(idFreq.get(k)||0)+1);}
 const duplicates=new Set([...idFreq].filter(([,n])=>n>1).map(([k])=>k));
 const rows=expected.map(e=>{
   const items=grouped.get(e.name), valid=items.filter(x=>x.kind==='VALID'),legacy=items.filter(x=>x.kind==='LEGACY'),
     bad=items.filter(x=>x.kind==='MALFORMED'), dup=items.filter(x=>x.id&&duplicates.has(x.id.toLowerCase()));
   const current=e.runId?valid.filter(x=>x.id===e.runId):[];
   const stale=e.runId?valid.filter(x=>x.id!==e.runId):[];
   let status;
   if(items.length===0)status='MISSING';
   else if(dup.length)status='DUPLICATE_ID';
   else if(bad.length)status='MALFORMED';
   else if(current.length===1)status='VERIFIED_'+current[0].verdict;
   else if(e.runId&&stale.length)status='STALE';
   else if(valid.length)status=valid.length>1?'UNVERIFIED_MULTIPLE':'UNVERIFIED';
   else status='LEGACY';
   return {name:e.name,expectedRunProvided:!!e.runId,status,candidateReports:items.length,
     staleReports:stale.length,legacyReports:legacy.length,malformedReports:bad.length,duplicateIdReports:dup.length,
     observedVerdicts:tally([...valid,...legacy],x=>x.verdict),
     malformedReasons:tally(bad,x=>x.reason)};
 });
 const verified=rows.filter(r=>r.status.startsWith('VERIFIED_'));
 const verifiedVerdicts=tally(verified,r=>r.status.slice('VERIFIED_'.length));
 const historicalOnly=rows.filter(r=>!r.expectedRunProvided);
 const coverage={expectedScenarios:rows.length,locatedScenarios:rows.filter(r=>r.candidateReports>0).length,
   verifiedScenarios:verified.length,verifiedVerdicts,withoutExpectedRunId:historicalOnly.length,
   candidateReports:all.length,ignoredReportFiles,distinctDuplicateRunIds:duplicates.size,
   observedArchiveRecordVerdicts:tally(all.filter(x=>x.kind==='VALID'||x.kind==='LEGACY'),x=>x.verdict),
   statuses:tally(rows,r=>r.status)};
 const exitCode=verified.length!==rows.length||verifiedVerdicts.ERR?2:verifiedVerdicts.DIFF?1:0;
 return {schema:1,verificationScope:'ARCHIVE_METADATA_ONLY_NO_PROCESS_EXIT',coverage,rows,exitCode};
}

function cli(args){
 const options={};
 if(args.length%2!==0)throw Error('expected option and value pairs');
 for(let i=0;i<args.length;i+=2){
   if(!['--manifest','--scenario-dir','--reports','--prefix'].includes(args[i])||options[args[i]]!==undefined)
     throw Error('invalid or duplicate option');
   options[args[i]]=args[i+1];
 }
 if(!options['--reports']||!!options['--manifest']===!!options['--scenario-dir']||
     options['--manifest']&&options['--prefix']!==undefined)throw Error('use --manifest or --scenario-dir, plus --reports');
 const manifest=options['--manifest']?readJson(options['--manifest']):expectedFromScenarios(options['--scenario-dir'],options['--prefix']||'');
 return inventory(manifest,options['--reports']);
}
if(require.main===module){
 try{const result=cli(process.argv.slice(2));console.log(JSON.stringify(result,null,2));process.exitCode=result.exitCode;}
 catch{console.log(JSON.stringify({schema:1,error:'invalid, unreadable or empty inventory inputs',exitCode:2}));process.exitCode=2;}
}
module.exports={inventory,expectedFromScenarios,validateManifest};
