import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {upgradeWorkshopLongLines} from './workshop-long-lines-upgrade.mjs';

const script=readFileSync(process.env.SILVERNIA_TEST_UI_SOURCE ?? new URL('../toolbox/workshop_detail_ui.js',import.meta.url),'utf8');
function renderer() {
  const ctx={};
  runInNewContext(script+'\nglobalThis.translate=spTranslateLines;',ctx);
  return ctx.translate;
}
test('long descriptions translate every piece, preserving tail and whitespace',async()=>{
  const src='  '+ 'English words '.repeat(3000)+'TAIL English description  ';
  const calls=[];
  const out=await renderer()([src],'vi',async(text,target,source)=>{
    calls.push(text);
    assert.equal(target,'vi');assert.equal(source,'en');
    assert(text.length<=12000);
    return text.replaceAll('English','Tiếng Anh');
  });
  assert.equal(out[0],src.replaceAll('English','Tiếng Anh'));
  assert(calls.length>1,'must not silently truncate to the first provider request');
});
test('long unbroken text never bisects astral Unicode at the IPC size boundary',async()=>{
  const src='A'.repeat(11999)+'😀'+'B'.repeat(12000)+'TAIL';
  const calls=[];
  const out=await renderer()([src],'vi',async(text)=>{
    calls.push(text);
    assert(text.length<=12000);
    assert(text.isWellFormed(),'surrogate pair was split');
    return text.replaceAll('A','X');
  });
  assert.equal(out[0],src.replaceAll('A','X'));
  assert(calls.length>1);
});
test('failure in a later segment keeps the entire original line while independent lines can translate',async()=>{
  const src='English words '.repeat(1700)+'FAIL_TAIL';
  const another='Additional English words';
  const out=await renderer()([src,another],'vi',async(text)=>{
    if(text.includes('FAIL_TAIL')) throw new Error('mock failure');
    return text.replaceAll('English','Tiếng Anh');
  });
  assert.equal(out[0],src);
  assert.equal(out[1],another.replaceAll('English','Tiếng Anh'));
});
test('a single long failed line signals failure rather than publishing a translated prefix',async()=>{
  const src='English words '.repeat(1700)+'FAIL_TAIL';
  await assert.rejects(renderer()([src],'vi',async(text)=>{
    if(text.includes('FAIL_TAIL')) return '';
    return text.replaceAll('English','Tiếng Anh');
  }),/translate failed/);
});
test('translation line upgrader is idempotent and refuses unknown helper versions',()=>{
  assert.equal(upgradeWorkshopLongLines(script,script),script);
  assert.throws(()=>upgradeWorkshopLongLines(script.replace('const SP_TRANSLATION_LIMIT = 12000;','const SP_TRANSLATION_LIMIT = 12000; /*upstream edit*/'),script),/Unknown packed/);
  assert.throws(()=>upgradeWorkshopLongLines(script.replace('async function spTranslateParts(parts, targetLang, isActive = () => true) {','async function spTranslateParts(parts, targetLang, isActive = () => true) {/*upstream edit*/'),script),/Unknown packed/);
  assert.throws(()=>upgradeWorkshopLongLines(script.replace('async function spTranslateText(text, targetLang, sourceLang = "auto") {','async function spTranslateText(text, targetLang, sourceLang = "auto") {/*upstream edit*/'),script),/Unknown packed/);
  assert.equal(upgradeWorkshopLongLines('const unrelated=1;',script),'const unrelated=1;');
});
test('cancellation after a malformed batch response prevents individual fallback requests', async()=>{
  let active=true, release;
  const first=new Promise(r=>{release=r;});
  let calls=0;
  const promise=renderer()(["First English sentence","Second English sentence","Third English sentence"],"vi",async()=>{
    calls++;
    return calls===1?first:"mock translation";
  },()=>active);
  assert.equal(calls,1);
  active=false;release("malformed single line");
  await assert.rejects(promise,/translation canceled/);
  assert.equal(calls,1);
});
test('a canceled translation before work begins issues no requests',async()=>{
  let calls=0;
  await assert.rejects(renderer()(["An English sentence"],"vi",async()=>{calls++;return "translation";},()=>false),/translation canceled/);
  assert.equal(calls,0);
});
test('a correctly sized batch with a blank translated slot retries only that source row',async()=>{
  const input=["First English row","Second English row","Third English row"];
  const requests=[];
  const out=await renderer()(input,"vi",async(text)=>{
    requests.push(text);
    return requests.length===1?"Dòng một\n\nDòng ba":"Dòng hai";
  });
  assert.deepEqual(Array.from(out),["Dòng một","Dòng hai","Dòng ba"]);
  assert.deepEqual(requests,[input.join("\n"),input[1]]);
});

test('a blank explicit translation of a short title is failure, not successful unchanged text',async()=>{
  await assert.rejects(renderer()(["Guide"],"vi",async()=>""),/translate failed/);
});
