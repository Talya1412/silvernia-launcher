# -*- coding: utf-8 -*-
"""Diagnostics accuracy: PAK mount confirmation, stale engine logs, frame-gen state and the persistent event log."""

PRELOAD_SNIPPET = 'eventLog:()=>s("silver:event-log"),'

HELPERS = r'''const _spSessionStart=line=>{const x=/^\s*(\d{4})-(\d\d)-(\d\d)[ T](\d\d):(\d\d):(\d\d)/.exec(String(line||""));return x?new Date(+x[1],+x[2]-1,+x[3],+x[4],+x[5],+x[6]).getTime():0},_spFmtTime=(ms,vi)=>{const d=new Date(ms),p=v=>String(v).padStart(2,"0"),day=p(d.getDate()),mon=p(d.getMonth()+1),hm=`${p(d.getHours())}:${p(d.getMinutes())}`;return vi?`${hm} ${day}/${mon}/${d.getFullYear()}`:`${d.getFullYear()}-${mon}-${day} ${hm}`},_spParseMountLog=text=>{const mounted=new Map(),failed=new Map();let found=0;const base=v=>v.replace(/\\/g,"/").split("/").pop().trim(),ok=v=>{const n=base(v);mounted.set(n.toLowerCase(),n),failed.delete(n.toLowerCase())},bad=v=>{const n=base(v);mounted.has(n.toLowerCase())||failed.set(n.toLowerCase(),n)};for(const line of String(text||"").split(/\r?\n/)){let x;if(x=/\bOK already mounted:\s*(.+?\.pak)\s+order=/i.exec(line))ok(x[1]);else if(x=/\bMount\([^)]*\)\s+(.+?\.pak)\b.*?->\s*(OK|FAILED)\b/i.exec(line))(x[2].toUpperCase()==="OK"?ok:bad)(x[1]);else if(x=/\bsummary:.*\bfound_mods=(\d+)/.exec(line))found=Math.max(found,Number(x[1]))}return{found,mounted:[...mounted.values()],failed:[...failed.values()]}},_spReadMounts=async(binDir,since)=>{if(!since)return null;const file=B.join(binDir,"sp_pak_mount.log"),st=await w.stat(file).catch(()=>null);if(!st||st.mtimeMs<since-2e3)return null;const text=await w.readFile(file,"utf8").catch(()=>"");return{time:st.mtimeMs,..._spParseMountLog(text)}},_spMountState=info=>{const m=info?.mounts?.mounted?.length||0,n=info?.paks||0,bad=info?.mounts?.failed?.length||0;return m&&n?m>=n&&!bad?"all":"some":""},_spMountText=(info,time)=>{const list=info.mounts.mounted,bad=info.mounts.failed||[],m=list.length,n=info.paks,fz=bad.length?`（失败：${bad.join("、")}）`:"",fv=bad.length?`; lỗi: ${bad.join(", ")}`:"";return m>=n&&!bad.length?N(`sp_pak_mount 日志确认游戏已在 ${_spFmtTime(time)} 的会话中挂载 ${m}/${n} 个 PAK：${list.join("、")}。`,`Nhật ký sp_pak_mount xác nhận game đã gắn ${m}/${n} PAK trong phiên ${_spFmtTime(time,!0)}: ${list.join(", ")}.`):N(`sp_pak_mount 日志显示 ${_spFmtTime(time)} 的会话中只挂载了 ${m}/${n} 个 PAK：${list.join("、")}${fz}。`,`Nhật ký sp_pak_mount cho thấy phiên ${_spFmtTime(time,!0)} chỉ gắn ${m}/${n} PAK: ${list.join(", ")}${fv}.`)},_spNormText=P=>{if(typeof P==="string")return{zh:P,en:P};return{...P,zh:P?.zh??P?.en??"",en:P?.en??P?.zh??""}},_spParseEventLog=text=>{const out=[];let cur=null;for(const raw of String(text||"").split(/\r?\n/)){const x=/^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s?(.*)$/.exec(raw);if(x){cur={time:x[1],body:x[2]},out.push(cur)}else if(cur&&raw)cur.body+="\n"+raw}return out.flatMap(o=>{const i=o.body.lastIndexOf(" | "),en=i<0?o.body:o.body.slice(0,i),zh=i<0?o.body:o.body.slice(i+3),t=zh.trim();return!t||t==="undefined"?[]:[{time:o.time,text:{zh,en:en.trim()==="undefined"?zh:en}}]})},_spMergeEvents=(file,ring)=>{const seen=new Set();return[...file.slice(-100),...ring].filter(e=>{const k=`${e.time}|${e.text.zh}`;return!seen.has(k)&&!!seen.add(k)}).sort((a,b)=>a.time.localeCompare(b.time))};
'''

HANDLERS = (
    'n("silver:event-log",async()=>{const text=await w.readFile(B.join(m.app.getPath("userData"),"silver","logs","toolbox.log"),"utf8").catch(()=>"");'
    'return _spMergeEvents(_spParseEventLog(text),globalThis.__SP_EVENT_RING||[])});'
)

FG_CHECKS = r'''const _spGameFg=(mode,plugin)=>plugin===void 0?null:plugin!=="0"?{level:"warn",title:q("游戏内帧生成和插件帧生成同时开启","Đang bật cả tạo khung hình trong game lẫn của plugin"),detail:q("游戏内置帧生成和 ReShade DLSS5 插件帧生成都开着，请关闭其中一个。","Tạo khung hình trong game và của plugin ReShade DLSS5 đang cùng bật. Hãy tắt một trong hai.")}:{level:"ok",title:q("正在使用游戏内置帧生成，ReShade 插件帧生成已关闭","Đang dùng tạo khung hình trong game, plugin ReShade đang tắt"),detail:q(`FGMode=${mode}，NRFrameGen=0`,`FGMode=${mode}, NRFrameGen=0`)};
'''

GH_OLD = 'function Gh(t){const A=[];if(t.graphicsQuality){let e;try{e=JSON.parse(t.graphicsQuality).FGMode}catch{e=void 0}typeof e=="number"&&e!==0&&A.push({level:"info",title:q("建议使用游戏内置帧生成","Nên dùng tạo khung hình tích hợp sẵn trong game"),detail:En})}'
GH_NEW = 'function Gh(t){const A=[];if(t.graphicsQuality){let e;try{e=JSON.parse(t.graphicsQuality).FGMode}catch{e=void 0}if(typeof e=="number"&&e!==0){const f=_spGameFg(e,t.pluginFg);A.push(f?{...f,gameFg:!0}:{level:"info",title:q("建议使用游戏内置帧生成","Nên dùng tạo khung hình tích hợp sẵn trong game"),detail:En})}}'

DIAG_PAGE_HOOK = r'''  const [history, setHistory] = reactExports.useState([]);
  reactExports.useEffect(() => {
    let alive = true;
    void window.silver.eventLog?.().then((res) => {
      if (alive && res?.ok) setHistory(res.value);
    }).catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
  const events = spMergeEvents(history, logs);
  const stamp = (time) => {
    const at = new Date(time), loc = globalThis.__SP_LOC(lang);
    return at.toDateString() === new Date().toDateString() ? at.toLocaleTimeString(loc) : `${at.toLocaleDateString(loc)} ${at.toLocaleTimeString(loc)}`;
  };
'''

MERGE_EVENTS = r'''function spMergeEvents(history, live) {
  const key = (line) => `${line.text?.zh}|${Math.round(Date.parse(line.time) / 2e3)}`;
  const seen = new Set(history.map(key));
  return [...history, ...live.filter((line) => !seen.has(key(line)))].sort((a, b) => String(a.time).localeCompare(String(b.time)));
}
'''


def _rep(src: str, old: str, new: str, label: str) -> str:
    assert src.count(old) == 1, f"diag_accuracy anchor {label}: {src.count(old)}"
    return src.replace(old, new)


def apply_preload(pre: str) -> str:
    if 'eventLog:' in pre:
        return pre
    anc = 'securityStatus:'
    assert anc in pre, "diag preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if '_spParseMountLog' in cjs:
        return cjs
    cjs = _rep(cjs, 'async function cg(t){', HELPERS.strip() + 'async function cg(t){', "helpers")
    cjs = _rep(cjs, 'c=Number(/\\bpid=(\\d+)\\b/i.exec(s[0]??"")?.[1]);return{', 'c=Number(/\\bpid=(\\d+)\\b/i.exec(s[0]??"")?.[1]),sessionStart=_spSessionStart(s[0]),mounts=await _spReadMounts(t,sessionStart);return{sessionStart,mounts,', "cg session")
    start = cjs.index('scanStatus:o?"recorded":')
    end = cjs.index('directoryEvent:', start)
    cjs = cjs[:start] + 'scanStatus:o?"recorded":I?mounts?.mounted.length?"recorded":"not-recorded":"unknown",' + cjs[end:]
    cjs = _rep(cjs, 'async function gg(t){const[A]=await Eg(t);if(!A)return;', 'async function gg(t,since){const[A]=await Eg(t);if(!A||!since||A.mtime<since-2e3)return;', "gg mtime")
    cjs = _rep(cjs, 'const i=e.lines;let n=i.length-1;for(;n>=0&&!i[n].includes("=== mod manager ===");)n--;', 'const i=e.lines;if(!i.some(c=>/=== mod manager|scan: \\d+ pak\\(s\\)|game-mounted mod:/i.test(c)))return;let n=i.length-1;for(;n>=0&&!i[n].includes("=== mod manager ===");)n--;', "gg readable")
    cjs = _rep(cjs, 'Q=await cg(A),M=await gg(A),', 'Q=await cg(A),M=await gg(A,Q.sessionStart),', "gB")

    healthy = 'n.installed&&!n.hotIssues.length&&!n.missing.length&&!n.errors.length&&!n.incomplete&&!(n.configuredFolder&&n.configuredFolder.toLowerCase()!==n.activeFolder.toLowerCase())'
    cjs = _rep(cjs, 'c=r??(n.directoryEvent==="listing-filtered"?', 'spState=' + healthy + '?_spMountState(n):"",c=spState?_spMountText(n,n.sessionStart):r??(n.directoryEvent==="listing-filtered"?', "detail")
    cjs = _rep(cjs, 'if(i.push({level:r?"warn":"info",title:N(`外观 Mod · ', 'if(i.push({level:spState==="all"?"ok":spState==="some"||r?"warn":"info",title:N(`外观 Mod · ', "level")
    cjs = _rep(cjs, '!n.errors.length&&!n.incomplete&&await IS(', '!n.errors.length&&!n.incomplete&&_spMountState(n)!=="all"&&await IS(', "bili tip")

    cjs = _rep(cjs, ':!l&&n.autoReload?N("尚无挂载记录。', ':!l&&n.engineLoad==="loaded"&&n.sessionStart?(engineOk=!0,N(`热加载引擎已在 ${_spFmtTime(n.sessionStart)} 的会话中加载。该引擎不单独写日志，因此没有扫描次数。`,`Engine nạp nóng đã nạp trong phiên ${_spFmtTime(n.sessionStart,!0)}. Engine này không ghi nhật ký riêng nên không có số lần quét.`)):!l&&n.autoReload?N("尚无挂载记录。', "engine row")
    cjs = _rep(cjs, 'n.hotReload){const l=n.engineLog,', 'n.hotReload){let engineOk=!1;const l=n.engineLog,', "engine flag")
    cjs = _rep(cjs, 'i.push({level:Q||d==="partial"||', 'i.push({level:engineOk?"ok":Q||d==="partial"||', "engine level")

    cjs = _rep(cjs, 'function Lh(t){', 'function Lh(t,hasFgStats){', "Lh")
    cjs = _rep(cjs, '_i("FG stats add-on")):e("info",', '_i("FG stats add-on")):hasFgStats&&e("info",', "fg stats")
    cjs = _rep(cjs, GH_OLD, FG_CHECKS.strip() + GH_NEW, "Gh")
    cjs = _rep(cjs, 'i=async o=>await R(o)?(await w.readFile(o)).toString("utf8"):void 0,n=Gh({', 'i=async o=>await R(o)?(await w.readFile(o)).toString("utf8"):void 0,rsIni=await i(B.join(A.binDir,"ReShade.ini")).catch(()=>{}),n=Gh({pluginFg:rsIni===void 0?void 0:PA(rsIni,"RenoDX.DLSS5","NRFrameGen")??"0",', "vh ini")
    cjs = _rep(cjs, 'checks:[...Lh(a).filter(o=>!n.some(I=>I.title.zh===o.title.zh)),...n]', 'checks:[...Lh(a,await R(B.join(A.binDir,"fg-stats.addon64"))).filter(o=>!n.some(I=>I.title.zh===o.title.zh||I.gameFg&&o.title.zh==="建议使用游戏内置帧生成")),...n]', "vh filter")

    cjs = _rep(cjs, 'E=P=>{c(P.zh===P.en?P.en:`${P.en} | ${P.zh}`);const T={time:new Date().toISOString(),text:P};t.emitLog(T)}', 'E=X=>{const P=_spNormText(X);c(P.zh===P.en?P.en:`${P.en} | ${P.zh}`);const T={time:new Date().toISOString(),text:P},ring=globalThis.__SP_EVENT_RING??=[];P.zh&&P.zh!=="undefined"&&(ring.push(T),ring.length>200&&ring.shift());t.emitLog(T)}', "emit")
    cjs = _rep(cjs, 'n("silver:security-status",', HANDLERS + 'n("silver:security-status",', "handler")
    return cjs


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function spMergeEvents(' in js:
        return js
    start = js.index('function DiagPage$1() {')
    end = js.index('const mb$2 = ', start)
    page = js[start:end]
    anc = '  const load2 = reactExports.useCallback('
    page = _rep(page, anc, DIAG_PAGE_HOOK.replace("\n", nl) + anc, "page hook")
    page = _rep(page, 'logs.length === 0 && ', 'events.length === 0 && ', "empty")
    page = _rep(page, 'logs.slice().reverse().map(', 'events.slice().reverse().map(', "map")
    page = _rep(page, 'children: new Date(line.time).toLocaleTimeString(lang === "en" ? "vi-VN" : "zh-CN") }),', 'children: stamp(line.time) }),', "stamp")
    return js[:start] + MERGE_EVENTS.replace("\n", nl) + page + js[end:]
