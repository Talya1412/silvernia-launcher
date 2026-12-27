import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { test } from 'node:test';
import { upgradeSidebarCurrentPage } from './sidebar-current-page.mjs';

const legacy = fs.readFileSync(new URL('./fixtures/ui-sidebar-legacy.js', import.meta.url), 'utf8').replace(/\r\n/g, '\n').trim();
const fixed = upgradeSidebarCurrentPage(legacy);

// Render the actual version-locked component into inert JSX records.
// Only two passive navigation pages are represented; callbacks must never run.
function navigation(source, silver, collapsed, page) {
  const state = {page,sidebarCollapsed:collapsed,setPage(){throw Error('navigation not executed');},setSidebarCollapsed(){throw Error('setting not executed');}};
  const icon = () => { throw Error('icon not executed'); };
  const jsx = (type,props,key)=>({type,props,key});
  const mock = {
    useFusion:pick=>pick({silver}),useStore:pick=>pick({}),useStore$1:pick=>pick(state),
    useT$1:()=>((zh,en)=>en),pendingModuleUpdates:()=>[],jsxRuntimeExports:{jsx,jsxs:jsx},
    ChevronLeft:icon,
    PRIMARY_NAV:[{page:'home',zh:'Home',en:'Home',icon,silverIcon:icon}],
    SYSTEM_NAV:[{page:'about',zh:'About',en:'About',icon,silverIcon:icon}],
    withIcons:items=>items
  };
  const component = vm.runInNewContext(source+'\nSidebar',mock,{contextCodeGeneration:{strings:false,wasm:false}});
  const buttons=[];
  function walk(v){ if(Array.isArray(v)){ v.forEach(walk); return; }
    if(v?.type==='button'&&v.props.className?.startsWith('nav-item')) buttons.push(v);
    if(v?.props) walk(v.props.children);
  }
  walk(component());return buttons.map(v=>({id:v.key,current:v.props['aria-current'],label:v.props['aria-label'],className:v.props.className,title:v.props.title}));
}

for(const silver of [true,false]) for(const collapsed of [true,false]) {
  test((silver?'Silver':'Classic')+' '+(collapsed?'collapsed':'expanded')+' indicates exactly the current page',()=>{
    for(const page of ['home','about']){
      const before = navigation(legacy,silver,collapsed,page),after=navigation(fixed,silver,collapsed,page);
      assert.equal(before.filter(b=>b.current==='page').length,0);
      assert.deepEqual(after.filter(b=>b.current==='page').map(b=>b.id),[page]);
      assert.equal(after.find(b=>b.id!==page).current,undefined);
      const omit = ({current,...b})=>b;assert.deepEqual(after.map(omit),before.map(omit));
    }
    assert.equal(navigation(fixed,silver,collapsed,'unknown').filter(b=>b.current==='page').length,0);
  });
}
test('only the two passive attributes are inserted; all class/route/action source remains byte-identical',()=>{
  const attributes = fixed.match(/^[ \t]*"aria-current": page === id \? "page" : void 0,\n/gm);
  assert.equal(attributes.length,2);assert.equal(fixed.replace(/^[ \t]*"aria-current": page === id \? "page" : void 0,\n/gm,''),legacy);
  for(const nl of ['\n','\r\n']){
    const prefix = 'function OtherNavigation() {}'+nl,suffix=nl+'function OtherButton() {}';
    const a=prefix+legacy.replace(/\n/g,nl)+suffix,b=prefix+fixed.replace(/\n/g,nl)+suffix;
    assert.equal(upgradeSidebarCurrentPage(a),b);assert.equal(upgradeSidebarCurrentPage(b),b);
  }
});
test('absent component is untouched; changed, duplicate and truncated component are rejected',()=>{
  assert.equal(upgradeSidebarCurrentPage('const notSidebar = true;'),'const notSidebar = true;');
  for(const value of [legacy+legacy,legacy.slice(0,-2),legacy.replace('setPage(id)','setPage("home")')])
    assert.throws(()=>upgradeSidebarCurrentPage(value),/Unrecognized/);
});
