import assert from 'node:assert/strict';
import { test } from 'node:test';
import vm from 'node:vm';
import fs from 'node:fs';
import { upgradeAccountDateLocale } from './account-date-locale.mjs';

const legacy = fs.readFileSync(new URL('./fixtures/ui-account-date-legacy.js',import.meta.url),'utf8').replace(/\r\n/g,'\n').trim();
const locale = {en:'en-US',vi:'vi-VN',zh:'zh-CN'};
const accountDate = vm.runInNewContext(upgradeAccountDateLocale(legacy)+'\naccountDate', {__SP_LOC:lang=>locale[lang]||locale.en});
for(const lang of ['en','vi','zh']){
  test('account uses '+locale[lang]+' month/day order on ambiguous local calendar dates',()=>{
    for(const day of ['2026-08-02','2026-02-08','2028-02-29']){
      assert.equal(accountDate(day,lang),new Date(day+'T00:00:00').toLocaleDateString(locale[lang]));
    }
  });
}
test('UTC SQL timestamps and offset ISO values preserve their instant; invalid/missing dates retain fallback',()=>{
  for(const lang of Object.keys(locale)){
    assert.equal(accountDate('2026-08-02 22:15:00',lang),new Date('2026-08-02T22:15:00Z').toLocaleDateString(locale[lang]));
    assert.equal(accountDate('2026-08-02T03:15:00+09:00',lang),new Date('2026-08-02T03:15:00+09:00').toLocaleDateString(locale[lang]));
    for(const value of [undefined,null,'','not a date']) assert.equal(accountDate(value,lang),'—');
  }
});
test('scoped migration preserves surrounding bytes, handles both EOLs and is idempotent',()=>{
  for(const nl of ['\n','\r\n']){
    const outside='const unrelated = "return new Date(local).toLocaleDateString(lang === \\"zh\\" ? \\"zh-CN\\" : \\"vi-VN\\");";'+nl;
    const source=legacy.replace(/\n/g,nl);
    const result=upgradeAccountDateLocale(outside+source+outside);
    assert.equal(result,outside+source.replace('lang === "zh" ? "zh-CN" : "vi-VN"','typeof globalThis.__SP_LOC === "function" ? globalThis.__SP_LOC(lang) : lang === "zh" ? "zh-CN" : "vi-VN"')+outside);
    assert.equal(upgradeAccountDateLocale(result),result);
  }
});
test('absent formatter unchanged and unknown, ambiguous or truncated formatters rejected',()=>{
  assert.equal(upgradeAccountDateLocale('function Header(){}'),'function Header(){}');
  for(const changed of [legacy.replace('Date.parse(value)','value'),legacy+legacy,'function accountDate(value, lang) {']){
    assert.throws(()=>upgradeAccountDateLocale(changed),/Unrecognized/);
  }
});

test('absent or non-callable locale helper preserves the known legacy locale policy',()=>{
  for(const context of [{},{__SP_LOC:null},{__SP_LOC:'unavailable'}]){
    const current=vm.runInNewContext(upgradeAccountDateLocale(legacy)+'\naccountDate',context);
    const previous=vm.runInNewContext(legacy+'\naccountDate',{});
    for(const lang of ['vi','zh','en','other']){
      for(const value of ['2026-08-02','2026-08-02 22:15:00','not a date',null]){
        assert.equal(current(value,lang),previous(value,lang));
      }
    }
  }
});
test('previously migrated formatter is upgraded exactly once across EOLs and unknown derivatives are rejected',()=>{
  const oldExpr='lang === "zh" ? "zh-CN" : "vi-VN"';
  const before=legacy.replace(oldExpr,'globalThis.__SP_LOC(lang)');
  for(const nl of ['\n','\r\n']){
    const output=upgradeAccountDateLocale(before.replace(/\n/g,nl));
    assert.notEqual(output,before.replace(/\n/g,nl));
    assert.equal(output,upgradeAccountDateLocale(legacy.replace(/\n/g,nl)));
    assert.equal(upgradeAccountDateLocale(output),output);
    assert.throws(()=>upgradeAccountDateLocale(before.replace('Date.parse(value)','value').replace(/\n/g,nl)),/Unrecognized/);
  }
});
