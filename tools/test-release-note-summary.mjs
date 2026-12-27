import assert from 'node:assert/strict';
import { test } from 'node:test';
import vm from 'node:vm';
import { upgradeReleaseNotesSummary } from './release-note-summary.mjs';

const before = String.raw`function releaseNotesSummary(notes, lang) {
  const localized = localizeReleaseNotes(notes, lang);
  if (localized.title) return localized.title.replace(VERSION_PREFIX, "");
  for (const raw of localized.body.split("\n")) {
    const line = raw.trim().replace(/^[#\-*•·\d.)\s]+/, "").trim();
    if (line) return line;
  }
  return "";
}`;
const after = upgradeReleaseNotesSummary(before);
const summarize = vm.runInNewContext(after + '\nreleaseNotesSummary',{
  localizeReleaseNotes:(v,lang)=>typeof v==='string'?{title:'',body:v}:v[lang],
  VERSION_PREFIX:/^(\d+(?:\.\d+)+)\s*·\s*/
});
test('preserves numbers that are technical terms, versions, counts, or the entire summary',()=>{
  for(const s of ['4K previews','120 FPS display','3D thumbnails','2.3.1 release','2026 support','.NET support','42','-20°C','+15%']){
    assert.equal(summarize(s,'en'),s);
  }
});
test('removes conventional headings, numeric list and bullet markers without eating content digits',()=>{
  for(const s of ['## 4K previews','- 4K previews','12. 4K previews','2) 4K previews','* 4K previews',
    '+ 4K previews','•4K previews','· 4K previews','### - 4K previews'])assert.equal(summarize(s,'en'),'4K previews');
});
test('skips blank lines, standalone list markers and thematic breaks',()=>{
  assert.equal(summarize('\r\n***\n- - -\n...\n--\n_ _ _\n##\n1.\n•\n4K previews\nlater','en'),'4K previews');
  assert.equal(summarize('\n---\n***\n','en'),'');
});
test('language section and title behavior is unchanged',()=>{
  const sections={en:{title:'2.1 · Notable changes',body:'ignored'},vi:{title:'',body:'## 4K mới'},
    zh:{title:'',body:'- 3D 预览'}};
  assert.equal(summarize(sections,'en'),'Notable changes');
  assert.equal(summarize(sections,'vi'),'4K mới'); assert.equal(summarize(sections,'zh'),'3D 预览');
});
test('LF and CRLF upgrades are idempotent and preserve neighbors',()=>{
  for(const nl of ['\n','\r\n']){
    const convert=s=>s.replace(/\r?\n/g,nl);
    const prefix='function Elsewhere(x){ return x.replace(/^[#0-9]+/,""); }'+nl, suffix=nl+'function Other(){}';
    const result=upgradeReleaseNotesSummary(prefix+convert(before)+suffix);
    assert.equal(result,prefix+convert(after)+suffix);
    assert.equal(upgradeReleaseNotesSummary(result),result);
  }
});
test('skips missing helper and refuses duplicate, unknown, partial or truncated helper',()=>{
  assert.equal(upgradeReleaseNotesSummary('function Other(){}'),'function Other(){}');
  const partial=after.replace(/    if \(line && [^\n]+/, '    if (line) return line;');
  for(const s of [before+before,before.replace('localized.title','localized.heading'),partial,before.split('\n}')[0]])
    assert.throws(()=>upgradeReleaseNotesSummary(s),/Unrecognized|Partially/);
});

test('closed ATX headings omit the closing run, including empty and tab-delimited headings',()=>{
  for(const s of ['## 4K previews ##','   ### 4K previews #   ','#\t4K previews\t######\t'])
    assert.equal(summarize(s,'en'),'4K previews');
  assert.equal(summarize('## ###\r\n## Next #####\r\nlater','en'),'Next');
});
test('closed heading keeps adjacent literal hashes and never strips closers from nonheadings',()=>{
  for(const [input,expected] of [
    ['4K previews ##','4K previews ##'],['- 4K previews ##','4K previews ##'],
    ['## C#','C#'],['## text###','text###'],[String.raw`## literal \###`,String.raw`literal \###`],
    ['####### not ATX ###','####### not ATX ###'],['    ## indented ##','indented ##']
  ]) assert.equal(summarize(input,'en'),expected);
  assert.equal(summarize('## C# ###','en'),'C#');
  assert.equal(summarize(String.raw`## literal \# ###`,'en'),String.raw`literal \#`);
});
test('migrates the exact previous release-note helper under LF and CRLF, rejecting nearby drift',()=>{
  const old=String.raw`    const line = raw.trim().replace(/^[#\-*•·\d.)\s]+/, "").trim();`;
  const line=String.raw`    const line = raw.trim().replace(/^(?:(?:#{1,6}|[-+*]|\d{1,9}[.)])(?:\s+|$)|[•·]\s*)+/, "").trim();`;
  const ret=String.raw`    if (line && !/^(?:[.#*•·)\s-]+|(?:_\s*){3,})$/.test(line)) return line;`;
  const previous=before.replace(old,()=>line).replace('    if (line) return line;',()=>ret);
  for(const nl of ['\n','\r\n']){
    const convert=s=>s.replace(/\r?\n/g,nl), unmoved='neighbor'+nl;
    const prior=unmoved+convert(previous)+nl+'next';
    const upgraded=upgradeReleaseNotesSummary(prior);
    assert.notEqual(upgraded,prior);
    assert.equal(upgraded,unmoved+convert(after)+nl+'next');
    assert.equal(upgradeReleaseNotesSummary(upgraded),upgraded);
    assert.throws(()=>upgradeReleaseNotesSummary(prior.replace('return line;','return line.trim();')),/Unrecognized|Partially/);
  }
});
