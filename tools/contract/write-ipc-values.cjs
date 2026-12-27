'use strict';
const {isDeepStrictEqual} = require('node:util');

// Only named time fields may receive the legacy epoch-millisecond scrub.
// In particular, don't erase an identically shaped byte count or numeric ID.
// Add further keys only with evidence from a documented channel contract.
const timeKeys = new Set(['addedAt','updatedAt','createdAt','installedAt','time','timestamp']);
const msNum=Symbol('normalized numeric timestamp'), msText=Symbol('normalized string timestamp');
function printable(v) {
  if (v === msNum || v === msText) return v === msNum ? '<MS:number>' : '<MS:string>';
  if (Array.isArray(v)) return v.map(printable);
  if (v !== null && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k,x])=>[k,printable(x)]));
  return v;
}
function normalizeIpc(v,root,normalizeLeaf,field) {
  if (Array.isArray(v)) return v.map(x=>normalizeIpc(x,root,normalizeLeaf,field));
  if (v !== null && typeof v === 'object') {
    return Object.fromEntries(Object.entries(v).map(([k,x])=>[k,normalizeIpc(x,root,normalizeLeaf,k)]));
  }
  const numeric = typeof v === 'number' || (typeof v === 'string' && /^\d{13}$/.test(v));
  if (numeric) {
    if (!timeKeys.has(field)) return v;
    // Retain the wire type even when the timestamp value itself is volatile.
    const n = normalizeLeaf(v,root);
    if (n === '<MS>') return typeof v === 'number' ? msNum : msText;
    return n;
  }
  return normalizeLeaf(v,root);
}

function compareIpcValues(e,t,rootE,rootT,normalizeLeaf) {
  const left=normalizeIpc(e,rootE,normalizeLeaf),right=normalizeIpc(t,rootT,normalizeLeaf);
  // Objects are unordered JSON members. Event arrays and payload arrays
  // remain positional, with strict key presence and primitive types.
  return {left:printable(left),right:printable(right),equal:isDeepStrictEqual(left,right)};
}

module.exports={compareIpcValues};
