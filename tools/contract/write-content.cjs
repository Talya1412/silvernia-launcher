'use strict';
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const tokens = new Map();
function scrubCopyRoot(value, root) {
  if (!root) return value;
  let token = tokens.get(root);
  if (!token) {
    const windows = /^(?:[a-z]:[\\/]|\\\\)/i.test(root);
    const back = root.replace(/\//g, '\\');
    const variants = windows
      ? [back.replace(/\\/g, '\\\\'), back, back.replace(/\\/g, '/')]
      : [root];
    const escaped = [...new Set(variants)].map(s => s.replace(/[.*+?^$()|[\]{}\\]/g,'\\$&'));
    // A sibling such as copy1-old is outside the copy. A path embedded inside
    // another path is not the fixture root either. Raw/JSON-escaped Windows
    // separators are accepted; the actual relative suffix remains untouched.
    token = new RegExp('(?<![\\w./\\\\-])(?:' + escaped.join('|') + ')(?=$|[\\\\/"\\r\\n])',windows?'gi':'g');
    tokens.set(root,token);
  }
  return value.replace(token,'<C>');
}

function strictText(bytes) {
  if (bytes.includes(0)) return null;
  try { return new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(bytes); }
  catch { return null; }
}

function digestContent(bytes, root, normalize) {
  const text = strictText(bytes);
  return crypto.createHash('sha256').update(text === null ? bytes : normalize(text,root)).digest('hex');
}

// A difference is established by the captured digests; rereads supply hints
// only. Never suppress a mismatch because invalid UTF-8 decodes lossily or
// because a file was replaced after the tree snapshot.
function changedContentDiff(v1,v2,c1,c2,normalize) {
  const out = {kind:'content-diff',path:v1.rel,sha1:v1.sha.slice(0,12),sha2:v2.sha.slice(0,12)};
  try {
    const a = strictText(fs.readFileSync(path.join(c1,v1.rel)));
    const b = strictText(fs.readFileSync(path.join(c2,v2.rel)));
    if (a === null || b === null) return {...out,diagnostic:'binary'};
    const x = normalize(a,c1), y = normalize(b,c2), min = Math.min(x.length,y.length);
    let pos = 0;
    while (pos < min && x[pos] === y[pos]) pos++;
    if (pos === min && x.length === y.length) return {...out,diagnostic:'equal-on-reread'};
    out.normFirstDiff = pos;
    out.normLen = [x.length,y.length];
    out.n1snip = x.slice(Math.max(0,pos-40),pos+90);
    out.n2snip = y.slice(Math.max(0,pos-40),pos+90);
  } catch { out.diagnostic = 'unavailable'; }
  return out;
}
module.exports = {scrubCopyRoot,digestContent,changedContentDiff};
