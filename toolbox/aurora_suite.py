# -*- coding: utf-8 -*-
"""Clean-room Aurora-inspired feature suite for Silvernia Launcher v1.7.6.

NO source code, binaries, APIs, or branding from Daturaxoxo/Aurora are copied.
All logic is original Silvernia Launcher code complying with Aurora License v1.2.

Features added:
  1. Bulk Actions (multi-select toggle on/off & 2-tap delete)
  2. Mod Notes, Hide/Unhide, On-Disk Rename, Grid/List view toggle
  3. Screenshot Manager (Win64 gallery, JPEG thumbs, Recycle Bin delete, Set as Mod Cover)
  4. One-click protocol handler (silvernia://install?source=gb|nexus|modulus&id=...)
  5. Optional mod.json manifest reader + 'Cần restart' flag badges
  6. Safe Launch Args editor (shared with Rust FastLaunch settings.json)
  7. Safe Proxy DLL status & fallback switcher (dbghelp.dll <-> winmm.dll / version.dll;
     explicitly protects dwmapi.dll UE4SS, xinput1_4.dll ViModLoader, and d3d12.dll ReShade)
"""
from __future__ import annotations

import pathlib


PRELOAD_ADD = (
    'modMetaGet:()=>s("silver:mod-meta-get"),'
    'modMetaSet:e=>s("silver:mod-meta-set",e),'
    'modRename:e=>s("silver:mod-rename",e),'
    'modBulkAction:e=>s("silver:mod-bulk-action",e),'
    'screenshotsList:()=>s("silver:screenshots-list"),'
    'screenshotThumb:e=>s("silver:screenshot-thumb",e),'
    'screenshotsDelete:e=>s("silver:screenshots-delete",e),'
    'screenshotsOpenDir:e=>s("silver:screenshots-open-dir",e),'
    'screenshotSetCover:e=>s("silver:screenshot-set-cover",e),'
    'proxyDllStatus:()=>s("silver:proxy-dll-status"),'
    'proxyDllSet:e=>s("silver:proxy-dll-set",e),'
    'launchArgsGet:()=>s("silver:launch-args-get"),'
    'launchArgsSet:e=>s("silver:launch-args-set",e),'
    'onOneClick:e=>u("silver:oneclick",e),'
)


def apply_preload(pre: str) -> str:
    if 'modMetaGet:' in pre:
        return pre
    anchor = 'backupOpenDir:()=>s("silver:backup-open-dir"),'
    assert pre.count(anchor) == 1, f"aurora_suite preload anchor count: {pre.count(anchor)}"
    return pre.replace(anchor, anchor + PRELOAD_ADD, 1)


MAIN_BLOCK = r'''
const _auMetaFile=B.resolve(m.app.getPath("userData"),"silver-mod-meta.json");
const _auMgrSettings=()=>B.join(process.env.LOCALAPPDATA||m.app.getPath("temp"),"SilverPalaceManager","settings.json");
const _auSafeFolder=nm=>{const s=String(nm||"").trim();if(!s||s.length>120||s==="."||s===".."||/[<>:"/\\|?*\x00-\x1f]/.test(s)||s.endsWith("."))return"";return s};
const _auSanitizeArgs=raw=>{const bad=/[&|;<>`$\r\n]/;const out=[];for(const tok of String(raw||"").split(/\s+/)){const t=tok.trim();if(!t||t.length>96||bad.test(t)||!(t.startsWith("-")||t.startsWith("/")))continue;out.push(t);if(out.length>=16)break}return out.join(" ")};
const _auFindModDir=async(gameDir,modName)=>{const lib=await a.current(gameDir);const lst=await tI(gameDir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const it=(lst.items||[]).find(x=>x.name.toLowerCase()===String(modName||"").toLowerCase());if(!it)return{lib,item:null,dir:""};const parent=it.folder?B.join(lib,it.folder):lib;return{lib,item:it,dir:B.join(parent,it.name)}};
const _auReadModJson=async dir=>{try{const fp=B.join(dir,"mod.json");const st=await w.lstat(fp).catch(()=>null);if(!st||!st.isFile()||st.isSymbolicLink()||st.size>65536)return null;const j=JSON.parse(await w.readFile(fp,"utf8"));if(!j||typeof j!=="object")return null;const url=String(j.supportUrl||j.url||j.link||"").trim();return{name:String(j.name||"").slice(0,120),author:String(j.author||"").slice(0,80),version:String(j.version||"").slice(0,40),description:String(j.description||"").slice(0,300),supportUrl:/^https?:\/\//i.test(url)?url:"",requiresRestart:!!j.requiresRestart}}catch{return null}};
const _auIdentifyProxy=async fp=>{const st=await w.stat(fp).catch(()=>null);if(!st||!st.isFile())return{present:!1,size:0,owner:"empty"};let txt="";try{const fh=await w.open(fp,"r");try{if(st.size<=16777216){const buf=Buffer.alloc(st.size);await fh.read(buf,0,st.size,0);txt=buf.toString("latin1")}else{const head=Buffer.alloc(1048576),tail=Buffer.alloc(4194304);await fh.read(head,0,head.length,0);await fh.read(tail,0,tail.length,Math.max(0,st.size-tail.length));txt=head.toString("latin1")+tail.toString("latin1")}}finally{await fh.close().catch(()=>{})}}catch{return{present:!0,size:st.size,owner:"unknown"}}if(/Everlight|AuroraTeam|Aurora's Engine/i.test(txt))return{present:!0,size:st.size,owner:"everlight"};if(/UE4SS/i.test(txt))return{present:!0,size:st.size,owner:"ue4ss"};if(/ViModLoader/i.test(txt))return{present:!0,size:st.size,owner:"vimod"};if(/ReShade/i.test(txt))return{present:!0,size:st.size,owner:"reshade"};return{present:!0,size:st.size,owner:"unknown"}};
const _auParseOneClick=argv=>{for(const raw of(Array.isArray(argv)?argv:[])){const s=String(raw||"").trim();if(!/^silvernia:\/\//i.test(s))continue;try{const u=new URL(s);const host=u.hostname.toLowerCase();if(host==="install"){const src=String(u.searchParams.get("source")||"gb").toLowerCase(),id=Number(u.searchParams.get("id")||"0");if(Number.isInteger(id)&&id>0&&["gb","nexus","modulus"].includes(src))return{kind:"install",source:src,id}}else if(host==="open"){const tab=String(u.searchParams.get("tab")||"mods").toLowerCase();if(["mods","filters","restore","keys","frame","home"].includes(tab))return{kind:"open",tab}}}catch{}}return null};
try{m.app.setAsDefaultProtocolClient&&m.app.setAsDefaultProtocolClient("silvernia")}catch{}
let _auPendingOc=_auParseOneClick(process.argv);
try{m.app.on("second-instance",(_ev,argv)=>{const oc=_auParseOneClick(argv);if(oc){_auPendingOc=oc;try{Ve("silver:oneclick",oc)}catch{}}});m.app.on("open-url",(ev,url)=>{const oc=_auParseOneClick([url]);if(oc){ev?.preventDefault?.();_auPendingOc=oc;try{Ve("silver:oneclick",oc)}catch{}}})}catch{}
n("silver:mod-meta-get",async()=>{const st=await t.core.status();const userMeta=await _wsReadJson(_auMetaFile,{});const manifests={},items=[];if(st?.game?.dir){const lib=await a.current(st.game.dir).catch(()=>"");const lst=await tI(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>({items:[]}));const q=await _wsReadQueue().catch(()=>[]);const qNames=new Set(q.map(x=>String(x.modName||"").toLowerCase()));for(const it of(lst.items||[])){const key=it.name.toLowerCase();const dir=it.folder?B.join(lib,it.folder,it.name):B.join(lib,it.name);const mj=await _auReadModJson(dir);if(mj)manifests[key]=mj;items.push({name:it.name,folder:it.folder||"",stem:it.stem||"",enabled:!!it.enabled,group:it.group||"",requiresRestart:!!mj?.requiresRestart||qNames.has(key),queued:qNames.has(key)})}}if(_auPendingOc){const oc=_auPendingOc;_auPendingOc=null;setTimeout(()=>{try{Ve("silver:oneclick",oc)}catch{}},300)}return{ok:!0,userMeta,manifests,items,running:st?.game?await Ie(t.core.deps?.processes??$i).catch(()=>!1):!1}});
n("silver:mod-meta-set",async o=>{const req=g.z.object({name:g.z.string().min(1).max(255),note:g.z.string().max(400).optional(),hidden:g.z.boolean().optional()}).parse(o);const meta=await _wsReadJson(_auMetaFile,{});const key=req.name.toLowerCase();const cur=meta[key]&&typeof meta[key]==="object"?{...meta[key]}:{};if(req.note!==void 0)cur.note=req.note.trim();if(req.hidden!==void 0)cur.hidden=!!req.hidden;if(!cur.note&&!cur.hidden)delete meta[key];else meta[key]=cur;await _wsWriteJson(_auMetaFile,meta);return{ok:!0,userMeta:meta}});
n("silver:mod-rename",async o=>{const req=g.z.object({oldName:g.z.string().min(1).max(255),newName:g.z.string().min(1).max(120)}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const clean=_auSafeFolder(req.newName);if(!clean)throw new Error("Tên mới không hợp lệ (tránh ký tự < > : \" / \\ | ? *).");const{lib,item,dir}=await _auFindModDir(st.game.dir,req.oldName);if(!item)throw new Error("Không tìm thấy mod cần đổi tên.");if(clean.toLowerCase()===item.name.toLowerCase())return{ok:!0,newName:item.name};const running=await Ie(t.core.deps?.processes??$i).catch(()=>!1);if(item.enabled&&running)throw new Error("Hãy thoát game hoặc tắt mod trước khi đổi tên.");const parent=B.dirname(dir),dst=B.join(parent,clean);if(await gA(dst).catch(()=>!1))throw new Error("Đã có mod trùng tên này trong cùng thư mục.");const wasEnabled=!!item.enabled;if(wasEnabled)await tI(st.game.dir,_wsResDir(),{action:"toggle",name:item.name,enabled:!1},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);await w.rename(dir,dst);if(wasEnabled)await tI(st.game.dir,_wsResDir(),{action:"toggle",name:clean,enabled:!0},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const im=await _wsReadJson(_wsInstFile,{});let imCh=!1;for(const v of Object.values(im)){if(String(v?.modName||"").toLowerCase()===item.name.toLowerCase()){v.modName=clean;imCh=!0}}if(imCh)await _wsWriteJson(_wsInstFile,im);const meta=await _wsReadJson(_auMetaFile,{});const ok=item.name.toLowerCase(),nk=clean.toLowerCase();if(meta[ok]){meta[nk]=meta[ok];delete meta[ok];await _wsWriteJson(_auMetaFile,meta)}const q=await _wsReadQueue();let qCh=!1;for(const qi of q){if(String(qi.modName||"").toLowerCase()===ok){qi.modName=clean;qCh=!0}}if(qCh)await _wsWriteQueue(q);return{ok:!0,oldName:item.name,newName:clean}});
n("silver:mod-bulk-action",async o=>{const req=g.z.object({action:g.z.enum(["enable","disable","delete"]),names:g.z.array(g.z.string().min(1).max(255)).min(1).max(200)}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const running=await Ie(t.core.deps?.processes??$i).catch(()=>!1);let done=0,queued=0,errors=[];for(const nm of req.names){try{if(running){await _wsEnqueue(req.action==="delete"?{kind:"delete",modName:nm}:{kind:"toggle",modName:nm,enabled:req.action==="enable"});queued++;continue}if(req.action==="delete"){await tI(st.game.dir,_wsResDir(),{action:"delete",name:nm},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const im=await _wsReadJson(_wsInstFile,{});const low=nm.toLowerCase();let ch=!1;for(const[k2,v2]of Object.entries(im)){if(String(v2?.modName||"").toLowerCase()===low){delete im[k2];ch=!0}}if(ch)await _wsWriteJson(_wsInstFile,im)}else{await tI(st.game.dir,_wsResDir(),{action:"toggle",name:nm,enabled:req.action==="enable"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)}done++}catch(err){errors.push(`${nm}: ${String(err?.message||err).slice(0,80)}`)}}return{ok:!0,done,queued,errors,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}});
const _auShotSafe=async name=>{const st=await t.core.status();if(!st?.game?.dir)throw new Error("Hãy chọn thư mục game trước.");const base=B.basename(String(name||""));if(!base||base!==name||!/\.(png|jpe?g|webp)$/i.test(base))throw new Error("Tên ảnh không hợp lệ.");const w64=UA(st.game.dir).binDir,fp=B.join(w64,base);return{w64,fp,base}};
n("silver:screenshots-list",async()=>{const st=await t.core.status();if(!st?.game?.dir)return{ok:!0,dir:"",items:[]};const w64=UA(st.game.dir).binDir;const ents=await w.readdir(w64,{withFileTypes:!0}).catch(()=>[]);const items=[];for(const e of ents){if(!e.isFile()||!/\.(png|jpe?g|webp)$/i.test(e.name))continue;const fp=B.join(w64,e.name);const st2=await w.stat(fp).catch(()=>null);if(!st2)continue;items.push({name:e.name,size:st2.size,mtimeMs:st2.mtimeMs})}items.sort((x,y)=>y.mtimeMs-x.mtimeMs);return{ok:!0,dir:w64,items:items.slice(0,200)}});
n("silver:screenshot-thumb",async name=>{const{fp}=await _auShotSafe(g.z.string().min(1).max(255).parse(name));const img=m.nativeImage.createFromPath(fp);if(img.isEmpty())return{ok:!1,dataUrl:""};const resized=img.resize({width:320,quality:"good"});return{ok:!0,dataUrl:`data:image/jpeg;base64,${resized.toJPEG(78).toString("base64")}`}});
n("silver:screenshots-delete",async name=>{const{fp}=await _auShotSafe(g.z.string().min(1).max(255).parse(name));await m.shell.trashItem(fp);return{ok:!0}});
n("silver:screenshots-open-dir",async name=>{const st=await t.core.status();if(!st?.game?.dir)return{ok:!1};const w64=UA(st.game.dir).binDir;if(name){try{const{fp}=await _auShotSafe(String(name));if(await R(fp).catch(()=>!1)){m.shell.showItemInFolder(fp);return{ok:!0}}}catch{}}await m.shell.openPath(w64);return{ok:!0}});
n("silver:screenshot-set-cover",async o=>{const req=g.z.object({name:g.z.string().min(1).max(255),modName:g.z.string().min(1).max(255)}).parse(o);const{fp}=await _auShotSafe(req.name);const st=await t.core.status();const{item,dir}=await _auFindModDir(st.game.dir,req.modName);if(!item||!dir)throw new Error("Không tìm thấy mod đích để đặt ảnh bìa.");const img=m.nativeImage.createFromPath(fp);if(img.isEmpty())throw new Error("Không đọc được ảnh chụp này.");const out=img.resize({width:960,quality:"better"}).toJPEG(88);await w.writeFile(B.join(dir,"preview_SP.jpg"),out);return{ok:!0,modName:item.name}});
n("silver:proxy-dll-status",async()=>{const st=await t.core.status();if(!st?.game?.dir)return{ok:!0,proxies:[],activeEverlight:""};const w64=UA(st.game.dir).binDir;const slots=["dbghelp.dll","winmm.dll","version.dll","dwmapi.dll","xinput1_4.dll","d3d12.dll"];const proxies=[];let activeEverlight="";for(const nm of slots){const info=await _auIdentifyProxy(B.join(w64,nm));if(info.owner==="everlight"&&!activeEverlight)activeEverlight=nm.replace(/\.dll$/i,"");proxies.push({name:nm,...info,protected:["dwmapi.dll","xinput1_4.dll","d3d12.dll"].includes(nm)})}return{ok:!0,proxies,activeEverlight,running:await Ie(t.core.deps?.processes??$i).catch(()=>!1)}});
n("silver:proxy-dll-set",async o=>{const req=g.z.object({mode:g.z.enum(["dbghelp","winmm","version"])}).parse(o);const st=await t.core.status();if(!st?.game?.dir)throw new Error("Hãy chọn thư mục game trước.");if(await Ie(t.core.deps?.processes??$i).catch(()=>!1))throw new Error("Hãy thoát game trước khi đổi Proxy DLL.");const w64=UA(st.game.dir).binDir;const allowed=["dbghelp.dll","winmm.dll","version.dll"];let curPath="",curName="";for(const nm of allowed){const fp=B.join(w64,nm);const inf=await _auIdentifyProxy(fp);if(inf.owner==="everlight"){curPath=fp;curName=nm;break}}if(!curPath)throw new Error("Không tìm thấy Proxy DLL Everlight trong Binaries\\Win64.");const dstName=req.mode+".dll",dstPath=B.join(w64,dstName);if(curName===dstName)return{ok:!0,activeEverlight:req.mode};const dstInfo=await _auIdentifyProxy(dstPath);if(dstInfo.present&&dstInfo.owner!=="everlight")throw new Error(`Tệp ${dstName} đang thuộc thành phần khác (${dstInfo.owner}) — không ghi đè để tránh xung đột.`);await w.rename(curPath,dstPath);return{ok:!0,activeEverlight:req.mode}});
n("silver:launch-args-get",async()=>{const raw=await _wsReadJson(_auMgrSettings(),{});return{ok:!0,args:String(raw?.launch_args||"")}});
n("silver:launch-args-set",async raw=>{const clean=_auSanitizeArgs(g.z.string().max(300).parse(raw??""));const sp=_auMgrSettings();const cur=await _wsReadJson(sp,{game_dir:"",launcher_exe:"",fast_launch:!0,lang:"en"});cur.launch_args=clean;await _wsWriteJson(sp,cur);return{ok:!0,args:clean}});
'''


def apply_main(cjs: str) -> str:
    old_ident = 'const _auIdentifyProxy=async fp=>{const st=await w.stat(fp).catch(()=>null);if(!st||!st.isFile())return{present:!1,size:0,owner:"empty"};let buf;try{const fh=await w.open(fp,"r");try{const len=Math.min(st.size,524288);buf=Buffer.alloc(len);await fh.read(buf,0,len,0)}finally{await fh.close().catch(()=>{})}}catch{return{present:!0,size:st.size,owner:"unknown"}}const txt=buf.toString("latin1");'
    new_ident = 'const _auIdentifyProxy=async fp=>{const st=await w.stat(fp).catch(()=>null);if(!st||!st.isFile())return{present:!1,size:0,owner:"empty"};let txt="";try{const fh=await w.open(fp,"r");try{if(st.size<=16777216){const buf=Buffer.alloc(st.size);await fh.read(buf,0,st.size,0);txt=buf.toString("latin1")}else{const head=Buffer.alloc(1048576),tail=Buffer.alloc(4194304);await fh.read(head,0,head.length,0);await fh.read(tail,0,tail.length,Math.max(0,st.size-tail.length));txt=head.toString("latin1")+tail.toString("latin1")}}finally{await fh.close().catch(()=>{})}}catch{return{present:!0,size:st.size,owner:"unknown"}}'
    if 'silver:mod-meta-get' in cjs:
        if old_ident in cjs:
            cjs = cjs.replace(old_ident, new_ident, 1)
        return cjs
    anchor = 'n("silver:backup-open-dir",async()=>{await w.mkdir(_bkRoot,{recursive:!0});await m.shell.openPath(_bkRoot);return{ok:!0,dir:_bkRoot}});'
    assert anchor in cjs, "aurora_suite main backup-open-dir anchor not found"
    # Strip newlines cleanly so single-line minified JS structure stays intact
    payload = ''.join(line.strip() for line in MAIN_BLOCK.splitlines() if line.strip())
    return cjs.replace(anchor, anchor + payload, 1)


RENDERER_PANELS = r'''
function ModAuroraManagerPanel({ disabled, onRefreshMods }) {
  const [meta, setMeta] = reactExports.useState({ userMeta: {}, manifests: {}, items: [], running: false });
  const [view, setView] = reactExports.useState(() => { try { return localStorage.getItem("sp_mods_view") || "list"; } catch { return "list"; } });
  const [filter, setFilter] = reactExports.useState("all");
  const [q, setQ] = reactExports.useState("");
  const [sel, setSel] = reactExports.useState(() => new Set());
  const [busy, setBusy] = reactExports.useState(false);
  const [editNoteFor, setEditNoteFor] = reactExports.useState("");
  const [noteDraft, setNoteDraft] = reactExports.useState("");
  const [renameFor, setRenameFor] = reactExports.useState("");
  const [renameDraft, setRenameDraft] = reactExports.useState("");
  const [armBulkDel, setArmBulkDel] = reactExports.useState(false);
  const load = reactExports.useCallback(async () => {
    if (!window.silver?.modMetaGet) return;
    const r = await window.silver.modMetaGet().catch(() => null);
    if (r?.ok && r.value) setMeta(r.value);
  }, []);
  reactExports.useEffect(() => {
    void load();
    const onQ = () => { void load(); };
    window.addEventListener("sp-mod-queue-applied", onQ);
    return () => window.removeEventListener("sp-mod-queue-applied", onQ);
  }, [load]);
  reactExports.useEffect(() => {
    if (!armBulkDel) return;
    const tm = setTimeout(() => setArmBulkDel(false), 4000);
    return () => clearTimeout(tm);
  }, [armBulkDel]);
  const setViewMode = (v) => { setView(v); try { localStorage.setItem("sp_mods_view", v); } catch {} };
  const ql = q.trim().toLowerCase();
  const visible = (meta.items || []).filter((it) => {
    const um = meta.userMeta?.[it.name.toLowerCase()] || {};
    if (filter !== "hidden" && um.hidden) return false;
    if (filter === "hidden" && !um.hidden) return false;
    if (filter === "on" && !it.enabled) return false;
    if (filter === "off" && it.enabled) return false;
    if (filter === "restart" && !it.requiresRestart) return false;
    if (ql && !`${it.name} ${it.folder} ${um.note || ""} ${meta.manifests?.[it.name.toLowerCase()]?.author || ""}`.toLowerCase().includes(ql)) return false;
    return true;
  });
  const toggleSel = (nm) => setSel((prev) => { const n = new Set(prev); n.has(nm) ? n.delete(nm) : n.add(nm); return n; });
  const doBulk = async (action) => {
    const names = [...sel];
    if (!names.length || !window.silver?.modBulkAction || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.modBulkAction({ action, names });
      if (r?.ok && r.value) {
        const v = r.value;
        if (v.queue) useWorkshop.setState({ queue: v.queue });
        if (v.installed) useWorkshop.setState({ installed: v.installed });
        setSel(new Set());
        const msg = v.queued ? `Đã xếp hàng ${v.queued} mod (áp dụng khi thoát game).` : `Đã ${action === "enable" ? "bật" : action === "disable" ? "tắt" : "xóa"} ${v.done} mod${v.errors?.length ? ` (${v.errors.length} lỗi)` : ""}.`;
        useStore.getState().showToast(v.errors?.length ? "warn" : "ok", msg, 3600);
        await load();
        onRefreshMods?.();
      }
    } finally { setBusy(false); }
  };
  const saveNote = async (nm) => {
    if (!window.silver?.modMetaSet) return;
    const r = await window.silver.modMetaSet({ name: nm, note: noteDraft });
    if (r?.ok && r.value) setMeta((p) => ({ ...p, userMeta: r.value.userMeta || {} }));
    setEditNoteFor("");
  };
  const toggleHide = async (nm, curHidden) => {
    if (!window.silver?.modMetaSet) return;
    const r = await window.silver.modMetaSet({ name: nm, hidden: !curHidden });
    if (r?.ok && r.value) setMeta((p) => ({ ...p, userMeta: r.value.userMeta || {} }));
  };
  const saveRename = async (oldName) => {
    if (!window.silver?.modRename || !renameDraft.trim()) return;
    setBusy(true);
    try {
      const r = await window.silver.modRename({ oldName, newName: renameDraft.trim() });
      if (r?.ok && r.value) {
        useStore.getState().showToast("ok", `Đã đổi tên thành «${r.value.newName}».`, 2400);
        setRenameFor("");
        await load();
        onRefreshMods?.();
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Không đổi tên được.", 3400);
      }
    } finally { setBusy(false); }
  };
  const toggleOne = async (it) => {
    if (!window.silver?.modBulkAction || busy) return;
    setBusy(true);
    try {
      await window.silver.modBulkAction({ action: it.enabled ? "disable" : "enable", names: [it.name] });
      await load();
      onRefreshMods?.();
    } finally { setBusy(false); }
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Quản lý hàng loạt, Ghi chú & Đổi tên",
    en: "BULK & META",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(List, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", alignItems: "center", gap: "6px" }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: view === "list" ? "gold" : "obsidian", onClick: () => setViewMode("list"), children: "Danh sách" }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: view === "grid" ? "gold" : "obsidian", onClick: () => setViewMode("grid"), children: "Lưới" }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon", title: "Làm mới danh sách", onClick: () => void load(), children: /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13 }) })
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center", marginBottom: "10px" }, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "text", className: "sp-mini-input", placeholder: "Lọc tên, nhóm, ghi chú, tác giả…", value: q, onChange: (e) => setQ(e.target.value), style: { flex: "1 1 200px", minWidth: "150px" } }),
        [["all", "Tất cả"], ["on", "Đang bật"], ["off", "Đang tắt"], ["restart", "Cần restart"], ["hidden", "Mod ẩn"]].map(([k, lbl]) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-web-pill" + (filter === k ? " on" : ""), onClick: () => setFilter(k), children: lbl }, k))
      ] }),
      visible.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center", marginBottom: "10px", padding: "6px 8px", borderRadius: "8px", background: "rgba(216,179,106,0.06)", border: "1px solid rgba(216,179,106,0.18)" }, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", onClick: () => setSel(sel.size === visible.length ? new Set() : new Set(visible.map((x) => x.name))), children: sel.size === visible.length ? "Bỏ chọn" : `Chọn hết (${visible.length})` }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { fontSize: "12px", color: "rgba(235,226,208,0.7)", marginRight: "auto" }, children: sel.size ? `Đã chọn ${sel.size} mod` : "Tích chọn nhiều mod để thao tác hàng loạt" }),
        sel.size > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", disabled: busy || disabled, onClick: () => void doBulk("enable"), children: "Bật đã chọn" }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: busy || disabled, onClick: () => void doBulk("disable"), children: "Tắt đã chọn" }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "crimson", disabled: busy || disabled, onClick: () => { if (!armBulkDel) { setArmBulkDel(true); return; } setArmBulkDel(false); void doBulk("delete"); }, children: armBulkDel ? "Xác nhận xóa?" : "Xóa đã chọn" })
        ] })
      ] }),
      visible.length > 0 ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
        style: view === "grid" ? { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(240px, 1fr))", gap: "8px" } : { display: "flex", flexDirection: "column", gap: "6px" },
        children: visible.map((it) => {
          const low = it.name.toLowerCase();
          const um = meta.userMeta?.[low] || {};
          const mj = meta.manifests?.[low] || null;
          const checked = sel.has(it.name);
          return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
            style: { padding: "8px 10px", borderRadius: "8px", border: `1px solid ${checked ? "rgba(216,179,106,0.65)" : "rgba(255,255,255,0.08)"}`, background: checked ? "rgba(216,179,106,0.09)" : "rgba(18,15,12,0.55)", display: "flex", flexDirection: "column", gap: "5px" },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }, children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "checkbox", checked, onChange: () => toggleSel(it.name), style: { accentColor: "#d8b36a", cursor: "pointer" } }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("strong", { style: { fontSize: "12.5px", color: "#f6efe2", flex: "1 1 120px", wordBreak: "break-word" }, children: it.name }),
                it.requiresRestart && /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: "warn", children: "Cần restart" }),
                mj?.version && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { fontSize: "10.5px", color: "rgba(216,179,106,0.85)" }, children: `v${mj.version}` }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon", title: "Ghi chú", onClick: () => { setEditNoteFor(editNoteFor === it.name ? "" : it.name); setNoteDraft(um.note || ""); setRenameFor(""); }, children: /* @__PURE__ */ jsxRuntimeExports.jsx(StickyNote, { size: 13 }) }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon", title: "Đổi tên trên đĩa", disabled: busy || (meta.running && it.enabled), onClick: () => { setRenameFor(renameFor === it.name ? "" : it.name); setRenameDraft(it.name); setEditNoteFor(""); }, children: /* @__PURE__ */ jsxRuntimeExports.jsx(Pencil, { size: 13 }) }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon", title: um.hidden ? "Hiện lại mod" : "Ẩn khỏi danh sách chính", onClick: () => void toggleHide(it.name, !!um.hidden), children: /* @__PURE__ */ jsxRuntimeExports.jsx(um.hidden ? Eye : EyeOff, { size: 13 }) }),
                mj?.supportUrl && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon", title: "Mở trang hỗ trợ từ mod.json", onClick: () => void window.open(mj.supportUrl, "_blank"), children: /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 13 }) }),
                /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: !!it.enabled, disabled: busy || disabled, label: it.name, onChange: () => void toggleOne(it) })
              ] }),
              (it.folder || mj?.author || um.note) && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { fontSize: "11px", color: "rgba(229,213,183,0.68)", paddingLeft: "22px" }, children: [
                [it.folder, mj?.author ? `bởi ${mj.author}` : "", um.note ? `📝 ${um.note}` : ""].filter(Boolean).join(" · ")
              ] }),
              editNoteFor === it.name && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", paddingLeft: "22px" }, children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "text", className: "sp-mini-input", value: noteDraft, placeholder: "Nhập ghi chú cá nhân…", onChange: (e) => setNoteDraft(e.target.value), onKeyDown: (e) => { if (e.key === "Enter") void saveNote(it.name); }, style: { flex: 1 } }),
                /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", onClick: () => void saveNote(it.name), children: "Lưu" })
              ] }),
              renameFor === it.name && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", paddingLeft: "22px" }, children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "text", className: "sp-mini-input", value: renameDraft, placeholder: "Tên thư mục mới…", onChange: (e) => setRenameDraft(e.target.value), onKeyDown: (e) => { if (e.key === "Enter") void saveRename(it.name); }, style: { flex: 1 } }),
                /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", disabled: busy, onClick: () => void saveRename(it.name), children: "Đổi tên" })
              ] })
            ]
          }, it.name);
        })
      }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, { title: "Không có mod khớp bộ lọc", hint: "Thử xóa từ khóa hoặc chuyển sang tab «Tất cả»." })
    ]
  });
}

function ScreenshotManagerPanel({ modsList }) {
  const [open, setOpen] = reactExports.useState(false);
  const [items, setItems] = reactExports.useState([]);
  const [thumbs, setThumbs] = reactExports.useState({});
  const [targetMod, setTargetMod] = reactExports.useState("");
  const [armDel, setArmDel] = reactExports.useState("");
  const listRequest = reactExports.useRef(0);
  const load = reactExports.useCallback(async () => {
    const request = ++listRequest.current;
    if (!window.silver?.screenshotsList) return;
    const r = await window.silver.screenshotsList().catch(() => null);
    if (request === listRequest.current && r?.ok && r.value) setItems(Array.isArray(r.value.items) ? r.value.items : []);
  }, []);
  reactExports.useEffect(() => {
    void load();
    return () => { ++listRequest.current; };
  }, [load]);
  const thumbKey = (it) => JSON.stringify([it.name, it.size, it.mtimeMs]);
  reactExports.useEffect(() => {
    if (!open || !window.silver?.screenshotThumb) return;
    const visible = items.slice(0, 24);
    const keep = new Set(visible.map(thumbKey));
    setThumbs((p) => Object.keys(p).every((k) => keep.has(k)) ? p : Object.fromEntries(Object.entries(p).filter(([k]) => keep.has(k))));
    let alive = true;
    (async () => {
      for (const it of visible) {
        if (!alive) break;
        const key = thumbKey(it);
        if (thumbs[key]) continue;
        const r = await window.silver.screenshotThumb(it.name).catch(() => null);
        if (alive && r?.ok && r.value?.dataUrl) setThumbs((p) => ({ ...p, [key]: r.value.dataUrl }));
      }
    })();
    return () => { alive = false; };
  }, [open, items]);
  reactExports.useEffect(() => {
    if (!armDel) return;
    const tm = setTimeout(() => setArmDel(""), 4000);
    return () => clearTimeout(tm);
  }, [armDel]);
  const delShot = async (nm) => {
    const r = await window.silver.screenshotsDelete(nm).catch(() => null);
    if (r?.ok) {
      setItems((p) => p.filter((x) => x.name !== nm));
      useStore.getState().showToast("ok", "Đã chuyển ảnh chụp vào Thùng rác.", 2200);
    }
  };
  const setCover = async (nm) => {
    if (!targetMod) { useStore.getState().showToast("warn", "Hãy chọn 1 mod đích trước.", 2200); return; }
    const r = await window.silver.screenshotSetCover({ name: nm, modName: targetMod }).catch(() => null);
    if (r?.ok && r.value) useStore.getState().showToast("ok", `Đã đặt làm ảnh bìa cho «${r.value.modName}»!`, 2600);
    else useStore.getState().showToast("warn", r?.error?.message?.en || "Không đặt được ảnh bìa.", 3000);
  };
  const modNames = Array.isArray(modsList) ? modsList.map((x) => x.name) : [];
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: `Ảnh chụp màn hình (${items.length})`,
    en: "SCREENSHOTS",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Camera, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px" }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", onClick: () => void window.silver?.screenshotsOpenDir?.(""), children: /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [/* @__PURE__ */ jsxRuntimeExports.jsx(FolderOpen, { size: 13 }), " Mở Win64"] }) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: open ? "gold" : "obsidian", onClick: () => { setOpen(!open); if (!open) void load(); }, children: open ? "Thu gọn" : "Xem ảnh" })
    ] }),
    children: open && (items.length > 0 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", marginBottom: "10px", flexWrap: "wrap" }, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { fontSize: "12px", color: "rgba(235,226,208,0.75)" }, children: "Mod đích khi đặt ảnh bìa:" }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("select", { className: "sp-mini-select", value: targetMod, onChange: (e) => setTargetMod(e.target.value), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "", children: "— Chọn mod —" }),
          modNames.map((nm) => /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: nm, children: nm }, nm))
        ] })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
        style: { display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(210px, 1fr))", gap: "10px" },
        children: items.slice(0, 24).map((it) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
          style: { borderRadius: "8px", overflow: "hidden", border: "1px solid rgba(255,255,255,0.09)", background: "rgba(15,12,10,0.68)", display: "flex", flexDirection: "column" },
          children: [
            thumbs[thumbKey(it)] ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: thumbs[thumbKey(it)], alt: it.name, style: { width: "100%", height: "118px", objectFit: "cover", cursor: "pointer" }, onClick: () => void window.silver?.screenshotsOpenDir?.(it.name) }) : /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { height: "118px", display: "flex", alignItems: "center", justifyContent: "center", color: "rgba(255,255,255,0.3)" }, children: /* @__PURE__ */ jsxRuntimeExports.jsx(Image$1, { size: 22 }) }),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { padding: "6px 8px", display: "flex", flexDirection: "column", gap: "4px" }, children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { fontSize: "11px", color: "rgba(235,226,208,0.8)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }, title: it.name, children: `${new Date(it.mtimeMs).toLocaleString(globalThis.__SP_LOC?.(useStore.getState().lang) ?? "vi-VN")} · ${(it.size / 1048576).toFixed(1)} MB` }),
              /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "5px" }, children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", onClick: () => void setCover(it.name), children: "Đặt bìa" }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sw-icon is-danger", style: armDel === it.name ? { width: "auto", padding: "0 7px", fontSize: "11px", fontWeight: 700, color: "#ffd0d0" } : void 0, onClick: () => { if (armDel !== it.name) { setArmDel(it.name); return; } setArmDel(""); void delShot(it.name); }, children: armDel === it.name ? "Xóa?" : /* @__PURE__ */ jsxRuntimeExports.jsx(Trash2, { size: 13 }) })
              ] })
            ] })
          ]
        }, it.name))
      })
    ] }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, { title: "Chưa có ảnh chụp trong Binaries\\Win64", hint: "Nhấn PrintScreen trong game để chụp ảnh." }))
  });
}

function AdvancedBootProxyPanel({ disabled, running }) {
  const [args, setArgs] = reactExports.useState("");
  const [proxy, setProxy] = reactExports.useState({ proxies: [], activeEverlight: "" });
  const [busy, setBusy] = reactExports.useState(false);
  const load = reactExports.useCallback(async () => {
    const [a2, p2] = await Promise.all([
      window.silver?.launchArgsGet?.().catch(() => null),
      window.silver?.proxyDllStatus?.().catch(() => null)
    ]);
    if (a2?.ok && a2.value) setArgs(a2.value.args || "");
    if (p2?.ok && p2.value) setProxy(p2.value);
  }, []);
  reactExports.useEffect(() => { void load(); }, [load]);
  const saveArgs = async () => {
    if (!window.silver?.launchArgsSet || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.launchArgsSet(args);
      if (r?.ok && r.value) {
        setArgs(r.value.args || "");
        useStore.getState().showToast("ok", r.value.args ? `Đã lưu tham số khởi chạy: ${r.value.args}` : "Đã xóa tham số khởi chạy tùy chỉnh.", 2600);
      }
    } finally { setBusy(false); }
  };
  const setProxyMode = async (mode) => {
    if (!window.silver?.proxyDllSet || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.proxyDllSet({ mode });
      if (r?.ok && r.value) {
        useStore.getState().showToast("ok", `Đã chuyển Proxy Everlight sang ${mode}.dll!`, 2600);
        await load();
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Không đổi được Proxy DLL.", 3600);
      }
    } finally { setBusy(false); }
  };
  const ownerLbl = (o) => ({ everlight: "Everlight", ue4ss: "UE4SS (bảo vệ)", vimod: "Việt hóa (bảo vệ)", reshade: "ReShade (bảo vệ)", unknown: "Bên thứ 3", empty: "Trống" }[o] || o);
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Tham số khởi chạy & Proxy DLL dự phòng",
    en: "BOOT & PROXY",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 15 }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: "Tham số khởi chạy (Launch Args)",
        hint: "Áp dụng cho Steam / Epic / FastLaunch (tự lọc ký tự không an toàn). Giữ trống để chạy mặc định.",
        children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }, children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "text", className: "sp-mini-input", placeholder: "-dx11 -windowed", value: args, onChange: (e) => setArgs(e.target.value), style: { width: "180px" } }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", disabled: busy, onClick: () => void saveArgs(), children: "Lưu" })
        ] })
      }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", paddingBottom: "8px", borderBottom: "1px solid rgba(255,255,255,0.06)" }, children: ["-dx11", "-windowed", "-LOG", "-NoVerifyGC", "-NOSPLASH"].map((fl) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-web-pill" + (args.includes(fl) ? " on" : ""), onClick: () => setArgs((cur) => cur.includes(fl) ? cur.replace(fl, "").replace(/\s+/g, " ").trim() : `${cur} ${fl}`.trim()), children: fl }, fl)) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: `Proxy DLL của Everlight (${proxy.activeEverlight ? proxy.activeEverlight + ".dll" : "chưa thấy"})`,
        hint: "Chỉ chuyển giữa dbghelp.dll / winmm.dll / version.dll. Giữ nguyên dwmapi.dll (UE4SS), xinput1_4.dll (Việt hóa) & d3d12.dll (ReShade).",
        children: /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { display: "flex", gap: "6px" }, children: ["dbghelp", "winmm", "version"].map((m) => /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: proxy.activeEverlight === m ? "gold" : "obsidian", disabled: busy || disabled || running || !proxy.activeEverlight, onClick: () => void setProxyMode(m), children: m + ".dll" }, m)) })
      }),
      proxy.proxies?.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", marginTop: "6px" }, children: proxy.proxies.map((p) => /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: p.owner === "everlight" ? "ok" : p.protected && p.present ? "info" : p.owner === "unknown" ? "warn" : "idle", children: `${p.name}: ${ownerLbl(p.owner)}` }, p.name)) })
    ]
  });
}
'''


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function ModAuroraManagerPanel(' not in js:
        rp = js.find('function ModSnapshotsPanel(')
        if rp < 0:
            rp = js.find('function RestorePage$1()')
        assert rp > 0, "aurora_suite renderer component anchor not found"
        js = js[:rp] + RENDERER_PANELS.replace("\n", nl) + js[rp:]
    else:
        js = js.replace('jsxRuntimeExports.jsx(Image, { size: 22 })', 'jsxRuntimeExports.jsx(Image$1, { size: 22 })')

    mount_old = '/* @__PURE__ */ jsxRuntimeExports.jsx(ExtraModsSection, { disabled: disabled || !mods, onRefreshMods: () => void change({ action: "list" }) })'
    mount_new = (
        mount_old
        + ', /* @__PURE__ */ jsxRuntimeExports.jsx(ModAuroraManagerPanel, { disabled: disabled || !mods, onRefreshMods: () => void change({ action: "list" }) })'
        + ', /* @__PURE__ */ jsxRuntimeExports.jsx(ScreenshotManagerPanel, { modsList: mods?.items || [] })'
        + ', /* @__PURE__ */ jsxRuntimeExports.jsx(AdvancedBootProxyPanel, { disabled: disabled || !mods, running: running2 })'
    )
    if 'ModAuroraManagerPanel, {' not in js:
        assert mount_old in js, "aurora_suite ExtraModsSection mount anchor not found"
        js = js.replace(mount_old, mount_new, 1)

    oc_listener = '''try {
  if (typeof window !== "undefined" && window.silver?.onOneClick && !window.__spOcBound) {
    window.__spOcBound = true;
    window.silver.onOneClick(async (oc) => {
      if (!oc) return;
      if (oc.kind === "open" && oc.tab) {
        useStore.getState().setPage(oc.tab);
        return;
      }
      if (oc.kind === "install" && oc.id) {
        const ans = await useStore.getState().ask({
          tone: "question",
          title: "Liên kết cài đặt 1-click",
          body: `Mở Silvernia Workshop và tải mod #${oc.id} từ ${String(oc.source || "gb").toUpperCase()}?`,
          confirm: "Cài ngay",
          cancel: "Bỏ qua"
        });
        if (ans !== "confirm") return;
        useStore.getState().setPage("mods");
        useWorkshop.setState({ focus: oc.id });
        try {
          const ws = useWorkshop.getState();
          const allMods = [...(ws.items || []), ...(ws.extraItems || [])];
          const hit = allMods.find((m) => Number(m?.id) === Number(oc.id) || (oc.source === "gb" && String(m?.gbModUrl || "").endsWith("/" + oc.id)) || (oc.source === "nexus" && Number(m?.nexusModId) === Number(oc.id)));
          if (hit && typeof installWorkshopMod === "function") {
            void installWorkshopMod(hit, ws.autoEnable);
          } else {
            useStore.getState().showToast("info", `Đã mở mod #${oc.id} trong Kho mod — nhấn tải trực tiếp khi danh sách tải xong.`, 3600);
          }
        } catch {}
      }
    });
  }
} catch {}
'''
    if 'window.__spOcBound' not in js:
        marker = 'const silverPages = {'
        assert marker in js, "aurora_suite oneclick anchor not found"
        js = js.replace(marker, oc_listener.replace("\n", nl) + marker, 1)
    else:
        old_oc = '        useStore.getState().setPage("mods");' + nl + '        useWorkshop.setState({ focus: oc.id });' + nl + '      }'
        new_oc = (
            '        useStore.getState().setPage("mods");' + nl +
            '        useWorkshop.setState({ focus: oc.id });' + nl +
            '        try {' + nl +
            '          const ws = useWorkshop.getState();' + nl +
            '          const allMods = [...(ws.items || []), ...(ws.extraItems || [])];' + nl +
            '          const hit = allMods.find((m) => Number(m?.id) === Number(oc.id) || (oc.source === "gb" && String(m?.gbModUrl || "").endsWith("/" + oc.id)) || (oc.source === "nexus" && Number(m?.nexusModId) === Number(oc.id)));' + nl +
            '          if (hit && typeof installWorkshopMod === "function") { void installWorkshopMod(hit, ws.autoEnable); }' + nl +
            '          else { useStore.getState().showToast("info", `Đã mở mod #${oc.id} trong Kho mod — nhấn tải trực tiếp khi danh sách tải xong.`, 3600); }' + nl +
            '        } catch {}' + nl +
            '      }'
        )
        if 'typeof installWorkshopMod === "function"' not in js and old_oc in js:
            js = js.replace(old_oc, new_oc, 1)

    return js
