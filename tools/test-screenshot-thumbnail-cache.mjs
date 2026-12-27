import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createHash } from 'node:crypto';
import vm from 'node:vm';
import { test } from 'node:test';
import { upgradeScreenshotThumbnailCache as upgrade } from './screenshot-thumbnail-cache.mjs';

const read = p => fs.readFileSync(new URL(p,import.meta.url),'utf8').replace(/\r\n/g,'\n');
const legacy = read('./fixtures/ui-screenshot-thumb-legacy.js');
const changed = upgrade(legacy);
const template = read('../toolbox/aurora_suite.py');
const [oldEffect, oldImage] = slices(legacy), [newEffect, newImage] = slices(changed);
function slices(src) {
  const a=src.indexOf('\n')+1, b=src.indexOf('  }, [open, items]);',a)+'  }, [open, items]);'.length;
  const line=src.slice(b).match(/thumbs\[[^\n]+?alt: it\.name,/);
  assert.ok(b>a && line);
  return [src.slice(a,b),line[0]];
}

// Execute the actual preview effect and image expression against synthetic
// list metadata and strings only. No app, native actions, or files are opened.
function gallery(src, reader = async name => ({ok:true,value:{dataUrl:name}})) {
  const [effect,image] = slices(src);
  const ctx=vm.createContext({
    items:[], open:true, thumbs:{}, reactExports:{useEffect:f=>{ctx.cleanup=f();}},
    window:{silver:{screenshotThumb: async name => { calls.push(name); return reader(name); }}},
    setThumbs:fn=>{ctx.thumbs=fn(ctx.thumbs);},
    jsxRuntimeExports:{jsx:(_,props)=>props.src},
  },{codeGeneration:{strings:false,wasm:false}});
  const calls=[];
  const update = (items,open=true) => {
    ctx.cleanup?.(); ctx.items=items; ctx.open=open;
    vm.runInContext('(()=>{'+effect+'})()',ctx);
  };
  const show = it => {
    ctx.it=it;
    return vm.runInContext('(()=>{'+effect.slice(0,effect.indexOf('  reactExports.useEffect'))+'return '+image+' }) : null;})()',ctx);
  };
  return {update,show,calls,count:()=>Object.keys(ctx.thumbs).length};
}
const row=(name,size=10,mtimeMs=1)=>({name,size,mtimeMs});
const image=value=>({ok:true,value:{dataUrl:value}});
const settle=()=>new Promise(resolve=>setImmediate(resolve));

test('overwritten names never display stale thumbnails; either size or modification time invalidates',async()=>{
  for(const revised of [row('same.png',10,2),row('same.png',11,1)]) {
    for(const [src,isFixed] of [[legacy,false],[changed,true]]) {
      let version='original';
      const g=gallery(src,async()=>image(version));const first=row('same.png');
      g.update([first]);await settle();assert.equal(g.show(first),'original');
      version='new';g.update([revised]);
      if(!isFixed) {assert.equal(g.show(revised),'original');await settle();assert.equal(g.show(revised),'original');continue;}
      assert.equal(g.show(revised),null);await settle();assert.equal(g.show(revised),'new');assert.equal(g.count(),1);
    }
  }
});

test('rotating inventories retain only the visible 24 thumbnails, and discard an emptied gallery',async()=>{
  for(const [src,isFixed] of [[legacy,false],[changed,true]]){
    const g=gallery(src);
    for(let batch=0;batch<4;batch++){
      g.update(Array.from({length:30},(_,i)=>row('set'+batch+'-'+i+'.png')));await settle();
      assert.equal(g.count(),isFixed?24:24*(batch+1));
      assert.equal(g.calls.length,24*(batch+1));
    }
    g.update([]);await settle();assert.equal(g.count(),isFixed?0:96);
  }
});

test('unchanged rows survive reorder, a fresh array, and close/reopen without duplicate thumbnail reads',async()=>{
  const g=gallery(changed);
  const a=row('a ] , 🤍.png',0,-4),b=row('b.png');
  g.update([a,b]);await settle();
  g.update([b,{...a}]);await settle();g.update([b,a],false);await settle();g.update([b,a]);await settle();
  assert.deepEqual(g.calls,[a.name,b.name]);assert.equal(g.show(a),a.name);assert.equal(g.show(b),b.name);
  assert.equal(g.count(),2);
});

test('obsolete in-flight callbacks cannot replace the current preview or schedule remaining old rows',async()=>{
  let release;let first=true;
  const g=gallery(changed,async n=>{
    if(first){first=false;return new Promise(resolve=>{release=()=>resolve(image('expired'));});}
    return image('current');
  });
  const old=row('same.png'),now=row('same.png',20,2);
  g.update([old,row('old-tail.png')]);g.update([now]);await settle();assert.equal(g.show(now),'current');
  release();await settle();assert.equal(g.show(now),'current');assert.equal(g.show(old),null);
  assert.deepEqual(g.calls,['same.png','same.png']);assert.equal(g.count(),1);
});

test('failed preview does not hide later rows or become permanently cached',async()=>{
  let fail=true;const a=row('a.png'),b=row('b.png');
  const g=gallery(changed,async n=>{if(n===a.name&&fail) throw Error('synthetic unreadable');return image(n);});
  g.update([a,b]);await settle();assert.equal(g.show(a),null);assert.equal(g.show(b),b.name);
  fail=false;g.update([{...a},{...b}]);await settle();
  assert.equal(g.show(a),a.name);assert.deepEqual(g.calls,[a.name,b.name,a.name]);
});

test('generator contains the same exact effect and lookup; only these two regions migrate, LF/CRLF',()=>{
  assert.equal(template.split(newEffect).length,2);assert.equal(template.split(newImage).length,2);
  const oldTemplate=template.replace(newEffect,()=>oldEffect).replace(newImage,()=>oldImage);
  for(const nl of ['\n','\r\n']){
    const before=oldTemplate.replaceAll('\n',nl),after=template.replaceAll('\n',nl);
    assert.equal(upgrade(before),after);assert.equal(upgrade(after),after);
    const suffix=nl+'function Elsewhere() {'+nl+oldEffect.replaceAll('\n',nl)+nl+'}';
    const neighbor=legacy.replaceAll('\n',nl)+suffix;
    assert.equal(upgrade(neighbor),changed.replaceAll('\n',nl)+suffix);
  }
});

test('absent panel is unchanged; ambiguous, mixed, partial and drifted cache blocks are rejected',()=>{
  assert.equal(upgrade('function Other() {}'),'function Other() {}');
  for(const input of [legacy+legacy,legacy.replace(oldImage,newImage),legacy.replace(oldEffect,newEffect),
    legacy.replace(oldEffect,oldEffect+'\n'+oldEffect),legacy.replace(oldEffect,'  const thumbKey = () => 3;\n'+oldEffect),legacy.replace('items.slice(0, 24)','items.slice(0, 42)'),
    legacy.replace(/\n\}\s*$/,'')]) assert.throws(()=>upgrade(input),/Unrecognized/);
});

// Optional authorized reference: read only the header, manifest and pinned
// renderer member. Do not start the renderer or inspect any user's images.
const reference=process.env.SILVERNIA_GALLERY_ASAR;
test('pinned 1.7.6.11 renderer: exactly two passive regions change and nothing else', {skip:!reference},()=>{
  const fd=fs.openSync(reference,'r');
  try {
    const readAt=(size,pos)=>{
      assert(Number.isSafeInteger(size)&&size>0&&size<=16*1024**2);
      assert(Number.isSafeInteger(pos)&&pos>=0);
      const b=Buffer.alloc(size);assert.equal(fs.readSync(fd,b,0,size,pos),size);return b;
    };
    const h=readAt(16,0),off=8+h.readUInt32LE(4),meta=JSON.parse(readAt(h.readUInt32LE(12),16));
    const member=name=>{
      const e=name.split('/').reduce((d,k)=>d.files[k],meta);
      return readAt(e.size,off+Number(e.offset));
    };
    assert.equal(JSON.parse(member('package.json')).version,'1.7.6.11');
    const buf=member('out/renderer/assets/index-BKBZt0e8.js');
    assert.equal(createHash('sha256').update(buf).digest('hex'),'846a62145202c428bcc8627d50cfe0cd302951b14e68d56600f6fed1803bda0a');
    const before=buf.toString('utf8'),e=oldEffect.replaceAll('\n','\r\n'),n=newEffect.replaceAll('\n','\r\n');
    assert.equal(before.split(e).length,2);assert.equal(before.split(oldImage).length,2);
    const out=upgrade(before);
    assert.equal(out,before.replace(e,()=>n).replace(oldImage,()=>newImage));
    assert.equal(upgrade(out),out);
  } finally {fs.closeSync(fd);}
});
