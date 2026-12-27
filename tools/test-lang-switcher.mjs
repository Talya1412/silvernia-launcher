import assert from 'node:assert/strict';
import { test } from 'node:test';
import fs from 'node:fs';
import vm from 'node:vm';

const source = fs.readFileSync(new URL('../toolbox/lang_switcher_ui.js', import.meta.url), 'utf8');

// Only execute this renderer component. The DOM, hooks, storage and both stores
// are local doubles; no browser, application, network or persistence is used.
function mount(initial = 'vi') {
  let cursor = 0, tree, lang = initial, queue = [];
  const slots = [], nodes = new Map(), listeners = new Map(), changes = [];
  const body = { key: 'body' }, outside = { key: 'outside' };
  const document = {
    activeElement: body,
    addEventListener(type, fn) { (listeners.get(type) ?? listeners.set(type, new Set()).get(type)).add(fn); },
    removeEventListener(type, fn) { listeners.get(type)?.delete(fn); }
  };
  function ref(value) { return slots[cursor++] ??= { current: value }; }
  function effect(fn, deps) {
    const i = cursor++, prev = slots[i];
    if (!prev || deps.some((v,j) => !Object.is(prev.deps[j],v))) {
      queue.push(() => { prev?.undo?.(); slots[i] = {deps, undo:fn()}; });
    }
  }
  const reactExports = {
    useRef: ref, useState(value) {
      const i = cursor++; if (!(i in slots)) slots[i] = value;
      return [slots[i], next => { slots[i] = typeof next === 'function' ? next(slots[i]) : next; }];
    }, useId() { return ref(':test:').current; }, useLayoutEffect: effect, useEffect: effect
  };
  const store = (pick) => pick({lang});
  store.getState = () => ({setLang(code){ lang = code; changes.push(code); }});
  const jsx = (type, props, key) => ({type, props, key});
  const globals = {reactExports, jsxRuntimeExports:{jsx,jsxs:jsx}, useStore$1:store, useStore:store,
    Check(){}, Globe(){}, ChevronDown(){}, document, window:{}, localStorage:{setItem(){}}, __SP_TR:()=> 'Switch language'};
  const component = vm.runInNewContext(source + '\nSpLangSwitcher', globals);
  const get = key => nodes.get(key);
  function render() {
    cursor = 0; queue = []; tree = component();
    const seen = new Set();
    function commit(v, parent = null) {
      if (Array.isArray(v)) { for(const child of v) commit(child,parent); return; }
      if (!v || typeof v.type !== 'string') return;
      const p = v.props;
      const key = p.className === 'sp-lang-dd' ? 'wrap' :
        p.className?.startsWith('sp-lang-btn') ? 'trigger' :
        p.role === 'option' ? v.key : p.role === 'listbox' ? 'list' : null;
      let node = parent;
      if (key) {
        seen.add(key); node = nodes.get(key) ?? {key,
          focus(){ document.activeElement = this; },
          contains(other){ for(let n=other;n;n=n.parent) if(n===this) return true; return false; }
        };
        Object.assign(node,{p,parent}); nodes.set(key,node);
        if (typeof p.ref === 'function') p.ref(node); else if (p.ref) p.ref.current=node;
      }
      commit(p.children, node);
    }
    commit(tree);
    for(const [k,n] of nodes) if(!seen.has(k)){
      if(typeof n.p.ref === 'function') n.p.ref(null);
      if (document.activeElement === n) document.activeElement=body;
      nodes.delete(k);
    }
    for(const fn of queue) fn();
  }
  function key(name) {
    const target = document.activeElement;
    const e = {key:name,target,defaultPrevented:false,stopped:false,
      preventDefault(){this.defaultPrevented=true;},stopPropagation(){this.stopped=true;}};
    for(let n=target;n&&!e.stopped;n=n.parent) {e.currentTarget=n;n.p?.onKeyDown?.(e);}
    if(!e.stopped) for(const l of listeners.get('keydown') ?? []) l(e);
    render(); return e;
  }
  function click(k) { const n=get(k); n.focus(); n.p.onClick(); render(); }
  function leave() {
    const prev=document.activeElement; document.activeElement=outside;
    for(let n=prev;n;n=n.parent) n.p?.onBlur?.({target:prev,currentTarget:n,relatedTarget:outside});
    render();
  }
  function mousedownOutside() {
    for(const fn of listeners.get('mousedown') ?? []) fn({target:outside});
    document.activeElement=outside; render();
  }
  render(); get('trigger').focus();
  return {get, key, click, leave, mousedownOutside, listeners, changes, focus:()=>document.activeElement.key};
}

test('opening from the trigger focuses selected Vietnamese option and exposes its list', () => {
  const ui=mount(); ui.click('trigger');
  assert.equal(ui.focus(),'vi'); assert.equal(ui.get('vi').p['aria-selected'],true);
  assert.equal(ui.get('trigger').p['aria-expanded'],true);
  assert.ok(ui.get('list').p.id); assert.equal(ui.get('trigger').p['aria-controls'],ui.get('list').p.id);
});
test('arrow opens collapsed control; arrows wrap and Home/End move without selecting', () => {
  const ui=mount(); assert.equal(ui.key('ArrowDown').defaultPrevented,true); assert.equal(ui.focus(),'vi');
  for(const [k,n] of [['ArrowDown','zh'],['ArrowDown','en'],['ArrowUp','zh'],['Home','en'],['End','zh']]) {
    assert.equal(ui.key(k).defaultPrevented,true); assert.equal(ui.focus(),n);
  }
  assert.deepEqual(ui.changes,[]); assert.equal(ui.get('vi').p['aria-selected'],true);
});
test('Escape on a focused option closes without selecting and returns focus to opener', () => {
  const ui=mount(); ui.click('trigger'); ui.get('zh').focus(); ui.key('Escape');
  assert.equal(ui.get('list'),undefined); assert.equal(ui.focus(),'trigger'); assert.deepEqual(ui.changes,[]);
});
test('native option activation selects a language and returns focus to opener', () => {
  const ui=mount(); ui.click('trigger'); ui.click('en');
  assert.equal(ui.get('list'),undefined); assert.equal(ui.focus(),'trigger'); assert.deepEqual(ui.changes,['en','en']);
  ui.click('trigger'); assert.equal(ui.focus(),'en');
});
test('Tab is not trapped, and focus leaving the group dismisses it without being stolen', () => {
  const ui=mount(); ui.click('trigger'); assert.equal(ui.key('Tab').defaultPrevented,false); ui.leave();
  assert.equal(ui.get('list'),undefined); assert.equal(ui.focus(),'outside'); assert.deepEqual(ui.changes,[]);
});
test('mousedown outside dismisses, preserves destination focus and unregisters listener', () => {
  const ui=mount(); ui.click('trigger'); assert.equal(ui.listeners.get('mousedown').size,1);
  ui.mousedownOutside(); assert.equal(ui.get('list'),undefined); assert.equal(ui.focus(),'outside');
  assert.equal(ui.listeners.get('mousedown').size,0);
});
test('unexpected store language exposes the same fallback as the visually displayed trigger', () => {
  const ui=mount('unknown'); ui.click('trigger'); assert.equal(ui.focus(),'en');
  assert.equal(ui.get('en').p['aria-selected'],true);
});

import { upgradeLangSwitcher } from './lang-switcher-upgrade.mjs';
const py = fs.readFileSync(new URL('../toolbox/i18n_multi.py', import.meta.url), 'utf8').replace(/\r\n/g,'\n');
const legacy = py.split("LEGACY_LANG_SWITCHER_COMPONENT = r'''")[1].split("'''")[0].trim();
for (const [kind,nl] of [['LF','\n'],['CRLF','\r\n']]) {
  test(kind + ' packed upgrade replaces only known component and is idempotent', () => {
    const before = '/* unchanged prefix: $& */' + nl, after = nl + 'function OtherTitleButton() {}';
    const input = before + legacy.replace(/\n/g,nl) + after;
    const expected = before + source.trim().replace(/\r?\n/g,nl) + after;
    assert.equal(upgradeLangSwitcher(input,source),expected);
    assert.equal(upgradeLangSwitcher(expected,source),expected);
  });
}
test('unknown, duplicate and incomplete components fail closed; unrelated bundle is identical', () => {
  assert.throws(()=>upgradeLangSwitcher(legacy.replace('setOpen(false)','setOpen(true)'),source),/Unrecognized/);
  assert.throws(()=>upgradeLangSwitcher(legacy+'\n'+legacy,source),/Unrecognized/);
  assert.throws(()=>upgradeLangSwitcher('function SpLangSwitcher() {\n',source),/Unrecognized/);
  assert.equal(upgradeLangSwitcher('function Header() {}',source),'function Header() {}');
});
test('closed arrow-up opens selected option; native keys stay native', () => {
  const ui=mount('zh'); ui.key('ArrowUp'); assert.equal(ui.focus(),'zh');
  for(const k of ['Enter',' ','x']) assert.equal(ui.key(k).defaultPrevented,false);
  assert.deepEqual(ui.changes,[]);
});
test('Tab departure does not cancel traversal or select; options are not extra tab stops', () => {
  const ui=mount(); ui.click('trigger');
  for(const code of ['en','vi','zh']) assert.equal(ui.get(code).p.tabIndex,-1);
  ui.get('zh').focus(); assert.equal(ui.key('Tab').defaultPrevented,false);
  assert.equal(ui.focus(),'trigger'); assert.equal(ui.get('list'),undefined); assert.deepEqual(ui.changes,[]);
});
test('focus moving outside without a key dismisses; clicks on the trigger can close', () => {
  const ui=mount(); ui.click('trigger'); ui.leave(); assert.equal(ui.focus(),'outside'); assert.equal(ui.get('list'),undefined);
  ui.click('trigger'); ui.click('trigger'); assert.equal(ui.get('list'),undefined); assert.equal(ui.focus(),'trigger');
});
