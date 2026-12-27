'use strict';
const {auditSupportsVerdict}=require('./write-audit-metadata.cjs');
const fs=require('node:fs'),path=require('node:path');
const {verifyReport}=require('./write-report.cjs');
const MAX_LOG_BYTES=8*1024*1024,MAX_REPORT_BYTES=32*1024*1024;
// Recognize reserved markers broadly so malformed duplicates cannot disappear.
// Parse the actual record strictly: only the UUID admits both letter cases.
const RECORD_START=/^WRITE-HARNESS\s+(?:MATCH|DIFF|ALLOWED|ERR|ERROR)(?:\s|$)/i;
const TERMINAL=/^WRITE-HARNESS (MATCH|DIFF|ALLOWED|ERR|ERROR) channel=(\S+) return=(same|DIFF) events=(same|DIFF) treeDiffs=(0|[1-9]\d*) report=(.+) runId=([a-fA-F0-9-]{36})$/;
function fail(reason) { return {verdict:'ERR',code:2,reason}; }

// Match the archive reader's size/regular-file policy. Read only a bounded
// amount from the same captured descriptor; do not credit a changed capture.
function readBoundedUtf8(file,limit) {
 const usable=st=>st.isFile()&&!st.isSymbolicLink()&&Number.isSafeInteger(st.size)&&st.size>=0&&st.size<=limit;
 const same=(a,b)=>a.dev===b.dev&&a.ino===b.ino&&a.size===b.size&&a.mtimeMs===b.mtimeMs;
 const before=fs.lstatSync(file);
 if(!usable(before))throw Error('unreadable input');
 const fd=fs.openSync(file,'r');
 try {
   const st=fs.fstatSync(fd);
   if(!usable(st)||!same(before,st))throw Error('unstable input');
   const bytes=Buffer.alloc(st.size+1);let n=0;
   while(n<bytes.length){const k=fs.readSync(fd,bytes,n,bytes.length-n,null);if(!k)break;n+=k;}
   if(n!==st.size||!same(st,fs.fstatSync(fd)))throw Error('unstable input');
   return new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(0,n));
 }finally{fs.closeSync(fd);}
}

function samePath(a,b) {
 const l=path.resolve(a),r=path.resolve(b);
 return process.platform==='win32'?l.toLowerCase()===r.toLowerCase():l===r;
}
function parseTerminal(log) {
 if(typeof log!=='string' || Buffer.byteLength(log,'utf8')>MAX_LOG_BYTES) return null;
 let one=null;
 for(const line of log.split(/\r?\n/)) {
   if (/^WRITE-HARNESS-ERROR/i.test(line)) return null;
   if (!RECORD_START.test(line)) continue;
   if(one) return null;
   one=TERMINAL.exec(line);
   if(!one) return null;
 }
 if(!one || !Number.isSafeInteger(Number(one[5]))) return null;
 return {verdict:one[1],channel:one[2],returnEqual:one[3]==='same',eventsEqual:one[4]==='same',
  treeDiffCount:Number(one[5]),file:one[6],id:one[7]};
}

// Validate the truth of a single terminal result, never launch a scenario.
// A filename parsed out of stdout is never used for I/O; only the trusted
// expectation from the consumer is opened.
function classifyWriteResult({id,name,channel,reportPath,execution,stdout}) {
 if(typeof reportPath!=='string' || !reportPath || typeof id!=='string' || typeof name!=='string' || typeof channel!=='string')
   return fail('invalid trusted expectation');
 const line=parseTerminal(stdout);
 if(!line || line.id!==id || line.channel!==channel || !samePath(line.file,reportPath))
   return fail('terminal record missing or disagrees with expected identity');
 let checked;
 try {checked=verifyReport(reportPath,{id,name,execution}, {
   readFileSync:target=>readBoundedUtf8(target,MAX_REPORT_BYTES),
 });}
 catch {return fail('report is stale, invalid, or contradicts process exit');}
 const {report,verdict}=checked, c=report.compare;
 if(verdict!==line.verdict || report.channel!==channel || !c ||
    typeof c.returnEqual!=='boolean' || typeof c.eventsEqual!=='boolean' ||
    !Number.isSafeInteger(c.treeDiffCount) || c.treeDiffCount<0 ||
    !Array.isArray(c.treeDiffs) || c.treeDiffs.length!==Math.min(80,c.treeDiffCount) ||
    c.returnEqual!==line.returnEqual || c.eventsEqual!==line.eventsEqual || c.treeDiffCount!==line.treeDiffCount)
   return fail('terminal summary does not match report');
 if(verdict==='ERR'||verdict==='ERROR') return fail('harness reported an error');
 if(!auditSupportsVerdict(c.snapshotAudit))
   return fail('snapshot is incomplete');
 const match=c.returnEqual && c.eventsEqual && c.treeDiffCount===0;
 if((verdict==='MATCH')!==match) return fail('declared verdict contradicts comparison');
 if(verdict==='ALLOWED' && (typeof report.allowReason!=='string'||!report.allowReason.trim()))
   return fail('no explicit allowance');
 // A deliberate ALLOWED difference remains wrapper success, despite child's
 // legacy exit 1. DIFF is never collapsed into success.
 return {verdict,code:verdict==='DIFF'?1:0};
}

function cli(args) {
 if(args.length!==6) return fail('expected run ID, scenario, channel, exit status, report file and stdout file');
 const [id,name,channel,statusArg,reportPath,logPath]=args;
 if (!/^(?:0|[1-9]\d{0,2})$/.test(statusArg)||Number(statusArg)>255) return fail('invalid exit status');
 try {
   const stdout=readBoundedUtf8(logPath,MAX_LOG_BYTES);
   return classifyWriteResult({id,name,channel,reportPath,execution:{status:Number(statusArg)},stdout});
 } catch {return fail('cannot verify captured output');}
}

if(require.main===module) {
 const result=cli(process.argv.slice(2));
 console.log(result.verdict);
 if(result.reason) console.error(result.reason);
 process.exitCode=result.code;
}
module.exports={classifyWriteResult};
