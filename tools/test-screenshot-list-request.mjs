import assert from 'node:assert/strict';
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {test} from 'node:test';
import {upgradeScreenshotListRequest as upgrade} from './screenshot-list-request.mjs';
import {upgradeScreenshotThumbnailCache} from './screenshot-thumbnail-cache.mjs';

const read=p=>fs.readFileSync(new URL(p,import.meta.url),'utf8').replaceAll('\r\n','\n');
const legacy=read('./fixtures/ui-screenshot-list-legacy.js'),fixed=upgrade(legacy);
const template=read('../toolbox/aurora_suite.py');
const body=s=>s.slice(s.indexOf('\n')+1,s.lastIndexOf('\n}'));
const before=body(legacy),after=body(fixed);

const rows=(...names)=>names.map(name=>({name,size:100,mtimeMs:1}));
const success=items=>({ok:true,value:{items}});
const tick=()=>new Promise(resolve=>setImmediate(resolve));

// Only evaluate the actual panel's read-only loading block. Promises are
// controlled by the test; no app IPC, screenshot action, or real paths exist.
function mock(src) {
  const pending=[],effect=[],changes=[];
  const reactExports={
    useRef:current=>({current}),
    useCallback:fn=>fn,
    useEffect:fn=>effect.push(fn)
  };
  const context={
    reactExports,
    setItems:items=>changes.push(JSON.parse(JSON.stringify(items))),
    window:{silver:{screenshotsList:()=>new Promise((resolve,reject)=>pending.push({resolve,reject}))}}
  };
  const load=vm.runInNewContext('(()=>{'+body(src)+'\nreturn load;})()',context,{contextCodeGeneration:{strings:false,wasm:false}});
  assert.equal(effect.length,1);
  let cleanup;
  const mount=()=>{cleanup=effect[0]()};
  const unmount=()=>{cleanup?.()};
  return {pending,changes,mount,unmount,open:load,last:()=>changes.at(-1)};
}

test('later inventory response wins when earlier mount resolves last',async()=>{
  for(const [src,patched] of [[legacy,false],[fixed,true]]){
    const m=mock(src);m.mount();m.open();assert.equal(m.pending.length,2);
    const latest=rows('fresh.png'),obsolete=rows('old.png');
    m.pending[1].resolve(success(latest));await tick();assert.deepEqual(m.last(),latest);
    m.pending[0].resolve(success(obsolete));await tick();
    assert.deepEqual(m.last(),patched?latest:obsolete);
    if(patched)assert.equal(m.changes.length,1);
  }
});

test('older response is not rendered while a more recent list read is pending',async()=>{
  for(const [src,patched] of [[legacy,false],[fixed,true]]){
    const m=mock(src);m.mount();m.open();m.open();
    const old=rows('old.png'),latest=rows('latest.png');
    m.pending[0].resolve(success(old));m.pending[1].resolve(success(old));await tick();
    assert.equal(m.changes.length,patched?0:2);
    m.pending[2].resolve(success(latest));await tick();assert.deepEqual(m.last(),latest);
  }
});

test('failed latest request retains last committed inventory; an obsolete success cannot revive old rows',async()=>{
  const m=mock(fixed);m.mount();
  const keep=rows('kept.png');m.pending[0].resolve(success(keep));await tick();
  m.open();m.open();m.pending[2].reject(new Error('synthetic list failure'));await tick();
  m.pending[1].resolve(success(rows('obsolete.png')));await tick();
  assert.deepEqual(m.last(),keep);assert.equal(m.changes.length,1);
  m.open();m.pending[3].resolve(success([]));await tick();assert.deepEqual(m.last(),[]);
});

test('unmount invalidates pending result; subsequent strict-effect setup can load normally',async()=>{
  const latest=rows('latest.png');
  for(const [src,patched] of [[legacy,false],[fixed,true]]){
    const m=mock(src);m.mount();m.unmount();m.mount();
    m.pending[1].resolve(success(latest));await tick();
    m.pending[0].resolve(success(rows('stale.png')));await tick();
    assert.deepEqual(m.last(),patched?latest:rows('stale.png'));
    m.open();m.unmount();m.pending[2].resolve(success(rows('after-unmount.png')));await tick();
    assert.deepEqual(m.last(),patched?latest:rows('after-unmount.png'));
  }
});

test('single successful, failed, missing and nonarray value responses preserve prior display behavior',async()=>{
  for(const src of [legacy,fixed]){
    const m=mock(src);m.mount();
    const list=rows('synthetic.png');m.pending[0].resolve(success(list));await tick();assert.deepEqual(m.last(),list);
    m.open();m.pending[1].resolve({ok:false});await tick();assert.deepEqual(m.last(),list);
    m.open();m.pending[2].resolve({ok:true});await tick();assert.deepEqual(m.last(),list);
    m.open();m.pending[3].resolve({ok:true,value:{items:null}});await tick();assert.deepEqual(m.last(),[]);
  }
});

test('immutable canonical panel contains the exact migrated block and unchanged mount/open invocations, LF and CRLF',()=>{
  assert.equal(template.split(after).length,2);
  assert.match(template,/onClick: \(\) => \{ setOpen\(!open\); if \(!open\) void load\(\); \}/);
  const oldTemplate=template.replace(after,()=>before);
  for(const nl of ['\n','\r\n']){
    const a=oldTemplate.replaceAll('\n',nl),b=template.replaceAll('\n',nl);
    assert.equal(upgrade(a),b);assert.equal(upgrade(b),b);
    const other=nl+'function Unrelated() {'+nl+before.replaceAll('\n',nl)+nl+'}'+nl;
    assert.equal(upgrade(legacy.replaceAll('\n',nl)+other),fixed.replaceAll('\n',nl)+other);
  }
});

test('unrelated source untouched; duplicated, changed, partial and conflicting source rejected',()=>{
  assert.equal(upgrade('function Elsewhere(){}'),'function Elsewhere(){}');
  for(const value of [legacy+legacy,legacy.replace(before,before+'\n'+before),
    legacy.replace('Array.isArray(r.value.items)','Boolean(r.value.items)'),
    legacy.replace(before,'  const listRequest = {};\n'+before),
    legacy.slice(0,legacy.lastIndexOf('\n}'))])assert.throws(()=>upgrade(value),/Unrecognized/);
});

// Optional, exact previously authorized archived renderer. Read only named
// bounded members; never start the app, native functions or screenshot actions.
const ref=process.env.SILVERNIA_GALLERY_ASAR;
test('pinned renderer contains two reachable load initiators; list and thumbnail migrations commute', {skip:!ref},()=>{
  const fd=fs.openSync(ref,'r');
  try{
    const readAt=(size,pos)=>{
      assert(Number.isSafeInteger(size)&&size>0&&size<=16*1024**2);
      assert(Number.isSafeInteger(pos)&&pos>=0);
      const data=Buffer.alloc(size);assert.equal(fs.readSync(fd,data,0,size,pos),size);return data;
    };
    const h=readAt(16,0),off=8+h.readUInt32LE(4),meta=JSON.parse(readAt(h.readUInt32LE(12),16));
    const member=name=>{const e=name.split('/').reduce((d,k)=>d.files[k],meta);return readAt(e.size,off+Number(e.offset));};
    assert.equal(JSON.parse(member('package.json')).version,'1.7.6.11');
    const buf=member('out/renderer/assets/index-BKBZt0e8.js');
    assert.equal(createHash('sha256').update(buf).digest('hex'),'846a62145202c428bcc8627d50cfe0cd302951b14e68d56600f6fed1803bda0a');
    const src=buf.toString('utf8'),mark='function ScreenshotManagerPanel({ modsList }) {';
    const start=src.indexOf(mark),end=src.indexOf('\n}',start)+2,panel=src.slice(start,end);
    assert.match(panel,/onClick: \(\) => \{ setOpen\(!open\); if \(!open\) void load\(\); \}/);
    assert.equal(panel.split(before.replaceAll('\n','\r\n')).length,2);
    const changed=upgrade(src);
    assert.equal(changed,src.replace(before.replaceAll('\n','\r\n'),()=>after.replaceAll('\n','\r\n')));
    assert.equal(upgrade(changed),changed);
    assert.equal(upgradeScreenshotThumbnailCache(changed),upgrade(upgradeScreenshotThumbnailCache(src)));
  }finally{fs.closeSync(fd);}
});
