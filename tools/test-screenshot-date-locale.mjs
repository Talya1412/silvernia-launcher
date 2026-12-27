import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { test } from 'node:test';
import { upgradeScreenshotDateLocale } from './screenshot-date-locale.mjs';

const signature = 'function ScreenshotManagerPanel({ modsList }) {';
const template = fs.readFileSync(new URL('../toolbox/aurora_suite.py',import.meta.url),'utf8');
const metadataLine = template.split(/\r?\n/).find(line=>line.includes('title: it.name, children:') && line.includes('new Date(it.mtimeMs)'));
assert.ok(metadataLine, 'canonical screenshot metadata JSX is present');
const oldFormat = 'new Date(it.mtimeMs).toLocaleString("vi-VN")';
const newFormat = 'new Date(it.mtimeMs).toLocaleString(globalThis.__SP_LOC?.(useStore.getState().lang) ?? "vi-VN")';
assert.ok(metadataLine.includes(newFormat),'source generator emits active-language formatter');
const legacy = metadataLine.replace(newFormat,oldFormat);
const wrap = (line,nl='\n')=>signature+nl+line+nl+'}';
const locale = {en:'en-US',vi:'vi-VN',zh:'zh-CN'};
const data = {mtimeMs:Date.parse('2026-08-02T14:35:00Z'),size:2621440};
function format(line,lang,withRuntime=true) {
  const expr=line.match(/children: (\x60[^\n]+\x60) \}\)/)[1];
  return vm.runInNewContext(expr,{it:data,useStore:{getState:()=>({lang})},__SP_LOC:withRuntime?k=>locale[k]:undefined});
}
for(const [lang,tag] of Object.entries(locale)){
  test('gallery timestamp follows '+tag+' without changing the rest of the metadata',()=>{
    const patched=upgradeScreenshotDateLocale(wrap(legacy));
    assert.equal(format(patched,lang),new Date(data.mtimeMs).toLocaleString(tag)+' · 2.5 MB');
  });
}
test('older renderer with no localization runtime retains its previous display',()=>{
  assert.equal(format(metadataLine,'en',false),format(legacy,'en',false));
});
test('legacy metadata node matches canonical, with unchanged same-shaped neighbors in LF/CRLF',()=>{
  for(const nl of ['\n','\r\n']){
    const before = 'function Unrelated(){'+nl+legacy+nl+'}'+nl, after=nl+before;
    const result = upgradeScreenshotDateLocale(before+wrap(legacy,nl)+after);
    assert.equal(result,before+wrap(metadataLine,nl)+after);
    assert.equal(upgradeScreenshotDateLocale(result),result);
  }
});
test('absent panel unchanged; unrecognized, duplicate or truncated markup is rejected',()=>{
  assert.equal(upgradeScreenshotDateLocale(legacy),legacy);
  for(const body of [wrap(legacy.replace('title: it.name','title: other')), wrap(legacy+'\n'+legacy),wrap(legacy)+wrap(legacy),signature]){
    assert.throws(()=>upgradeScreenshotDateLocale(body),/Unrecognized/);
  }
});
