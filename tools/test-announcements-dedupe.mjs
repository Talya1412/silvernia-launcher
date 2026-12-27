import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { test } from 'node:test';
import { upgradeAnnouncementDedupe } from './announcements-dedupe.mjs';

const legacy=fs.readFileSync(new URL('./fixtures/ui-announcements-parser-legacy.js',import.meta.url),'utf8').replace(/\r\n/g,'\n').trim();
const changed=upgradeAnnouncementDedupe(legacy);
// Exercise synthetic text-only notices. Sorting uses the supported publishedAt
// and pinned fields. No cache, URL access, document, network, or action exists.
function parser(src) {
  const run=vm.runInNewContext(src+'\nparseAnnouncementsPayload',{
    sortAnnouncements:items=>[...items].sort((a,b)=>Number(b.pinned)-Number(a.pinned)||b.publishedAt.localeCompare(a.publishedAt)),
    isSafeHttpsUrl:()=>false, normalizeCode:()=>null, normalizeLink:()=>null, normalizeTag:v=>v??'notice'
  });
  return raw=>JSON.parse(JSON.stringify(run(raw)));
}
const old=parser(legacy),parse=parser(changed);
const valid=(id,title,date='2026-02-02',pinned=false)=>({id,title,content:'Synthetic notice text',publishedAt:date,pinned});
const broken=(id,title)=>({id,title});
test('an empty invalid occurrence cannot hide a valid notice with the same id',()=>{
  const notice=valid('one','Correction');
  const rows=[broken('one','Incomplete'),notice];
  assert.deepEqual(old(rows),[]); assert.deepEqual(parse(rows),old([notice]));
  assert.deepEqual(parse({announcements:rows}),old([notice]));
});
test('multiple discarded entries do not poison trimmed ids; first accepted duplicate still wins',()=>{
  const first=valid(' notice-9 ','First valid'),second=valid('notice-9','Later');
  assert.deepEqual(parse([broken('notice-9','Empty'),broken(' notice-9 ','Also empty'),first,second]),old([first]));
  assert.deepEqual(parse([first,broken('notice-9','Incomplete'),second]),old([first,second]));
});
test('unrelated accepted notices preserve sorted order and complete normalized data',()=>{
  const rows=[valid('old','Old','2025-01-01'),valid('a','Recent','2026-02-03'),valid('p','Pinned','2024-01-01',true)];
  const received=parse([broken('a','Draft'),...rows]); assert.deepEqual(received,old(rows));
  assert.deepEqual(received.map(x=>x.id),['p','a','old']);
});
test('invalid input and textless entries remain ineligible, and valid unique feeds are unchanged',()=>{
  for(const payload of [null,{},'bad',[],[null,{},broken('x','Empty')],{announcements:[valid('v','Published')]}]){
    assert.deepEqual(parse(payload),old(payload));
  }
});
test('the only changed operation is when the id enters the set; preserved LF and CRLF neighbors',()=>{
  const late='    if (!content && images2.length === 0 && codes.length === 0) continue;\n    seen2.add(id);\n';
  const early='    seen2.add(id);\n';
  assert.equal(changed.replace(late,late.replace(early,'')).replace('    const publishedAt =',early+'    const publishedAt ='),legacy);
  for(const nl of ['\n','\r\n']){
    const outside='function unrelated(){ return "seen2.add(id);"; }'+nl;
    const input=outside+legacy.replace(/\n/g,nl)+nl+outside;
    const expected=outside+changed.replace(/\n/g,nl)+nl+outside;
    const result=upgradeAnnouncementDedupe(input); assert.equal(result,expected); assert.equal(upgradeAnnouncementDedupe(result),result);
  }
});
test('absent parser unchanged and ambiguous, truncated, or unfamiliar versions rejected',()=>{
  assert.equal(upgradeAnnouncementDedupe('function Unrelated(){}'),'function Unrelated(){}');
  for(const candidate of [legacy+legacy,legacy.slice(0,-2),legacy.replace('if (!id','if (id')]){
    assert.throws(()=>upgradeAnnouncementDedupe(candidate),/Unrecognized/);
  }
});
