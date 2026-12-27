'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const VERSION=1, UUID=/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/i;
const codes=Object.freeze({MATCH:0,DIFF:1,ALLOWED:1,ERR:2,ERROR:2});
function exitForVerdict(v) {
  if (typeof v!=='string' || !Object.hasOwn(codes,v)) throw new Error('unknown report verdict');
  return codes[v];
}
function newRun(id=crypto.randomUUID()) {
  if (typeof id!=='string' || !UUID.test(id)) throw new Error('invalid report run ID');
  return {schema:VERSION,id};
}
function finalTimestamp(value) {
  if (typeof value!=='string' || Number.isNaN(Date.parse(value))) return false;
  return new Date(value).toISOString()===value;
}
function reportName(name) {
  if (typeof name!=='string' || !/^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(name))
    throw new Error('invalid report scenario name');
  return name;
}
function archivedReportPath(dir,name) {
  return path.join(dir,reportName(name)+'-report.json');
}

// Commit a complete, fsynced document by same-directory rename. On an I/O
// failure preserve the previous document and remove only the temp we created.
function atomicJson(target,document,io=fs) {
  const encoded=JSON.stringify(document,null,2);
  if (typeof encoded!=='string') throw new Error('document is not JSON serializable');
  const body=encoded+'\n';
  const tmp=path.join(path.dirname(target),'.sln-report-'+crypto.randomUUID()+'.tmp');
  let fd,owned=false;
  try {
    fd=io.openSync(tmp,'wx');owned=true;
    io.writeFileSync(fd,body,'utf8');
    io.fsyncSync(fd);
    io.closeSync(fd);fd=undefined;
    io.renameSync(tmp,target);owned=false;
  } finally {
    if (fd!==undefined) {try {io.closeSync(fd);} catch {}}
    if (owned) {try {io.unlinkSync(tmp);} catch {}}
  }
}

// No success document or success log is available until all final checks and
// cleanup have resolved. A failure to publish is an error and leaves any old
// archived report distinguishable by run ID. This helper never deletes paths.
function finishReport({report,verdict,run,name,fixtureMutated,keep,workReport,archiveReport,cleanup,
  io=fs,clock=()=>new Date().toISOString()}) {
  exitForVerdict(verdict);
  report.name=reportName(name);
  newRun(run.id);
  if(run.schema!==VERSION)throw new Error('invalid report run schema');
  if(fixtureMutated || report.fixtureMutated) {
    report.fixtureMutated=true;
    verdict='ERR';
  }
  if (report.cleanupFailed) verdict='ERR';
  const target=keep? workReport:archiveReport;
  if(!keep) {
    io.mkdirSync(path.dirname(target),{recursive:true});
    try {cleanup();}
    catch (err) {
      report.cleanupFailed=true;
      report.cleanupErrorCode=err && typeof err.code==='string'?err.code:'unavailable';
      verdict='ERR';
    }
  }
  report.verdict=verdict;
  report.run={...run,completedAt:clock()};
  if(!finalTimestamp(report.run.completedAt)) throw new Error('invalid report completion time');
  atomicJson(target,report,io);
  return {target,verdict,code:exitForVerdict(verdict)};
}

// Read-only verification for a consumer that knows the ID it supplied before
// launching its own runner. A file's mere existence or mtime is not proof of
// THIS run, and a timeout/signal/unexpected exit cannot yield a PASS.
function verifyReport(target,{id,name,execution},io=fs) {
  newRun(id);reportName(name);
  if (!execution || execution.error || execution.signal || !Number.isInteger(execution.status))
    throw new Error('execution was not a normal exit');
  const report=JSON.parse(io.readFileSync(target,'utf8'));
  if (!report || typeof report!=='object' || report.name!==name ||
      !report.run || report.run.schema!==VERSION || report.run.id!==id ||
      (report.runId!==undefined && report.runId!==report.run.id) ||
      !finalTimestamp(report.run.completedAt))
    throw new Error('missing, stale, or incomplete report for expected run');
  const code=exitForVerdict(report.verdict);
  if (code!==execution.status) throw new Error('report disagrees with process status');
  if ((report.fixtureMutated || report.cleanupFailed) && code!==2)
    throw new Error('report claims success despite final failure');
  return {report,code,verdict:report.verdict};
}

module.exports={newRun,archivedReportPath,atomicJson,finishReport,verifyReport,exitForVerdict};
