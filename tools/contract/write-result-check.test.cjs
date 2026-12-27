'use strict';
const test=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),crypto=require('node:crypto');
const {spawnSync}=require('node:child_process');
const {newRun,atomicJson}=require('./write-report.cjs');
const {classifyWriteResult}=require('./write-result-check.cjs');

function fixture(t,p={}){
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'sln-check-unit-'));
 t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
 const reportPath=path.join(root,'reports with spaces.json'),logPath=path.join(root,'stdout.log');
 const id=newRun().id,name='mock-scenario',channel='mock:return';
 const report={name,channel,run:{schema:1,id,completedAt:new Date().toISOString()},
   compare:{returnEqual:true,eventsEqual:true,treeDiffCount:0,treeDiffs:[]},
   verdict:'MATCH',...p};
 atomicJson(reportPath,report);
 const expected={id,name,channel,reportPath}, verdict=report.verdict, code=['MATCH'].includes(verdict)?0:verdict==='DIFF'||verdict==='ALLOWED'?1:2;
 const stdout=()=> 'log start\nWRITE-HARNESS '+report.verdict+' channel='+report.channel+' return='+(report.compare.returnEqual?'same':'DIFF')+
 ' events='+(report.compare.eventsEqual?'same':'DIFF')+' treeDiffs='+report.compare.treeDiffCount+' report='+reportPath+' runId='+report.run.id+'\n';
 return {root,reportPath,logPath,report,expected,stdout,code};
}
function check(f,over={}) {
 return classifyWriteResult({...f.expected,execution:{status:f.code},stdout:f.stdout(),...over});
}
function diffSummary(){return{...fixtureFields(),returnEqual:false};}
function fixtureFields(){return{returnEqual:true,eventsEqual:true,treeDiffCount:0,treeDiffs:[]};}
test('valid MATCH preserves label and wrapper code 0',t=>{
 const f=fixture(t),v=check(f);assert.equal(v.verdict,'MATCH');assert.equal(v.code,0);
});
test('ALLOWED preserves label and maps child exit 1 to wrapper success',t=>{
 const f=fixture(t,{verdict:'ALLOWED',allowReason:'documented synthetic difference',compare:diffSummary()});
 const v=check(f);assert.equal(v.verdict,'ALLOWED');assert.equal(v.code,0);
});
test('actual DIFF remains wrapper code 1',t=>{
 const f=fixture(t,{verdict:'DIFF',compare:diffSummary()});
 const v=check(f);assert.equal(v.verdict,'DIFF');assert.equal(v.code,1);
});
test('ERR/ERROR both map to ERR code 2',t=>{
 for(const verdict of ['ERR','ERROR']){
  const f=fixture(t,{verdict});const v=check(f);assert.equal(v.verdict,'ERR');assert.equal(v.code,2);
 }
});
test('false green printed MATCH with child status 2 is rejected',t=>{
 const f=fixture(t);assert.equal(check(f,{execution:{status:2}}).code,2);
});
test('non-normal child termination rejected despite valid report and stdout',t=>{
 const f=fixture(t);
 for(const execution of [{status:null,signal:'SIGTERM'},{status:null,error:{code:'ETIMEDOUT'}}])
  assert.equal(check(f,{execution}).code,2);
});
test('missing and stale archive cannot be accepted',t=>{
 const f=fixture(t);
 assert.equal(check(f,{id:crypto.randomUUID()}).code,2);
 assert.equal(check(f,{reportPath:path.join(f.root,'missing.json')}).code,2);
});
test('strict stdout requires exactly one well-formed terminal record',t=>{
 const f=fixture(t);
 for(const stdout of ['',f.stdout()+f.stdout(),f.stdout().replace('channel=','wrong='),f.stdout()+'WRITE-HARNESS-ERROR fabricated\n'])
  assert.equal(check(f,{stdout}).code,2);
});
test('stdout run ID, channel and archive path must match the trusted report',t=>{
 const f=fixture(t);
 for(const stdout of [f.stdout().replace(f.expected.id,crypto.randomUUID()),
   f.stdout().replace(f.expected.channel,'mock:other'),f.stdout().replace(f.reportPath,path.join(f.root,'other.json'))])
  assert.equal(check(f,{stdout}).code,2);
});
test('stdout summary and report booleans must agree',t=>{
 const f=fixture(t);
 for(const stdout of [f.stdout().replace('return=same','return=DIFF'),f.stdout().replace('events=same','events=DIFF'),
   f.stdout().replace('treeDiffs=0','treeDiffs=2')])assert.equal(check(f,{stdout}).code,2);
});
test('structured comparison must support declared verdict and explicit allow',t=>{
 for(const p of [
  {verdict:'MATCH',compare:diffSummary()}, {verdict:'DIFF'},
  {verdict:'ALLOWED',compare:diffSummary()}, {verdict:'ALLOWED',allowReason:'reason'},
  {compare:{...fixtureFields(),treeDiffs:[{}]}},
  {compare:{...fixtureFields(),snapshotAudit:{issueCount:1}}}
 ]) {const f=fixture(t,p);assert.equal(check(f).code,2);}
});
test('same run ID with wrong scenario or report channel fails',t=>{
 const f=fixture(t);assert.equal(check(f,{name:'wrong'}).code,2);
 assert.equal(check(f,{channel:'mock:wrong'}).code,2);
});
function cli(f,stdout,code){
 fs.writeFileSync(f.logPath,stdout);
 return spawnSync(process.execPath,[path.join(__dirname,'write-result-check.cjs'),f.expected.id,f.expected.name,f.expected.channel,
  String(code),f.reportPath,f.logPath],{encoding:'utf8',timeout:10000,windowsHide:true});
}
test('CLI emits only stable wrapper label and correct process code',t=>{
 const states=[['MATCH',{},0,'MATCH'],['DIFF',{compare:diffSummary()},1,'DIFF'],
  ['ALLOWED',{compare:diffSummary(),allowReason:'reason'},0,'ALLOWED'],['ERROR',{},2,'ERR']];
 for(const [verdict,extra,status,label] of states){
  const f=fixture(t,{verdict,...extra}),c=cli(f,f.stdout(),f.code);
  assert.equal(c.status,status);assert.equal(c.stdout.trim(),label);
 }
});
test('CLI rejects stdout with malformed encoding and invalid status',t=>{
 const f=fixture(t),bad=Buffer.concat([Buffer.from(f.stdout()),Buffer.from([0x80])]);
 for(const [stdout,code] of [[bad,0],[f.stdout(),'not-a-number'],[f.stdout(),128]]){
  const c=cli(f,stdout,code);assert.equal(c.status,2);assert.equal(c.stdout.trim(),'ERR');
 }
});
test('synthetic owned child can publish a false green before failing; wrapper rejects it',t=>{
 const f=fixture(t), child=spawnSync(process.execPath,['-e','console.log(process.argv[1]);process.exit(2);',
   f.stdout().trimEnd()],{encoding:'utf8',timeout:10000,windowsHide:true});
 assert.equal(child.status,2);assert.match(child.stdout,/WRITE-HARNESS MATCH/);
 const c=cli(f,child.stdout,child.status);assert.equal(c.status,2);assert.equal(c.stdout.trim(),'ERR');
});

test('malformed UTF-8 report cannot be made valid by lossy decoding',t=>{
 const f=fixture(t), raw=Buffer.from(JSON.stringify({...f.report,extra:'change-me'}));
 const a=raw.indexOf(Buffer.from('change-me'));
 fs.writeFileSync(f.reportPath,Buffer.concat([raw.subarray(0,a),Buffer.from([0x80]),raw.subarray(a+9)]));
 assert.equal(check(f).code,2);
});
test('malformed trusted expectations and oversized stdout fail closed',t=>{
 const f=fixture(t);assert.equal(check(f,{reportPath:undefined}).code,2);
 assert.equal(check(f,{stdout:'a'.repeat(8*1024*1024+1)+f.stdout()}).code,2);
});
test('optional Bash smoke: captured status then verifier then legacy aggregate labels',
 {skip:!process.env.SILVERNIA_TEST_BASH},t=>{
 const f=fixture(t),mock=path.join(f.root,'child.cjs'),helper=path.join(__dirname,'write-report.cjs');
 fs.writeFileSync(mock,[
  "const {atomicJson}=require(process.argv[2]);",
  "const [name,id,file]=process.argv.slice(3);const actual=name==='allow'?'ALLOWED':name==='diff'?'DIFF':'MATCH';",
  "const cmp={returnEqual:actual==='MATCH',eventsEqual:true,treeDiffCount:0,treeDiffs:[]};",
  "const report={name,channel:'mock:return',verdict:actual,run:{schema:1,id,completedAt:new Date().toISOString()},compare:cmp,allowReason:'synthetic'};",
  "atomicJson(file,report);console.log('WRITE-HARNESS '+actual+' channel=mock:return return='+(cmp.returnEqual?'same':'DIFF')+' events=same treeDiffs=0 report='+file+' runId='+id);",
  "process.exit(name==='false-match'?2:actual==='MATCH'?0:1);"
 ].join('\n'));
 // This shell invokes ONLY the temporary fake child, never the application
 // or the live harness. Capture the real process exit before checking stdout.
 const shell=[
  'pass=0; diffc=0; errc=0; count=0',
  'for name in "$@"; do',
  '  count=$((count+1)); id=$("$NODE_EXE" -e "process.stdout.write(require(\'node:crypto\').randomUUID())")',
  '  report="$ROOT/$name-report.json"; log="$ROOT/$name-log.txt"',
  '  "$NODE_EXE" "$MOCK" "$HELPER" "$name" "$id" "$report" > "$log"',
  '  child_status=$?',
  '  v=$("$NODE_EXE" "$CHECK" "$id" "$name" mock:return "$child_status" "$report" "$log" 2>/dev/null)',
  '  check_status=$?',
  '  case "$v/$check_status" in',
  '    MATCH/0|ALLOWED/0) pass=$((pass+1));;',
  '    DIFF/1) diffc=$((diffc+1));;',
  '    *) v=ERR; errc=$((errc+1));;',
  '  esac',
  '  echo "$name: $v"',
  'done',
  'echo "TOTALS match=$pass diff=$diffc err=$errc"',
  'if [ "$count" -eq 0 ] || [ "$errc" -gt 0 ]; then exit 2; fi',
  'if [ "$diffc" -gt 0 ]; then exit 1; fi',
  'exit 0'
 ].join('\n');
 const env={...process.env,NODE_EXE:process.execPath,MOCK:mock,HELPER:helper,
  ROOT:f.root,CHECK:path.join(__dirname,'write-result-check.cjs')};
 const cases=[
  [['match','allow'],0,'TOTALS match=2 diff=0 err=0'],
  [['diff'],1,'TOTALS match=0 diff=1 err=0'],
  [['false-match'],2,'TOTALS match=0 diff=0 err=1'],
  [[],2,'TOTALS match=0 diff=0 err=0']
 ];
 for(const [names,status,summary] of cases){
  const out=spawnSync(process.env.SILVERNIA_TEST_BASH,['-c',shell,'mock-shell',...names],
   {env,encoding:'utf8',timeout:15000,windowsHide:true});
  assert.equal(out.status,status,out.stderr);assert.ok(out.stdout.includes(summary),out.stdout);
 }
});

test('explicitly malformed audit values cannot silently become a wrapper MATCH',t=>{
 for(const snapshotAudit of [null,false,0,'',[],{}]){
   const f=fixture(t,{compare:{...fixtureFields(),snapshotAudit}}),r=check(f);
   assert.equal(r.verdict,'ERR');assert.equal(r.code,2);
 }
});
test('nonzero sampled or staged issues cannot become MATCH, DIFF or accepted ALLOWED',t=>{
 for(const snapshotAudit of [
  {issueCount:0,issues:[{kind:'synthetic'}]},
  {issueCount:0,stages:{left:{entries:1,issues:1}}},
  {issueCount:0,stages:{left:{issues:'0'}}}
 ]){
  for(const verdict of ['MATCH','DIFF','ALLOWED']){
   const summary=verdict==='MATCH'?fixtureFields():diffSummary();
   const f=fixture(t,{verdict,allowReason:'synthetic',compare:{...summary,snapshotAudit}}),r=check(f);
   assert.equal(r.code,2);assert.equal(r.verdict,'ERR');
  }
 }
});
test('omitted, compact, and complete clean audits preserve wrapper outcomes',t=>{
 for(const snapshotAudit of [undefined,{issueCount:0},{issueCount:0,issues:[],stages:{left:{issues:0}}}]){
  for(const [verdict,code] of [['MATCH',0],['DIFF',1],['ALLOWED',0]]){
   const summary=verdict==='MATCH'?fixtureFields():diffSummary();
   const f=fixture(t,{verdict,allowReason:'synthetic',compare:{...summary,snapshotAudit}}),r=check(f);
   assert.equal(r.code,code);assert.equal(r.verdict,verdict);
  }
 }
});

test('result verification has the same 32 MiB report boundary as archive inventory',t=>{
 const f=fixture(t),limit=32*1024*1024,initial=fs.statSync(f.reportPath).size;
 fs.appendFileSync(f.reportPath,' '.repeat(limit-initial));
 assert.equal(fs.statSync(f.reportPath).size,limit);
 assert.equal(check(f).code,0);
 fs.appendFileSync(f.reportPath,' ');
 assert.equal(check(f).code,2);
});
test('result verification does not follow a candidate marked as a symbolic link',t=>{
 const f=fixture(t),lstat=fs.lstatSync,open=fs.openSync;let candidateOpened=false,result;
 try{
   fs.lstatSync=function(file,...args){
     if(file===f.reportPath)return {isFile:()=>false,isSymbolicLink:()=>true};
     return lstat.call(fs,file,...args);
   };
   fs.openSync=function(file,...args){
     if(file===f.reportPath)candidateOpened=true;
     return open.call(fs,file,...args);
   };
   result=check(f);
 }finally{fs.lstatSync=lstat;fs.openSync=open;}
 assert.equal(result.code,2);assert.equal(candidateOpened,false);
});
test('result verification rejects a report changed during its capture and closes the descriptor',t=>{
 const f=fixture(t),fstat=fs.fstatSync,close=fs.closeSync;let captures=0,closed=0,result;
 try{
   fs.fstatSync=function(...args){
     const stat=fstat.apply(fs,args);captures++;
     if(captures===2)stat.mtimeMs+=1;
     return stat;
   };
   fs.closeSync=function(...args){closed++;return close.apply(fs,args);};
   result=check(f);
 }finally{fs.fstatSync=fstat;fs.closeSync=close;}
 assert.equal(result.code,2);assert.equal(captures,2);assert.equal(closed,1);
});
test('captured stdout remains compatible at the 8 MiB boundary and rejects one extra byte',t=>{
 const f=fixture(t),terminal=f.stdout(),limit=8*1024*1024;
 const full='a'.repeat(limit-Buffer.byteLength(terminal)-1)+'\n'+terminal;
 assert.equal(Buffer.byteLength(full),limit);
 let result=cli(f,full,0);assert.equal(result.status,0);
 result=cli(f,'a'+full,0);assert.equal(result.status,2);
});

test('a noncanonical SAME marker is not a difference eligible for ALLOWED',t=>{
 for(const field of ['return','events']){
   const compare={...fixtureFields(),[field+'Equal']:false};
   const f=fixture(t,{verdict:'ALLOWED',allowReason:'fabricated marker test',compare});
   const stdout=f.stdout().replace(field+'=DIFF',field+'=SAME');
   const r=check(f,{stdout});assert.deepEqual([r.verdict,r.code],['ERR',2],field);
 }
});
test('an extra malformed terminal or error marker cannot hide beside a canonical result',t=>{
 const f=fixture(t),line=f.stdout().split('\n')[1];
 for(const extra of [line.replace('WRITE-HARNESS MATCH','write-harness match'),
   line.replace('WRITE-HARNESS MATCH','WRITE-HARNESS\tMATCH'),'write-harness-error mock failure']){
   assert.equal(check(f,{stdout:f.stdout()+extra+'\n'}).code,2);
 }
});
test('canonical stdout remains valid with CRLF and an uppercase expected UUID',t=>{
 const f=fixture(t);
 const id='ABCDEF12-ABCD-ABCD-ABCD-ABCDEF123456';
 f.report.run.id=id;atomicJson(f.reportPath,f.report);
 const r=check(f,{id,stdout:f.stdout().replace(/\n/g,'\r\n')});
 assert.deepEqual(r,{verdict:'MATCH',code:0});
});

test('process result cannot accept a contradictory explicit legacy run identity',t=>{
 const f=fixture(t),bad=f.expected.id.replace(/^./,f.expected.id[0]==='a'?'b':'a');
 for(const runId of [bad,'not-a-run-id',null,{}]){
  atomicJson(f.reportPath,{...f.report,runId});
  const r=check(f);assert.equal(r.code,2);assert.equal(r.verdict,'ERR');
 }
});
test('process result accepts absent or exactly agreeing legacy identity',t=>{
 const f=fixture(t);
 for(const runId of [undefined,f.expected.id]){
  atomicJson(f.reportPath,{...f.report,runId});
  assert.deepEqual(check(f),{verdict:'MATCH',code:0});
 }
});
