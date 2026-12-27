'use strict';
// Only counts are inspected. Do not retain sample contents, stage names, or paths.
// An omitted audit is valid for older reports; an explicitly malformed one is not.
function auditSupportsVerdict(audit,allowIssues=false) {
 if(audit===undefined)return true;
 const record=x=>x!==null&&typeof x==='object'&&!Array.isArray(x);
 const count=x=>Number.isSafeInteger(x)&&x>=0;
 if(!record(audit)||!count(audit.issueCount)||(!allowIssues&&audit.issueCount!==0))return false;
 if(audit.issues!==undefined&&(!Array.isArray(audit.issues)||audit.issues.length>audit.issueCount))return false;
 if(audit.stages!==undefined){
   if(!record(audit.stages))return false;
   let remaining=audit.issueCount;
   for(const stage of Object.values(audit.stages)){
     if(!record(stage)||!count(stage.issues)||stage.issues>remaining)return false;
     remaining-=stage.issues;
   }
 }
 // Summaries may omit stages and truncate samples; neither is proof that
 // further issues did not exist. Do not require an exact count of samples.
 return true;
}
module.exports={auditSupportsVerdict};
