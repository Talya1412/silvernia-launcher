'use strict';
const path = require('node:path');

const SAMPLE_LIMIT = 20;
function createSnapshotAudit() { return {issueCount:0, issues:[], stages:{}}; }
function snapshotVerdict(audit, candidate) { return audit.issueCount > 0 ? 'ERROR' : candidate; }

// Never treat an unreadable subtree, an unobserved special entry, or a collision
// between two normalized paths as a complete snapshot. Keep collecting evidence
// so the caller can tear its processes down normally before returning ERROR.
function captureTree({root, ignore, phase, audit, io, normalize, hash}) {
  const out = new Map(), summary = {entries:0, issues:0};
  audit.stages[phase] = summary;
  const note = (kind,rel,detail) => {
    audit.issueCount++; summary.issues++;
    if (audit.issues.length < SAMPLE_LIMIT) audit.issues.push({phase,kind,path:rel||'.',...detail});
  };
  const add = (key,value) => {
    if (out.has(key)) {
      note('normalized-path-collision',value.rel,{other:out.get(key).rel});
      return;
    }
    out.set(key,value);
  };
  const visit = (dir,rel) => {
    let entries;
    try { entries = io.readdirSync(dir,{withFileTypes:true}); }
    catch (err) { note('directory-unreadable',rel,{code:err.code || 'unavailable'}); return; }
    for (const entry of entries) {
      const full=path.join(dir,entry.name), r=rel?rel+'/'+entry.name:entry.name, low=r.toLowerCase();
      if (ignore.some(ig=>low.includes(ig))) continue;
      if (entry.isDirectory()) {
        if (ignore.some(ig=>(low+'/').includes(ig))) continue;
        add(normalize(low,root)+'/',{sha:'<dir>',size:0,rel:r});
        visit(full,r);
      } else if (entry.isFile()) {
        let sha,size;
        try { sha=hash(full,root); size=io.statSync(full).size; }
        catch (err) { note('file-unreadable',r,{code:err.code || 'unavailable'}); continue; }
        const key=normalize(low,root).replace(/\b[0-9a-f]{64}\b/g,'<H>');
        add(key,{sha,size,rel:r});
      } else {
        // Do not follow symbolic links/reparse entries to inspect their targets.
        note('unsupported-entry',r,{});
      }
    }
  };
  visit(root,'');
  summary.entries=out.size;
  return out;
}
module.exports = {createSnapshotAudit,captureTree,snapshotVerdict};
