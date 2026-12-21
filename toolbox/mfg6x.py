from pathlib import Path
import re

PATCHED_MFG_SHA256 = "87a6141ca3d2f95a734f30c585a32a61b66d0e21f380b413a73807f4a96bf060"
PATCHED_NR_SHA256  = "dfb4f167e9fb7e56a3fa9a9637e2469c1fc7fdb08fa06484f8857c7fde06360b"

# === 0. Patch out/preload/index.cjs -> localized-preload.cjs (always from clean source) ===
preload_src = Path("out/preload/index.cjs")
preload_dst = Path("localized-preload.cjs")
pre = preload_src.read_text("utf8")

old_pre_t = 'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
new_pre_t = (
    'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
    'installMfg6x:"sp:toolbox:install-mfg6x",'
    'uninstallMfg6x:"sp:toolbox:uninstall-mfg6x",'
    'setRayTracing:"sp:toolbox:set-ray-tracing",'
    'setLowLatency:"sp:toolbox:set-low-latency",'
    'setFastBoot:"sp:toolbox:set-fast-boot",'
    'fastLaunch:"sp:toolbox:fast-launch",'
    'viManifest:"sp:toolbox:vi-manifest",'
    'viEnable:"sp:toolbox:vi-enable",'
    'viDisable:"sp:toolbox:vi-disable",'
    'viSetup:"sp:toolbox:vi-setup",'
    'viOpenApp:"sp:toolbox:vi-open-app",'
    'viConfigGet:"sp:toolbox:vi-config-get",'
    'viConfigSet:"sp:toolbox:vi-config-set",'
    'consolidateInGame:"sp:toolbox:consolidate-ingame",'
    'openWebUrl:"sp:toolbox:open-web-url",'
)
assert pre.count(old_pre_t) == 1, f"preload t anchor count: {pre.count(old_pre_t)}"
pre = pre.replace(old_pre_t, new_pre_t, 1)

old_pre_w = 'workshopOpen:(e,r)=>s("silver:workshop-open",e,r),'
new_pre_w_ws = (
    'workshopOpen:(e,r)=>s("silver:workshop-open",e,r),'
    'workshopTranslate:e=>s("silver:workshop-translate",e),'
    'workshopInstalled:()=>s("silver:workshop-installed"),'
    'workshopInstall:e=>s("silver:workshop-install",e),'
    'workshopAutoDownload:e=>s("silver:workshop-auto-download",e),'
    'workshopNexusKey:e=>s("silver:workshop-nexus-key",e),'
    'workshopHasNexusKey:()=>s("silver:workshop-has-nexus-key"),'
    'workshopToggle:e=>s("silver:workshop-toggle",e),'
    'workshopUninstall:e=>s("silver:workshop-uninstall",e),'
    'modSetPriority:e=>s("silver:mod-set-priority",e),'
    'extraModsList:()=>s("silver:extra-mods-list"),'
    'extraModsToggle:e=>s("silver:extra-mods-toggle",e),'
    'extraModsDelete:e=>s("silver:extra-mods-delete",e),'
    'extraModsImport:()=>s("silver:extra-mods-import"),'
    'everlightConfig:e=>s("silver:everlight-config",e),'
    'modQueueGet:()=>s("silver:mod-queue-get"),'
    'modQueueRemove:e=>s("silver:mod-queue-remove",e),'
    'modQueueFlush:()=>s("silver:mod-queue-flush"),'
    'modQueueApplyRestart:e=>s("silver:mod-queue-apply-restart",e),'
    'modConflicts:()=>s("silver:mod-conflicts"),'
    'onModQueueApplied:e=>u("silver:mod-queue-applied",e),'
)
assert pre.count(old_pre_w) == 1, f"preload workshopOpen anchor count: {pre.count(old_pre_w)}"
pre = pre.replace(old_pre_w, new_pre_w_ws, 1)

old_pre_w = 'setFreeCamDither:e=>s(a.setFreeCamDither,e),'
new_pre_w = (
    'setFreeCamDither:e=>s(a.setFreeCamDither,e),'
    'installMfg6x:()=>s(a.installMfg6x),'
    'uninstallMfg6x:()=>s(a.uninstallMfg6x),'
    'setRayTracing:e=>s(a.setRayTracing,e),'
    'setLowLatency:e=>s(a.setLowLatency,e),'
    'setFastBoot:e=>s(a.setFastBoot,e),'
    'fastLaunch:()=>s(a.fastLaunch),'
    'viManifest:()=>s(a.viManifest),'
    'viEnable:()=>s(a.viEnable),'
    'viDisable:()=>s(a.viDisable),'
    'viSetup:()=>s(a.viSetup),'
    'viOpenApp:()=>s(a.viOpenApp),'
    'viConfigGet:()=>s(a.viConfigGet),'
    'viConfigSet:e=>s(a.viConfigSet,e),'
    'consolidateInGame:()=>s(a.consolidateInGame),'
    'openWebUrl:e=>s(a.openWebUrl,e),'
)
assert pre.count(old_pre_w) == 1, f"preload w anchor count: {pre.count(old_pre_w)}"
pre = pre.replace(old_pre_w, new_pre_w, 1)

preload_dst.write_text(pre, "utf8")
print("Patched localized-preload.cjs (MFG 6x, Ray Tracing, Rust FastLaunch, Viet Hoa IPC)")

# === 1. Patch localized-index.cjs (Main process) ===
cjs_path = Path("localized-index.cjs")
cjs = cjs_path.read_text("utf8")

# 1a. Extend schema & zt defaults (v1.7.5)
old_ef = 'compatPanel:u.z.boolean()}).strict(),zt={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,'
new_ef = 'compatPanel:u.z.boolean(),mfgUnlock:u.z.boolean().optional(),mfgMultiplier:u.z.number().int().min(2).max(6).optional(),mfgDynamic:u.z.boolean().optional()}).strict(),zt={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,mfgUnlock:!1,mfgMultiplier:6,mfgDynamic:!0,'
if new_ef not in cjs:
    assert cjs.count(old_ef) == 1, f"Ef anchor count: {cjs.count(old_ef)}"
    cjs = cjs.replace(old_ef, new_ef, 1)

# 1b. Extend Kp(a) to read [RenoDX.MFGUnlock]
old_mp = 'const c=t("FGStats","Csv");return c!==void 0&&(e.csv=c==="1"),'
new_mp = 'const mu=t("RenoDX.MFGUnlock","Enabled");mu!==void 0&&(e.mfgUnlock=mu==="1");const mm=t("RenoDX.MFGUnlock","ForceMultiplier")??t("RenoDX.MFGUnlock","MaxCount");mm&&/^[2-6]$/.test(mm)&&(e.mfgMultiplier=Number(mm));const md=t("RenoDX.MFGUnlock","DynamicMFG");md!==void 0&&(e.mfgDynamic=md==="1");const c=t("FGStats","Csv");return c!==void 0&&(e.csv=c==="1"),'
if 'RenoDX.MFGUnlock","ForceMultiplier' not in cjs:
    assert cjs.count(old_mp) == 1, f"mp anchor count: {cjs.count(old_mp)}"
    cjs = cjs.replace(old_mp, new_mp, 1)

# 1c. Extend qp() to write [RenoDX.MFGUnlock] + restore sleek native DLSS5 NR panel by default (NRUiRenderer=1 when !compatPanel)
cjs = cjs.replace('NRUiRenderer:"0",', 'NRUiRenderer:e.compatPanel?"0":"1",', 1)
old_yp = 'h=Be(h,"OVERLAY",{Language:t==="en"?"en-US":"zh-CN"}),Xd(h)}'
new_yp = (
    'h=Be(h,"OVERLAY",{Language:t==="en"?"en-US":"zh-CN"}),'
    '(e.mfgUnlock!==void 0&&(/\\[RenoDX\\.MFGUnlock\\]/i.test(h)||e.mfgUnlock))&&('
    'h=Be(h,"RenoDX.MFGUnlock",{'
    'Enabled:Pc(!!e.mfgUnlock),'
    'ForceMultiplier:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'MaxCount:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'DynamicMaxMultiplier:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'DynamicMFG:Pc(e.mfgDynamic!==!1),'
    '...(je(h,"RenoDX.MFGUnlock","BlackwellFrameworkKernels")===void 0?{BlackwellFrameworkKernels:"1",TemporalFix:"1",BoundaryArtifactMitigationMode:"1",AdaptiveQualityProfile:"3",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2",DlssFrameGenerationPreset:"2",DynamicTargetFPS:"0",RuntimeSelectionMode:"1"}:{})'
    '})),'
    'Xd(h)}'
)
if 'RenoDX.MFGUnlock' not in cjs[cjs.index('function qp('):cjs.index('async function pi(')]:
    assert cjs.count(old_yp) == 1, f"yp anchor count: {cjs.count(old_yp)}"
    cjs = cjs.replace(old_yp, new_yp, 1)
else:
    cjs = cjs.replace('RuntimeSelectionMode:"0"}:{})', 'RuntimeSelectionMode:"1"}:{})', 1)

# 1d. Allowlist Silvernia Launcher repo, GameBanana Workshop, SilverPalaceTools & Wiki Viet Nam links in Fy, J.openLink & K.openLink (100% idempotent)
fy_start = 'const Fy={'
fy_end = '};'
assert fy_start in cjs, "Fy anchor not found"
i_fys = cjs.index(fy_start)
i_fye = cjs.index(fy_end, i_fys) + len(fy_end)
new_ry = 'const Fy={github:"https://github.com/Talya1412/silvernia-launcher",site:"https://modulus.top",workshop:"https://gamebanana.com/games/24145",mfg6x:"https://github.com/Talya1412/silvernia-launcher",viethoa:"https://silverpalacetools.com/vi/viet-hoa",sptools:"https://silverpalacetools.com/vi",wikivn:"https://silverpalacewikivietnam.com/",upstream:"https://github.com/modulus-dot/silverpalace-toolbox"};'
cjs = cjs[:i_fys] + new_ry + cjs[i_fye:]

j_open_start = 'L.ipcMain.handle(J.openLink,async(o,r)=>{const c=u.z.enum(['
j_open_end = ']).parse(r);await un(Fy[c],'
assert j_open_start in cjs and j_open_end in cjs, "J.openLink anchor not found"
i_jos = cjs.index(j_open_start) + len(j_open_start)
i_joe = cjs.index(j_open_end, i_jos)
cjs = cjs[:i_jos] + '"github","site","workshop","mfg6x","viethoa","sptools","wikivn","upstream"' + cjs[i_joe:]

ko_tail = ',s}const hv="AZP2"'
assert ko_tail in cjs, "K.openLink tail anchor not found"
i_koe = cjs.index(ko_tail)
i_kos = cjs.rindex('const o={github:"https://github.com/', 0, i_koe)
new_xopen = 'const o={github:"https://github.com/Talya1412/silvernia-launcher",site:"https://modulus.top",mfg6x:"https://github.com/Talya1412/silvernia-launcher",viethoa:"https://silverpalacetools.com/vi/viet-hoa",sptools:"https://silverpalacetools.com/vi",wikivn:"https://silverpalacewikivietnam.com/",upstream:"https://github.com/modulus-dot/silverpalace-toolbox"};return L.ipcMain.handle(K.openLink,async(r,c)=>{r.sender===e()?.webContents&&await un(o[u.z.enum(["github","site","mfg6x","viethoa","sptools","wikivn","upstream"]).parse(c)],e(),a.lang)})'
cjs = cjs[:i_kos] + new_xopen + cjs[i_koe:]

# 1e. Register channels in J and IPC handlers (idempotent via fixed anchors)
j_start = 'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
j_end = 'freeCamConfig:"sp:toolbox:freecam-config",'
assert j_start in cjs and j_end in cjs, "J start/end anchors not found"
i_js = cjs.index(j_start) + len(j_start)
i_je = cjs.index(j_end, i_js)
j_extra = (
    'installMfg6x:"sp:toolbox:install-mfg6x",'
    'uninstallMfg6x:"sp:toolbox:uninstall-mfg6x",'
    'setRayTracing:"sp:toolbox:set-ray-tracing",'
    'setLowLatency:"sp:toolbox:set-low-latency",'
    'setFastBoot:"sp:toolbox:set-fast-boot",'
    'fastLaunch:"sp:toolbox:fast-launch",'
    'viManifest:"sp:toolbox:vi-manifest",'
    'viEnable:"sp:toolbox:vi-enable",'
    'viDisable:"sp:toolbox:vi-disable",'
    'viSetup:"sp:toolbox:vi-setup",'
    'viOpenApp:"sp:toolbox:vi-open-app",'
    'viConfigGet:"sp:toolbox:vi-config-get",'
    'viConfigSet:"sp:toolbox:vi-config-set",'
    'consolidateInGame:"sp:toolbox:consolidate-ingame",'
    'openWebUrl:"sp:toolbox:open-web-url",'
)
cjs = cjs[:i_js] + j_extra + cjs[i_je:]

ipc_start = 't(J.setFreeCamDither,o=>a.core.setFreeCamDither(u.z.boolean().parse(o))),'
ipc_end = 't(J.freeCamConfig,()=>a.core.freeCamConfig()),'
assert ipc_start in cjs and ipc_end in cjs, "IPC start/end anchors not found"
i_is = cjs.index(ipc_start) + len(ipc_start)
i_ie = cjs.index(ipc_end, i_is)
ipc_extra = (
    't(J.installMfg6x,()=>a.core.installMfg6x()),'
    't(J.uninstallMfg6x,()=>a.core.uninstallMfg6x()),'
    't(J.setRayTracing,o=>a.core.setRayTracing(u.z.boolean().parse(o))),'
    't(J.setLowLatency,o=>a.core.setLowLatency(u.z.boolean().parse(o))),'
    't(J.setFastBoot,o=>a.core.setFastBoot(u.z.boolean().parse(o))),'
    't(J.fastLaunch,()=>a.core.fastLaunch()),'
    't(J.viManifest,()=>a.core.viManifest()),'
    't(J.viEnable,()=>a.core.viEnable()),'
    't(J.viDisable,()=>a.core.viDisable()),'
    't(J.viSetup,()=>a.core.viSetup()),'
    't(J.viOpenApp,()=>a.core.viOpenApp()),'
    't(J.viConfigGet,()=>a.core.viConfigGet()),'
    't(J.viConfigSet,o=>a.core.viConfigSet(o)),'
    't(J.consolidateInGame,()=>a.core.consolidateInGame()),'
    't(J.openWebUrl,async o=>{const u2=u.z.string().url().parse(o);const h=new URL(u2).hostname.toLowerCase();if(!/^https:$/i.test(new URL(u2).protocol)||!(h==="silverpalacetools.com"||h.endsWith(".silverpalacetools.com")||h==="silverpalacewikivietnam.com"||h.endsWith(".silverpalacewikivietnam.com")))throw new Error("Blocked external URL");await L.shell.openExternal(u2);return{ok:!0}}),'
)
cjs = cjs[:i_is] + ipc_extra + cjs[i_ie:]

# 1f-pre. Move modules dirs (ai for Azur + py() for Silver Palace) to persistent userData/modules so SFX cache updates never lose downloaded GPU/filter packs
old_ka = 'const ai=()=>l.join(l.dirname(L.app.getPath("exe")),"modules");'
new_ka = 'const ai=()=>l.join(L.app.getPath("userData"),"modules");'
if old_ka in cjs:
    cjs = cjs.replace(old_ka, new_ka, 1)

old_jg = 'function py(){return{toolboxDir:L.app.isPackaged?l.join(l.dirname(L.app.getPath("exe")),"silver"):tu(),...L.app.isPackaged?{modulesDir:l.join(l.dirname(L.app.getPath("exe")),"modules","silver")}:{},dataDir:l.join(L.app.getPath("userData"),"silver"),resourcesDir:l.join(L.app.isPackaged?process.resourcesPath:l.resolve(L.app.getAppPath(),"resources"),"silver")}}'
new_jg = 'function py(){return{toolboxDir:tu(),modulesDir:l.join(L.app.getPath("userData"),"modules","silver"),dataDir:l.join(L.app.getPath("userData"),"silver"),resourcesDir:l.join(L.app.isPackaged?process.resourcesPath:l.resolve(L.app.getAppPath(),"resources"),"silver")}}'
if new_jg not in cjs:
    assert cjs.count(old_jg) == 1, f"py anchor count: {cjs.count(old_jg)}"
    cjs = cjs.replace(old_jg, new_jg, 1)

# Auto-download missing GPU quality pack inside installLocked(), setFrameSource(), and selectGpuPack()
old_il = 'async installLocked(){await this.activeTier();'
new_il = 'async installLocked(){await this._ensureQualityPack();'
if old_il in cjs:
    cjs = cjs.replace(old_il, new_il, 1)

old_sfs = 'if(hi(e)&&await this.dlss5.status(s)!=="installed"){if(!await this.store.entries("dlss5"))'
new_sfs = 'if(hi(e)&&await this.dlss5.status(s)!=="installed"){await this._ensureQualityPack();if(!await this.store.entries("dlss5"))'
if old_sfs in cjs:
    cjs = cjs.replace(old_sfs, new_sfs, 1)

sgp_start = 'async selectGpuPack(e){'
sgp_end = 'async launch(){'
i_sgps = cjs.index(sgp_start)
i_sgpe = cjs.index(sgp_end, i_sgps)
new_sgp = (
    'async selectGpuPack(e){'
    'const t=this.game;'
    'if(t&&await wt(this.deps.processes).catch(()=>!0))throw new R("game-running","游戏正在运行，请退出后再切换显卡画质包。","Hãy đóng game Silver Palace trước khi đổi gói đồ họa GPU.");'
    'if(!(await this.tiers()).includes(e)){this.deps.log(U(`未检测到所选显卡画质包，正在自动下载（${Kn(e)}）…`,`Chưa có gói đồ họa đã chọn, đang tự động tải (${Kn(e)})…`));await this.downloadModule(Kn(e))}'
    'if(!(await this.tiers()).includes(e))throw new R("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải.",{needs:Kn(e)});'
    'const s=this.deps.config.value.gpuPack,k=!!t&&s===e&&!!(await this._mfgStatus(t.root,t.layout.binDir).catch(()=>({}))).mfgPatched;'
    'if(await this.deps.config.setGpuPack(e),t&&!k)try{await ze(t.layout.binDir,async()=>{await this.dlss5.status(t.layout.binDir)==="installed"&&await this.installLocked()},this.deps.processes)}catch(i){throw await this.deps.config.setGpuPack(s),i}'
    'return this.deps.log(U(`显卡画质包：${sl(e).zh}`,("Gói đồ họa "+String(sl(e).en)+""))),this.status()}'
)
cjs = cjs[:i_sgps] + new_sgp + cjs[i_sgpe:]

old_az_sgp = 'async selectGpuPack(e){if(!(await this.deps.modules.tiers()).includes(e))throw new v("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","The quality pack for that card is not here yet. Download it on the Updates page first.",{needs:tc(e)});'
new_az_sgp = 'async selectGpuPack(e){if(!(await this.deps.modules.tiers()).includes(e)){await this.downloadModule(tc(e))}if(!(await this.deps.modules.tiers()).includes(e))throw new v("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải.",{needs:tc(e)});'
if old_az_sgp in cjs:
    cjs = cjs.replace(old_az_sgp, new_az_sgp, 1)

# Localize fallback quality-pack error messages
cjs = cjs.replace(
    '"No quality pack yet. Download the one for this card on the Updates page first."',
    '"Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải gói đồ họa."'
)
cjs = cjs.replace(
    '"ReShade DLSS5 needs the quality pack for this card. Download it on the Updates page first."',
    '"ReShade DLSS5 cần gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải."'
)
cjs = cjs.replace(
    '"The quality pack for that card is not here yet. Download it on the Updates page first."',
    '"Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải."'
)

# 1f. Extend status() defaults & return object
st_def_re = re.compile(r'dlss5Engine:s\.engine,dlss5MaxMultiplier:s\.maxMultiplier[^}]*\};')
new_st_def = (
    'dlss5Engine:s.engine,dlss5MaxMultiplier:s.maxMultiplier,'
    'mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,lowLatency:!1,fastBoot:!1,'
    'fastLaunchBundled:!1,viInstalled:!1,viHasCache:!1,viHasApp:!1,viVersion:"",unifiedOverlay:!1};'
)
assert st_def_re.search(cjs), "status def anchor not found"
cjs = st_def_re.sub(new_st_def, cjs, count=1)

st_body_start = 'const{root:r,layout:c}=this.game,d=await wt(this.deps.processes??oi).catch(()=>!0),h=await this.dlss5.status(c.binDir).catch(()=>"broken"),f=await Ms(c.binDir).catch(()=>zt)'
st_body_end = ';return{...o,'
assert st_body_start in cjs and st_body_end in cjs, "status body anchors not found"
i_bs = cjs.index(st_body_start) + len(st_body_start)
i_be = cjs.index(st_body_end, i_bs)
st_body_extra = ',_mi=await this._mfgStatus(r,c.binDir).catch(()=>({mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,lowLatency:!1,fastBoot:!1,fastLaunchBundled:!1,viInstalled:!1,viHasCache:!1,viHasApp:!1,viVersion:"",unifiedOverlay:!1}))'
cjs = cjs[:i_bs] + st_body_extra + cjs[i_be:]

old_outdated = 'outdated:n.dlss5&&h==="installed"?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
new_outdated = 'outdated:n.dlss5&&h==="installed"&&!_mi.mfgPatched?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
if '!_mi.mfgPatched?' not in cjs:
    assert cjs.count(old_outdated) == 1, f"outdated anchor count: {cjs.count(old_outdated)}"
    cjs = cjs.replace(old_outdated, new_outdated, 1)

if ',..._mi,' not in cjs:
    old_st_ret_orig = 'freeCamDither:await _h(r).catch(()=>!1),'
    assert cjs.count(old_st_ret_orig) == 1
    cjs = cjs.replace(old_st_ret_orig, 'freeCamDither:await _h(r).catch(()=>!1),..._mi,', 1)

# 1g. Inject core methods backed by native Rust sp-helper.exe (100% idempotent replacement, v1.7.5 symbols)
mfg_methods = f'''async _ensureQualityPack(){{if(await this.activeTier())return this.tier;const e=(await this.deps.gpu().catch(()=>({{}}))).tier||"rtx2040",t=Kn(e);return this.deps.log(U(`未检测到本机画质包，正在自动下载（${{t}}）…`,`Chưa có gói đồ họa cho GPU này, đang tự động tải (${{t}})…`)),await this.downloadModule(t),this.activeTier()}}async _mfgSha256(e){{const t=await p.readFile(e);return Q.createHash("sha256").update(t).digest("hex")}}async _mfgWalk(e,t=""){{const s=await p.readdir(e,{{withFileTypes:!0}}),i=[];for(const n of s){{const o=t?`${{t}}/${{n.name}}`:n.name,r=l.join(e,n.name);n.isDirectory()?i.push(...await this._mfgWalk(r,o)):n.isFile()&&i.push(o)}}return i}}_helperExe(){{return this.deps.resourcesDir?l.join(this.deps.resourcesDir,"bin","sp-helper.exe"):""}}async _runHelper(e){{const t=this._helperExe();if(!t||!await F(t).catch(()=>!1))throw new R("missing-payload","未找到内置 Rust 核心助手（sp-helper.exe）。","Bundled Rust helper (sp-helper.exe) was not found.");try{{const{{stdout:s}}=await gp(t,e,{{windowsHide:!0,maxBuffer:4*1024*1024}});return String(s??"").trim()}}catch(s){{const i=String(s?.stderr||s?.message||s).trim();throw new R("helper-error",i||"Rust 助手执行失败。",i||"Rust helper execution failed.")}}}}async _mfgStatus(e,t){{const s=l.join(t,"renodx-mfgunlock.addon64"),i=l.join(t,"dlss5-nr.addon64"),n=await F(s).catch(()=>!1),o=!!this.deps.resourcesDir&&await F(l.join(this.deps.resourcesDir,"mfg6x","SilverPalace","Binaries","Win64","renodx-mfgunlock.addon64")).catch(()=>!1),r=await F(l.join(e,"_Backups","latest-mfg6x-backup.txt")).catch(()=>!1);let c=!1;if(n){{const g=await this._mfgSha256(s).catch(()=>"");if(g==="{PATCHED_MFG_SHA256}"){{if(await F(i).catch(()=>!1)){{const k=await this._mfgSha256(i).catch(()=>"");c=k==="{PATCHED_NR_SHA256}"}}else c=!0}}}}let d=null;const m=l.join(e,"SilverPalace","Saved","Config","WindowsClient","GameUserSettings.ini");if(await F(m).catch(()=>!1)){{const g=await p.readFile(m,"utf8").catch(()=>"");d=/^r\\.RayTracing\\.EnableinGame\\s*=\\s*True\\b/im.test(g)||/^sg\\.RayTracingQuality\\s*=\\s*[1-9]/im.test(g)}}let ll=!1,fb=!1;const ri=l.join(t,"ReShade.ini"),ei2=l.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini");let g1="",g2="";if(await F(ri).catch(()=>!1))g1=await p.readFile(ri,"utf8").catch(()=>"");if(await F(ei2).catch(()=>!1))g2=await p.readFile(ei2,"utf8").catch(()=>"");if(g1&&g2){{ll=je(g1,"RenoDX.MFGUnlock","ReflexModeOverride")==="3"&&je(g1,"RenoDX.MFGUnlock","ReflexVrrHeadroomEnabled")==="1"&&je(g1,"RenoDX.DLSS5","NRVramBuffering")==="2"&&/^r\\.D3D12\\.MaxFrameLatency\\s*=\\s*1\\b/im.test(g2)&&/^r\\.OneFrameThreadLag\\s*=\\s*0\\b/im.test(g2)}}if(g2){{fb=/^r\\.ShaderPipelineCache\\.StartupMode\\s*=\\s*3\\b/im.test(g2)&&/^s\\.AsyncLoadingThreadEnabled\\s*=\\s*1\\b/im.test(g2)}}const h=this._helperExe(),flb=!!h&&await F(h).catch(()=>!1),v=await F(l.join(t,"pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)&&await F(l.join(t,"xinput1_4.dll")).catch(()=>!1),la=process.env.LOCALAPPDATA||"",vc=!!la&&(await F(l.join(la,"SilverPalaceViTools","mod_build","SilverPalace","Binaries","Win64","pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)||await F(l.join(la,"SilverPalaceManager","vimod_stash","pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)),va=!!la&&await F(l.join(la,"Programs","SilverPalaceTools Viet Hoa","silverpalace-vi-tools.exe")).catch(()=>!1);let vv="";if(la){{try{{const g=JSON.parse(await p.readFile(l.join(la,"SilverPalaceViTools","config.json"),"utf8"));vv=String(g?.update?.translation_version||"")}}catch{{}}}}const noJunk=!await F(l.join(t,"silvernia-hub.addon64")).catch(()=>!1)&&!await F(l.join(t,"fg-stats.addon64")).catch(()=>!1)&&!await F(l.join(t,"sp-filters.addon64")).catch(()=>!1);const nrNative=!g1||je(g1,"RenoDX.DLSS5","NRUiRenderer")!=="0";let mfgNative=!0;const mfgIniP=l.join(t,"MFGAdaUnlock.ini");if(await F(mfgIniP).catch(()=>!1)){{const mt=await p.readFile(mfgIniP,"utf8").catch(()=>"");mfgNative=/^Window\\s*=\\s*1\\b/im.test(mt)&&!/^PerfOverlay\\s*=\\s*1\\b/im.test(mt)}}return{{mfgAddon:n,mfgPatched:c,mfgBundled:o,mfgHasBackup:r,rayTracing:d,lowLatency:ll,fastBoot:fb,fastLaunchBundled:flb,viInstalled:v,viHasCache:vc,viHasApp:va,viVersion:vv,unifiedOverlay:noJunk&&nrNative&&mfgNative}}}}async _consolidateInGameOverlays(e){{if(!e)return;for(const junk of["silvernia-hub.addon64","sp-filters.addon64","fg-stats.addon64","ReShade2.ini"]){{const jp=l.join(e,junk);await F(jp).catch(()=>!1)&&await p.rm(jp,{{force:!0}}).catch(()=>{{}})}}const mfgIni=l.join(e,"MFGAdaUnlock.ini");if(await F(mfgIni).catch(()=>!1)){{const orig=await Ge(mfgIni).catch(()=>"");let mt=orig;mt=Be(mt,"Panel",{{Window:"1"}}),mt=Be(mt,"Overlay",{{PerfOverlay:"0"}});const out=Xd(mt);out!==orig&&await we(mfgIni,out).catch(()=>{{}})}}const rsIni=l.join(e,"ReShade.ini");if(await F(rsIni).catch(()=>!1)){{const orig=await Ge(rsIni).catch(()=>"");let rt=orig;je(rt,"RenoDX.DLSS5","NRUiRenderer")==="0"&&(rt=Be(rt,"RenoDX.DLSS5",{{NRUiRenderer:"1"}})),je(rt,"FGStats","Show")!=="0"&&(rt=Be(rt,"FGStats",{{Show:"0"}})),je(rt,"OVERLAY","ShowFPS")===void 0&&(rt=Be(rt,"OVERLAY",{{ShowFPS:"1",FPSPosition:"1"}}));const out=Xd(rt);out!==orig&&await we(rsIni,out).catch(()=>{{}})}}const metaP=l.join(e,"sp-dlss5-install.json");if(await F(metaP).catch(()=>!1)){{try{{const m=JSON.parse(await p.readFile(metaP,"utf8"));if(Array.isArray(m.files)){{const filtered=m.files.filter(f=>!["fg-stats.addon64","silvernia-hub.addon64"].includes(String(f?.name||"").toLowerCase()));filtered.length!==m.files.length&&(m.files=filtered,await p.writeFile(metaP,JSON.stringify(m,null,4)+"\\n","utf8"))}}}}catch{{}}}}}}async consolidateInGame(){{const e=this.requireGame();if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.","Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.");return await this._consolidateInGameOverlays(e.layout.binDir),this.deps.log(U("Đã khôi phục 2 giao diện gốc đẹp (Home = DLSS5 NR, Alt+Home = MFG 6×) và dọn sạch addon thừa.","Đã khôi phục 2 giao diện gốc đẹp & hoạt động live (Home = DLSS5 NR, Alt+Home = MFG 6×), giữ 1 thanh FPS và dọn sạch Silvernia Hub cũ, FGStats & addon thừa.")),this.status()}}async _applyFastBootFile(e,s){{const n=l.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini");if(await F(n).catch(()=>!1)||s){{await p.mkdir(l.dirname(n),{{recursive:!0}});let o=await F(n).catch(()=>!1)?await p.readFile(n,"utf8"):"[/Script/Engine.RendererSettings]\\r\\n";if(s){{o=Be(o,"/Script/Engine.RendererSettings",{{"r.ShaderPipelineCache.StartupMode":"3","r.ShaderPipelineCache.BatchTime":"8.0","r.ShaderPipelineCache.BackgroundBatchTime":"2.0","r.CreateShadersOnLoad":"0","gc.TimeBetweenPurgingPendingKillObjects":"60"}});o=Be(o,"/Script/Engine.StreamingSettings",{{"s.AsyncLoadingThreadEnabled":"1","s.LevelStreamingActorsUpdateTimeLimit":"10.0","s.LevelStreamingComponentsRegistrationGranularity":"20"}})}}else{{o=o.split(/\\r?\\n/).filter(r=>!/^(?:r\\.ShaderPipelineCache\\.(?:StartupMode|BatchTime|BackgroundBatchTime)|r\\.CreateShadersOnLoad|gc\\.TimeBetweenPurgingPendingKillObjects|s\\.AsyncLoadingThreadEnabled|s\\.LevelStreamingActorsUpdateTimeLimit|s\\.LevelStreamingComponentsRegistrationGranularity)\\s*=/i.test(r.trim())).join("\\r\\n")}}await p.writeFile(n,Xd(o),"utf8")}}}}async setFastBoot(e){{const t=this.requireGame();if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.","Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.");return await this._applyFastBootFile(t.root,!!e),this.deps.log(e?U("Đã bật tăng tốc nạp game UE5 (FastBoot: async loading thread + background PSO cache).","Đã bật tăng tốc nạp game UE5 (FastBoot: AsyncLoadingThread + PSO StartupMode=3 + tăng tốc streaming)."):U("Đã tắt tăng tốc nạp UE5 (khôi phục Engine.ini mặc định).","Đã tắt tăng tốc nạp UE5 (gỡ các khóa FastBoot khỏi Engine.ini).")),this.status()}}async _applyLowLatencyFiles(e,t,s){{const i=l.join(t,"ReShade.ini");if(await F(i).catch(()=>!1)){{let n=await Ge(i);if(s){{n=Be(n,"RenoDX.DLSS5",{{NRPasses:"1",NRFollowInputRes:"0",NRResolutionScale:"0.50",NRVramBuffering:"2",NROpticalFlowLevel:"0",NROpticalFlowGrid:"0",NROpticalFlowHalf:"1"}});const curT=je(n,"RenoDX.MFGUnlock","DynamicTargetFPS");n=Be(n,"RenoDX.MFGUnlock",{{ReflexModeOverride:"3",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"1",ReflexVrrHeadroomBasisPoints:"300",...(curT&&curT!=="0"?{{}}:{{DynamicTargetFPS:"0"}})}})}}else{{n=Be(n,"RenoDX.DLSS5",{{NRVramBuffering:"0",NROpticalFlowLevel:"1",NROpticalFlowGrid:"1",NROpticalFlowHalf:"0"}}),n=Be(n,"RenoDX.MFGUnlock",{{ReflexModeOverride:"0",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"0"}})}}await we(i,Xd(n))}}const n=l.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini");if(await F(n).catch(()=>!1)||s){{await p.mkdir(l.dirname(n),{{recursive:!0}});let o=await F(n).catch(()=>!1)?await p.readFile(n,"utf8"):"[/Script/Engine.RendererSettings]\\r\\n";if(s){{o=Be(o,"/Script/Engine.RendererSettings",{{"r.Streamline.Reflex.Enable":"1","r.Streamline.Reflex.Mode":"3","r.D3D12.MaxFrameLatency":"1","r.D3D12.AllowTearing":"1","r.VSync":"0","r.OneFrameThreadLag":"0","r.GTSyncType":"1","r.Streaming.LimitPoolSizeToVRAM":"1","r.Streaming.PoolSize":"2400","r.MotionBlurQuality":"0","r.SceneColorFringeQuality":"0"}})}}else{{o=o.split(/\\r?\\n/).filter(r=>!/^r\\.(?:Streamline\\.Reflex\\.(?:Enable|Mode)|D3D12\\.(?:MaxFrameLatency|AllowTearing)|VSync|OneFrameThreadLag|GTSyncType|Streaming\\.(?:LimitPoolSizeToVRAM|PoolSize)|MotionBlurQuality|SceneColorFringeQuality)\\s*=/i.test(r.trim())).join("\\r\\n")}}await p.writeFile(n,Xd(o),"utf8")}}}}async setLowLatency(e){{const t=this.requireGame();if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再切换低延迟优化。","Hãy đóng game Silver Palace trước khi đổi chế độ giảm độ trễ.");return await this._applyLowLatencyFiles(t.root,t.layout.binDir,!!e),this.deps.log(e?U("已开启低延迟优化（Reflex On+Boost、DXGI Waitable MaxFrameLatency=1、VRR Headroom、UE5 低延迟 CVar、DLSS5 NR 1 Pass 0.55×）。","Đã bật chế độ Giảm độ trễ tối đa (Reflex On+Boost, DXGI Waitable MaxFrameLatency=1, VRR Headroom, UE5 low-latency CVars & DLSS5 NR 1 pass 0.55×)."):U("已恢复默认延迟/同步设置。","Đã tắt chế độ giảm độ trễ tùy chỉnh và khôi phục mặc định.")),this.status()}}async installMfg6x(){{const e=this.requireGame();if(!this.deps.resourcesDir)throw new R("missing-payload","缺少内置资源目录，无法安装 MFG 6×。","Bundled resources folder is unavailable.");const t=l.join(this.deps.resourcesDir,"mfg6x");if(!await ie(t).catch(()=>!1))throw new R("missing-payload","未找到内置 MFG 6× 组件包（resources\\\\silver\\\\mfg6x）。","Bundled MFG 6x payload was not found in resources\\\\silver\\\\mfg6x.");if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再安装 MFG 6×。","Hãy đóng game Silver Palace trước khi cài MFG 6×.");const s=e.root,i=e.layout.binDir;if(await this.dlss5.status(i).catch(()=>"none")!=="installed"){{await this.install()}}const n=await F(l.join(i,"nvngx_dlssnr.dll")).catch(()=>!1)||await F(l.join(i,"dlss5-nr.addon64")).catch(()=>!1),o=(await this._mfgWalk(t)).filter(v=>n||!v.toLowerCase().endsWith("dlss5-nr.addon64")),r=new Date().toISOString().replace(/[-:T]/g,"").slice(0,14),c=l.join(s,"_Backups"),d=l.join(c,`Before-MFG6x-${{r}}`),h=[],ad=[];await p.mkdir(d,{{recursive:!0}});for(const v of o){{const g=l.join(s,...v.split("/"));if(await F(g).catch(()=>!1)){{const k=l.join(d,...v.split("/"));await p.mkdir(l.dirname(k),{{recursive:!0}}),await p.copyFile(g,k),h.push(v)}}else ad.push(v)}}for(const v of["SilverPalace/Binaries/Win64/ReShade.ini","SilverPalace/Binaries/Win64/sp-dlss5-install.json","SilverPalace/Saved/Config/WindowsClient/Engine.ini"]){{const g=l.join(s,...v.split("/"));if(await F(g).catch(()=>!1)){{const k=l.join(d,...v.split("/"));await p.mkdir(l.dirname(k),{{recursive:!0}}),await p.copyFile(g,k),h.push(v)}}}}await p.writeFile(l.join(d,"backup-manifest.json"),JSON.stringify({{timestamp:r,gameDir:s,backedUp:h,addedFiles:ad}},null,2),"utf8"),await p.writeFile(l.join(c,"latest-mfg6x-backup.txt"),d,"utf8");for(const v of o){{const g=l.join(t,...v.split("/")),k=l.join(s,...v.split("/"));await p.mkdir(l.dirname(k),{{recursive:!0}}),await p.copyFile(g,k)}}const m=l.join(i,"ReShade.ini");let x=await F(m).catch(()=>!1)?await Ge(m):"";const prevTgt=je(x,"RenoDX.MFGUnlock","DynamicTargetFPS");x=Be(x,"RenoDX.DLSS5",{{NeuralUplift:"1",NRFrameGen:"0",NRHookPoint:"0",NRPasses:"1",NRFollowInputRes:"0",NRResolutionScale:"0.50",NRStyle:"1",NRIntensity:"1",NRVramBuffering:"2",NROpticalFlowLevel:"0",NROpticalFlowGrid:"0",NROpticalFlowHalf:"1",NRUiRenderer:"1"}}),x=Be(x,"RenoDX.MFGUnlock",{{Enabled:"1",ForceMultiplier:"6",MaxCount:"6",DynamicMaxMultiplier:"6",DynamicMFG:"1",DynamicTargetFPS:prevTgt&&prevTgt!=="0"?prevTgt:"0",RuntimeSelectionMode:"1",BlackwellFrameworkKernels:"1",TemporalFix:"1",AdaptiveQualityProfile:"3",BoundaryArtifactMitigationMode:"1",DlssFrameGenerationPreset:"2",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2",ReflexModeOverride:"3",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"1",ReflexVrrHeadroomBasisPoints:"300"}}),await we(m,Xd(x)),await this._applyLowLatencyFiles(s,i,!0),await this._consolidateInGameOverlays(i);const y=l.join(i,"sp-dlss5-install.json");if(await F(y).catch(()=>!1)){{try{{const v=JSON.parse(await p.readFile(y,"utf8"));if(Array.isArray(v.files)){{const g=l.join(s,"Engine","Plugins","SilverPalace","StreamlineCore","Binaries","ThirdParty","Win64");let k=!1;for(const S of v.files){{const b=S.scope==="game"?l.join(i,S.name):S.scope==="streamline"?l.join(g,S.name):null;if(b&&await F(b).catch(()=>!1)){{const w=await this._mfgSha256(b);S.sha256!==w&&(S.sha256=w,k=!0)}}}}k&&await p.writeFile(y,JSON.stringify(v,null,4)+"\\n","utf8")}}}}catch{{}}}}return this.deps.log(U("已安装 MFG 6× + DLSS 5 NR 显存解锁与低延迟优化（Streamline 2.14.16 / DLSS 310.9.16），原文件已备份至 _Backups。","Đã cài MFG 6× + bỏ giới hạn VRAM + tối ưu giảm độ trễ (Streamline 2.14.16 / DLSS 310.9.16). Tệp gốc đã được sao lưu trong _Backups.")),this.status()}}async uninstallMfg6x(){{const e=this.requireGame();if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再卸载 MFG 6×。","Hãy đóng game Silver Palace trước khi gỡ MFG 6×.");const t=e.root,s=e.layout.binDir,i=l.join(t,"_Backups"),n=l.join(i,"latest-mfg6x-backup.txt");let o="";if(await F(n).catch(()=>!1))o=(await p.readFile(n,"utf8")).trim();if(!o||!await ie(o).catch(()=>!1)){{const d=await p.readdir(i,{{withFileTypes:!0}}).catch(()=>[]),h=d.filter(x=>x.isDirectory()&&x.name.startsWith("Before-MFG6x-")).map(x=>x.name).sort().reverse()[0];h&&(o=l.join(i,h))}}const r=o?l.join(o,"backup-manifest.json"):"";if(r&&await F(r).catch(()=>!1)){{const d=JSON.parse(await p.readFile(r,"utf8"));for(const h of d.backedUp??[]){{const src=l.join(o,...h.split("/")),m=l.join(t,...h.split("/"));await F(src).catch(()=>!1)&&(await p.mkdir(l.dirname(m),{{recursive:!0}}),await p.copyFile(src,m))}}for(const h of d.addedFiles??[]){{const dst=l.join(t,...h.split("/"));await p.rm(dst,{{force:!0}}).catch(()=>{{}})}}await p.rm(n,{{force:!0}}).catch(()=>{{}})}}else{{await p.rm(l.join(s,"renodx-mfgunlock.addon64"),{{force:!0}}).catch(()=>{{}}),await p.rm(l.join(s,"MFGAdaUnlock.ini"),{{force:!0}}).catch(()=>{{}});const d=l.join(s,"ReShade.ini");if(await F(d).catch(()=>!1)){{const h=Be(await Ge(d),"RenoDX.MFGUnlock",{{Enabled:"0"}});await we(d,Xd(h))}}}}return this.deps.log(U("已卸载 MFG 6× 并恢复原文件备份。","Đã gỡ MFG 6× và khôi phục tệp gốc từ bản sao lưu.")),this.status()}}async setRayTracing(e){{const t=this.requireGame();if(await wt(this.deps.processes??oi).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再修改光线追踪设置。","Hãy đóng game Silver Palace trước khi đổi cài đặt Ray Tracing.");const s=l.join(t.root,"SilverPalace","Saved"),i=l.join(s,"Config","WindowsClient","GameUserSettings.ini"),n=l.join(s,"LocalCache","GraphicsQuality.json");if(!await F(i).catch(()=>!1))throw new R("not-found","未找到 GameUserSettings.ini，请先启动一次游戏生成配置文件。","Không tìm thấy GameUserSettings.ini. Hãy mở game ít nhất một lần trước.");let o=await p.readFile(i,"utf8");o=/^sg\\.RayTracingQuality=\\d+/m.test(o)?o.replace(/^sg\\.RayTracingQuality=\\d+/m,`sg.RayTracingQuality=${{e?3:0}}`):o.replace(/^\\[ScalabilityGroups\\]\\r?\\n/m,`$&sg.RayTracingQuality=${{e?3:0}}\\r\\n`),o=/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im.test(o)?o.replace(/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im,`r.RayTracing.EnableinGame=${{e?"True":"False"}}`):`${{o.trimEnd()}}\\r\\n\\r\\n[RayTracing]\\r\\nr.RayTracing.EnableinGame=${{e?"True":"False"}}\\r\\n`,await p.writeFile(i,o,"utf8");if(await F(n).catch(()=>!1)){{let r=await p.readFile(n,"utf8");r=r.replace(/("RayTracingEnabled"\\s*:\\s*)(?:true|false)\\b/i,`$1${{e?"true":"false"}}`),await p.writeFile(n,r,"utf8")}}return this.deps.log(e?U("已开启游戏内光线追踪（Ray Tracing）。","Đã bật Ray Tracing trong cấu hình game."):U("已关闭游戏内光线追踪（推荐 8 GB 显存关闭以获得更高基础帧率）。","Đã tắt Ray Tracing trong cấu hình game (khuyến nghị trên GPU 8 GB để tăng FPS nền).")),this.status()}}async fastLaunch(){{const e=this.requireGame();if(await wt(this.deps.processes))throw new R("game-running","游戏已经在运行。","The game is already running.");const t=ua(e),s=await this.resolveLauncher(e);if(this.game!==e)throw new R("invalid-path","游戏已切换，请重新启动。","Game selection changed. Please try again.");if(t)return this.launch();if(!s)throw new R("invalid-path","未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。","On Home, choose the official Launcher.exe for this installation.");const i=this.deps.config.frameSource(e.root),n=e.layout.binDir,o=await this.dlss5.status(n)==="installed";if(hi(i)&&o){{if(!await F(l.join(n,"ReShade.ini")).catch(()=>!1)){{try{{await this.activeTier(),await pi(n,await Ms(n),this.lang,this.profile)}}catch(c){{this.deps.log(U(`启动前写入设置失败：${{c.message}}`,"Không lưu được thiết lập trước khi mở trò chơi. "+String(c.message)))}}}}if(!this.deps.config.memo(e.root).signatureRestored){{await this.applyReShadeSignature(!1).catch(c=>this.deps.log(c instanceof R?c.text:U(String(c),String(c))))}}}}await Promise.all([this._consolidateInGameOverlays(n).catch(()=>{{}}),this.checkModLoader(e.root).catch(()=>{{}})]);const r=this._helperExe();if(!r||!await F(r).catch(()=>!1))return this.launch();const d=ue.spawn(r,["fast-launch","--game-dir",e.root,"--launcher",s.exe],{{detached:!0,stdio:"ignore",windowsHide:!0}});d.unref(),this.deps.log(U(`已通过原生 Rust 快速直进游戏（FastLaunch v2）：${{s.exe}}`,`Đang vào game siêu nhanh (Rust FastLaunch v2 + Ghost Watchdog): ${{s.exe}}`));const h=ni((await Ms(n)).panelKey);return{{panelKey:hi(i)&&o?Qi(h):"",fastLaunch:!0}}}}async viManifest(){{const e=await this._runHelper(["vi-manifest"]);return JSON.parse(e)}}async viEnable(){{const e=this.requireGame(),t=await this._runHelper(["vi-enable","--game-dir",e.root]);return this.deps.log(U(`越南语汉化：${{t}}`,`Việt hóa game: ${{t}}`)),this.status()}}async viDisable(){{const e=this.requireGame(),t=await this._runHelper(["vi-disable","--game-dir",e.root]);return this.deps.log(U(`已关闭越南语汉化：${{t}}`,`Đã tắt Việt hóa game: ${{t}}`)),this.status()}}async viSetup(){{const e=await this._runHelper(["vi-setup"]);return this.deps.log(U(`已启动 SilverPalaceTools 越南语安装程序：${{e}}`,`Đã tải và mở bộ cài SilverPalaceTools Việt hóa: ${{e}}`)),this.status()}}async viOpenApp(){{const e=await this._runHelper(["vi-open-app"]);return this.deps.log(U(`已打开 SilverPalaceTools：${{e}}`,`Đã mở ứng dụng SilverPalaceTools Việt hóa.`)),{{ok:!0}}}}async viConfigGet(){{const e=this.game?.root,args=["vi-config-get",...e?["--game-dir",e]:[]],s=await this._runHelper(args);return JSON.parse(s)}}async viConfigSet(e){{const t=this.requireGame(),o=e&&typeof e==="object"?e:{{}};const args=["vi-config-set","--game-dir",t.root,"--uid-hide",o.uidHide?"1":"0","--uid-replace",o.uidReplace?"1":"0","--uid-text",String(o.uidText??""),"--font-kind",String(o.fontKind||"stock"),"--font-id",String(o.fontId||"be-vietnam-pro"),"--font-path",String(o.fontPath??""),"--font-size",String(Number(o.fontSizePct)||100)];const msg=await this._runHelper(args);return this.deps.log(U(msg,msg)),{{ok:!0,message:msg,status:await this.status(),config:await this.viConfigGet().catch(()=>null)}}}}'''

method_anchor = 'async setFreeCamDither(e){'
if 'async _ensureQualityPack(){' in cjs:
    start = cjs.index('async _ensureQualityPack(){')
    end = cjs.index(method_anchor, start)
    cjs = cjs[:start] + mfg_methods + cjs[end:]
elif 'async _mfgSha256(e){' in cjs:
    start = cjs.index('async _mfgSha256(e){')
    end = cjs.index(method_anchor, start)
    cjs = cjs[:start] + mfg_methods + cjs[end:]
else:
    assert cjs.count(method_anchor) == 1
    cjs = cjs.replace(method_anchor, mfg_methods + method_anchor, 1)

# 1h. Multi-Source Workshop (Modulus + GameBanana + Nexus Mods) + Auto-Translate + Auto-Update + Priority + Extra Mods (v1.7.5 symbols)
ws_start_anchor = 's=new Ty(l.resolve(L.app.getPath("userData"),"silver-workshop-cache.json"));'
ws_end_anchor = 'let n;t(J.pickModLibrary,'
assert ws_start_anchor in cjs and ws_end_anchor in cjs, "Workshop IPC anchors not found"
i_wss = cjs.index(ws_start_anchor) + len(ws_start_anchor)
i_wse = cjs.index(ws_end_anchor, i_wss)
ws_ipc_block = (
    'const _wsViFile=l.resolve(L.app.getPath("userData"),"silver-workshop-vi-cache.json"),'
    '_wsInstFile=l.resolve(L.app.getPath("userData"),"silver-workshop-installed.json"),'
    '_wsExtraFile=l.resolve(L.app.getPath("userData"),"silver-workshop-extra-cache.json"),'
    '_wsNexusKeyFile=l.resolve(L.app.getPath("userData"),"nexus-api-key.txt"),'
    '_wsResDir=()=>l.resolve(L.app.isPackaged?process.resourcesPath:l.resolve(L.app.getAppPath(),"resources"),"silver"),'
    '_wsHelper=()=>l.join(_wsResDir(),"bin","sp-helper.exe"),'
    '_wsGbUrl=m=>{if(m?.gbModUrl)return m.gbModUrl;const txt=[m?.description,m?.descriptionEn].filter(Boolean).join(" "),mm=/https?:\\/\\/gamebanana\\.com\\/mods\\/\\d+/i.exec(txt);return mm?mm[0]:null},'
    '_wsGbId=m=>{if(m?.gbModId)return Number(m.gbModId);const uu=_wsGbUrl(m),mm=uu&&/\\/mods\\/(\\d+)/i.exec(uu);return mm?Number(mm[1]):0},'
    '_wsReadJson=async(fp,def)=>{try{return JSON.parse(await p.readFile(fp,"utf8"))}catch{return def}},'
    '_wsWriteJson=async(fp,val)=>{await p.mkdir(l.dirname(fp),{recursive:!0});const tmp=fp+".tmp";await p.writeFile(tmp,JSON.stringify(val,null,2),"utf8"),await p.rename(tmp,fp)},'
    '_wsGetNexusKey=async()=>{try{return(await p.readFile(_wsNexusKeyFile,"utf8")).trim()}catch{return""}},'
    '_wsSig=m=>`${m?.updatedAt??""}|${m?.name??""}|${m?.nameEn??""}`;'
    'let _wsExtraAt=0,_wsMergedItems=[];'
    'const _wsFetchExtra=async(force=!1)=>{if(!force&&Date.now()-_wsExtraAt<6e4){const cached=await _wsReadJson(_wsExtraFile,null);if(cached)return cached}const hp=_wsHelper();if(!await F(hp).catch(()=>!1))return _wsReadJson(_wsExtraFile,{gamebanana:[],nexus:[]});try{const{stdout}=await gp(hp,["ws-fetch-extra","--cache",_wsExtraFile],{windowsHide:!0,maxBuffer:16*1024*1024,timeout:45e3});_wsExtraAt=Date.now();return JSON.parse(String(stdout||"{}"))}catch{return _wsReadJson(_wsExtraFile,{gamebanana:[],nexus:[]})}},'
    '_wsMergeAndOverlay=async(snap,extra)=>{const modItems=Array.isArray(snap?.items)?snap.items:[],modGbIds=new Set(),gbById=new Map();for(const gm of(Array.isArray(extra?.gamebanana)?extra.gamebanana:[])){const gid=Number(gm.gbModId||0);gid&&gbById.set(gid,gm)}const modTagged=modItems.map(m=>{const gb=_wsGbUrl(m),gid=_wsGbId(m);gid&&modGbIds.add(gid);const gm=gid?gbById.get(gid):null;const fresher=!!(gm&&gm.updatedAt&&(!m.updatedAt||String(gm.updatedAt)>String(m.updatedAt)));return{...m,catalogSource:"modulus",...gb?{gbModUrl:gb}:{},...fresher?{updatedAt:gm.updatedAt,...gm.version?{version:gm.version}:{}}:{}}});const gbItems=(Array.isArray(extra?.gamebanana)?extra.gamebanana:[]).map(m=>{const gid=Number(m.gbModId||0),dup=!!(gid&&modGbIds.has(gid));return{...m,catalogSource:"gamebanana",tags:(m.tags||[]).map((tg,idx)=>({id:tg.id??`gb-${m.id}-${idx}`,...tg})),...dup?{dupOfModulus:!0}:{}}});const nxItems=(Array.isArray(extra?.nexus)?extra.nexus:[]).map(m=>({...m,catalogSource:"nexus",tags:(m.tags||[]).map((tg,idx)=>({id:tg.id??`nx-${m.id}-${idx}`,...tg}))}));const combined=[...modTagged,...gbItems,...nxItems];if(!combined.length){_wsMergedItems=[];return snap}const vc=await _wsReadJson(_wsViFile,{});const overlaid=combined.map(m=>{const tr=vc[String(m.id)];return{...m,...tr?{nameVi:tr.nameVi,descriptionVi:tr.descVi,variantVi:tr.variantVi,collectionVi:tr.collectionVi}:{}}});_wsMergedItems=overlaid;return{...(snap||{}),state:"ready",items:overlaid}},'
    '_wsRunTr=async(items,force=!1)=>{if(!Array.isArray(items)||!items.length)return{};const vc=await _wsReadJson(_wsViFile,{});const need=force||items.some(m=>{const c=vc[String(m.id)];return!c||c.sig!==_wsSig(m)||!c.nameVi});if(!need)return vc;const hp=_wsHelper();if(!await F(hp).catch(()=>!1))return vc;const reqP=l.join(L.app.getPath("temp"),`sp-ws-tr-${process.pid}-${Date.now()}.json`);try{await p.writeFile(reqP,JSON.stringify(items.map(m=>({id:m.id,updated_at:m.updatedAt||"",name:m.name||"",name_en:m.nameEn||"",desc:m.description||"",desc_en:m.descriptionEn||"",variant:m.variantName||"",collection:m.collectionName||""}))),"utf8");const{stdout}=await gp(hp,["ws-translate","--input",reqP,"--cache",_wsViFile,...force?["--force"]:[]],{windowsHide:!0,maxBuffer:16*1024*1024,timeout:9e4});return JSON.parse(String(stdout||"{}"))}catch{return vc}finally{await p.rm(reqP,{force:!0}).catch(()=>{})}};'
    't("silver:workshop",async o=>{const mode=u.z.enum(["cached","sync","full"]).parse(o);if(mode==="cached"){const[snap,extra]=await Promise.all([s.load("cached"),_wsReadJson(_wsExtraFile,null)]);return _wsMergeAndOverlay(snap,extra)}const[snap,extra]=await Promise.all([s.load(mode).catch(()=>s.snapshot??null),_wsFetchExtra(mode==="full")]);const merged=await _wsMergeAndOverlay(snap,extra);if(merged?.items?.length){await _wsRunTr(merged.items,!1).catch(()=>{});return _wsMergeAndOverlay(snap,extra)}return merged}),'
    't("silver:workshop-dismiss",o=>s.dismiss(u.z.string().datetime().parse(o))),'
    't("silver:workshop-open",async(o,r)=>{const id=u.z.number().int().positive().parse(o),src=u.z.string().optional().parse(r);if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached"),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const item=_wsMergedItems.find(x=>x.id===id);if(item&&item.catalogSource&&item.catalogSource!=="modulus"){const url=(src&&item.sources?.find(x=>x.id===src)?.url)||item.pageUrl||item.gbModUrl;if(url&&/^https?:\\/\\//i.test(url)){await un(url,e(),await a.core.getLang());return}}const c=s.link(id,src);await un(c,e(),await a.core.getLang())}),'
    't("silver:workshop-translate",async o=>{const snap=s.snapshot??await s.load("cached")??await s.load("sync").catch(()=>null);const extra=await _wsReadJson(_wsExtraFile,null)??await _wsFetchExtra(!1);const merged=await _wsMergeAndOverlay(snap,extra);if(merged?.items?.length)await _wsRunTr(merged.items,!!o);return _wsMergeAndOverlay(snap,extra)}),'
    't("silver:workshop-has-nexus-key",async()=>!!(await _wsGetNexusKey())),'
    't("silver:workshop-nexus-key",async o=>{const k=u.z.string().max(256).parse(o??"").trim();if(!k){await p.rm(_wsNexusKeyFile,{force:!0}).catch(()=>{});return{saved:!1}}await p.mkdir(l.dirname(_wsNexusKeyFile),{recursive:!0});await p.writeFile(_wsNexusKeyFile,k,"utf8");return{saved:!0}}),'
    't(J.access,async()=>{const o=(await a.core.status()).game?.dir;return ou(o?ot(o).binDir:void 0)}),'
    't(J.relaunchAdmin,()=>ru("silver"));'
    'const i=new Kg(l.resolve(L.app.getPath("userData"),"silver-mod-paths"));'
    'const _wsCoreProtected=new Set(["dbghelp.dll","d3d12.dll","dxgi.dll","dwmapi.dll","xinput1_4.dll","everlight.asi","sp_pak_mount.asi","renodx-mfgunlock.addon64","dlss5-nr.addon64","nvngx_dlss.dll","nvngx_dlssg.dll","nvngx_dlssnr.dll","sl.interposer.dll","sl.dlss_g.dll","sl.common.dll","sl.reflex.dll","reshade.ini"]),'
    '_wsSideloadShims=new Set(["winmm.dll","version.dll","dinput8.dll","dsound.dll","dwmapi.dll","xinput1_3.dll","xinput1_4.dll","dbghelp.dll"]),'
    '_wsBrokenAsis=new Set(["sp_sidekeys.asi"]),'
    '_wsExtraModsFile=l.resolve(L.app.getPath("userData"),"silver-extra-mods.json"),'
    '_wsExtraModsDir=l.resolve(L.app.getPath("userData"),"silver-extra-mods"),'
    '_wsExtraBakDir=l.resolve(L.app.getPath("userData"),"silver-extra-mods","_backups"),'
    '_wsQueueFile=l.resolve(L.app.getPath("userData"),"silver-mod-queue.json"),'
    '_wsParsePrio=stem=>{const mm=/_(\\d+)_P$/i.exec(String(stem||""));return mm?Number(mm[1]):0},'
    '_wsAssetCache=new Map(),'
    '_wsScanModAssets=async(lib,item)=>{const dir=item.folder?l.join(lib,item.folder,item.name):l.join(lib,item.name);const ents=await p.readdir(dir).catch(()=>[]);const utoc=ents.find(x=>/\\.utoc$/i.test(x)),pak=ents.find(x=>/\\.pak$/i.test(x));const target=utoc?l.join(dir,utoc):pak?l.join(dir,pak):null;if(!target)return new Map();const st=await p.stat(target).catch(()=>null);if(!st||!st.isFile())return new Map();const ck=`${target}|${st.size}|${st.mtimeMs}`,hit=_wsAssetCache.get(ck);if(hit)return hit;let buf;if(!utoc&&st.size>524288){const fh=await p.open(target,"r");try{buf=Buffer.alloc(524288);await fh.read(buf,0,524288,st.size-524288)}finally{await fh.close().catch(()=>{})}}else{buf=await p.readFile(target)}const str=buf.toString("latin1"),map=new Map(),re=/([A-Za-z0-9_][A-Za-z0-9_.-]{2,110}\\.(?:uasset|umap|lua))\\b/gi;let m;while((m=re.exec(str))){const raw=m[1],low=raw.toLowerCase();if(low==="modactor.uasset"||low==="assetregistry.uasset")continue;if(!map.has(low))map.set(low,raw)}if(_wsAssetCache.size>400)_wsAssetCache.clear();_wsAssetCache.set(ck,map);return map},'
    '_wsAssetRank=nm=>/^sk_/i.test(nm)?0:/^(?:bp_|mm_|wbp_)/i.test(nm)?1:/\\.lua$/i.test(nm)?2:/^t_/i.test(nm)?3:4,'
    '_wsComputeConflicts=async(lib,items)=>{const t0=Date.now(),enabled=(items||[]).filter(x=>x.enabled);const scanned=await Promise.all(enabled.map(async it=>({item:it,prio:_wsParsePrio(it.stem),assets:await _wsScanModAssets(lib,it).catch(()=>new Map())})));const par=scanned.map((_,idx)=>idx),fnd=x=>{while(par[x]!==x){par[x]=par[par[x]];x=par[x]}return x},uni=(a2,b2)=>{const ra=fnd(a2),rb=fnd(b2);if(ra!==rb)par[ra]=rb};const edgeShared=new Map();for(let i2=0;i2<scanned.length;i2++){const mapA=scanned[i2].assets;if(!mapA.size)continue;for(let j2=i2+1;j2<scanned.length;j2++){const mapB=scanned[j2].assets;if(!mapB.size)continue;const shared=[],small=mapA.size<=mapB.size?mapA:mapB,big=mapA.size<=mapB.size?mapB:mapA;for(const[low,raw]of small.entries()){if(big.has(low))shared.push(raw)}if(shared.length){uni(i2,j2);edgeShared.set(`${i2}:${j2}`,shared)}}}const clusters=new Map();for(const[k,shared]of edgeShared.entries()){const[i2,j2]=k.split(":").map(Number),rt=fnd(i2);if(!clusters.has(rt))clusters.set(rt,{idxSet:new Set(),assets:new Map()});const cl=clusters.get(rt);cl.idxSet.add(i2);cl.idxSet.add(j2);for(const raw of shared){const low=raw.toLowerCase();if(!cl.assets.has(low))cl.assets.set(low,raw)}}const groups=[];for(const cl of clusters.values()){const mods=[...cl.idxSet].map(idx=>scanned[idx]).sort((a2,b2)=>b2.prio-a2.prio||a2.item.name.localeCompare(b2.item.name)).map(x=>({name:x.item.name,folder:x.item.folder||"",stem:x.item.stem||"",priority:x.prio}));const sharedAssets=[...cl.assets.values()].sort((a2,b2)=>_wsAssetRank(a2)-_wsAssetRank(b2)||a2.localeCompare(b2));groups.push({id:mods.map(x=>x.name).sort().join("|"),mods,sharedAssets})}return{groups,scannedCount:enabled.length,elapsedMs:Date.now()-t0}},'
    '_wsAssetConflictsFor=async(lib,items,modName)=>{const res=await _wsComputeConflicts(lib,items),hit=res.groups.find(g=>g.mods.some(m=>m.name===modName));if(!hit)return{others:[],sharedAssets:[],winner:""};return{others:hit.mods.filter(m=>m.name!==modName).map(m=>`${m.name} (P:${m.priority})`),sharedAssets:hit.sharedAssets.slice(0,3),winner:hit.mods[0]?.name||""}};'
    'let _wsQueueApplying=!1,_wsQueueRestarting=!1,_wsQueueTimer=null;'
    'const _wsReadQueue=async()=>{const q=await _wsReadJson(_wsQueueFile,[]);return Array.isArray(q)?q:[]},'
    '_wsStopQueueWatcher=()=>{if(_wsQueueTimer){clearInterval(_wsQueueTimer);_wsQueueTimer=null}},'
    '_wsWriteQueue=async q=>{await _wsWriteJson(_wsQueueFile,q);q.length?_wsEnsureQueueWatcher():_wsStopQueueWatcher();return q},'
    '_wsEnsureQueueWatcher=()=>{if(_wsQueueTimer)return;_wsQueueTimer=setInterval(async()=>{if(_wsQueueApplying||_wsQueueRestarting)return;const q=await _wsReadQueue();if(!q.length){_wsStopQueueWatcher();return}if(await wt(a.core.deps?.processes??oi).catch(()=>!0))return;await _wsFlushQueue("game-exit").catch(()=>{})},2500)},'
    '_wsQueueKey=op=>op.extraId?`ex:${op.extraId}`:op.modName?`mod:${String(op.modName).toLowerCase()}`:`id:${op.modId||""}`,'
    '_wsEnqueue=async op=>{const q=await _wsReadQueue(),key=_wsQueueKey(op),item={id:`mq-${Date.now().toString(36)}-${Math.random().toString(36).slice(2,6)}`,...op,queuedAt:new Date().toISOString()};const filtered=q.filter(x=>{if(_wsQueueKey(x)!==key)return!0;if(op.kind==="delete"||op.kind==="extra-delete")return!1;if(x.kind===op.kind)return!1;if((op.kind==="toggle"||op.kind==="extra-toggle")&&(x.kind==="delete"||x.kind==="extra-delete"))return!1;return!0});filtered.push(item);return _wsWriteQueue(filtered)},'
    '_wsExtractPakToLib=async(gameDir,resDir,archivePath,prevLive,targetFolder="")=>{const lib=await i.current(gameDir),destRoot=targetFolder?l.join(lib,targetFolder):lib;await p.mkdir(destRoot,{recursive:!0});const liveNow=await cy(gameDir,resDir,{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i).catch(()=>({items:[]}));let instName="",addedNames=[];const yhSrc=archivePath.toLowerCase().endsWith(".pak")?[archivePath]:archivePath;await Yh(yhSrc,resDir,async Pe=>{const rt=Qh(Pe),stem=prevLive?.name||l.parse(archivePath).name,yc=ty(stem,rt);const existingDirs=new Set([...(liveNow.items||[]).map(x=>x.name.toLowerCase()),...(await p.readdir(destRoot,{withFileTypes:!0}).catch(()=>[])).filter(x=>x.isDirectory()).map(x=>x.name.toLowerCase())]);const uniqueName=base=>{let nm=base,k=2;while(existingDirs.has(nm.toLowerCase())){nm=`${base} (${k})`;k++}existingDirs.add(nm.toLowerCase());return nm};if(rt.length>1){for(const[idx,grp]of rt.entries()){const nm=uniqueName(yc[idx]);await Xa(grp,nm,destRoot);addedNames.push(nm)}instName=addedNames[0]||stem;return}const[only]=rt;if(prevLive){const targetParent=prevLive.folder?l.join(lib,prevLive.folder):lib,targetDir=l.join(targetParent,prevLive.name),tmpName=`.sp-live-replace-${process.pid}-${Date.now()}`;await Xa(only,tmpName,lib,targetDir);await p.rm(targetDir,{recursive:!0,force:!0}).catch(()=>{});await p.mkdir(targetParent,{recursive:!0});await p.rename(l.join(lib,tmpName),targetDir);instName=prevLive.name;addedNames=[instName]}else{const nm=uniqueName(stem);await Xa(only,nm,destRoot);instName=nm;addedNames=[nm]}});return{instName,addedNames,lib}},'
    '_wsWalkFiles=async(dir,rel="")=>{const ents=await p.readdir(dir,{withFileTypes:!0}).catch(()=>[]),out=[];for(const ent of ents){if(ent.name==="__MACOSX"||ent.name===".DS_Store"||ent.name.toLowerCase()==="desktop.ini")continue;const r=rel?`${rel}/${ent.name}`:ent.name,fp=l.join(dir,ent.name);ent.isDirectory()?out.push(...await _wsWalkFiles(fp,r)):ent.isFile()&&out.push({rel:r,full:fp,name:ent.name})}return out},'
    '_wsEverlightCfg=async(gameDir,patch=null)=>{if(!gameDir)return{installed:!1,luaScripting:!1,thirdPartyModules:!0};const{binDir}=ot(gameDir),resDir=_wsResDir(),cfgP=l.join(binDir,"Everlight","Configuration","Everlight.cfg");let inst=await hn(gameDir,binDir,resDir).catch(()=>!1);if(patch&&!inst){if(await wt(a.core.deps?.processes??oi).catch(()=>!1))throw new Error("Hãy đóng game Silver Palace trước khi sửa cấu hình Everlight.");await p.mkdir(l.join(ot(gameDir).projectDir,"Content","Paks",Hh),{recursive:!0});inst=await hn(gameDir,binDir,resDir,!0)}const orig=await p.readFile(cfgP,"utf8").catch(()=>null);let txt=orig??"[security]\\r\\nroot_loading = true\\r\\nlua_scripting = false\\r\\nthird_party_modules = true\\r\\n";if(patch&&typeof patch==="object"){if(typeof patch.luaScripting==="boolean"){txt=/^\\s*lua_scripting\\s*=/im.test(txt)?txt.replace(/^\\s*lua_scripting\\s*=.*$/im,`lua_scripting = ${patch.luaScripting?"true":"false"}`):`${txt.trimEnd()}\\r\\nlua_scripting = ${patch.luaScripting?"true":"false"}\\r\\n`}if(typeof patch.thirdPartyModules==="boolean"){txt=/^\\s*third_party_modules\\s*=/im.test(txt)?txt.replace(/^\\s*third_party_modules\\s*=.*$/im,`third_party_modules = ${patch.thirdPartyModules?"true":"false"}`):`${txt.trimEnd()}\\r\\nthird_party_modules = ${patch.thirdPartyModules?"true":"false"}\\r\\n`}if(orig===null||txt!==orig){await p.mkdir(l.dirname(cfgP),{recursive:!0});await p.writeFile(cfgP,txt,"utf8")}}return{installed:!!inst,luaScripting:/^\\s*lua_scripting\\s*=\\s*true\\b/im.test(txt),thirdPartyModules:!/^\\s*third_party_modules\\s*=\\s*false\\b/im.test(txt)}},'
    '_wsDetectIni=async(name,fp)=>{const low=name.toLowerCase();const map={"input.ini":"Input.ini","engine.ini":"Engine.ini","gameusersettings.ini":"GameUserSettings.ini","scalability.ini":"Scalability.ini","game.ini":"Game.ini"};if(map[low])return{targetKind:"ue5-ini",targetRel:map[low]};const txt=await p.readFile(fp,"utf8").catch(()=>"");if(/^Techniques\\s*=/m.test(txt)||/^PreprocessorDefinitions\\s*=/m.test(txt))return{targetKind:"reshade-ini",targetRel:name};if(/\\[\\/Script\\/Engine\\.InputSettings\\]|ActionMappings=|AxisMappings=/i.test(txt))return{targetKind:"ue5-ini",targetRel:"Input.ini"};if(/\\[\\/Script\\/Engine\\.RendererSettings\\]|\\[SystemSettings\\]|\\[ConsoleVariables\\]/i.test(txt))return{targetKind:"ue5-ini",targetRel:"Engine.ini"};return null},'
    '_wsParseReadmeIniPatch=txt=>{if(!txt||txt.length>65536)return null;const tgtMatch=/\\b(Engine|Input|GameUserSettings|Scalability)\\.ini\\b/i.exec(txt);const blocks=[],fenceRe=/```(?:ini|cfg|conf|toml|text)?\\s*\\r?\\n([\\s\\S]*?)```/gi;let fm;while((fm=fenceRe.exec(txt)))blocks.push(fm[1]);const parseBlock=raw=>{const out=[];let sec="";for(const line of raw.split(/\\r?\\n/)){const s=line.trim();if(!s||s.startsWith(";")||s.startsWith("#")||s.startsWith("//"))continue;const sm=/^\\[([^\\]\\r\\n]{2,120})\\]$/.exec(s);if(sm){sec=sm[1].trim();continue}const km=/^([A-Za-z0-9_.\\-/]+)\\s*=\\s*([^\\r\\n#;]+)$/.exec(s);if(km&&sec&&/^(?:ConsoleVariables|SystemSettings|RayTracing|\\/Script\\/|Core\\.System|ScalabilityGroups)/i.test(sec)){out.push({section:sec,key:km[1].trim(),value:km[2].trim()})}}return out};let entries=[];for(const b of blocks){const e2=parseBlock(b);if(e2.length)entries.push(...e2)}if(!entries.length)entries=parseBlock(txt);if(!entries.length)return null;const dedup=[],seen=new Set();for(const e2 of entries){const k=`${e2.section.toLowerCase()}\\0${e2.key.toLowerCase()}`;if(!seen.has(k)){seen.add(k);dedup.push(e2)}}const iniMap={engine:"Engine.ini",input:"Input.ini",gameusersettings:"GameUserSettings.ini",scalability:"Scalability.ini"};const targetRel=tgtMatch?(iniMap[tgtMatch[1].toLowerCase()]||"Engine.ini"):dedup.some(x=>/InputSettings/i.test(x.section))?"Input.ini":"Engine.ini";return{targetRel,entries:dedup}},'
    '_wsRemoveIniKey=(txt,sec,key)=>{const sep=txt.includes("\\r\\n")?"\\r\\n":"\\n",lines=txt.split(/\\r?\\n/);let inSec=!1;const out=[];for(const ln of lines){const sm=Rr.exec(ln);if(sm){inSec=sm[1].trim().toLowerCase()===sec.toLowerCase();out.push(ln);continue}if(inSec){const km=Lr.exec(ln);if(km&&km[1].trim().toLowerCase()===key.toLowerCase())continue}out.push(ln)}return out.join(sep).replace(/[\\r\\n]+$/,"")+sep},'
    '_wsExtraSetEnabled=async(gameDir,id,enable)=>{if(await wt(a.core.deps?.processes??oi).catch(()=>!1))throw new Error("Hãy đóng game Silver Palace trước khi bật/tắt mod nâng cao.");const list=await _wsReadJson(_wsExtraModsFile,[]),item=list.find(x=>x.id===id);if(!item)throw new Error("Không tìm thấy mod nâng cao này.");const{binDir}=ot(gameDir),winCfgDir=l.join(gameDir,"SilverPalace","Saved","Config","WindowsClient");if(!enable){const otherIni=new Set(list.filter(x=>x.id!==id&&x.enabled).flatMap(x=>(x.deployedPaths||[]).map(d=>d.ue5IniName).filter(Boolean)));for(const dp of(item.deployedPaths||[])){if(dp.toolExe){if(typeof gp==="function"){await gp("taskkill.exe",["/IM",dp.toolExe,"/T"],{windowsHide:!0,timeout:4e3}).catch(()=>{});await gp("taskkill.exe",["/F","/IM",dp.toolExe,"/T"],{windowsHide:!0,timeout:4e3}).catch(()=>{})}}else if(Array.isArray(dp.iniPatch)&&dp.path){if(await F(dp.path).catch(()=>!1)){await p.chmod(dp.path,0o666).catch(()=>{});let cur=await p.readFile(dp.path,"utf8").catch(()=>"");for(const pe of dp.iniPatch){cur=pe.prev===null||pe.prev===void 0?_wsRemoveIniKey(cur,pe.section,pe.key):Be(cur,pe.section,{[pe.key]:pe.prev})}await p.writeFile(dp.path,Xd(cur),"utf8")}}else if(dp.win64Bak){if(await F(dp.win64Bak).catch(()=>!1)){await p.mkdir(l.dirname(dp.path),{recursive:!0});await p.copyFile(dp.win64Bak,dp.path);await p.rm(dp.win64Bak,{force:!0}).catch(()=>{})}else{await p.rm(dp.path,{force:!0}).catch(()=>{})}}else if(dp.ue5IniName){if(!otherIni.has(dp.ue5IniName)){const bak=l.join(_wsExtraBakDir,dp.ue5IniName+".orig");if(await F(bak).catch(()=>!1)){await p.mkdir(l.dirname(dp.path),{recursive:!0});await p.chmod(dp.path,0o666).catch(()=>{});await p.copyFile(bak,dp.path)}else{await p.rm(dp.path,{force:!0}).catch(()=>{})}}}else{await p.rm(dp.path,{recursive:!0,force:!0}).catch(()=>{})}}item.deployedPaths=[],item.enabled=!1,await _wsWriteJson(_wsExtraModsFile,list);return item}if(item.type==="asi"||item.type==="lua"){await _wsEverlightCfg(gameDir,{thirdPartyModules:!0,...item.type==="lua"?{luaScripting:!0}:{}})}const deployed=[];for(const mf of(item.files||[])){const src=l.join(_wsExtraModsDir,item.id,...mf.rel.split("/"));if(mf.targetKind==="ue5-ini-patch"){const entries=Array.isArray(mf.iniEntries)?mf.iniEntries:JSON.parse(await p.readFile(src,"utf8").catch(()=>"[]"));if(!entries.length)continue;const dst=l.join(winCfgDir,mf.targetRel),bak=l.join(_wsExtraBakDir,mf.targetRel+".orig");if(!await F(bak).catch(()=>!1)&&await F(dst).catch(()=>!1)){await p.mkdir(_wsExtraBakDir,{recursive:!0}),await p.copyFile(dst,bak)}await p.mkdir(l.dirname(dst),{recursive:!0});await p.chmod(dst,0o666).catch(()=>{});let cur=await F(dst).catch(()=>!1)?await p.readFile(dst,"utf8"):"";const patchPrev=[];for(const en of entries){patchPrev.push({section:en.section,key:en.key,prev:je(cur,en.section,en.key)??null});cur=Be(cur,en.section,{[en.key]:en.value})}await p.writeFile(dst,Xd(cur),"utf8");deployed.push({path:dst,iniPatch:patchPrev});continue}if(!await F(src).catch(()=>!1))continue;if(mf.targetKind==="tool-exe"){deployed.push({path:src,toolExe:mf.targetRel})}else if(mf.targetKind==="tool-data"){}else if(mf.targetKind==="asi"){const dst=l.join(binDir,"Everlight","Plugins",...mf.targetRel.split("/"));await p.mkdir(l.dirname(dst),{recursive:!0}),await p.copyFile(src,dst),deployed.push({path:dst})}else if(mf.targetKind==="lua"){const modFolder=mf.ue4ssModName||item.id;const dst1=l.join(binDir,"Everlight","Scripts",modFolder,...mf.targetRel.split("/"));await p.mkdir(l.dirname(dst1),{recursive:!0}),await p.copyFile(src,dst1),deployed.push({path:dst1});const ue4ssMods=l.join(binDir,"ue4ss","Mods");if(await ie(ue4ssMods).catch(()=>!1)){const dst2=l.join(ue4ssMods,modFolder,...mf.targetRel.split("/"));await p.mkdir(l.dirname(dst2),{recursive:!0}),await p.copyFile(src,dst2),deployed.push({path:dst2})}}else if(mf.targetKind==="win64-dll"){const dst=l.join(binDir,...mf.targetRel.split("/"));let win64Bak="";if(await F(dst).catch(()=>!1)){win64Bak=l.join(_wsExtraBakDir,`win64-${item.id}-${mf.targetRel.replace(/[\\\\/]/g,"_")}`);await p.mkdir(_wsExtraBakDir,{recursive:!0});await p.copyFile(dst,win64Bak)}await p.mkdir(l.dirname(dst),{recursive:!0}),await p.copyFile(src,dst),deployed.push(win64Bak?{path:dst,win64Bak}:{path:dst})}else if(mf.targetKind==="ue5-ini"){const dst=l.join(winCfgDir,mf.targetRel),bak=l.join(_wsExtraBakDir,mf.targetRel+".orig");if(!await F(bak).catch(()=>!1)&&await F(dst).catch(()=>!1)){await p.mkdir(_wsExtraBakDir,{recursive:!0}),await p.copyFile(dst,bak)}await p.mkdir(l.dirname(dst),{recursive:!0}),await p.chmod(dst,0o666).catch(()=>{}),await p.copyFile(src,dst),deployed.push({path:dst,ue5IniName:mf.targetRel})}else if(mf.targetKind==="reshade-ini"){const dst=l.join(binDir,"reshade-shaders",mf.targetRel);await p.mkdir(l.dirname(dst),{recursive:!0}),await p.copyFile(src,dst),deployed.push({path:dst})}}item.deployedPaths=deployed,item.enabled=!0,await _wsWriteJson(_wsExtraModsFile,list);return item},'
    '_wsInstallExtraFromPath=async(gameDir,srcPath,displayTitle,autoEnable=!0,workshopModId=null)=>{const tmp=await p.mkdtemp(l.join(ea.tmpdir(),"sp-extra-"));try{const low=srcPath.toLowerCase();let files=[];if(/\\.(zip|7z|rar)$/i.test(low)){await hh(await Xo(l.join(_wsResDir(),"archiver")),srcPath,tmp);files=await _wsWalkFiles(tmp);if(!files.some(x=>/\\.(pak|asi|lua|ini|dll|exe)$/i.test(x.name))){const innerArch=files.filter(x=>/\\.(zip|7z|rar)$/i.test(x.name));if(innerArch.length===1){const nested=l.join(tmp,"_nested");await p.mkdir(nested,{recursive:!0});await hh(await Xo(l.join(_wsResDir(),"archiver")),innerArch[0].full,nested).catch(()=>{});const nf=await _wsWalkFiles(nested);if(nf.length)files=nf}}}else{const bn=l.basename(srcPath),dst=l.join(tmp,bn);await p.copyFile(srcPath,dst);files=[{rel:bn,full:dst,name:bn}]}const safe=files.filter(x=>!_wsCoreProtected.has(x.name.toLowerCase()));const blockedAsis=safe.filter(x=>_wsBrokenAsis.has(x.name.toLowerCase()));const asiFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".asi")&&!_wsBrokenAsis.has(x.name.toLowerCase()));const luaFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".lua"));const dllFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".dll")&&!/^(?:ue4ss|vcruntime|msvcp|concrt)/i.test(x.name));const iniFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".ini"));let modType="",picked=[];if(asiFiles.length){modType="asi";const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";const byName=new Map();for(const af of asiFiles){const k=af.name.toLowerCase();if(!byName.has(k))byName.set(k,[]);byName.get(k).push(af)}const hasDupVariant=[...byName.values()].some(v=>v.length>1);let chosenDir=null;if(hasDupVariant){const dirs=[...new Set(asiFiles.map(x=>dirOf(x.rel)))];const rankDir=d=>{const dl=d.toLowerCase();if(dl==="")return 0;if(/(?:^|\\/)(?:default|main|standard|everlight|aurora|plugins)$/.test(dl))return 1;return 2+dl.split("/").length};dirs.sort((a2,b2)=>rankDir(a2)-rankDir(b2)||a2.localeCompare(b2));chosenDir=dirs[0]}const comp=safe.filter(x=>{if(!/\\.(asi|ini|cfg|json|toml|dll|txt)$/i.test(x.name)||/readme/i.test(x.name))return!1;if(_wsSideloadShims.has(x.name.toLowerCase())||_wsBrokenAsis.has(x.name.toLowerCase()))return!1;if(chosenDir!==null){const xd=dirOf(x.rel);if(xd!==chosenDir&&xd!=="")return!1}return!0});const seenT=new Set();for(const cf of comp){const parts=cf.rel.split("/"),pi2=parts.findIndex(x=>x.toLowerCase()==="plugins");const tRel=pi2>=0&&pi2<parts.length-1?parts.slice(pi2+1).join("/"):cf.name;const tk=tRel.toLowerCase();if(seenT.has(tk))continue;seenT.add(tk);picked.push({...cf,targetKind:"asi",targetRel:tRel})}}else if(luaFiles.length){modType="lua";const ue4Match=luaFiles.map(x=>/(?:^|\\/)((?:ue4ss|4ss)\\/mods\\/([^/]+))\\//i.exec(x.rel)).find(Boolean);if(ue4Match){const idx=ue4Match.index,modName=ue4Match[2],prefix=luaFiles.find(x=>/(?:^|\\/)((?:ue4ss|4ss)\\/mods\\/([^/]+))\\//i.test(x.rel)).rel.slice(0,idx+ue4Match[0].length);const comp=safe.filter(x=>x.rel.toLowerCase().startsWith(prefix.toLowerCase())&&/\\.(lua|json|ini|cfg|toml|dll|txt)$/i.test(x.name)&&!/readme|license|sha256|package_info/i.test(x.name));for(const cf of comp){const tRel=cf.rel.slice(prefix.length);if(tRel)picked.push({...cf,targetKind:"lua",targetRel:tRel,ue4ssModName:modName})}}else{const scrMatch=luaFiles.map(x=>/^([^/]+)\\/scripts\\//i.exec(x.rel)).find(Boolean);const topPref=scrMatch?scrMatch[1]+"/":"",modName=scrMatch?scrMatch[1]:"";const comp=safe.filter(x=>(!topPref||x.rel.toLowerCase().startsWith(topPref.toLowerCase()))&&/\\.(lua|json|ini|cfg|toml|txt)$/i.test(x.name)&&!/readme|license|sha256/i.test(x.name));for(const cf of comp){const tRel=topPref&&cf.rel.toLowerCase().startsWith(topPref.toLowerCase())?cf.rel.slice(topPref.length):cf.rel;picked.push({...cf,targetKind:"lua",targetRel:tRel,...modName?{ue4ssModName:modName}:{}})}}}else if(dllFiles.length){modType="dll";const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";const dllDirs=new Set(dllFiles.map(x=>dirOf(x.rel).toLowerCase()));const comp=safe.filter(x=>/\\.(dll|ini|cfg|json|toml)$/i.test(x.name)&&!/readme/i.test(x.name)&&dllDirs.has(dirOf(x.rel).toLowerCase()));const seenT=new Set();for(const cf of comp){const parts=cf.rel.split("/"),wi=parts.findIndex(x=>x.toLowerCase()==="win64");const tRel=wi>=0&&wi<parts.length-1?parts.slice(wi+1).join("/"):cf.name;const tk=tRel.toLowerCase();if(seenT.has(tk))continue;seenT.add(tk);picked.push({...cf,targetKind:"win64-dll",targetRel:tRel})}}else if(iniFiles.length){const mapped=[];for(const cf of iniFiles){const det=await _wsDetectIni(cf.name,cf.full);det&&mapped.push({...cf,...det})}if(mapped.length){modType=mapped.some(x=>x.targetKind==="ue5-ini")?"ini":"reshade";picked=mapped}}if(!picked.length){const docFiles=[...safe.filter(x=>/readme/i.test(x.name)&&/\\.(md|txt)$/i.test(x.name)),...safe.filter(x=>!/readme/i.test(x.name)&&/\\.(md|txt)$/i.test(x.name))];for(const df of docFiles){const raw=await p.readFile(df.full,"utf8").catch(()=>"");const patch=raw?_wsParseReadmeIniPatch(raw):null;if(patch&&patch.entries.length){const pf=l.join(tmp,"ini-patch.json");await p.writeFile(pf,JSON.stringify(patch.entries,null,2),"utf8");modType="ini";picked=[{rel:"ini-patch.json",full:pf,name:"ini-patch.json",targetKind:"ue5-ini-patch",targetRel:patch.targetRel,iniEntries:patch.entries}];break}}}if(!picked.length){const exeFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".exe")&&!/(?:^|[\\s._-])(?:unins|uninstall|setup|install|installer|crash|updater|redist|dxsetup|vcredist)/i.test(x.name)&&!/(?:^|\\/)(?:source|src|obj|bin\\/debug)\\//i.test(x.rel));if(exeFiles.length){const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";exeFiles.sort((a2,b2)=>a2.rel.split("/").length-b2.rel.split("/").length||a2.rel.localeCompare(b2.rel));const mainExe=exeFiles[0],exeDir=dirOf(mainExe.rel).toLowerCase();const comp=safe.filter(x=>x===mainExe||(dirOf(x.rel).toLowerCase()===exeDir&&/\\.(ini|cfg|json|toml|dll|txt)$/i.test(x.name)&&!/readme|license|changelog|sha256/i.test(x.name)));modType="tool";for(const cf of comp){picked.push({...cf,targetKind:cf===mainExe?"tool-exe":"tool-data",targetRel:cf.name})}}}if(!picked.length&&blockedAsis.length){throw new Error(`Plugin ${blockedAsis.map(x=>x.name).join(", ")} đã được tác giả cảnh báo gây treo/lỗi không vào được game Silver Palace. Hãy dùng bản công cụ chạy ngoài (SideKeys.exe) bằng cách tải lại từ Kho mod.`)}if(!picked.length){const exts=[...new Set(safe.map(x=>l.extname(x.name).toLowerCase()).filter(Boolean))].slice(0,6).join(", ")||"(trống)";throw new Error(`Gói mod không chứa tệp .pak/.ucas/.utoc, .asi, .lua, .dll, công cụ .exe hay cấu hình .ini hợp lệ (tìm thấy: ${exts}) — hãy mở trang GameBanana để xem hướng dẫn cài đặt.`)}const list=await _wsReadJson(_wsExtraModsFile,[]);const existing=workshopModId?list.find(x=>x.workshopModId===workshopModId):list.find(x=>x.name.toLowerCase()===displayTitle.toLowerCase());const id=existing?.id||("ex-"+Date.now().toString(36)+"-"+Math.random().toString(36).slice(2,6));const wasEnabled=!!existing?.enabled;if(existing&&wasEnabled){await _wsExtraSetEnabled(gameDir,id,!1).catch(()=>{})}const storeDir=l.join(_wsExtraModsDir,id);await p.rm(storeDir,{recursive:!0,force:!0}).catch(()=>{});await p.mkdir(storeDir,{recursive:!0});const storedFiles=[];for(const pf of picked){const dst=l.join(storeDir,...pf.rel.split("/"));await p.mkdir(l.dirname(dst),{recursive:!0}),await p.copyFile(pf.full,dst),storedFiles.push({rel:pf.rel,targetKind:pf.targetKind,targetRel:pf.targetRel,...pf.iniEntries?{iniEntries:pf.iniEntries}:{},...pf.ue4ssModName?{ue4ssModName:pf.ue4ssModName}:{}})}const rec={id,name:displayTitle,type:modType,files:storedFiles,enabled:!1,deployedPaths:[],workshopModId:workshopModId??existing?.workshopModId??null,installedAt:new Date().toISOString()};const idx=list.findIndex(x=>x.id===id);idx>=0?list[idx]=rec:list.unshift(rec);await _wsWriteJson(_wsExtraModsFile,list);const shouldEnable=wasEnabled||autoEnable;let finalItem=rec,queuedExtra=!1;if(shouldEnable){if(await wt(a.core.deps?.processes??oi).catch(()=>!1)){await _wsEnqueue({kind:"extra-toggle",extraId:rec.id,modName:rec.name,enabled:!0});queuedExtra=!0}else{finalItem=await _wsExtraSetEnabled(gameDir,id,!0).catch(()=>rec)}}return{item:finalItem,updated:!!existing,queued:queuedExtra}}finally{await p.rm(tmp,{recursive:!0,force:!0}).catch(()=>{})}},'
    '_wsExtraDelete=async(gameDir,id)=>{const list=await _wsReadJson(_wsExtraModsFile,[]),idx=list.findIndex(x=>x.id===id);if(idx<0)return!1;const item=list[idx];if(item.enabled&&gameDir){await _wsExtraSetEnabled(gameDir,id,!1)}await p.rm(l.join(_wsExtraModsDir,id),{recursive:!0,force:!0}).catch(()=>{});list.splice(idx,1);await _wsWriteJson(_wsExtraModsFile,list);if(item.workshopModId){const im=await _wsReadJson(_wsInstFile,{});delete im[String(item.workshopModId)];await _wsWriteJson(_wsInstFile,im)}return!0},'
    '_wsLaunchEnabledTools=async()=>{const list=await _wsReadJson(_wsExtraModsFile,[]),tools=list.filter(x=>x.enabled&&x.type==="tool");if(!tools.length)return;const ps=await(a.core.deps?.processes??oi)().catch(()=>new Set),runningLow=new Set([...ps].map(x=>String(x).toLowerCase()));for(const item of tools){for(const mf of(item.files||[])){if(mf.targetKind!=="tool-exe")continue;const exePath=l.join(_wsExtraModsDir,item.id,...mf.rel.split("/"));if(!await F(exePath).catch(()=>!1))continue;if(runningLow.has(mf.targetRel.toLowerCase()))continue;try{const ch=ue.spawn(exePath,[],{cwd:l.dirname(exePath),detached:!0,stdio:"ignore",windowsHide:!1});ch.unref();a.core.deps?.log?.(U(`已随游戏启动外置辅助工具：${mf.targetRel}`,`Đã tự chạy công cụ đi kèm game: ${mf.targetRel}`))}catch{}}}},'
    '_wsLiveInstalled=async()=>{const instMap=await _wsReadJson(_wsInstFile,{});const extraList=await _wsReadJson(_wsExtraModsFile,[]),extraById=new Map(extraList.map(x=>[x.id,x]));const st=await a.core.status().catch(()=>null);if(!st?.game?.dir)return instMap;try{const live=await cy(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);const liveByName=new Map((live.items||[]).map(x=>[x.name.toLowerCase(),x]));const out={};for(const[k,v]of Object.entries(instMap)){if(v?.kind==="extra"&&v.extraId){const ex=extraById.get(v.extraId);if(ex)out[k]={...v,enabled:!!ex.enabled,extraType:ex.type}}else if(v?.modName){const li=liveByName.get(v.modName.toLowerCase());if(li)out[k]={...v,enabled:!!li.enabled,folder:li.folder||"",stem:li.stem||"",priority:_wsParsePrio(li.stem)}}}return out}catch{return instMap}};'
    't("silver:workshop-installed",async()=>_wsLiveInstalled()),'
    't("silver:everlight-config",async o=>{const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const patch=o?u.z.object({luaScripting:u.z.boolean().optional(),thirdPartyModules:u.z.boolean().optional()}).parse(o):null;return _wsEverlightCfg(st.game.dir,patch)}),'
    't("silver:extra-mods-list",async()=>{const st=await a.core.status().catch(()=>null);return{items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st?.game?.dir||null,null)}}),'
    't("silver:extra-mods-toggle",async o=>{const req=u.z.object({id:u.z.string().min(1),enabled:u.z.boolean()}).parse(o);const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");if(await wt(a.core.deps?.processes??oi).catch(()=>!1)){const list=await _wsReadJson(_wsExtraModsFile,[]),it=list.find(x=>x.id===req.id);const queue=await _wsEnqueue({kind:"extra-toggle",extraId:req.id,modName:it?.name||req.id,enabled:req.enabled});return{queued:!0,queue,items:list,everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}await _wsExtraSetEnabled(st.game.dir,req.id,req.enabled);return{queued:!1,queue:await _wsReadQueue(),items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}),'
    't("silver:extra-mods-delete",async o=>{const req=u.z.object({id:u.z.string().min(1)}).parse(o);const st=await a.core.status();if(st.game&&await wt(a.core.deps?.processes??oi).catch(()=>!1)){const list=await _wsReadJson(_wsExtraModsFile,[]),it=list.find(x=>x.id===req.id);const queue=await _wsEnqueue({kind:"extra-delete",extraId:req.id,modName:it?.name||req.id});return{queued:!0,queue,items:list,everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}await _wsExtraDelete(st?.game?.dir||null,req.id);return{queued:!1,queue:await _wsReadQueue(),items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st?.game?.dir||null,null),installed:await _wsLiveInstalled()}}),'
    't("silver:extra-mods-import",async()=>{const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const pick=await L.dialog.showOpenDialog({properties:["openFile"],filters:[{name:"Mod nâng cao (ZIP / 7Z / RAR / ASI / LUA / DLL / INI / EXE)",extensions:["zip","7z","rar","asi","lua","dll","ini","exe","md","txt"]}]});if(pick.canceled||!pick.filePaths?.length)return{canceled:!0};const fp=pick.filePaths[0],title=l.parse(fp).name;const res=await _wsInstallExtraFromPath(st.game.dir,fp,title,!0,null);a.core.deps?.log?.(U(`已导入高级 Mod（${res.item.type.toUpperCase()}）：${res.item.name}`,`Đã nhập mod nâng cao (${res.item.type.toUpperCase()}): ${res.item.name}`));return{canceled:!1,queued:!!res.queued,queue:await _wsReadQueue(),imported:res.item,items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st.game.dir,null)}}),'
    't("silver:mod-set-priority",async o=>{const req=u.z.object({name:u.z.string().min(1),priority:u.z.number().int().min(1).max(9999)}).parse(o);const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const resDir=_wsResDir();const live=await cy(st.game.dir,resDir,{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);if(await wt(a.core.deps?.processes??oi).catch(()=>!1)){const queue=await _wsEnqueue({kind:"priority",modName:req.name,priority:req.priority});return{...live,queued:!0,queue}}const target=(live.items||[]).find(x=>x.name===req.name);if(!target)throw new Error("Không tìm thấy mod trong thư viện.");const base=target.stem.replace(/(?:_\\d+)?_P$/i,""),newStem=`${base}_${req.priority}_P`;if(newStem===target.stem)return live;if((live.items||[]).some(x=>x.name!==target.name&&x.stem.toLowerCase()===newStem.toLowerCase()))throw new Error(`Tên tệp ưu tiên «${newStem}» bị trùng với mod khác.`);const wasOn=!!target.enabled;if(wasOn){await cy(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!1},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i)}const modDir=l.join(live.library,target.folder||"",target.name);const done=[];try{for(const ext of[".pak",".ucas",".utoc"]){const from=l.join(modDir,target.stem+ext),to=l.join(modDir,newStem+ext);if(await F(from).catch(()=>!1)){await p.rename(from,to);done.push([to,from])}}}catch(err){for(const[to,from]of done.reverse())await p.rename(to,from).catch(()=>{});if(wasOn)await cy(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i).catch(()=>{});throw err}if(wasOn){await cy(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i)}a.core.deps?.log?.(U(`已调整 Mod 优先级（${target.name} → ${req.priority}）`,`Đã đặt độ ưu tiên mod «${target.name}» = ${req.priority} (${newStem}).`));return cy(st.game.dir,resDir,{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i)});'
    'const _wsInstallOne=async(mod,autoEnable=!1)=>{const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace ở trang chủ trước khi tải mod.");const gbUrl=_wsGbUrl(mod),nxId=mod?.nexusModId?Number(mod.nexusModId):0;if(!gbUrl&&!nxId)return{ok:!1,fallbackExternal:!0,modId:mod.id,message:"Mod này chỉ có trên Quark / PikPak (chưa có link tải trực tiếp)."};const hp=_wsHelper();if(!await F(hp).catch(()=>!1))throw new Error("Thiếu sp-helper.exe.");const resDir=_wsResDir(),instBefore=await _wsReadJson(_wsInstFile,{}),prevRec=instBefore[String(mod.id)],before=await cy(st.game.dir,resDir,{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i),prevLive=prevRec?.modName&&prevRec?.kind!=="extra"?(before.items||[]).find(x=>x.name.toLowerCase()===prevRec.modName.toLowerCase()):null,gameRunning=await wt(a.core.deps?.processes??oi).catch(()=>!1);if(prevLive?.enabled&&gameRunning){const queue=await _wsEnqueue({kind:"ws-update",modId:mod.id,modName:prevLive.name,autoEnable:!!autoEnable});return{ok:!0,queued:!0,updated:!1,enabled:!0,queue,modId:mod.id,modName:prevLive.name,installed:await _wsLiveInstalled()}}const vc=await _wsReadJson(_wsViFile,{}),tr=vc[String(mod.id)],title=(prevLive?.name||tr?.nameVi||mod.nameEn||mod.name||`Mod_${mod.id}`).trim(),dlDir=l.join(process.env.LOCALAPPDATA||L.app.getPath("temp"),"SilverPalaceToolbox-Cache","ws-downloads");let dl;if(gbUrl){try{const{stdout}=await gp(hp,["ws-download","--url",gbUrl,"--title",title,"--variant",mod.variantName||"","--size",String(mod.fileSize||0),...mod.imageUrl?["--image-url",mod.imageUrl]:[],"--out-dir",dlDir],{windowsHide:!0,maxBuffer:4*1024*1024,timeout:18e4});dl=JSON.parse(String(stdout||"{}"))}catch(err){const msg=String(err?.stderr||err?.message||err).trim();throw new Error("Tải mod GameBanana thất bại: "+msg)}if(!dl?.ok||!dl.filePath)throw new Error("Không nhận được tệp mod từ GameBanana.")}else{const nxKey=await _wsGetNexusKey(),nxUrl=mod.pageUrl||`https://www.nexusmods.com/silverpalace/mods/${nxId}?tab=files`;if(!nxKey)return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Chưa nhập Nexus API Key (Premium) — đang mở trang tải Nexus Mods."};try{const{stdout}=await gp(hp,["ws-download-nexus","--mod-id",String(nxId),"--api-key",nxKey,"--title",title,...mod.imageUrl?["--image-url",mod.imageUrl]:[],"--out-dir",dlDir],{windowsHide:!0,maxBuffer:4*1024*1024,timeout:18e4});dl=JSON.parse(String(stdout||"{}"))}catch(err){const msg=String(err?.stderr||err?.message||err).trim();if(msg.includes("NEXUS_PREMIUM_REQUIRED"))return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Tài khoản Nexus thường không hỗ trợ tải trực tiếp qua API — đang mở trang Nexus trên trình duyệt."};if(msg.includes("NEXUS_KEY_REQUIRED"))return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Chưa nhập Nexus API Key — đang mở trang Nexus Mods."};throw new Error("Tải mod Nexus thất bại: "+msg)}if(!dl?.ok||!dl.filePath)throw new Error("Không nhận được tệp mod từ Nexus Mods.")}let archivePath=dl.filePath;try{if(prevLive){const wanted=l.join(l.dirname(dl.filePath),prevLive.name+l.extname(dl.filePath));if(wanted.toLowerCase()!==dl.filePath.toLowerCase()){await p.rename(dl.filePath,wanted).then(()=>{archivePath=wanted}).catch(()=>{})}}const directExtra=/\\.(asi|lua|ini|dll)$/i.test(archivePath);let after=null,liveExtracted=null,pakErr=null,rawPakDir=null;if(!directExtra){if(gameRunning){try{liveExtracted=await _wsExtractPakToLib(st.game.dir,resDir,archivePath,prevLive)}catch(e2){pakErr=e2;liveExtracted=null}}else{try{let cyAction={action:"archive",source:archivePath,onExists:"replace",accept:!0},cySrc=archivePath;if(archivePath.toLowerCase().endsWith(".pak")){rawPakDir=await p.mkdtemp(l.join(ea.tmpdir(),"sp-rawpak-"));const sub=l.join(rawPakDir,l.parse(archivePath).name);await p.mkdir(sub,{recursive:!0});await p.copyFile(archivePath,l.join(sub,l.basename(archivePath)));cyAction={action:"folder",source:sub,onExists:"replace",accept:!0};cySrc=sub}after=await cy(st.game.dir,resDir,cyAction,cySrc,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i)}catch(e2){pakErr=e2;after=null}finally{rawPakDir&&await p.rm(rawPakDir,{recursive:!0,force:!0}).catch(()=>{})}}}if(!after&&!liveExtracted){let exRes;try{exRes=await _wsInstallExtraFromPath(st.game.dir,archivePath,title,autoEnable,mod.id)}catch(exErr){const pm=String(pakErr?.message?.en||pakErr?.message?.zh||pakErr?.message||pakErr||"");const isGenericNoPak=/没有找到 Mod 文件|Không tìm thấy tệp mod/i.test(pm);if(pakErr&&!isGenericNoPak)throw pakErr;throw exErr}const instMap=await _wsReadJson(_wsInstFile,{});instMap[String(mod.id)]={version:mod.version||"1.0",updatedAt:mod.updatedAt||"",modName:exRes.item.name,kind:"extra",extraId:exRes.item.id,extraType:exRes.item.type,gbFile:dl.gbFile||"",installedAt:new Date().toISOString()};await _wsWriteJson(_wsInstFile,instMap);a.core.deps?.log?.(U(`已安装高级 Mod（${exRes.item.type.toUpperCase()}）：${exRes.item.name}`,`Đã cài mod nâng cao (${exRes.item.type.toUpperCase()}): ${exRes.item.name}`));return{ok:!0,updated:exRes.updated,queued:!!exRes.queued,installedInGame:gameRunning,kind:"extra",extraType:exRes.item.type,enabled:exRes.item.enabled,queue:await _wsReadQueue(),modId:mod.id,modName:exRes.item.name,gbFile:dl.gbFile||"",conflicts:[],installed:await _wsLiveInstalled()}}let instName="",nowEnabled=!1,conflicts=[],conflictAssets=[],autoEnableErr="",queuedToggle=!1;if(liveExtracted){instName=liveExtracted.instName;if(dl.coverPath&&await F(dl.coverPath).catch(()=>!1)){const coverBuf=await p.readFile(dl.coverPath).catch(()=>null);if(coverBuf){const targetDir=prevLive?.folder?l.join(liveExtracted.lib,prevLive.folder,instName):l.join(liveExtracted.lib,instName);await eu(targetDir,coverBuf).catch(()=>{})}}if(autoEnable){await _wsEnqueue({kind:"toggle",modId:mod.id,modName:instName,enabled:!0});queuedToggle=!0}}else{const beforeNames=new Set((before.items||[]).map(x=>x.name.toLowerCase()));const stem=l.parse(archivePath).name;const added=(prevLive&&(after.items||[]).find(x=>x.name.toLowerCase()===prevLive.name.toLowerCase()))||(after.items||[]).find(x=>!beforeNames.has(x.name.toLowerCase()))||(after.items||[]).find(x=>x.name.toLowerCase()===stem.toLowerCase());instName=prevLive?.name||added?.name||stem;if(dl.coverPath&&await F(dl.coverPath).catch(()=>!1)&&added){await cy(st.game.dir,resDir,{action:"preview",name:instName,path:dl.coverPath},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i).catch(()=>{})}nowEnabled=!!added?.enabled;if(autoEnable&&added&&!added.enabled&&!await wt(a.core.deps?.processes??oi).catch(()=>!1)){try{const tog=await cy(st.game.dir,resDir,{action:"toggle",name:instName,enabled:!0},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);if(tog){nowEnabled=!0;const ac=await _wsAssetConflictsFor(tog.library,tog.items,instName).catch(()=>({others:[],sharedAssets:[]}));if(ac.others.length){conflicts=ac.others;conflictAssets=ac.sharedAssets}else{const cur=(tog.items||[]).find(x=>x.name===instName);if(cur?.folder&&!/^(utility|other|功能|其他)$/i.test(cur.folder)){conflicts=(tog.items||[]).filter(x=>x.enabled&&x.name!==instName&&x.folder===cur.folder).map(x=>x.name)}}}}catch(te2){autoEnableErr=String(te2?.message?.en||te2?.message||te2);a.core.deps?.log?.(U(`自动启用 Mod 失败（${instName}）：${autoEnableErr}`,`Auto bật mod «${instName}» thất bại: ${autoEnableErr}`))}}}const instMap=await _wsReadJson(_wsInstFile,{});instMap[String(mod.id)]={version:mod.version||"1.0",updatedAt:mod.updatedAt||"",modName:instName,gbFile:dl.gbFile||"",installedAt:new Date().toISOString()};await _wsWriteJson(_wsInstFile,instMap);a.core.deps?.log?.(U(prevLive?`已自动更新工坊 Mod：${instName}`:`已自动下载并安装工坊 Mod：${instName}`,liveExtracted?`Đã tải mod «${instName}» vào thư viện khi game đang chạy${queuedToggle?" (đã xếp hàng tự bật sau khi thoát game)":""}`:prevLive?`Đã cập nhật mod (giữ nguyên trạng thái bật/tắt): ${instName}`:`Đã tải & cài mod từ kho: ${instName}`));return{ok:!0,updated:!!prevLive,installedInGame:!!liveExtracted,queued:queuedToggle,enabled:nowEnabled,autoEnableErr,conflicts,conflictAssets,queue:await _wsReadQueue(),modId:mod.id,modName:instName,gbFile:dl.gbFile||"",installed:await _wsLiveInstalled()}}finally{await p.rm(archivePath,{force:!0}).catch(()=>{});archivePath!==dl.filePath&&await p.rm(dl.filePath,{force:!0}).catch(()=>{});dl.coverPath&&await p.rm(dl.coverPath,{force:!0}).catch(()=>{})}};'
    'const _wsFlushQueue=async(reason="manual")=>{if(_wsQueueApplying)return{applied:0,failed:0,remaining:await _wsReadQueue(),errors:[],installed:await _wsLiveInstalled()};const q=await _wsReadQueue();if(!q.length)return{applied:0,failed:0,remaining:[],errors:[],installed:await _wsLiveInstalled()};if(await wt(a.core.deps?.processes??oi).catch(()=>!1))return{applied:0,failed:0,remaining:q,skippedRunning:!0,errors:[],installed:await _wsLiveInstalled()};const st=await a.core.status().catch(()=>null);if(!st?.game?.dir)return{applied:0,failed:0,remaining:q,errors:[],installed:await _wsLiveInstalled()};_wsQueueApplying=!0;const rem=[],errs=[];let applied=0;try{const resDir=_wsResDir();for(const op of q){try{if(op.kind==="toggle"){await cy(st.game.dir,resDir,{action:"toggle",name:op.modName,enabled:!!op.enabled},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);applied++}else if(op.kind==="delete"){await cy(st.game.dir,resDir,{action:"delete",name:op.modName},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);if(op.modId){const im=await _wsReadJson(_wsInstFile,{});delete im[String(op.modId)];await _wsWriteJson(_wsInstFile,im)}applied++}else if(op.kind==="priority"){const live=await cy(st.game.dir,resDir,{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);const target=(live.items||[]).find(x=>x.name===op.modName);if(target){const base=target.stem.replace(/(?:_\\d+)?_P$/i,""),newStem=`${base}_${op.priority}_P`;if(newStem!==target.stem){const wasOn=!!target.enabled;if(wasOn)await cy(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!1},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);const modDir=l.join(live.library,target.folder||"",target.name);for(const ext of[".pak",".ucas",".utoc"]){const from=l.join(modDir,target.stem+ext),to=l.join(modDir,newStem+ext);if(await F(from).catch(()=>!1))await p.rename(from,to)}if(wasOn)await cy(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i)}}applied++}else if(op.kind==="extra-toggle"){await _wsExtraSetEnabled(st.game.dir,op.extraId,!!op.enabled);applied++}else if(op.kind==="extra-delete"){await _wsExtraDelete(st.game.dir,op.extraId);applied++}else if(op.kind==="ws-update"){if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached")??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const m=_wsMergedItems.find(x=>x.id===op.modId);if(m){await _wsInstallOne(m,!!op.autoEnable);applied++}}}catch(err){const msg=String(err?.message?.en||err?.message||err);errs.push(`${op.modName||op.modId||op.extraId}: ${msg}`);rem.push(op)}}await _wsWriteQueue(rem);const installed=await _wsLiveInstalled();const summary={reason,applied,failed:errs.length,remaining:rem,errors:errs,installed};if(applied>0||errs.length>0){a.core.deps?.log?.(U(`已自动应用排队 Mod 变更：成功 ${applied}，失败 ${errs.length}`,`Đã tự động áp dụng hàng đợi mod (${reason}): thành công ${applied}${errs.length?`, lỗi ${errs.length}`:""}.`));try{e()?.webContents?.send("silver:mod-queue-applied",summary)}catch{}}return summary}finally{_wsQueueApplying=!1}};'
    'const _wsApplyAndRestart=async(useFast=!0)=>{if(_wsQueueRestarting)throw new Error("Đang thực hiện áp dụng & khởi động lại game…");_wsQueueRestarting=!0;try{const psFn=a.core.deps?.processes??oi,waitExit=async ms=>{const until=Date.now()+ms;while(Date.now()<until){mi=void 0;if(!await wt(psFn).catch(()=>!0))return!0;await new Promise(q=>setTimeout(q,250))}mi=void 0;return!await wt(psFn).catch(()=>!0)};mi=void 0;if(await wt(psFn).catch(()=>!1)){for(const exe of Zp){await gp("taskkill.exe",["/IM",exe],{windowsHide:!0,timeout:5e3}).catch(()=>{})}let exited=await waitExit(3500);if(!exited){for(const exe of Zp){await gp("taskkill.exe",["/F","/IM",exe,"/T"],{windowsHide:!0,timeout:6e3}).catch(()=>{})}exited=await waitExit(5000)}if(!exited)throw new Error("Không thể đóng game Silver Palace tự động — hãy đóng game thủ công rồi thử lại.")}mi=void 0;const psAfter=await psFn().catch(()=>new Set);for(const exe of[...psAfter].filter(q=>Jp.test(q))){await gp("taskkill.exe",["/F","/IM",exe,"/T"],{windowsHide:!0,timeout:6e3}).catch(()=>{})}mi=void 0;await new Promise(q=>setTimeout(q,400));mi=void 0;const summary=await _wsFlushQueue("apply-restart");mi=void 0;let relaunched=!1,fastLaunch=!1,launchErr="";try{const hp=a.core._helperExe?.(),canFast=useFast&&!!hp&&await F(hp).catch(()=>!1);if(!canFast)await _wsLaunchEnabledTools().catch(()=>{});const lr=canFast?await a.core.fastLaunch():await a.core.launch();relaunched=!0,fastLaunch=!!lr?.fastLaunch}catch(le){launchErr=String(le?.message?.en||le?.message||le)}a.core.deps?.log?.(U(`已执行一键应用并重启游戏：应用 ${summary.applied} 项${launchErr?`，启动提示：${launchErr}`:""}`,`Đã áp dụng ${summary.applied} thay đổi mod${relaunched?(fastLaunch?" và khởi động lại siêu nhanh (Rust FastLaunch)":" và mở lại Silver Palace"):launchErr?` (chưa mở lại được game: ${launchErr})`:""}.`));return{...summary,relaunched,fastLaunch,launchErr}}finally{_wsQueueRestarting=!1}};'
    't("silver:mod-queue-get",async()=>({items:await _wsReadQueue(),applying:_wsQueueApplying||_wsQueueRestarting,gameRunning:await wt(a.core.deps?.processes??oi).catch(()=>!1)})),'
    't("silver:mod-queue-remove",async o=>{const req=u.z.object({id:u.z.string().optional(),clearAll:u.z.boolean().optional()}).parse(o??{});const q=req.clearAll?[]:(await _wsReadQueue()).filter(x=>x.id!==req.id);await _wsWriteQueue(q);return{items:q,applying:_wsQueueApplying||_wsQueueRestarting,gameRunning:await wt(a.core.deps?.processes??oi).catch(()=>!1)}}),'
    't("silver:mod-queue-flush",async()=>_wsFlushQueue("manual")),'
    't("silver:mod-queue-apply-restart",async o=>{const req=u.z.object({useFast:u.z.boolean().optional()}).parse(o??{});return _wsApplyAndRestart(req.useFast!==!1)}),'
    't("silver:mod-conflicts",async()=>{const st=await a.core.status().catch(()=>null);if(!st?.game?.dir)return{groups:[],scannedCount:0,elapsedMs:0};const live=await cy(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);return _wsComputeConflicts(live.library,live.items)}),'
    '_wsReadQueue().then(q=>{q.length&&_wsEnsureQueueWatcher()}).catch(()=>{});'
    't("silver:workshop-install",async o=>{const req=u.z.object({modId:u.z.number().int().positive(),autoEnable:u.z.boolean().optional()}).parse(o);if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached")??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const mod=_wsMergedItems.find(x=>x.id===req.modId);if(!mod)throw new Error("Không tìm thấy mod trong kho. Hãy làm mới danh sách.");return _wsInstallOne(mod,!!req.autoEnable)}),'
    't("silver:workshop-toggle",async o=>{const req=u.z.object({modId:u.z.number().int().positive(),enabled:u.z.boolean()}).parse(o);const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const liveInst=await _wsLiveInstalled(),rec=liveInst[String(req.modId)];if(!rec)throw new Error("Mod chưa được cài trong thư viện.");if(await wt(a.core.deps?.processes??oi).catch(()=>!1)){const queue=await _wsEnqueue(rec.kind==="extra"&&rec.extraId?{kind:"extra-toggle",modId:req.modId,extraId:rec.extraId,modName:rec.modName,enabled:req.enabled}:{kind:"toggle",modId:req.modId,modName:rec.modName,enabled:req.enabled});return{ok:!0,queued:!0,enabled:req.enabled,modName:rec.modName,conflicts:[],queue,installed:liveInst}}if(rec.kind==="extra"&&rec.extraId){await _wsExtraSetEnabled(st.game.dir,rec.extraId,req.enabled);return{ok:!0,queued:!1,enabled:req.enabled,modName:rec.modName,conflicts:[],queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}const after=await cy(st.game.dir,_wsResDir(),{action:"toggle",name:rec.modName,enabled:req.enabled},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);let conflicts=[],conflictAssets=[];if(req.enabled){const ac=await _wsAssetConflictsFor(after.library,after.items,rec.modName).catch(()=>({others:[],sharedAssets:[]}));if(ac.others.length){conflicts=ac.others;conflictAssets=ac.sharedAssets}else{const cur=(after.items||[]).find(x=>x.name===rec.modName);if(cur?.folder&&!/^(utility|other|功能|其他)$/i.test(cur.folder)){conflicts=(after.items||[]).filter(x=>x.enabled&&x.name!==rec.modName&&x.folder===cur.folder).map(x=>x.name)}}}return{ok:!0,queued:!1,enabled:req.enabled,modName:rec.modName,conflicts,conflictAssets,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}),'
    't("silver:workshop-uninstall",async o=>{const req=u.z.object({modId:u.z.number().int().positive()}).parse(o);const st=await a.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const liveInst=await _wsLiveInstalled(),rec=liveInst[String(req.modId)];if(!rec)throw new Error("Mod không còn trong thư viện.");if(await wt(a.core.deps?.processes??oi).catch(()=>!1)){const queue=await _wsEnqueue(rec.kind==="extra"&&rec.extraId?{kind:"extra-delete",modId:req.modId,extraId:rec.extraId,modName:rec.modName}:{kind:"delete",modId:req.modId,modName:rec.modName});return{ok:!0,queued:!0,modName:rec.modName,queue,installed:liveInst}}if(rec.kind==="extra"&&rec.extraId){await _wsExtraDelete(st.game.dir,rec.extraId);return{ok:!0,queued:!1,modName:rec.modName,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}await cy(st.game.dir,_wsResDir(),{action:"delete",name:rec.modName},void 0,void 0,m=>L.shell.openPath(m),_y,m=>L.shell.trashItem(m),i);const im=await _wsReadJson(_wsInstFile,{});delete im[String(req.modId)];await _wsWriteJson(_wsInstFile,im);return{ok:!0,queued:!1,modName:rec.modName,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}),'
    't("silver:workshop-auto-download",async o=>{const req=u.z.object({mode:u.z.enum(["installed-updates","notice","updates","all"]).default("updates"),limit:u.z.number().int().min(1).max(60).optional()}).parse(o??{});const[snap,extra]=await Promise.all([s.snapshot??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null).then(c=>c??_wsFetchExtra(!1))]);const merged=await _wsMergeAndOverlay(snap,extra);const items=merged?.items||[];const instMap=await _wsLiveInstalled();if(!items.length)return{ok:!0,mode:req.mode,skippedRunning:!1,downloaded:0,skipped:0,failed:0,total:0,installed:instMap};if(req.mode==="installed-updates"&&await wt(a.core.deps?.processes??oi).catch(()=>!1))return{ok:!0,mode:req.mode,skippedRunning:!0,downloaded:0,skipped:0,failed:0,total:0,installed:instMap};const hasNxKey=!!(await _wsGetNexusKey());const isOutdated=(m,rec)=>!!rec&&(rec.version!==(m.version||"1.0")||(!!m.updatedAt&&rec.updatedAt!==m.updatedAt));const canDl=m=>!!_wsGbUrl(m)||(hasNxKey&&!!m.nexusModId);const needs=m=>{if(m.dupOfModulus)return!1;if(!canDl(m))return!1;const rec=instMap[String(m.id)];return!rec||isOutdated(m,rec)};let cands=[];if(req.mode==="installed-updates"){cands=items.filter(m=>canDl(m)&&isOutdated(m,instMap[String(m.id)]))}else if(req.mode==="notice"){const ids=new Set([...(snap?.notice?.added||[]).map(x=>x.id),...(snap?.notice?.updated||[]).map(x=>x.id)]);cands=items.filter(m=>ids.has(m.id)&&needs(m))}else if(req.mode==="updates"){const ids=new Set([...(snap?.notice?.added||[]).map(x=>x.id),...(snap?.notice?.updated||[]).map(x=>x.id)]);cands=items.filter(m=>ids.has(m.id)&&needs(m));if(!cands.length){const lim=req.limit??5;cands=items.filter(needs).sort((x,y)=>(y.updatedAt||"").localeCompare(x.updatedAt||"")||y.id-x.id).slice(0,lim)}}else{cands=items.filter(needs)}let downloaded=0,skipped=0,failed=0,lastInst=instMap;for(const mod of cands){try{const r=await _wsInstallOne(mod,!1);r.ok?(downloaded++,lastInst=r.installed):skipped++}catch(err){failed++,a.core.deps?.log?.(U(`自动下载/更新 Mod 失败（${mod.id}）：${err?.message||err}`,`Tải/cập nhật mod #${mod.id} thất bại: ${err?.message||err}`))}}return{ok:!0,mode:req.mode,skippedRunning:!1,downloaded,skipped,failed,total:cands.length,installed:lastInst}});'
)
cjs = cjs[:i_wss] + ws_ipc_block + cjs[i_wse:]

# 1i. Native UE5 SpLocalContent support for pure .pak mods (MoreLikeAAA, Anti-Dither, Lua script PAKs)
#     + auto-close idle official launcher processes (SilverPalaceLauncherGlobal / MonitorGlobal) when game is closed
cy_helpers_anchor = 'const f=await me(l.join(h,"Content/Paks",Hh)),w=await me(l.join(h,"Content/Paks",Hg)),'
cy_helpers_inject = (
    '_spLocalRoot=l.join(h,"Mods","SpLocalContent"),'
    '_spLocalPlugin=l.join(_spLocalRoot,"SpLocalContent.uplugin"),'
    '_spLocalPaks=l.join(_spLocalRoot,"Content","Paks","WindowsClient"),'
    '_spIsPurePak=arr=>Array.isArray(arr)&&arr.length===1&&l.extname(arr[0]).toLowerCase()===".pak",'
    '_spEnsurePlugin=async()=>{await p.mkdir(_spLocalPaks,{recursive:!0});if(!await F(_spLocalPlugin).catch(()=>!1))await p.writeFile(_spLocalPlugin,JSON.stringify({FileVersion:3,Version:1,VersionName:"1.0.0.31",FriendlyName:"Silver Palace Local Content",EnabledByDefault:!0,CanContainContent:!0},null,4)+"\\r\\n","utf8")},'
    '_spPureMatch=async srcPak=>{const dst=l.join(_spLocalPaks,l.basename(srcPak));if(!await F(dst).catch(()=>!1))return!1;try{const r0=await p.stat(srcPak,{bigint:!0}),c0=await p.stat(dst,{bigint:!0});if(r0.dev===c0.dev&&r0.ino===c0.ino)return!0;const h1=await te(srcPak);return!!h1&&h1===await te(dst)}catch{return!1}},'
    '_spCloseIdleLauncher=async()=>{const ps=await i().catch(()=>new Set);if(ew(ps)||!tw(ps))return;for(const exe of[...ps].filter(q=>Jp.test(q))){await gp("taskkill.exe",["/F","/IM",exe,"/T"],{windowsHide:!0,timeout:6e3}).catch(()=>{})}mi=void 0;await new Promise(q=>setTimeout(q,350));mi=void 0},'
)
if '_spLocalRoot=l.join(h,"Mods","SpLocalContent")' not in cjs:
    assert cjs.count(cy_helpers_anchor) == 1, "cy() helpers anchor not found"
    cjs = cjs.replace(cy_helpers_anchor, cy_helpers_anchor + cy_helpers_inject, 1)

cy_enabled_old = 'P=await ie(W)&&zs(await Ft(W))||!j&&await Ma(O,await T(w,_)),'
cy_enabled_new = 'P=(_spIsPurePak(O)?await _spPureMatch(O[0]):!1)||await ie(W)&&zs(await Ft(W))||!j&&await Ma(O,await T(w,_)),'
if cy_enabled_new not in cjs:
    assert cjs.count(cy_enabled_old) == 1, "cy() enabled check anchor not found"
    cjs = cjs.replace(cy_enabled_old, cy_enabled_new, 1)

cy_launcher_old = 'return ze(d,async()=>{if(tw(await i()))throw new Error("请先关闭白银之城官方启动器。");'
cy_launcher_new = 'return ze(d,async()=>{if(tw(await i())){await _spCloseIdleLauncher();if(tw(await i()))throw new Error("请先关闭白银之城官方启动器。");}'
if cy_launcher_new not in cjs:
    assert cjs.count(cy_launcher_old) == 1, "cy() launcher guard anchor not found"
    cjs = cjs.replace(cy_launcher_old, cy_launcher_new, 1)

cy_enable_conflict_old = 'if(await se(_))throw new Error("游戏目录已有同名文件夹，请先检查。");'
cy_enable_conflict_new = 'if(await se(_)&&!(_spIsPurePak(O)&&await Ma(O,_,!0)))throw new Error("游戏目录已有同名文件夹，请先检查。");'
if cy_enable_conflict_new not in cjs:
    assert cjs.count(cy_enable_conflict_old) == 1, "cy() enable conflict anchor not found"
    cjs = cjs.replace(cy_enable_conflict_old, cy_enable_conflict_new, 1)

cy_enable_write_old = 'await p.mkdir(l.parse(_).dir,{recursive:!0});const W=await p.mkdtemp(l.join(a,".sp-enable-"));try{for(const P of O){const C=await T(W,l.basename(P));await p.link(P,C).catch(()=>p.copyFile(P,C,re.constants.COPYFILE_EXCL))}await p.rename(W,_)}finally{await p.rm(W,{recursive:!0,force:!0})}'
cy_enable_write_prev = 'if(_spIsPurePak(O)){if(await se(_)&&await Ma(O,_,!0))await p.rm(_,{recursive:!0,force:!0}).catch(()=>{});await _spEnsurePlugin();const dst=l.join(_spLocalPaks,l.basename(O[0]));if(await se(dst)&&!await _spPureMatch(O[0]))throw new Error("SpLocalContent đã có tệp .pak trùng tên khác nội dung, hãy kiểm tra trước.");if(!await F(dst).catch(()=>!1))await p.link(O[0],dst).catch(()=>p.copyFile(O[0],dst,re.constants.COPYFILE_EXCL));return}await p.mkdir(l.parse(_).dir,{recursive:!0});const W=await p.mkdtemp(l.join(a,".sp-enable-"));try{for(const P of O){const C=await T(W,l.basename(P));await p.link(P,C).catch(()=>p.copyFile(P,C,re.constants.COPYFILE_EXCL))}await p.rename(W,_)}finally{await p.rm(W,{recursive:!0,force:!0})}'
cy_enable_write_new = 'if(_spIsPurePak(O)){if(await se(_)&&await Ma(O,_,!0))await p.rm(_,{recursive:!0,force:!0}).catch(()=>{});await _spEnsurePlugin();const dst=l.join(_spLocalPaks,l.basename(O[0]));if(await se(dst)&&!await _spPureMatch(O[0]))await p.rm(dst,{force:!0}).catch(()=>{});if(!await F(dst).catch(()=>!1))await p.link(O[0],dst).catch(()=>p.copyFile(O[0],dst));return}await p.mkdir(l.parse(_).dir,{recursive:!0});const W=await p.mkdtemp(l.join(a,".sp-enable-"));try{for(const P of O){const C=await T(W,l.basename(P));await p.link(P,C).catch(()=>p.copyFile(P,C,re.constants.COPYFILE_EXCL))}await p.rename(W,_)}finally{await p.rm(W,{recursive:!0,force:!0})}'
if cy_enable_write_new not in cjs:
    if cy_enable_write_prev in cjs:
        cjs = cjs.replace(cy_enable_write_prev, cy_enable_write_new, 1)
    else:
        assert cjs.count(cy_enable_write_old) == 1, "cy() enable write anchor not found"
        cjs = cjs.replace(cy_enable_write_old, cy_enable_write_new, 1)

cy_disable_old = 'const P=await se(O);if(P&&!await Ma(W,O,!A))throw new Error("游戏副本已变化，取消移除。");if(A){if(!r)throw new Error("系统回收站不可用，已取消删除。");try{await r(_)}catch{throw new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")}}if(P)try{await p.rm(O,{recursive:!0})}catch(C){throw A?new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。"):C}'
cy_disable_prev = 'const P=await se(O),spDst=_spIsPurePak(W)?l.join(_spLocalPaks,l.basename(W[0])):"",spOn=!!(spDst&&await F(spDst).catch(()=>!1));if(P&&!await Ma(W,O,!A))throw new Error("游戏副本已变化，取消移除。");if(spOn&&!await _spPureMatch(W[0]))throw new Error("Tệp trong SpLocalContent đã bị thay đổi bên ngoài, hủy thao tác gỡ.");if(A){if(!r)throw new Error("系统回收站不可用，已取消删除。");try{await r(_)}catch{throw new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")}}if(P)try{await p.rm(O,{recursive:!0})}catch(C){throw A?new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。"):C}if(spOn)try{await p.rm(spDst,{force:!0})}catch(C){throw A?new Error("Đã chuyển bản gốc vào Thùng rác, nhưng không thể dọn bản sao trong SpLocalContent."):C}'
cy_disable_new = 'const P=await se(O),spDst=_spIsPurePak(W)?l.join(_spLocalPaks,l.basename(W[0])):"",spOn=!!(spDst&&await F(spDst).catch(()=>!1));if(P&&!await Ma(W,O,!A))throw new Error("游戏副本已变化，取消移除。");if(A){if(!r)throw new Error("系统回收站不可用，已取消删除。");try{await r(_)}catch{throw new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")}}if(P)try{await p.rm(O,{recursive:!0})}catch(C){throw A?new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。"):C}if(spOn)try{await p.rm(spDst,{force:!0})}catch(C){throw A?new Error("Đã chuyển bản gốc vào Thùng rác, nhưng không thể dọn bản sao trong SpLocalContent."):C}'
if cy_disable_new not in cjs:
    if cy_disable_prev in cjs:
        cjs = cjs.replace(cy_disable_prev, cy_disable_new, 1)
    else:
        assert cjs.count(cy_disable_old) == 1, "cy() disable anchor not found"
        cjs = cjs.replace(cy_disable_old, cy_disable_new, 1)

cy_preset_old = 'for(const _ of I.off){const O=await Ft(await y(g,_.folder??"",_.name),!1);if(!await Ma(O,await y(f,_.folder??"",_.name),!0))throw new Error("游戏副本已变化："+_.name)}'
cy_preset_new = 'for(const _ of I.off){const O=await Ft(await y(g,_.folder??"",_.name),!1);if(!await Ma(O,await y(f,_.folder??"",_.name),!0)&&!(_spIsPurePak(O)&&await _spPureMatch(O[0])))throw new Error("游戏副本已变化："+_.name)}'
if cy_preset_new not in cjs:
    assert cjs.count(cy_preset_old) == 1, "cy() preset off check anchor not found"
    cjs = cjs.replace(cy_preset_old, cy_preset_new, 1)

# 1j. Flush any pending in-game mod queue right before launching Silver Palace (both standard launch & Rust FastLaunch)
#     and auto-start enabled standalone companion tool mods on standard launch (FastLaunch starts them elevated in Rust)
_l_launch_new = 't(J.launch,async()=>{await _wsFlushQueue("pre-launch").catch(()=>{});await _wsLaunchEnabledTools().catch(()=>{});if(a.core.game?.layout?.binDir)await a.core._consolidateInGameOverlays(a.core.game.layout.binDir).catch(()=>{});return a.core.launch()})'
if _l_launch_new not in cjs:
    for _l_prev in [
        't(J.launch,async()=>{await _wsFlushQueue("pre-launch").catch(()=>{});await _wsLaunchEnabledTools().catch(()=>{});return a.core.launch()})',
        't(J.launch,async()=>{await _wsFlushQueue("pre-launch").catch(()=>{});return a.core.launch()})',
        't(J.launch,()=>a.core.launch())',
    ]:
        if _l_prev in cjs:
            cjs = cjs.replace(_l_prev, _l_launch_new, 1)
            break
    assert _l_launch_new in cjs, "Launch flush anchor not found"

_l_fast_new = 't(J.fastLaunch,async()=>{await _wsFlushQueue("pre-launch").catch(()=>{});return a.core.fastLaunch()})'
if _l_fast_new not in cjs:
    assert cjs.count('t(J.fastLaunch,()=>a.core.fastLaunch())') == 1, "FastLaunch flush anchor not found"
    cjs = cjs.replace('t(J.fastLaunch,()=>a.core.fastLaunch())', _l_fast_new, 1)

# 1k. Queue toggle / delete / archive cleanly inside J.mods when Silver Palace is running
jm_old = 'const h=l.resolve(L.app.isPackaged?process.resourcesPath:l.resolve(L.app.getAppPath(),"resources"),"silver"),f=!d&&(r.action==="folder"||r.action==="archive");return cy(c.game.dir,h,f?{action:"list"}:r,d,void 0,w=>L.shell.openPath(w),_y,w=>L.shell.trashItem(w),i)'
jm_new = 'const h=l.resolve(L.app.isPackaged?process.resourcesPath:l.resolve(L.app.getAppPath(),"resources"),"silver"),f=!d&&(r.action==="folder"||r.action==="archive");if(!f&&await wt(a.core.deps?.processes??oi).catch(()=>!1)){if(r.action==="toggle"||r.action==="delete"){const live=await cy(c.game.dir,h,{action:"list"},void 0,void 0,w=>L.shell.openPath(w),_y,w=>L.shell.trashItem(w),i),queue=await _wsEnqueue(r.action==="toggle"?{kind:"toggle",modName:r.name,enabled:!!r.enabled}:{kind:"delete",modName:r.name});return{...live,queued:!0,queue}}if(r.action==="archive"&&d){await _wsExtractPakToLib(c.game.dir,h,d,null,r.folder||"");const live=await cy(c.game.dir,h,{action:"list"},void 0,void 0,w=>L.shell.openPath(w),_y,w=>L.shell.trashItem(w),i);return{...live,installedInGame:!0,queue:await _wsReadQueue()}}}return cy(c.game.dir,h,f?{action:"list"}:r,d,void 0,w=>L.shell.openPath(w),_y,w=>L.shell.trashItem(w),i)'
if jm_new not in cjs:
    assert cjs.count(jm_old) == 1, "J.mods in-game queue anchor not found"
    cjs = cjs.replace(jm_old, jm_new, 1)

# 1l. Deploy & track clean-room Rust sp_pak_mount.asi inside Everlight\Modules\ (fixes Global v1.0.1.16+ not auto-mounting SilverPalaceMods)
br_old = '["Everlight/Configuration/Everlight.sig",l.join(t,"Configuration/Everlight.sig")]]}'
br_new = '["Everlight/Configuration/Everlight.sig",l.join(t,"Configuration/Everlight.sig")],["Everlight/Modules/sp_pak_mount.asi",l.join(t,"Modules/sp_pak_mount.asi")]]}'
if br_new not in cjs:
    assert cjs.count(br_old) == 1, "Br() Everlight.sig anchor not found"
    cjs = cjs.replace(br_old, br_new, 1)

zg_new = 'const Zg={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],"Everlight/Modules/sp_pak_mount.asi":["d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51","7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05","b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115"]};'
if zg_new not in cjs:
    for zg_prev in [
        'const Zg={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],"Everlight/Modules/sp_pak_mount.asi":["d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51","7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05"]};',
        'const Zg={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],"Everlight/Modules/sp_pak_mount.asi":["d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51"]};',
        'const Zg={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"]};',
    ]:
        if zg_prev in cjs:
            cjs = cjs.replace(zg_prev, zg_new, 1)
            break
    assert zg_new in cjs, "Zg old-hash map anchor not found"

# Disable redundant filter addon deployment (ReShade d3d12.dll handles Ctrl+[ / Ctrl+] natively; native DLSS5 NR + MFG Unlock UIs stay clean & live)
cjs = cjs.replace('const nh="silvernia-hub.addon64";', 'const nh="sp-filters.addon64";', 1)
cjs = cjs.replace('addon:l.join(t.resourcesDir,"addons","silvernia-hub.addon64")', 'addon:""', 1)
cjs = cjs.replace('addon:l.join(t.resourcesDir,"addons","sp-filters.addon64")', 'addon:""', 1)
assert 'addon:""' in cjs, "filter addon disablement failed"

hn_rm_old = 'for(const g of[l.join(i,"Configuration"),l.join(i,"Plugins"),i])await p.rmdir(g).catch(()=>{});'
hn_rm_new = 'for(const g of[l.join(i,"Configuration"),l.join(i,"Plugins"),l.join(i,"Modules"),i])await p.rmdir(g).catch(()=>{});'
if hn_rm_new not in cjs:
    assert cjs.count(hn_rm_old) == 1, "hn() cleanup dirs anchor not found"
    cjs = cjs.replace(hn_rm_old, hn_rm_new, 1)

xg_old = 'return o?"recorded":r?"not-recorded":"unknown";'
xg_new = '{if(o)return"recorded";if(r){const _ml=l.join(l.dirname(a),"sp_pak_mount.log"),_mt=await p.readFile(_ml,"utf8").catch(()=>"");if(/(?:newly_mounted=[1-9]|already_mounted=[1-9]|Mount\\([^)]+\\) .+-> OK)/i.test(_mt))return"recorded";return"not-recorded"}return"unknown"};'
if xg_new not in cjs:
    assert cjs.count(xg_old) == 1, "Xg() scanStatus anchor not found"
    cjs = cjs.replace(xg_old, xg_new, 1)

# 1k. Silvernia Launcher rebrand, lock edition to Silver Palace (keep appName="SilverPalaceToolbox" to preserve %APPDATA% userData!) & force Vietnamese ("en")
ss_start = 'const ss={'
ss_end = 'function Wf(a,e){'
assert ss_start in cjs and ss_end in cjs, "ss / Wf edition anchors not found"
i_sss = cjs.index(ss_start)
i_sse = cjs.index(ss_end, i_sss)
new_ss_block = (
    'const ss={'
    'azur:{name:{zh:"Silvernia Launcher",en:"Silvernia Launcher"},appName:"SilverPalaceToolbox",appId:"com.talya1412.silvernia-launcher",exe:"SilverniaLauncher.exe"},'
    'silver:{name:{zh:"Silvernia Launcher",en:"Silvernia Launcher"},appName:"SilverPalaceToolbox",appId:"com.talya1412.silvernia-launcher",exe:"SilverniaLauncher.exe"}'
    '},xr=a=>a==="azur"||a==="silver";'
    'function Gf(a){return"silver"}'
    'function T1(a,e,t,s){return"silver"}'
    'function I1(a,e){return"silver"}'
)
cjs = cjs[:i_sss] + new_ss_block + cjs[i_sse:]

cjs = cjs.replace('backgroundColor:"#fdf3dc",title:ss[_s].name.zh,', 'backgroundColor:"#14100d",title:ss[_s].name.en,', 1)
cjs = cjs.replace('relaunchDisplayName:t.name.zh', 'relaunchDisplayName:t.name.en', 1)

# 1m. Enable sandboxed <webview> for embedded SilverPalaceTools & Wiki Viet Nam workspaces + native Live-Map DisplayMedia capture (100% idempotent!)
wp_old = 'contextIsolation:!0,sandbox:!0,nodeIntegration:!1,webSecurity:!0,spellcheck:!1,devTools:!L.app.isPackaged'
wp_new = 'contextIsolation:!0,sandbox:!0,nodeIntegration:!1,webSecurity:!0,webviewTag:!0,spellcheck:!1,devTools:!L.app.isPackaged'
if wp_old in cjs:
    cjs = cjs.replace(wp_old, wp_new, 1)
assert 'webviewTag:!0' in cjs, "BrowserWindow webviewTag patch failed"

wv_hook_start = 'Dd&&a.webContents.once("did-finish-load",()=>{G1(a,Dd)}),'
wv_hook_end   = 'a.webContents.setWindowOpenHandler(()=>({action:"deny"})),'
assert wv_hook_start in cjs and wv_hook_end in cjs, "BrowserWindow webview hook anchors not found"
i_wvs = cjs.index(wv_hook_start) + len(wv_hook_start)
i_wve = cjs.index(wv_hook_end, i_wvs)
wv_hook_code = (
    '(()=>{const _ok=u2=>{try{const p2=new URL(u2),h=p2.hostname.toLowerCase();return p2.protocol==="https:"&&(h==="silverpalacetools.com"||h.endsWith(".silverpalacetools.com")||h==="silverpalacewikivietnam.com"||h.endsWith(".silverpalacewikivietnam.com"))}catch{return!1}},'
    '_auth=u2=>{try{const p2=new URL(u2),h=p2.hostname.toLowerCase();return p2.protocol==="https:"&&/(?:^|\\.)(?:accounts\\.google\\.com|discord\\.com|discordapp\\.com|github\\.com|facebook\\.com)$/i.test(h)}catch{return!1}};'
    'a.webContents.on("will-attach-webview",(ev,wp,pr)=>{delete wp.preload,wp.nodeIntegration=!1,wp.contextIsolation=!0,wp.sandbox=!0,wp.webSecurity=!0,_ok(pr.src)||ev.preventDefault()});'
    'a.webContents.on("did-attach-webview",(ev,wc)=>{wc.setWindowOpenHandler(({url:u2})=>_ok(u2)?(wc.loadURL(u2),{action:"deny"}):_auth(u2)?{action:"allow"}:(/^https?:\\/\\//i.test(u2)&&L.shell.openExternal(u2).catch(()=>{}),{action:"deny"}))});'
    'const _ses=L.session.fromPartition("persist:silvernia-web");'
    'if(!_ses.__spWebInit){_ses.__spWebInit=!0;_ses.setPermissionRequestHandler((wc,perm,cb)=>cb(["clipboard-read","clipboard-sanitized-write","display-capture","media","fullscreen"].includes(perm)));'
    'typeof _ses.setDisplayMediaRequestHandler==="function"&&_ses.setDisplayMediaRequestHandler((req,cb)=>{L.desktopCapturer.getSources({types:["window","screen"]}).then(srcs=>{const g=srcs.find(x=>/silver\\s*palace/i.test(x.name)&&!/silvernia|launcher/i.test(x.name))||srcs.find(x=>/silver\\s*palace/i.test(x.name))||srcs.find(x=>String(x.id||"").startsWith("screen:"))||srcs[0];cb(g?{video:g}:{})}).catch(()=>cb({}))})}})(),'
)
cjs = cjs[:i_wvs] + wv_hook_code + cjs[i_wve:]
old_wr_lang = 'await a.load(),a.value.lang||await a.setLang(L.app.getLocale().toLowerCase().startsWith("zh")?"zh":"en");'
new_wr_lang = 'await a.load(),a.value.lang!=="en"&&await a.setLang("en");'
if old_wr_lang in cjs:
    cjs = cjs.replace(old_wr_lang, new_wr_lang, 1)
assert new_wr_lang in cjs, "whenReady lang force anchor not found"

cjs_path.write_text(cjs, "utf8")
print("Patched localized-index.cjs (Silvernia Launcher v1.7.5 + Rust sp-helper.exe FastLaunch + sp_pak_mount.asi + Viet Hoa + SpLocalContent + Workshop)")

# === 2. Patch localized-index-dbcWqAnE.js (Renderer UI, v1.7.5) ===
js_path = Path("localized-index-dbcWqAnE.js")
js = js_path.read_text("utf8")
nl = "\r\n" if "\r\n" in js[:5000] else "\n"

# 2a. Renderer schema
old_schema = '  compatPanel: boolean()\n}).strict();'
new_schema = '  compatPanel: boolean(),\n  mfgUnlock: boolean().optional(),\n  mfgMultiplier: number().int().min(2).max(6).optional(),\n  mfgDynamic: boolean().optional()\n}).strict();'
if 'mfgMultiplier: number().int().min(2).max(6)' not in js:
    t_old = old_schema.replace("\n", nl)
    assert t_old in js, "renderer schema anchor not found"
    js = js.replace(t_old, new_schema.replace("\n", nl), 1)

# 2b. HomePage MFG 6x quick switch (idempotent between handleFgToggle & ReShade filter)
home_mfg_block = '''      (status.mfgAddon || status.mfgBundled) && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("MFG 多帧生成 (Ada 6×)", "MFG 6× (RTX 40 Ada)"),
          hotkey: !status.mfgAddon
            ? t2("安装", "Cài đặt")
            : !status.mfgPatched
              ? t2("补丁", "Vá VRAM")
              : s.mfgUnlock
                ? (s.mfgDynamic ? `DMFG ${s.mfgMultiplier ?? 6}×` : `${s.mfgMultiplier ?? 6}×`)
                : t2("配置", "Cấu hình"),
          hotkeyMuted: !status.mfgAddon || !s.mfgUnlock,
          hotkeyTitle: t2("点击前往画质页安装或调整 2×–6× 倍率与动态 MFG", "Nhấp để cài đặt hoặc chỉnh bội số 2×–6× và Dynamic MFG trong mục DLSS5 & FG"),
          onHotkeyClick: () => setPage("frame"),
          checked: dlssReady && !!status.mfgAddon && !!s.mfgUnlock,
          muted: !dlssReady || !status.mfgAddon,
          disabled: busyOrRunning,
          onChange: (v) => {
            if (!status.mfgAddon) {
              setPage("frame");
              return;
            }
            void saveSettings$1(v ? { mfgUnlock: true, frameGen: false } : { mfgUnlock: false });
          }
        }
      ),'''

home_start_anchor = '          onChange: (v) => void handleFgToggle(v)\n        }\n      ),'
home_end_anchor   = '      /* @__PURE__ */ jsxRuntimeExports.jsx(\n        HomeSwitch,\n        {\n          label: t2("ReShade 画面滤镜",'
hs = home_start_anchor.replace("\n", nl)
he = home_end_anchor.replace("\n", nl)
assert hs in js and he in js, "HomePage start/end anchors not found"
i_hs = js.index(hs) + len(hs)
i_he = js.index(he, i_hs)
js = js[:i_hs] + nl + home_mfg_block.replace("\n", nl) + nl + js[i_he:]

# 2c. FramePage$1 state + action handlers (idempotent between panelKey and switchSource)
fp_start = '  const panelKey = keyLabel$1(parseKeySpec$1(s.panelKey), "Home");'
fp_end   = '  const switchSource = async (next) => {'
assert fp_start in js and fp_end in js, "FramePage handler start/end anchors not found"
i_fps = js.index(fp_start) + len(fp_start)
i_fpe = js.index(fp_end, i_fps)

# Put viRemote + viCfg React state right after `const setPage = useStore((s2) => s2.setPage);` inside FramePage$1
fp_fn_pos = js.index('function FramePage$1()')
fp_setpage = '  const setPage = useStore((s2) => s2.setPage);'
fp_sp_pos = js.index(fp_setpage, fp_fn_pos)
if 'const [viRemote, setViRemote] = reactExports.useState(null);' not in js[fp_fn_pos:fp_fn_pos + 600]:
    js = js[:fp_sp_pos + len(fp_setpage)] + nl + '  const [viRemote, setViRemote] = reactExports.useState(null);' + js[fp_sp_pos + len(fp_setpage):]
if 'const [viCfg, setViCfg] = reactExports.useState(null);' not in js[fp_fn_pos:fp_fn_pos + 1200]:
    vi_r_anchor = '  const [viRemote, setViRemote] = reactExports.useState(null);'
    vi_r_pos = js.index(vi_r_anchor, fp_fn_pos) + len(vi_r_anchor)
    vi_cfg_state = nl + '  const [viCfg, setViCfg] = reactExports.useState(null);' + nl + '  const [viCfgBusy, setViCfgBusy] = reactExports.useState(false);' + nl + '  reactExports.useEffect(() => { window.silver?.viConfigGet?.().then((r) => { if (r?.ok && r.value) setViCfg(r.value); }).catch(() => {}); }, [status?.game?.dir, status?.viInstalled]);'
    js = js[:vi_r_pos] + vi_cfg_state + js[vi_r_pos:]
i_fps = js.index(fp_start) + len(fp_start)
i_fpe = js.index(fp_end, i_fps)

frame_handlers_extra = '''
  const installMfg6xPack = async () => {
    if (locked) return;
    const toastId = useStore.getState().showToast(
      "loading",
      t2("正在部署 MFG 6× 与显存解锁补丁…", "Đang cài MFG 6× + bỏ giới hạn VRAM…")
    );
    const res = await run(
      t2("正在安装 MFG 6× 组件包…", "Đang cài gói MFG 6×…"),
      () => window.silver.installMfg6x()
    );
    if (res) {
      const msg = t2("MFG 6× + 显存解锁已安装完成，原文件已备份。", "Đã cài xong MFG 6× + bỏ giới hạn VRAM (đã sao lưu tệp gốc).");
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2800);
    } else {
      useStore.getState().clearToast(toastId);
    }
  };
  const uninstallMfg6xPack = async () => {
    if (locked) return;
    const ans = await ask({
      tone: "warn",
      title: t2("卸载 MFG 6× 并恢复原文件？", "Gỡ MFG 6× và khôi phục tệp gốc?"),
      body: t2(
        "将从 _Backups 还原安装前的 Streamline/DLSS、dlss5-nr.addon64 与 ReShade.ini，并移除 MFG Unlock 插件。",
        "Sẽ khôi phục các tệp Streamline/DLSS, dlss5-nr.addon64 và ReShade.ini từ _Backups, đồng thời gỡ bỏ addon MFG Unlock."
      ),
      confirm: t2("卸载并恢复", "Gỡ & Khôi phục"),
      cancel: t2("取消", "Hủy")
    });
    if (ans !== "confirm") return;
    const res = await run(
      t2("正在卸载 MFG 6× 并恢复备份…", "Đang gỡ MFG 6× và khôi phục bản sao lưu…"),
      () => window.silver.uninstallMfg6x()
    );
    if (res) {
      const msg = t2("已卸载 MFG 6× 并恢复原文件。", "Đã gỡ MFG 6× và khôi phục tệp gốc.");
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2400);
    }
  };
  const toggleRayTracing = async (next) => {
    if (locked) return;
    const res = await run(
      next
        ? t2("正在开启游戏内光线追踪…", "Đang bật Ray Tracing…")
        : t2("正在关闭游戏内光线追踪…", "Đang tắt Ray Tracing…"),
      () => window.silver.setRayTracing(next)
    );
    if (res) {
      const msg = next
        ? t2("已开启游戏内 Ray Tracing。", "Đã bật Ray Tracing trong cấu hình game.")
        : t2("已关闭游戏内 Ray Tracing。", "Đã tắt Ray Tracing trong cấu hình game.");
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2200);
    }
  };
  const toggleLowLatency = async (next) => {
    if (locked) return;
    const res = await run(
      next
        ? t2("正在应用低延迟管线优化…", "Đang bật tối ưu giảm độ trễ…")
        : t2("正在恢复默认延迟设置…", "Đang khôi phục thiết lập độ trễ mặc định…"),
      () => window.silver.setLowLatency(next)
    );
    if (res) {
      const msg = next
        ? t2("已开启低延迟模式（Reflex Boost + DXGI Waitable + UE5 + NR 1 Pass）。", "Đã bật Giảm độ trễ tối đa (Reflex Boost + DXGI Waitable + UE5 + NR 1 pass).")
        : t2("已恢复默认延迟设置。", "Đã khôi phục thiết lập độ trễ mặc định.");
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2400);
    }
  };
  const toggleViMod = async (next) => {
    if (locked) return;
    const res = await run(
      next
        ? t2("正在启用越南语汉化 (ViMod)…", "Đang bật Việt hóa game (ViMod)…")
        : t2("正在关闭越南语汉化 (ViMod)…", "Đang tắt Việt hóa game (ViMod)…"),
      () => (next ? window.silver.viEnable() : window.silver.viDisable())
    );
    if (res) {
      const msg = next
        ? t2("已启用越南语汉化（请在游戏内将文字语言设为 English）。", "Đã bật Việt hóa game (đặt ngôn ngữ chữ trong game là English).")
        : t2("已关闭越南语汉化（已本地缓存，可随时秒开）。", "Đã tắt Việt hóa game (đã lưu cache, bật lại tức thì).");
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2600);
    }
  };
  const checkViUpdate = async () => {
    const res = await run(
      t2("正在连接 silverpalacetools.com 检查汉化版本…", "Đang kiểm tra bản Việt hóa mới từ silverpalacetools.com…"),
      () => window.silver.viManifest(),
      { skipRefresh: true }
    );
    if (res) {
      setViRemote(res);
      useStore.getState().showToast(
        "ok",
        t2(`最新汉化：${res.translation?.version}（${res.translation?.string_count} 条）`, `Bản dịch mới nhất: ${res.translation?.version} (${res.translation?.string_count} chuỗi)`),
        2800
      );
    }
  };
  const runViSetup = async () => {
    if (locked) return;
    const res = await run(
      t2("正在下载并校验官方 SilverPalaceTools 安装程序…", "Đang tải & xác minh SHA-256 bộ cài SilverPalaceTools Việt hóa…"),
      () => window.silver.viSetup()
    );
    if (res) {
      useStore.getState().showToast("ok", t2("已启动官方越南语汉化安装程序。", "Đã mở bộ cài SilverPalaceTools Việt hóa chính thức."), 2600);
    }
  };
  const openViApp = async () => {
    await run(
      t2("正在打开 SilverPalaceTools 越南语工具…", "Đang mở SilverPalaceTools Việt hóa…"),
      () => window.silver.viOpenApp(),
      { quiet: true, skipRefresh: true }
    );
  };
  const applyViConfig = async () => {
    if (locked || viCfgBusy || !viCfg) return;
    setViCfgBusy(true);
    const toastId = useStore.getState().showToast("loading", "Đang đóng gói lại ViMod với Font & UID mới (chờ 5–15 giây)…");
    try {
      const r = await window.silver.viConfigSet(viCfg);
      if (r?.ok && r.value) {
        if (r.value.config) setViCfg(r.value.config);
        const msg = r.value.message || "Đã áp dụng Font & UID vào gói Việt hóa!";
        useStore.getState().setFooter(msg);
        useStore.getState().showToast("ok", msg, 3200);
        await refresh();
      } else {
        useStore.getState().clearToast(toastId);
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Cập nhật Font / UID thất bại.", 4000);
      }
    } finally {
      setViCfgBusy(false);
    }
  };
  const toggleFastBoot = async (next) => {
    if (locked) return;
    const res = await run(
      next ? "Đang bật tăng tốc nạp game UE5 (FastBoot)…" : "Đang tắt tăng tốc nạp game UE5…",
      () => window.silver.setFastBoot(next)
    );
    if (res) {
      const msg = next
        ? "Đã bật UE5 FastBoot (AsyncLoadingThread + PSO StartupMode=3 + tăng tốc streaming)!"
        : "Đã tắt UE5 FastBoot (gỡ khóa tăng tốc khỏi Engine.ini).";
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 2400);
    }
  };
  const runConsolidateInGame = async () => {
    if (locked) return;
    const res = await run(
      "Đang khôi phục 2 bảng điều chỉnh gốc đẹp (Home & Alt+Home) và dọn addon thừa…",
      () => window.silver.consolidateInGame()
    );
    if (res) {
      const msg = "Đã khôi phục giao diện gốc đẹp & hoạt động live: Home (DLSS5 NR) và Alt+Home (MFG 6×)!";
      useStore.getState().setFooter(msg);
      useStore.getState().showToast("ok", msg, 3000);
    }
  };
'''
js = js[:i_fps] + frame_handlers_extra.replace("\n", nl) + js[i_fpe:]

# 2d. FramePage$1 panels: MFG 6x Panel + Viet Hoa (silverpalacetools.com) Panel (idempotent between start/end anchors)
frame_panels = '''      (status.mfgAddon || status.mfgBundled) && /* @__PURE__ */ jsxRuntimeExports.jsxs(
        Panel$1,
        {
          title: t2("MFG 6× 多帧生成 & 显存解锁（RTX 40 Ada）", "MFG 6× & Bỏ giới hạn VRAM (RTX 40 Ada)"),
          en: "MFG 6×",
          icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Sparkles, { size: 15 }),
          aside: /* @__PURE__ */ jsxRuntimeExports.jsx(
            Pill$1,
            {
              tone: !status.mfgAddon ? "idle" : !status.mfgPatched ? "warn" : s.mfgUnlock ? "ok" : "idle",
              children: !status.mfgAddon
                ? t2("未安装", "Chưa cài")
                : !status.mfgPatched
                  ? t2("需补丁", "Cần vá VRAM")
                  : s.mfgUnlock
                    ? (s.mfgDynamic
                        ? t2(`已开启 · DMFG ≤${s.mfgMultiplier ?? 6}×`, `Đang bật · DMFG ≤${s.mfgMultiplier ?? 6}×`)
                        : t2(`已开启 · ${s.mfgMultiplier ?? 6}×`, `Đang bật · ${s.mfgMultiplier ?? 6}×`))
                    : t2("已关闭", "Đang tắt")
            }
          ),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("内置 MFG 6× + VRAM 解锁组件包", "Gói tích hợp MFG 6× + Bỏ giới hạn VRAM"),
                hint: status.mfgAddon && status.mfgPatched
                  ? t2("已部署 Streamline 2.14.16 + DLSS 310.9.16 与双显存解锁补丁（sl::Result 39 & NR 512MB Guard）。原文件已备份。", "Đã cài Streamline 2.14.16 + DLSS 310.9.16 và cả 2 bản vá VRAM (sl::Result 39 & NR 512 MB guard). Tệp gốc đã được sao lưu.")
                  : t2("一键自动备份原文件，部署 Streamline 2.14.16 + DLSS 310.9.16 + 已修补插件，解除 8 GB 显存限制。", "Tự sao lưu tệp gốc và cài Streamline 2.14.16 + DLSS 310.9.16 + 2 addon đã vá để chạy MFG 6× cùng DLSS 5 NR trên GPU 8 GB."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  (!status.mfgAddon || !status.mfgPatched) && status.mfgBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "gold",
                      disabled: locked,
                      onClick: () => void installMfg6xPack(),
                      children: !status.mfgAddon
                        ? t2("一键安装 MFG 6×", "Cài MFG 6× + Vá VRAM")
                        : t2("应用显存解锁补丁", "Vá lại bỏ giới hạn VRAM")
                    }
                  ),
                  status.mfgAddon && status.mfgPatched && status.mfgBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      disabled: locked,
                      onClick: () => void installMfg6xPack(),
                      children: t2("重新安装", "Cài lại")
                    }
                  ),
                  status.mfgAddon && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "crimson",
                      disabled: locked,
                      onClick: () => void uninstallMfg6xPack(),
                      children: t2("卸载并恢复", "Gỡ & Khôi phục")
                    }
                  )
                ] })
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("开启 MFG Unlock 多帧生成解锁", "Bật mở khóa đa khung hình (MFG Unlock)"),
                hint: t2("在 RTX 40 上解锁原生 DLSS-G 多帧生成（最高 6×）。开启时会自动关闭 DLSS5 插件自带帧生成以避免冲突。", "Mở khóa DLSS-G Multi Frame Generation (tối đa 6×) trên RTX 40. Tự động tắt tạo khung hình của plugin DLSS5 để tránh xung đột."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Toggle$1,
                  {
                    checked: !!s.mfgUnlock,
                    disabled: locked || !dlssReady || !status.mfgAddon,
                    onChange: (v) => void saveSettings$1(v ? { mfgUnlock: true, frameGen: false } : { mfgUnlock: false })
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("MFG 倍率上限", "Bội số khung hình (MFG)"),
                hint: t2("选择 2×–6× 倍率（6× = 1 帧真实 + 5 帧生成）。下次启动游戏生效。", "Chọn bội số từ 2× đến 6× (6× = 1 khung gốc + 5 khung tạo thêm). Có hiệu lực khi mở lại game."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Segmented$1,
                  {
                    value: s.mfgMultiplier ?? 6,
                    disabled: locked || !dlssReady || !status.mfgAddon || !s.mfgUnlock,
                    onChange: (mfgMultiplier) => void saveSettings$1({ mfgMultiplier }),
                    options: [2, 3, 4, 5, 6].map((n) => ({ value: n, label: `${n}×` }))
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("动态多帧生成（Dynamic MFG）", "Dynamic MFG (Tự động theo tần số quét)"),
                hint: t2("根据显示器刷新率在 2× 到所选上限之间自动调整倍率，减少无效插帧和延迟。", "Tự động điều chỉnh bội số từ 2× đến mức tối đa đã chọn theo tần số quét màn hình để tối ưu độ mượt và độ trễ."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Toggle$1,
                  {
                    checked: s.mfgDynamic !== false,
                    disabled: locked || !dlssReady || !status.mfgAddon || !s.mfgUnlock,
                    onChange: (mfgDynamic) => void saveSettings$1({ mfgDynamic })
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("低延迟管线优化（Reflex Boost + DXGI Waitable）", "Giảm độ trễ tối đa (Reflex Boost + DXGI Waitable)"),
                hint: t2("强制 Reflex On+Boost、DXGI Waitable（MaxFrameLatency=1）、VRR Headroom、UE5 低延迟 CVar 与 DLSS5 NR 1 Pass (0.55×)，不降低画质与滤镜。", "Ép Reflex On+Boost, DXGI Waitable (MaxFrameLatency=1), VRR Headroom, CVar giảm trễ UE5 và DLSS5 NR 1 pass (0.55×) — không hạ đồ họa hay bộ lọc."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Toggle$1,
                  {
                    checked: !!status.lowLatency,
                    disabled: locked || !dlssReady || !status.mfgAddon,
                    onChange: (v) => void toggleLowLatency(v)
                  }
                )
              }
            ),
            status.rayTracing !== null && status.rayTracing !== void 0 && /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("游戏内光线追踪（Ray Tracing）", "Ray Tracing trong game"),
                hint: t2("8 GB 显存同时开启 MFG 6× + DLSS5 NR 时建议关闭光线追踪以保持高基础帧率与顺滑视角。", "Khuyến nghị tắt Ray Tracing trên GPU 8 GB khi chạy MFG 6× + DLSS 5 NR để giữ FPS nền cao và xoay camera mượt."),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Toggle$1,
                  {
                    checked: !!status.rayTracing,
                    disabled: locked,
                    onChange: (v) => void toggleRayTracing(v)
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: "Tăng tốc nạp game UE5 (FastBoot · Engine.ini)",
                hint: "Bật AsyncLoadingThread, PSO StartupMode=3 & tăng tốc streaming (lấy cảm hứng từ Silverium) giúp vào màn hình đăng nhập và thế giới 3D nhanh hơn, không ảnh hưởng đồ họa.",
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Toggle$1,
                  {
                    checked: !!status.fastBoot,
                    disabled: locked || !status.game,
                    onChange: (v) => void toggleFastBoot(v)
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: "Giao diện điều chỉnh trong game (Gốc đẹp · Live)",
                hint: status.unifiedOverlay
                  ? "Đang dùng 2 bảng gốc đẹp & hoạt động trực tiếp trong RAM: Home (DLSS 5 NR) và Alt+Home (MFG 6×), giữ 1 thanh FPS duy nhất và đã dọn sạch FGStats tiếng Trung, Silvernia Hub cũ & addon Azur thừa."
                  : "Khôi phục 2 giao diện gốc đẹp (Home = DLSS 5 NR, Alt+Home = MFG 6×), tắt HUD trùng lặp và dọn bỏ addon thừa (Silvernia Hub cũ, FGStats, sp-filters).",
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: status.unifiedOverlay ? "ok" : "warn", children: status.unifiedOverlay ? "Gốc đẹp · Live" : "Cần đồng bộ" }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: status.unifiedOverlay ? "ghost" : "gold",
                      disabled: locked || !status.game,
                      onClick: () => void runConsolidateInGame(),
                      children: status.unifiedOverlay ? "Đồng bộ lại" : "Khôi phục bảng gốc ngay"
                    }
                  )
                ] })
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "note info", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "note-title", children: "Phím tắt gọn trong game (2 bảng gốc đẹp & chỉnh trực tiếp)" }),
              "Home: mở bảng DLSS 5 NR gốc đẹp (chỉnh live). Alt+Home: mở bảng MFG 6× gốc đẹp (chỉnh live). Phím nhanh: F6 (bật/tắt DLSS5 NR), Ctrl+[ / Ctrl+] (đổi bộ lọc), F9/F10/F11 (FreeCam/Chống mờ/Khóa), Ctrl+Shift+F10 (nạp mod PAK mới)."
            ] })
          ]
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsxs(
        Panel$1,
        {
          title: "Việt hóa, Ẩn UID & Font chữ game (Tích hợp SilverPalaceTools)",
          en: "VIỆT HÓA · UID · FONT",
          icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Globe, { size: 15 }),
          aside: /* @__PURE__ */ jsxRuntimeExports.jsx(
            Pill$1,
            {
              tone: status.viInstalled ? "ok" : "idle",
              children: status.viInstalled
                ? (status.viVersion ? `Đang bật · ${status.viVersion}` : "Đang bật")
                : "Đang tắt"
            }
          ),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: "Bật / Tắt Việt hóa game (ViMod)",
                hint: status.viInstalled
                  ? "Đang nạp gói pakchunk99999-ViMod + xinput1_4.dll. Đặt Text Language trong game là English (giọng lồng tiếng tùy chọn)."
                  : status.viHasCache
                    ? "Đã có sẵn gói ViMod trong cache máy — bấm bật là chạy ngay lập tức."
                    : "Chưa có bản dựng trên máy — bấm sẽ tự tải & xác minh SHA-256 bộ cài SilverPalaceTools Việt hóa chính thức.",
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  !status.viInstalled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "gold",
                      disabled: locked || viCfgBusy,
                      onClick: () => void toggleViMod(true),
                      children: status.viHasCache ? "Bật Việt hóa ngay" : "Tải & Cài Việt hóa"
                    }
                  ),
                  status.viInstalled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "crimson",
                      disabled: locked || viCfgBusy,
                      onClick: () => void toggleViMod(false),
                      children: "Tắt Việt hóa"
                    }
                  ),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      disabled: locked || viCfgBusy,
                      onClick: () => void runViSetup(),
                      children: "Cập nhật dữ liệu dịch"
                    }
                  ),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      onClick: () => void checkViUpdate(),
                      children: "Kiểm tra bản mới"
                    }
                  ),
                  status.viHasApp && /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      onClick: () => void openViApp(),
                      title: "Chỉ cần mở khi muốn dùng chế độ OCR phụ đề trực tiếp",
                      children: "Công cụ ngoài (OCR)"
                    }
                  ),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      onClick: () => void window.silver.openLink("viethoa"),
                      children: "silverpalacetools.com"
                    }
                  )
                ] })
              }
            ),
            viCfg && /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: "Ẩn / Đổi chữ UID trong game",
                hint: "Tích hợp trực tiếp từ SilverPalaceTools — chỉnh ngay tại đây không cần mở app ngoài (sau khi chỉnh bấm «Áp dụng Font & UID»).",
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Segmented$1,
                    {
                      value: viCfg.uidReplace ? "replace" : viCfg.uidHide ? "hide" : "show",
                      disabled: locked || viCfgBusy,
                      onChange: (mode) => setViCfg((prev) => ({
                        ...prev,
                        uidHide: mode !== "show",
                        uidReplace: mode === "replace"
                      })),
                      options: [
                        { value: "hide", label: "Ẩn UID" },
                        { value: "replace", label: "Đổi chữ" },
                        { value: "show", label: "Hiện gốc" }
                      ]
                    }
                  ),
                  viCfg.uidReplace && /* @__PURE__ */ jsxRuntimeExports.jsx("input", {
                    type: "text",
                    value: viCfg.uidText || "",
                    disabled: locked || viCfgBusy,
                    placeholder: "VD: tên kênh / nickname…",
                    onChange: (e) => setViCfg((prev) => ({ ...prev, uidText: e.target.value })),
                    style: { width: "170px", padding: "5px 8px", borderRadius: "6px", border: "1px solid rgba(216,179,106,0.35)", background: "rgba(18,15,13,0.85)", color: "#f6efe2", fontSize: "12px" }
                  })
                ] })
              }
            ),
            viCfg && /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: "Font chữ tiếng Việt & cỡ chữ trong game",
                hint: "Chọn bộ font tích hợp (hỗ trợ đầy đủ dấu tiếng Việt) và cỡ chữ, sau đó bấm «Áp dụng Font & UID» để tự dựng lại & cài gói ViMod.",
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsxs("select", {
                    disabled: locked || viCfgBusy,
                    value: viCfg.fontKind === "bundled" ? viCfg.fontId : "stock",
                    onChange: (e) => {
                      const v = e.target.value;
                      setViCfg((prev) => v === "stock" ? { ...prev, fontKind: "stock" } : { ...prev, fontKind: "bundled", fontId: v });
                    },
                    style: { padding: "5px 8px", borderRadius: "6px", border: "1px solid rgba(216,179,106,0.35)", background: "#1b1714", color: "#f6efe2", fontSize: "12px" },
                    children: [
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "stock", children: "Font gốc của game" }),
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "be-vietnam-pro", children: "Be Vietnam Pro (Sans tiếng Việt)" }),
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "inter", children: "Inter (Sans rõ nét)" }),
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "lora", children: "Lora (Serif mềm)" }),
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "cormorant-garamond", children: "Cormorant Garamond (Victoria)" }),
                      /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "playfair-display", children: "Playfair Display (Cổ điển)" })
                    ]
                  }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx("select", {
                    disabled: locked || viCfgBusy,
                    value: String(viCfg.fontSizePct || 100),
                    onChange: (e) => setViCfg((prev) => ({ ...prev, fontSizePct: Number(e.target.value) || 100 })),
                    style: { padding: "5px 8px", borderRadius: "6px", border: "1px solid rgba(216,179,106,0.35)", background: "#1b1714", color: "#f6efe2", fontSize: "12px" },
                    children: [85, 90, 95, 100, 105, 110, 115, 120].map((pct) => /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: String(pct), children: pct === 100 ? "100% (Chuẩn)" : `${pct}%` }, pct))
                  }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "gold",
                      disabled: locked || viCfgBusy || !status.game || !viCfg.hasViTools,
                      onClick: () => void applyViConfig(),
                      children: viCfgBusy ? "Đang đóng gói ViMod…" : "Áp dụng Font & UID"
                    }
                  )
                ] })
              }
            ),
            viRemote && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "note info", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "note-title", children: `silverpalacetools.com · ${viRemote.translation?.version ?? ""} (${viRemote.translation?.string_count ?? ""} chuỗi · App v${viRemote.app?.version ?? ""})` }),
              viRemote.translation?.notes ?? ""
            ] })
          ]
        }
      ),'''

frame_start_anchor = '    status.frameSource === "dlss5" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: ['
frame_end_anchor   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs(\n        Panel$1,\n        {\n          title: t2("ReShade DLSS5 参数调校",'
fs_a = frame_start_anchor.replace("\n", nl)
fe_a = frame_end_anchor.replace("\n", nl)
assert fs_a in js and fe_a in js, "FramePage panel start/end anchors not found"
i_fs = js.index(fs_a) + len(fs_a)
i_fe = js.index(fe_a, i_fs)
js = js[:i_fs] + nl + frame_panels.replace("\n", nl) + nl + js[i_fe:]

# 2e. OSD preview FPS
old_osd = 'jsxRuntimeExports.jsx("b", { children: s.frameGen ? 58 * s.fgMultiplier : 58 })'
new_osd = 'jsxRuntimeExports.jsx("b", { children: (status.mfgAddon && s.mfgUnlock) ? 58 * (s.mfgMultiplier ?? 6) : s.frameGen ? 58 * s.fgMultiplier : 58 })'
if old_osd in js:
    js = js.replace(old_osd, new_osd, 1)

# 2f. launchGame() FastLaunch wiring
old_launch_fn = '''async function launchGame() {
  const res = await run(t("正在启动《白银之城》…", "Đang khởi chạy Silver Palace…"), () => window.silver.launch());
  if (res) {
    if (useStore.getState().status?.game?.launchVia === "launcher") {
      useStore.getState().setFooter(t("已打开官方启动器，请在启动器内点击「开始游戏」。", "Đã mở trình khởi chạy chính thức. Nhấn Chơi ở đó."));
      return;
    }'''
new_launch_fn = '''async function launchGame() {
  const useFast = !!useStore.getState().status?.fastLaunchBundled && (() => { try { return localStorage.getItem("sp_fast_launch") !== "0"; } catch { return true; } })();
  const res = await run(
    useFast
      ? t("正在快速直进《白银之城》…", "Đang vào game siêu nhanh…")
      : t("正在启动《白银之城》…", "Đang khởi chạy Silver Palace…"),
    () => (useFast ? window.silver.fastLaunch() : window.silver.launch())
  );
  if (res) {
    if (res.fastLaunch) {
      useStore.getState().setFooter(t("已启动 Rust 快速直进模式：自动点击开始、死锁自恢复并自动进入 3D 世界。", "Đang vào game siêu nhanh (Rust): tự bấm Start, gỡ deadlock và tự vào thế giới 3D."));
      return;
    }
    if (useStore.getState().status?.game?.launchVia === "launcher") {
      useStore.getState().setFooter(t("已打开官方启动器，请在启动器内点击「开始游戏」。", "Đã mở trình khởi chạy chính thức. Nhấn Chơi ở đó."));
      return;
    }'''
if 'window.silver.fastLaunch()' not in js:
    t_lf = old_launch_fn.replace("\n", nl)
    assert t_lf in js, "launchGame anchor not found"
    js = js.replace(t_lf, new_launch_fn.replace("\n", nl), 1)

# 2g. QuickTuningHud: fastLaunchOn state + FastLaunch & Viet Hoa HomeSwitch (idempotent between FreeCam & button)
qth_anchor = '  const setPage = useStore((s2) => s2.setPage);\n  const dlssReady = usesReShade$1(status.frameSource) && status.dlss5 === "installed";'
qth_new = '  const setPage = useStore((s2) => s2.setPage);\n  const [fastLaunchOn, setFastLaunchOn] = reactExports.useState(() => { try { return localStorage.getItem("sp_fast_launch") !== "0"; } catch { return true; } });\n  const dlssReady = usesReShade$1(status.frameSource) && status.dlss5 === "installed";'
if 'const [fastLaunchOn, setFastLaunchOn]' not in js:
    t_qth = qth_anchor.replace("\n", nl)
    assert t_qth in js, "QuickTuningHud state anchor not found"
    js = js.replace(t_qth, qth_new.replace("\n", nl), 1)

fc_start = '          onChange: (enabled) => void handleFreeCamToggle(enabled)\n        }\n      ),'
fc_end   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs(\n        "button",\n        {'
fcs = fc_start.replace("\n", nl)
fce = fc_end.replace("\n", nl)
assert fcs in js and fce in js, "QuickTuningHud FreeCam end anchors not found"
i_fcs = js.index(fcs) + len(fcs)
i_fce = js.index(fce, i_fcs)

quick_extra_switches = '''      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("快速直进游戏", "Vào game siêu nhanh"),
          hotkey: fastLaunchOn ? t2("Rust · 3D", "Rust · 3D") : t2("关闭", "Tắt"),
          hotkeyMuted: !fastLaunchOn,
          hotkeyTitle: t2("基于原生 Rust Win32：自动点击开始、死锁自恢复、提升优先级并自动进入 3D 世界", "Lõi Rust Win32 thuần: tự bấm Start, gỡ deadlock Detours, nâng ưu tiên CPU và tự vào thẳng 3D"),
          onHotkeyClick: () => void ask({
            tone: "info",
            title: t2("快速直进游戏 (Rust FastLaunch)", "Vào game siêu nhanh (Rust FastLaunch)"),
            body: t2(
              "开启后点击「启动白银之城」将由原生 Rust 核心自动执行：\\n1. 启动官方启动器并自动点击「开始游戏」\\n2. 自动检测并重试启动死锁（Detours deadlock）\\n3. 提升游戏 CPU 优先级并最小化启动器\\n4. 自动点击标题页直进 3D 世界",
              "Khi bật, nhấn «Chơi Silver Palace» sẽ chạy lõi Rust FastLaunch v2 tự động:\\n1. Dọn tiến trình treo không cửa sổ (ghost process) từ phiên cũ nếu có\\n2. Mở / khôi phục Launcher chính thức không chờ trễ, nâng ưu tiên CPU và tự bấm Start Game\\n3. Thu nhỏ Launcher ngay khi game vừa chạy, nâng ưu tiên CPU từ giây 0 & tự gỡ deadlock Detours\\n4. Tự bấm CLICK TO START nhanh vào thẳng 3D + tự dọn tiến trình treo khi bạn thoát game"
            ),
            confirm: t2("知道了", "Đã hiểu")
          }),
          checked: fastLaunchOn,
          disabled: busyOrRunning || !status.game,
          onChange: (enabled) => {
            try { localStorage.setItem("sp_fast_launch", enabled ? "1" : "0"); } catch {}
            setFastLaunchOn(enabled);
          }
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: "Tăng tốc nạp UE5",
          hotkey: status.fastBoot ? "FastBoot" : "Tắt",
          hotkeyMuted: !status.fastBoot,
          hotkeyTitle: "AsyncLoadingThread + PSO StartupMode=3 + Streaming boost trong Engine.ini giúp vào game nhanh hơn",
          onHotkeyClick: () => setPage("frame"),
          checked: !!status.fastBoot,
          disabled: busyOrRunning || !status.game,
          onChange: (enabled) => void run(
            enabled ? "Đang bật tăng tốc nạp game UE5 (FastBoot)…" : "Đang tắt tăng tốc nạp game UE5…",
            () => window.silver.setFastBoot(enabled)
          )
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("越南语游戏汉化", "Việt hóa game (ViMod)"),
          hotkey: status.viInstalled ? (status.viVersion || "ViMod") : t2("设置", "Cài đặt"),
          hotkeyMuted: !status.viInstalled,
          hotkeyTitle: t2("点击前往管理 silverpalacetools.com 越南语汉化", "Nhấp để quản lý Việt hóa silverpalacetools.com trong mục DLSS5 & FG"),
          onHotkeyClick: () => setPage("frame"),
          checked: !!status.viInstalled,
          disabled: busyOrRunning || !status.game,
          onChange: (enabled) => void run(
            enabled ? t2("正在开启越南语汉化…", "Đang bật Việt hóa game…") : t2("正在关闭越南语汉化…", "Đang tắt Việt hóa game…"),
            () => (enabled ? window.silver.viEnable() : window.silver.viDisable())
          )
        }
      ),'''
js = js[:i_fcs] + nl + quick_extra_switches.replace("\n", nl) + nl + js[i_fce:]

# 2h. Rebrand AboutPage (Giới thiệu) & HomePage credits bar to Silvernia Launcher (100% idempotent slices!)
about_fn_start = 'function AboutPage() {'
about_fn_end   = 'const art = (name) =>'
assert about_fn_start in js and about_fn_end in js, "AboutPage function slice anchors not found"
i_as = js.index(about_fn_start)
i_ae = js.index(about_fn_end, i_as)
new_about_page = '''function AboutPage() {
  const t2 = useT$1();
  const status = useStore$1((s) => s.status);
  return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "page", children: /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel, { title: t2("关于", "Giới thiệu"), icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Info, { size: 16 }), children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "about-head", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(SilverPalaceEmblem, { size: 72 }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "about-title", children: [
          "Silvernia Launcher",
          " ",
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "badge-special inline", children: "SILVER PALACE · VI" })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "about-sub", children: [
          "v",
          status?.version.replace(/\\.0$/, "") ?? "1.7.5",
          " · Silvernia Launcher · ",
          t2("非官方玩家工具，与游戏开发商无关。", "Trình khởi chạy & quản lý mod không chính thức cho Silver Palace, độc lập với nhà phát triển trò chơi.")
        ] })
      ] })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "lead", children: t2("使用第三方插件可能违反游戏规则，可能导致崩溃或账号风险，请自行判断。所有改动都有记录和备份，可在「恢复与卸载」一键还原。", "Tiện ích bên thứ ba có thể vi phạm quy định trò chơi, khiến game bị treo hoặc gây rủi ro cho tài khoản. Hãy cân nhắc trước khi dùng. Mọi thay đổi đều được ghi lại và sao lưu; bạn có thể hoàn tác trong mục Khôi phục.") }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "button-row", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn, { onClick: () => void window.toolbox.openLink("github"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Code, { size: 15 }),
        " Talya1412/silvernia-launcher"
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn, { onClick: () => void window.toolbox.openLink("sptools"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 15 }),
        " SilverPalaceTools (Tiếng Việt)"
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn, { onClick: () => void window.toolbox.openLink("wikivn"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(MapPin, { size: 15 }),
        " Silver Palace Wiki Việt Nam"
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn, { onClick: () => void window.toolbox.openLink("site"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Globe, { size: 15 }),
        " Nguồn gốc (modulus.top)"
      ] })
    ] })
  ] }) });
}
'''
js = js[:i_as] + new_about_page.replace("\n", nl) + js[i_ae:]

# Rebrand HomePage top-right credits bar to Silvernia + GitHub + Việt hóa (idempotent slice!)
hc_start = 'return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "h-credits", children: ['
hc_end   = '    /* @__PURE__ */ jsxRuntimeExports.jsxs(\n      "button",\n      {\n        type: "button",\n        role: "switch",\n        "aria-checked": liveWallpaper2,'
hcs_a = hc_start
hce_a = hc_end.replace("\n", nl)
assert hcs_a in js and hce_a in js, "Home h-credits slice anchors not found"
i_hcs = js.index(hcs_a) + len(hcs_a)
i_hce = js.index(hce_a, i_hcs)
new_h_credits = '''
    /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: "Silvernia" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", title: "Mở SilverPalaceTools ngay trong launcher", onClick: () => openInAppSite("sptools", "https://silverpalacetools.com/vi"), children: "SilverPalaceTools" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", title: "Mở Silver Palace Wiki Việt Nam ngay trong launcher", onClick: () => openInAppSite("wikivn", "https://silverpalacewikivietnam.com/"), children: "Wiki Việt Nam" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", title: "Mở Bản đồ tương tác (5.263 điểm + Vị trí trực tiếp)", onClick: () => openInAppSite("wikivn", "https://silverpalacewikivietnam.com/map"), children: "Bản đồ" }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", onClick: () => void window.silver.openLink("github"), children: "GitHub" }),
'''
js = js[:i_hcs] + new_h_credits.replace("\n", nl) + js[i_hce:]

# Show live loading toast when clicking a GPU quality pack card (may auto-download ~30 MB)
old_pick = '  const pickTier = async (tier) => {\n    await run(t2("正在切换显卡画质包…", "Đang đổi gói GPU…"), () => window.silver.selectGpuPack(tier), { quiet: true });\n  };'
new_pick = '  const pickTier = async (tier) => {\n    const toastId = useStore.getState().showToast("loading", t2("正在下载并切换显卡画质包…", "Đang tải / áp dụng gói đồ họa GPU…"));\n    const res = await run(t2("正在切换显卡画质包…", "Đang tải / đổi gói đồ họa GPU…"), () => window.silver.selectGpuPack(tier));\n    if (res) {\n      useStore.getState().showToast("ok", t2("已切换显卡画质包。", "Đã chọn gói đồ họa GPU."), 2200);\n    } else {\n      useStore.getState().clearToast(toastId);\n    }\n  };'
if old_pick.replace("\n", nl) in js:
    js = js.replace(old_pick.replace("\n", nl), new_pick.replace("\n", nl), 1)

# 2i. Workshop Auto-Translate (Vietnamese) + Direct 1-Click & Auto-Download UI (100% idempotent!)
# 2i-1. workshopTitle helper respects autoTranslate + nameVi (supports both finish.py viModName and plain upstream)
wt_old_vi = 'const workshopTitle = (mod, lang) => lang === "en" && mod.nameEn ? viModName(mod.nameEn) : mod.name;'
wt_old_raw = 'const workshopTitle = (mod, lang) => lang === "en" && mod.nameEn ? mod.nameEn : mod.name;'
wt_new = 'const wsAutoTr = () => { try { return localStorage.getItem("sp_ws_auto_translate") !== "0"; } catch { return true; } }; const workshopTitle = (mod, lang) => lang === "en" ? (wsAutoTr() && mod.nameVi ? mod.nameVi : (mod.nameEn ? (typeof viModName === "function" ? viModName(mod.nameEn) : mod.nameEn) : mod.name)) : mod.name;'
if 'const wsAutoTr = ' not in js:
    if wt_old_vi in js:
        js = js.replace(wt_old_vi, wt_new, 1)
    elif wt_old_raw in js:
        js = js.replace(wt_old_raw, wt_new, 1)
assert 'const wsAutoTr = ' in js, "wsAutoTr injection anchor not found"

# 2i-2. VariantPicker uses variantVi / collectionVi when Auto-Translate is ON
vp_old = '    const text = m.variantName || m.name;'
vp_new = '    const text = (wsAutoTr() && m.variantVi) || m.variantName || (wsAutoTr() && m.nameVi) || m.name;'
if vp_old in js:
    js = js.replace(vp_old, vp_new, 1)

vp_col_old = '      name: splitVersion(mod.collectionName || mod.name).base || t2("合集", "Bộ sưu tập"),'
vp_col_new = '      name: splitVersion((wsAutoTr() && mod.collectionVi) || mod.collectionName || (wsAutoTr() && mod.nameVi) || mod.name).base || t2("合集", "Bộ sưu tập"),'
if vp_col_old in js:
    js = js.replace(vp_col_old, vp_col_new, 1)

# 2i-3. WorkshopDetail uses nameVi & descriptionVi + GameBanana/Nexus labels + Direct Download button
wd_t_old = '  const title = english && mod.nameEn || mod.name;\n  const desc = (english && mod.descriptionEn || mod.description || mod.descriptionEn || "").trim();'
wd_t_new = '  const _wsAt = useWorkshop((s2) => s2.autoTranslate);\n  const title = english ? (_wsAt && mod.nameVi || mod.nameEn || mod.name) : mod.name;\n  const desc = (english ? (_wsAt && mod.descriptionVi || mod.descriptionEn || mod.description) : (mod.description || mod.descriptionEn) || "").trim();'
if wd_t_old.replace("\n", nl) in js:
    js = js.replace(wd_t_old.replace("\n", nl), wd_t_new.replace("\n", nl), 1)

wd_lbl_old = '  const labels2 = {\n    quark: t2("夸克网盘下载", "Tải qua Quark"),\n    "quark-backup": t2("夸克备用下载", "Tải bản dự phòng từ Quark"),\n    pikpak: t2("PikPak 下载", "Tải qua PikPak")\n  };'
wd_lbl_new = '  const labels2 = {\n    quark: t2("夸克网盘下载", "Tải qua Quark"),\n    "quark-backup": t2("夸克备用下载", "Tải bản dự phòng từ Quark"),\n    pikpak: t2("PikPak 下载", "Tải qua PikPak"),\n    gamebanana: "GameBanana",\n    nexus: "Nexus Mods"\n  };'
if wd_lbl_old.replace("\n", nl) in js:
    js = js.replace(wd_lbl_old.replace("\n", nl), wd_lbl_new.replace("\n", nl), 1)

wd_short_old = '"data-short": s.id === "quark" ? t2("夸克", "Quark") : s.id === "quark-backup" ? t2("夸克备用", "Sao lưu") : "PikPak",'
wd_short_new = '"data-short": s.id === "quark" ? t2("夸克", "Quark") : s.id === "quark-backup" ? t2("夸克备用", "Sao lưu") : s.id === "gamebanana" ? "GameBanana" : s.id === "nexus" ? "Nexus" : "PikPak",'
if wd_short_old in js:
    js = js.replace(wd_short_old, wd_short_new, 1)

wd_sec_old = '            /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [\n              mod.sources.map((s) =>'
wd_sec_prev = '            /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [\n              mod.gameId === "silver-palace" && (mod.gbModUrl || mod.nexusModId) && /* @__PURE__ */ jsxRuntimeExports.jsx(DirectModBtn, { mod, detail: true }),\n              mod.sources.map((s) =>'
wd_sec_new = '            /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [\n              mod.gameId === "silver-palace" && (mod.gbModUrl || mod.nexusModId) && /* @__PURE__ */ jsxRuntimeExports.jsx(DirectModBtn, { mod, detail: true }),\n              mod.sources.filter((s) => !["quark", "quark-backup", "pikpak"].includes(s.id)).map((s) =>'
for prev in (wd_sec_prev, wd_sec_old):
    if prev.replace("\n", nl) in js:
        js = js.replace(prev.replace("\n", nl), wd_sec_new.replace("\n", nl), 1)
assert 'mod.sources.filter((s) => !["quark", "quark-backup", "pikpak"].includes(s.id)).map((s) =>' in js, "WorkshopDetail Quark/PikPak filter anchor not found"
js = js.replace('jsxRuntimeExports.jsx("small", { children: "MODULUS" })', 'jsxRuntimeExports.jsx("small", { children: "SILVERNIA WORKSHOP" })')

# Hide upstream paid-account DirectDownload ("trực tiếp" / "không áp dụng") on Silver Palace detail modals
wd_dd_old = '              /* @__PURE__ */ jsxRuntimeExports.jsx(DirectDownload, { mod, close })'
wd_dd_new = '              mod.gameId !== "silver-palace" && /* @__PURE__ */ jsxRuntimeExports.jsx(DirectDownload, { mod, close })'
if wd_dd_old in js and wd_dd_new not in js:
    js = js.replace(wd_dd_old, wd_dd_new, 1)

# Fix Vietnamese badge mistranslations ("Đặt 2" -> "Bộ 2", raw "功能" -> "Chức năng")
js = js.replace('mode === "badge" ? t2("合集", "Đặt") : current?.label', 'mode === "badge" ? t2("合集", "Bộ") : current?.label')
js = js.replace('children: card?.name[loc] || mod.characterName', 'children: card?.name[loc] || (lang === "en" && mod.characterName === "功能" ? "Chức năng" : mod.characterName)')

# 2i-4. matchesWorkshopMod includes Vietnamese fields in search + fixes unreferenced `lang`
mwm_lang_bug = 'mod.nameEn, workshopTitle(mod, lang),'
if mwm_lang_bug in js:
    js = js.replace(mwm_lang_bug, 'mod.nameEn, workshopTitle(mod, "en"),', 1)
mwm_old = '    mod.descriptionEn,'
mwm_new = '    mod.descriptionEn,\n    mod.nameVi,\n    mod.descriptionVi,\n    mod.variantVi,\n    mod.collectionVi,'
if '    mod.nameVi,' not in js and mwm_old in js:
    js = js.replace(mwm_old, mwm_new, 1)

# 2i-5. Extend useWorkshop store + multi-source & Nexus Key helpers + DirectModBtn (self-healing idempotent slice)
uw_start_anchor = 'const useWorkshop = create('
uw_end_anchor   = 'let running;'
assert uw_start_anchor in js and uw_end_anchor in js, "useWorkshop slice anchors not found"
i_uws = js.index(uw_start_anchor)
i_uwe = js.index(uw_end_anchor, i_uws)
uw_new = '''const useWorkshop = create(() => ({
  offline: false,
  refreshing: false,
  autoTranslate: (() => { try { return localStorage.getItem("sp_ws_auto_translate") !== "0"; } catch { return true; } })(),
  autoUpdate: (() => { try { return localStorage.getItem("sp_ws_auto_update") !== "0"; } catch { return true; } })(),
  autoEnable: (() => { try { return localStorage.getItem("sp_ws_auto_enable") !== "0"; } catch { return true; } })(),
  autoDownload: (() => { try { return localStorage.getItem("sp_ws_auto_download") !== "0"; } catch { return true; } })(),
  installed: {},
  busyIds: {},
  queue: [],
  assetConflicts: [],
  flushingQueue: false,
  translating: false,
  updatingInstalled: false,
  batchDownloading: false,
  hasNexusKey: false,
  lastAutoNotice: "",
  lastAutoUpdateSig: "",
  lastNexusWarnSig: ""
}));
function setWorkshopAutoTranslate(on) {
  try { localStorage.setItem("sp_ws_auto_translate", on ? "1" : "0"); } catch {}
  useWorkshop.setState({ autoTranslate: on });
  if (on) void runWorkshopTranslate(false);
}
function setWorkshopAutoUpdate(on) {
  try { localStorage.setItem("sp_ws_auto_update", on ? "1" : "0"); } catch {}
  useWorkshop.setState({ autoUpdate: on, lastAutoUpdateSig: "" });
  if (on) void runWorkshopUpdateInstalled(false, false);
}
function setWorkshopAutoEnable(on) {
  try { localStorage.setItem("sp_ws_auto_enable", on ? "1" : "0"); } catch {}
  useWorkshop.setState({ autoEnable: on });
}
function setWorkshopAutoDownload(on) {
  try { localStorage.setItem("sp_ws_auto_download", on ? "1" : "0"); } catch {}
  useWorkshop.setState({ autoDownload: on });
}
function parseModPrio(stem) {
  const m = /_(\\d+)_P$/i.exec(String(stem || ""));
  return m ? Number(m[1]) : 0;
}
function ModPrioSelect({ mod, disabled, onSetPriority }) {
  const t2 = useT();
  const cur = parseModPrio(mod?.stem);
  const presets = [10, 100, 500, 999];
  const opts = presets.includes(cur) ? presets : [cur, ...presets].sort((a, b) => a - b);
  return /* @__PURE__ */ jsxRuntimeExports.jsx("select", {
    title: t2("调整 PAK 加载优先级（数值越高越后加载，覆盖低优先级 Mod）", "Độ ưu tiên nạp (_P): số càng lớn càng nạp sau và ghi đè mod thấp hơn"),
    "aria-label": "Priority " + (mod?.name || ""),
    disabled: disabled || !onSetPriority,
    value: String(cur),
    onClick: (e) => e.stopPropagation(),
    onChange: (e) => {
      const v = Number(e.target.value);
      if (v > 0 && v !== cur) onSetPriority(mod.name, v);
    },
    style: {
      padding: "3px 6px",
      borderRadius: "6px",
      fontSize: "11px",
      fontWeight: 600,
      background: "rgba(216,179,106,0.12)",
      border: "1px solid rgba(216,179,106,0.34)",
      color: "#ebd095",
      cursor: disabled ? "default" : "pointer"
    },
    children: opts.map((p) => /* @__PURE__ */ jsxRuntimeExports.jsx("option", {
      value: String(p),
      style: { background: "#1b1714", color: "#f5ebd8" },
      children: p === 999 ? "P: 999 (Tối đa)" : p === 500 ? "P: 500 (Cao)" : p === 100 ? "P: 100 (Chuẩn)" : p === 10 ? "P: 10 (Thấp)" : `P: ${p}`
    }, p))
  });
}
function ExtraModsSection({ disabled, onRefreshMods }) {
  const t2 = useT();
  const [data, setData] = reactExports.useState({ items: [], everlight: { installed: false, luaScripting: false, thirdPartyModules: true } });
  const [busy, setBusy] = reactExports.useState(false);
  const load = reactExports.useCallback(async () => {
    if (!window.silver?.extraModsList) return;
    const r = await window.silver.extraModsList().catch(() => null);
    if (r?.ok && r.value) setData(r.value);
  }, []);
  reactExports.useEffect(() => {
    void load();
    const onApplied = () => { void load(); };
    window.addEventListener("sp-mod-queue-applied", onApplied);
    return () => window.removeEventListener("sp-mod-queue-applied", onApplied);
  }, [load]);
  const toggleLua = async (on) => {
    if (!window.silver?.everlightConfig || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.everlightConfig({ luaScripting: on });
      if (r?.ok && r.value) {
        setData((prev) => ({ ...prev, everlight: r.value }));
        useStore.getState().showToast("ok", on ? "Đã bật Everlight Lua Scripting (lua_scripting = true)." : "Đã tắt Everlight Lua Scripting.", 2400);
        onRefreshMods?.();
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Không đổi được cấu hình Everlight.", 3200);
      }
    } finally { setBusy(false); }
  };
  const doImport = async () => {
    if (!window.silver?.extraModsImport || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.extraModsImport();
      if (r?.ok && r.value && !r.value.canceled) {
        setData({ items: r.value.items || [], everlight: r.value.everlight || data.everlight });
        if (r.value.queue) useWorkshop.setState({ queue: r.value.queue });
        if (r.value.queued) {
          useStore.getState().showToast("info", `Game đang chạy — đã nhập «${r.value.imported?.name}» (${String(r.value.imported?.type || "").toUpperCase()}) và xếp hàng tự bật ngay khi thoát game!`, 4200);
        } else {
          useStore.getState().showToast("ok", `Đã nhập mod «${r.value.imported?.name}» (${String(r.value.imported?.type || "").toUpperCase()})!`, 3000);
        }
        void refreshWorkshopInstalled();
        onRefreshMods?.();
      } else if (r && !r.ok) {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Nhập mod nâng cao thất bại.", 3600);
      }
    } finally { setBusy(false); }
  };
  const doToggle = async (id, enabled) => {
    if (!window.silver?.extraModsToggle || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.extraModsToggle({ id, enabled });
      if (r?.ok && r.value) {
        setData({ items: r.value.items || [], everlight: r.value.everlight || data.everlight });
        if (r.value.installed) useWorkshop.setState({ installed: r.value.installed });
        if (r.value.queue) useWorkshop.setState({ queue: r.value.queue });
        if (r.value.queued) {
          useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng ${enabled ? "bật" : "tắt"} mod nâng cao (tự áp dụng ngay khi thoát game)!`, 3600);
        } else {
          useStore.getState().showToast("ok", enabled ? "Đã bật mod nâng cao." : "Đã tắt mod nâng cao (khôi phục tệp gốc nếu là INI).", 2400);
        }
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Đổi trạng thái mod thất bại.", 3400);
      }
    } finally { setBusy(false); }
  };
  const doDelete = async (id, name) => {
    if (!window.silver?.extraModsDelete || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.extraModsDelete({ id });
      if (r?.ok && r.value) {
        setData({ items: r.value.items || [], everlight: r.value.everlight || data.everlight });
        if (r.value.installed) useWorkshop.setState({ installed: r.value.installed });
        if (r.value.queue) useWorkshop.setState({ queue: r.value.queue });
        if (r.value.queued) {
          useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng gỡ «${name}» (tự áp dụng ngay khi thoát game)!`, 3600);
        } else {
          useStore.getState().showToast("ok", `Đã gỡ sạch «${name}»!`, 2600);
        }
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Gỡ mod thất bại.", 3400);
      }
    } finally { setBusy(false); }
  };
  const badgeStyle = (tp) => tp === "asi"
    ? { bg: "rgba(184,155,255,0.18)", bd: "rgba(184,155,255,0.45)", fg: "#d8c7ff", text: "ASI" }
    : tp === "lua"
      ? { bg: "rgba(86,204,242,0.18)", bd: "rgba(86,204,242,0.45)", fg: "#9ee5ff", text: "LUA" }
      : tp === "dll"
        ? { bg: "rgba(129,140,248,0.18)", bd: "rgba(129,140,248,0.45)", fg: "#c7d2fe", text: "DLL" }
        : tp === "tool"
          ? { bg: "rgba(52,211,153,0.18)", bd: "rgba(52,211,153,0.48)", fg: "#9df5d1", text: "TOOL" }
          : tp === "reshade"
            ? { bg: "rgba(104,211,152,0.18)", bd: "rgba(104,211,152,0.45)", fg: "#aef0c9", text: "RESHADE" }
            : { bg: "rgba(242,208,107,0.18)", bd: "rgba(242,208,107,0.45)", fg: "#f7de8c", text: "INI" };
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: t2("高级 Mod 管理器（ASI 插件 · Lua 脚本 · DLL · 外置工具 · UE5 INI）", "Mod nâng cao (ASI · Lua · DLL · Tool · UE5 INI · ReShade)"),
    en: "ASI · LUA · DLL · TOOL · INI",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", disabled: disabled || busy, onClick: () => void doImport(), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Upload, { size: 13 }),
      t2("导入 ASI / Lua / DLL / 工具 / INI", "Nhập file (.zip / .asi / .lua / .dll / .exe / .ini)")
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("开启 Everlight Lua 脚本支持（lua_scripting）", "Bật Everlight Lua Scripting (lua_scripting)"),
        hint: t2("允许 Everlight 加载 Scripts 目录下的 Lua 脚本 Mod（安装 Lua Mod 时也会自动开启）。", "Cho phép Everlight nạp các mod script Lua trong Everlight\\Scripts (cũng tự động bật khi cài mod Lua)."),
        children: /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: !!data.everlight?.luaScripting, disabled: disabled || busy, label: "Lua Scripting", onChange: (v) => void toggleLua(v) })
      }),
      data.items.length > 0 ? data.items.map((item) => {
        const bs = badgeStyle(item.type);
        const fileHint = (item.files || []).map((x) => x.targetKind === "ue5-ini-patch" && Array.isArray(x.iniEntries) ? `${x.targetRel} (${x.iniEntries.map((e) => `${e.key}=${e.value}`).slice(0, 2).join(", ")})` : x.targetKind === "tool-exe" ? `${x.targetRel} (chạy ngoài — tự mở cùng game)` : x.targetRel).slice(0, 4).join(", ");
        return /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
          title: /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { style: { display: "inline-flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }, children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { padding: "1px 6px", borderRadius: "4px", fontSize: "10.5px", fontWeight: 700, background: bs.bg, border: `1px solid ${bs.bd}`, color: bs.fg }, children: bs.text }),
            item.name
          ] }),
          hint: fileHint || item.type,
          children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", alignItems: "center", gap: "8px" }, children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
              type: "button",
              className: "sw-icon is-danger",
              disabled: disabled || busy,
              title: t2("卸载并还原原文件", "Gỡ bỏ & khôi phục file gốc"),
              onClick: () => void doDelete(item.id, item.name),
              children: /* @__PURE__ */ jsxRuntimeExports.jsx(Trash2, { size: 14 })
            }),
            /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: !!item.enabled, disabled: disabled || busy, label: item.name, onChange: (v) => void doToggle(item.id, v) })
          ] })
        }, item.id);
      }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("暂无 ASI / Lua / INI 扩展 Mod", "Chưa có mod nâng cao (ASI / Lua / INI)"),
        hint: t2("在「创意工坊」点击一键下载 Cursor Lock / CameraUnlock / 手柄布局等非 PAK Mod 时会自动识别安装到这里，也可手动导入并自动备份还原原 INI 配置。", "Khi bấm «Tải & Cài» trên Kho mod cho các mod không phải .pak (Cursor Lock, CameraUnlock, Controller Layout, Engine.ini...) sẽ tự nhận diện & quản lý tại đây, có tự sao lưu & khôi phục file gốc.")
      })
    ]
  });
}
async function refreshWorkshopInstalled() {
  if (!window.silver?.workshopInstalled) return null;
  const r = await window.silver.workshopInstalled().catch(() => null);
  if (r?.ok && r.value) {
    useWorkshop.setState({ installed: r.value });
    return r.value;
  }
  return useWorkshop.getState().installed;
}
let _mqSub = false;
function ensureModQueueListener() {
  if (_mqSub || typeof window === "undefined" || !window.silver?.onModQueueApplied) return;
  _mqSub = true;
  window.silver.onModQueueApplied((summary) => {
    if (!summary) return;
    const patch = { queue: Array.isArray(summary.remaining) ? summary.remaining : [] };
    if (summary.installed) patch.installed = summary.installed;
    useWorkshop.setState(patch);
    try { window.dispatchEvent(new CustomEvent("sp-mod-queue-applied", { detail: summary })); } catch {}
    void refreshModConflicts();
    if (summary.reason !== "apply-restart" && (summary.applied > 0 || summary.failed > 0)) {
      const msg = summary.failed > 0
        ? `Hàng đợi mod: đã tự áp dụng ${summary.applied} thay đổi, ${summary.failed} lỗi (${(summary.errors || []).slice(0, 2).join("; ")}).`
        : `Đã tự động áp dụng ${summary.applied} thay đổi mod trong hàng đợi ngay sau khi thoát game!`;
      useStore.getState().showToast(summary.failed > 0 ? "warn" : "ok", msg, 4500);
    }
  });
}
try { ensureModQueueListener(); } catch {}
async function refreshModQueue() {
  ensureModQueueListener();
  if (!window.silver?.modQueueGet) return [];
  const r = await window.silver.modQueueGet().catch(() => null);
  if (r?.ok && r.value) {
    const items = Array.isArray(r.value.items) ? r.value.items : [];
    useWorkshop.setState({ queue: items });
    return items;
  }
  return useWorkshop.getState().queue;
}
async function refreshModConflicts() {
  if (!window.silver?.modConflicts) return [];
  const r = await window.silver.modConflicts().catch(() => null);
  if (r?.ok && r.value) {
    const groups = Array.isArray(r.value.groups) ? r.value.groups : [];
    useWorkshop.setState({ assetConflicts: groups });
    return groups;
  }
  return useWorkshop.getState().assetConflicts;
}
function AssetConflictsBanner({ prefs, disabled, onKeepOnly }) {
  const t2 = useT();
  const groups = useWorkshop((s2) => s2.assetConflicts);
  if (!groups || !groups.length) return null;
  const disp = (m) => (prefs?.names && prefs.names[m.name]) || m.name;
  const shortDisp = (m) => {
    const s = disp(m);
    return s.length > 26 ? s.slice(0, 24) + "…" : s;
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsx(Panel$1, {
    title: t2(`检测到真实 UE5 资源冲突 (${groups.length})`, `Cảnh báo xung đột tệp UE5 thật (${groups.length})`),
    en: "UTOC · PAK",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(TriangleAlert, { size: 15 }),
    children: groups.map((g) => {
      const winner = g.mods[0];
      const losers = g.mods.slice(1);
      const filePreview = (g.sharedAssets || []).slice(0, 4).join(", ") + ((g.sharedAssets || []).length > 4 ? ` (+${g.sharedAssets.length - 4} tệp khác)` : "");
      return /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: `«${disp(winner)}» (P:${winner.priority}) đang ghi đè ${losers.map((m) => `«${disp(m)}» (P:${m.priority})`).join(", ")}`,
        hint: `Trùng ${g.sharedAssets.length} tệp thật (${filePreview}). Mod ưu tiên thấp hơn sẽ không hiện hoặc mất menu trong game — hãy chỉ giữ 1 mod.`,
        children: /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
          style: { display: "flex", gap: "6px", flexWrap: "wrap", justifyContent: "flex-end" },
          children: g.mods.slice(0, 3).map((m, idx) => /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, {
            size: "sm",
            variant: idx === 1 ? "gold" : "obsidian",
            disabled,
            title: `Tắt ${g.mods.length - 1} mod trùng còn lại và chỉ giữ «${disp(m)}»`,
            onClick: () => void onKeepOnly(g.mods, m.name),
            children: `Chỉ giữ «${shortDisp(m)}»`
          }, m.name))
        })
      }, g.id);
    })
  });
}
async function removeModQueueItem(id, clearAll = false) {
  if (!window.silver?.modQueueRemove) return;
  const r = await window.silver.modQueueRemove(clearAll ? { clearAll: true } : { id }).catch(() => null);
  if (r?.ok && r.value) {
    useWorkshop.setState({ queue: Array.isArray(r.value.items) ? r.value.items : [] });
    useStore.getState().showToast("info", clearAll ? "Đã xóa toàn bộ hàng đợi mod." : "Đã bỏ mục khỏi hàng đợi mod.", 2200);
  }
}
async function flushModQueue(onAppliedCb) {
  if (!window.silver?.modQueueFlush || useWorkshop.getState().flushingQueue) return;
  useWorkshop.setState({ flushingQueue: true });
  try {
    const r = await window.silver.modQueueFlush().catch(() => null);
    if (r?.ok && r.value) {
      const v = r.value;
      useWorkshop.setState({ queue: Array.isArray(v.remaining) ? v.remaining : [], ...(v.installed ? { installed: v.installed } : {}) });
      if (v.skippedRunning) {
        useStore.getState().showToast("warn", "Game Silver Palace vẫn đang chạy — hàng đợi sẽ tự động áp dụng ngay khi bạn thoát game.", 3600);
      } else {
        onAppliedCb?.();
        if (v.applied === 0 && v.failed === 0) {
          useStore.getState().showToast("info", "Không có mục nào cần áp dụng trong hàng đợi.", 2200);
        }
      }
    }
  } finally {
    useWorkshop.setState({ flushingQueue: false });
  }
}
async function applyAndRestartModQueue(onAppliedCb) {
  if (!window.silver?.modQueueApplyRestart || useWorkshop.getState().flushingQueue) return;
  const count = (useWorkshop.getState().queue || []).length;
  const running = !!useStore.getState().status?.running;
  const useFast = !!useStore.getState().status?.fastLaunchBundled && (() => { try { return localStorage.getItem("sp_fast_launch") !== "0"; } catch { return true; } })();
  useWorkshop.setState({ flushingQueue: true });
  const toastId = useStore.getState().showToast(
    "loading",
    running
      ? `Đang đóng Silver Palace, áp dụng ${count} thay đổi mod và khởi động lại nhanh…`
      : `Đang áp dụng ${count} thay đổi mod và mở Silver Palace…`
  );
  try {
    const r = await window.silver.modQueueApplyRestart({ useFast }).catch((e) => ({ ok: false, error: { message: { en: String(e?.message || e) } } }));
    useStore.getState().clearToast(toastId);
    if (r?.ok && r.value) {
      const v = r.value;
      useWorkshop.setState({ queue: Array.isArray(v.remaining) ? v.remaining : [], ...(v.installed ? { installed: v.installed } : {}) });
      onAppliedCb?.();
      if (v.relaunched) {
        const launchTag = v.fastLaunch ? "và đang vào lại 3D siêu nhanh (Rust FastLaunch)" : "và đang mở lại Silver Palace";
        const msg = v.failed > 0
          ? `Đã áp dụng ${v.applied} mod (${v.failed} lỗi) ${launchTag}.`
          : `Đã áp dụng ${v.applied} thay đổi mod ${launchTag}!`;
        useStore.getState().showToast(v.failed > 0 ? "warn" : "ok", msg, 4800);
      } else {
        useStore.getState().showToast("warn", `Đã áp dụng ${v.applied} thay đổi mod, nhưng chưa mở lại được game: ${v.launchErr || "Hãy mở lại thủ công."}`, 5000);
      }
    } else {
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Áp dụng & khởi động lại game thất bại.";
      useStore.getState().showToast("warn", errMsg, 4500);
    }
  } finally {
    useWorkshop.setState({ flushingQueue: false });
  }
}
function formatQueueOpLabel(op) {
  if (!op) return "";
  if (op.kind === "ws-update") return "↑ Cập nhật";
  if (op.kind === "delete" || op.kind === "extra-delete") return "× Gỡ";
  if (op.kind === "priority") return `P:${op.priority}`;
  if (op.kind === "toggle" || op.kind === "extra-toggle") return op.enabled ? "+ Bật" : "- Tắt";
  return op.kind || "";
}
function ModQueueBanner({ onApplied }) {
  const t2 = useT();
  const queue = useWorkshop((s2) => s2.queue);
  const flushing = useWorkshop((s2) => s2.flushingQueue);
  const running = useStore((s2) => !!s2.status?.running);
  if (!queue || !queue.length) return null;
  return /* @__PURE__ */ jsxRuntimeExports.jsx(Panel$1, {
    title: running
      ? t2(`游戏运行中 · 待应用 Mod 队列 (${queue.length})`, `Hàng đợi Mod khi đang trong game (${queue.length})`)
      : t2(`待应用 Mod 队列 (${queue.length})`, `Hàng đợi Mod chờ áp dụng (${queue.length})`),
    en: "AUTO-APPLY",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Clock, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }, children: [
      running ? /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
        size: "sm",
        variant: "gold",
        disabled: flushing,
        title: "Tự đóng Silver Palace, áp dụng toàn bộ hàng đợi mod và vào lại thẳng 3D bằng Rust FastLaunch",
        onClick: () => void applyAndRestartModQueue(onApplied),
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(flushing ? RotateCw : Zap, { size: 12 }),
          flushing ? t2("正在应用并重启…", "Đang áp dụng & mở lại…") : t2("应用并快速重启游戏", "Áp dụng & Vào lại nhanh")
        ]
      }) : /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
          size: "sm",
          variant: "gold",
          disabled: flushing,
          title: "Áp dụng tất cả thay đổi trong hàng đợi ngay bây giờ",
          onClick: () => void flushModQueue(onApplied),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 12 }),
            flushing ? t2("应用中…", "Đang áp dụng…") : t2("立即应用", "Áp dụng ngay")
          ]
        }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
          size: "sm",
          variant: "obsidian",
          disabled: flushing,
          title: "Áp dụng tất cả thay đổi trong hàng đợi rồi mở Silver Palace ngay",
          onClick: () => void applyAndRestartModQueue(onApplied),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(Play, { size: 12 }),
            t2("应用并启动游戏", "Áp dụng & Chơi")
          ]
        })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, {
        size: "sm",
        variant: "ghost",
        disabled: flushing,
        onClick: () => void removeModQueueItem(void 0, true),
        children: t2("清空", "Xóa hết")
      })
    ] }),
    children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", flexDirection: "column", gap: "8px", padding: "2px 0" }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { fontSize: "12px", color: "rgba(245, 224, 178, 0.85)" }, children: running
        ? "Silver Palace đang chạy — bấm «Áp dụng & Vào lại nhanh» để tự đóng game, áp dụng toàn bộ hàng đợi và vào lại thẳng 3D bằng Rust FastLaunch, hoặc cứ chơi tiếp (tự áp dụng ngay khi bạn thoát game)."
        : "Silver Palace đã đóng — bấm «Áp dụng ngay», «Áp dụng & Chơi», hoặc chờ vài giây để Toolbox tự áp dụng." }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { display: "flex", flexWrap: "wrap", gap: "6px" }, children: queue.map((op) => {
        const isDel = op.kind === "delete" || op.kind === "extra-delete";
        const isOn = (op.kind === "toggle" || op.kind === "extra-toggle") && op.enabled;
        const badgeBg = isDel ? "rgba(214,72,72,0.22)" : isOn ? "rgba(74,173,120,0.22)" : "rgba(216,179,106,0.20)";
        const badgeFg = isDel ? "#ffb4b4" : isOn ? "#aef0c9" : "#f7de8c";
        return /* @__PURE__ */ jsxRuntimeExports.jsxs("span", {
          style: {
            display: "inline-flex",
            alignItems: "center",
            gap: "6px",
            padding: "4px 8px",
            borderRadius: "6px",
            fontSize: "12px",
            background: "rgba(255,255,255,0.05)",
            border: "1px solid rgba(216,179,106,0.32)",
            color: "#f5ebd8"
          },
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { padding: "1px 5px", borderRadius: "4px", fontSize: "10.5px", fontWeight: 700, background: badgeBg, color: badgeFg }, children: formatQueueOpLabel(op) }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: op.modName || `#${op.modId || op.extraId}` }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
              type: "button",
              title: "Bỏ khỏi hàng đợi",
              disabled: flushing,
              onClick: () => void removeModQueueItem(op.id, false),
              style: { display: "inline-flex", alignItems: "center", padding: "1px", background: "transparent", border: "none", color: "rgba(245,235,216,0.65)", cursor: "pointer" },
              children: /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 12 })
            })
          ]
        }, op.id);
      }) })
    ] })
  });
}
async function refreshNexusKey() {
  if (!window.silver?.workshopHasNexusKey) return false;
  const r = await window.silver.workshopHasNexusKey().catch(() => null);
  if (r?.ok) {
    useWorkshop.setState({ hasNexusKey: !!r.value });
    return !!r.value;
  }
  return useWorkshop.getState().hasNexusKey;
}
async function saveNexusKey(key) {
  if (!window.silver?.workshopNexusKey) return;
  const r = await window.silver.workshopNexusKey(String(key ?? "")).catch(() => null);
  if (r?.ok && r.value) {
    useWorkshop.setState({ hasNexusKey: !!r.value.saved });
    useStore.getState().showToast(
      "ok",
      r.value.saved ? "Đã lưu Nexus API Key (hỗ trợ tải & tự cập nhật 1 chạm với tài khoản Nexus Premium)!" : "Đã xóa Nexus API Key.",
      2800
    );
  }
}
async function runWorkshopTranslate(force = false) {
  if (!window.silver?.workshopTranslate || useWorkshop.getState().translating) return;
  useWorkshop.setState({ translating: true });
  const toastId = force ? useStore.getState().showToast("loading", "Đang dịch toàn bộ kho mod (Modulus + GameBanana + Nexus) sang tiếng Việt…") : null;
  try {
    const r = await window.silver.workshopTranslate(force);
    if (r?.ok && r.value) {
      useWorkshop.setState({ catalog: r.value });
      if (force) useStore.getState().showToast("ok", "Đã dịch tự động toàn bộ kho mod sang tiếng Việt!", 2400);
    } else if (toastId) {
      useStore.getState().clearToast(toastId);
    }
  } finally {
    useWorkshop.setState({ translating: false });
  }
}
async function installWorkshopMod(mod, autoEnable = useWorkshop.getState().autoEnable) {
  if (!window.silver?.workshopInstall) return;
  const id = mod.id;
  if (useWorkshop.getState().busyIds[id]) return;
  useWorkshop.setState((st) => ({ busyIds: { ...st.busyIds, [id]: true } }));
  const label = workshopTitle(mod, useStore.getState().lang);
  const toastId = useStore.getState().showToast("loading", `Đang tải & cài mod «${label}»…`);
  try {
    const r = await window.silver.workshopInstall({ modId: id, autoEnable: !!autoEnable });
    if (r?.ok && r.value?.ok) {
      const v = r.value;
      if (v.installed) useWorkshop.setState({ installed: v.installed });
      if (v.queue) useWorkshop.setState({ queue: v.queue });
      void refreshModConflicts();
      if (v.queued && !v.installedInGame) {
        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng cập nhật «${v.modName}» (tự tải & áp dụng ngay khi thoát game)!`, 4200);
      } else if (v.installedInGame) {
        useStore.getState().showToast(
          "info",
          v.queued
            ? `Game đang chạy — đã tải «${v.modName}» vào thư viện và xếp hàng tự bật ngay khi thoát game!`
            : `Game đang chạy — đã tải «${v.modName}» vào thư viện Mod (an toàn, không chạm file game)!`,
          4200
        );
      } else if (v.conflicts?.length) {
        const assetTag = v.conflictAssets?.length ? ` [${v.conflictAssets.join(", ")}]` : "";
        useStore.getState().showToast("warn", `Đã cài & bật «${v.modName}», CẢNH BÁO trùng tệp UE5${assetTag} với: ${v.conflicts.join(", ")} — vào tab Mod để tắt mod trùng!`, 5600);
      } else if (v.autoEnableErr) {
        useStore.getState().showToast("warn", `Đã tải & cài «${v.modName}», nhưng Auto bật chưa thành công: ${v.autoEnableErr}`, 4800);
      } else if (v.kind === "extra") {
        useStore.getState().showToast(
          "ok",
          v.extraType === "tool"
            ? `Đã cài công cụ chạy ngoài «${v.modName}»${v.enabled ? " (tự khởi chạy cùng game, không chèn vào game)!" : "!"}`
            : `Đã cài mod ${String(v.extraType || "EXTRA").toUpperCase()} «${v.modName}»${v.enabled ? " và tự động bật!" : "!"}`,
          3600
        );
      } else {
        useStore.getState().showToast(
          "ok",
          v.updated
            ? `Đã cập nhật «${v.modName}» (giữ nguyên thư mục & trạng thái bật/tắt)!`
            : v.enabled
              ? `Đã tải, cài & tự bật «${v.modName}»!`
              : `Đã tải & cài «${v.modName}» vào thư viện Mod!`,
          3000
        );
      }
    } else if (r?.ok && r.value?.fallbackExternal) {
      useStore.getState().showToast("warn", r.value.message || "Đang mở trang tải mod trên trình duyệt…", 3200);
      void open(id);
    } else {
      useStore.getState().clearToast(toastId);
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Tải mod thất bại.";
      useStore.getState().showToast("warn", errMsg, 3500);
    }
  } finally {
    useWorkshop.setState((st) => {
      const next = { ...st.busyIds };
      delete next[id];
      return { busyIds: next };
    });
  }
}
async function toggleWorkshopMod(mod, enabled) {
  if (!window.silver?.workshopToggle) return;
  const id = mod.id;
  if (useWorkshop.getState().busyIds[id]) return;
  useWorkshop.setState((st) => ({ busyIds: { ...st.busyIds, [id]: true } }));
  try {
    const r = await window.silver.workshopToggle({ modId: id, enabled });
    if (r?.ok && r.value?.ok) {
      const v = r.value;
      if (v.installed) useWorkshop.setState({ installed: v.installed });
      if (v.queue) useWorkshop.setState({ queue: v.queue });
      void refreshModConflicts();
      if (v.queued) {
        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng ${enabled ? "bật" : "tắt"} «${v.modName}» (tự áp dụng ngay khi thoát game)!`, 3600);
      } else if (v.conflicts?.length) {
        const assetTag = v.conflictAssets?.length ? ` [${v.conflictAssets.join(", ")}]` : "";
        useStore.getState().showToast("warn", `Đã bật «${v.modName}» — CẢNH BÁO trùng tệp UE5${assetTag} với: ${v.conflicts.join(", ")}!`, 5600);
      } else {
        useStore.getState().showToast("ok", enabled ? `Đã bật mod «${v.modName}»!` : `Đã tắt mod «${v.modName}».`, 2200);
      }
    } else {
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Không đổi được trạng thái mod (hãy đóng game & Launcher trước).";
      useStore.getState().showToast("warn", errMsg, 3500);
    }
  } finally {
    useWorkshop.setState((st) => {
      const next = { ...st.busyIds };
      delete next[id];
      return { busyIds: next };
    });
  }
}
async function uninstallWorkshopMod(mod) {
  if (!window.silver?.workshopUninstall) return;
  const id = mod.id;
  if (useWorkshop.getState().busyIds[id]) return;
  useWorkshop.setState((st) => ({ busyIds: { ...st.busyIds, [id]: true } }));
  try {
    const r = await window.silver.workshopUninstall({ modId: id });
    if (r?.ok && r.value?.ok) {
      if (r.value.installed) useWorkshop.setState({ installed: r.value.installed });
      if (r.value.queue) useWorkshop.setState({ queue: r.value.queue });
      void refreshModConflicts();
      if (r.value.queued) {
        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng gỡ «${r.value.modName}» (tự áp dụng ngay khi thoát game)!`, 3600);
      } else {
        useStore.getState().showToast("ok", `Đã gỡ mod «${r.value.modName}» (chuyển vào Thùng rác / khôi phục tệp gốc)!`, 3000);
      }
    } else {
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Gỡ mod thất bại (hãy đóng game & Launcher trước).";
      useStore.getState().showToast("warn", errMsg, 3500);
    }
  } finally {
    useWorkshop.setState((st) => {
      const next = { ...st.busyIds };
      delete next[id];
      return { busyIds: next };
    });
  }
}
async function runWorkshopUpdateInstalled(silentEmpty = false, resyncFirst = false) {
  if (!window.silver?.workshopAutoDownload || useWorkshop.getState().updatingInstalled) return;
  useWorkshop.setState({ updatingInstalled: true });
  const toastId = silentEmpty ? null : useStore.getState().showToast("loading", resyncFirst ? "Đang kiểm tra bản cập nhật mới từ Modulus · GameBanana · Nexus…" : "Đang cập nhật các mod đã cài…");
  try {
    if (resyncFirst) await syncWorkshop(true).catch(() => {});
    const r = await window.silver.workshopAutoDownload({ mode: "installed-updates" });
    if (r?.ok && r.value) {
      const v = r.value;
      if (v.installed) useWorkshop.setState({ installed: v.installed });
      if (v.skippedRunning) {
        if (!silentEmpty) useStore.getState().showToast("warn", "Game Silver Palace đang chạy — hãy đóng game trước khi cập nhật mod.", 3400);
      } else if (v.downloaded > 0) {
        useStore.getState().showToast("ok", `Đã tự động cập nhật ${v.downloaded} mod (giữ nguyên trạng thái bật/tắt)${v.failed ? ` (${v.failed} lỗi)` : ""}!`, 3800);
      } else if (!silentEmpty) {
        useStore.getState().showToast("info", v.failed ? `Cập nhật lỗi ${v.failed} mod.` : "Tất cả mod đã cài trên cả 3 nguồn đều là phiên bản mới nhất!", 2800);
      }
    } else if (toastId) {
      useStore.getState().clearToast(toastId);
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Cập nhật mod thất bại.";
      useStore.getState().showToast("warn", errMsg, 3500);
    }
  } finally {
    useWorkshop.setState({ updatingInstalled: false });
  }
}
async function runWorkshopBatchDownload(mode = "updates", silentEmpty = false) {
  if (!window.silver?.workshopAutoDownload || useWorkshop.getState().batchDownloading) return;
  useWorkshop.setState({ batchDownloading: true });
  const toastId = silentEmpty ? null : useStore.getState().showToast("loading", mode === "all" ? "Đang tải tất cả mod hỗ trợ trực tiếp vào thư viện…" : "Đang tự động tải các mod mới cập nhật…");
  try {
    const r = await window.silver.workshopAutoDownload({ mode });
    if (r?.ok && r.value) {
      const v = r.value;
      if (v.installed) useWorkshop.setState({ installed: v.installed });
      if (v.downloaded > 0) {
        useStore.getState().showToast("ok", `Đã tự động tải & cài ${v.downloaded} mod vào thư viện Mod${v.failed ? ` (${v.failed} lỗi)` : ""}!`, 3500);
      } else if (!silentEmpty) {
        useStore.getState().showToast("info", v.failed ? `Không tải được ${v.failed} mod.` : "Tất cả mod tải trực tiếp mới nhất đã có trong thư viện Mod.", 2600);
      }
    } else if (toastId) {
      useStore.getState().clearToast(toastId);
      const errMsg = r?.error?.message?.en || r?.error?.message?.zh || "Tự động tải mod thất bại.";
      useStore.getState().showToast("warn", errMsg, 3500);
    }
  } finally {
    useWorkshop.setState({ batchDownloading: false });
  }
}
function DirectModBtn({ mod, detail = false }) {
  const t2 = useT();
  const busy = useWorkshop((s2) => !!s2.busyIds[mod.id]);
  const rec = useWorkshop((s2) => s2.installed[String(mod.id)]);
  const queuedOp = useWorkshop((s2) => {
    const q = s2.queue || [];
    const nm = rec?.modName?.toLowerCase();
    return q.find((x) => (x.modId && x.modId === mod.id) || (nm && x.modName && x.modName.toLowerCase() === nm));
  });
  const hasNexusKey = useWorkshop((s2) => s2.hasNexusKey);
  const autoEnable = useWorkshop((s2) => s2.autoEnable);
  const [armDel, setArmDel] = reactExports.useState(false);
  reactExports.useEffect(() => {
    if (!armDel) return;
    const tm = setTimeout(() => setArmDel(false), 4000);
    return () => clearTimeout(tm);
  }, [armDel]);
  const isInstalled = !!rec;
  const isOutdated = isInstalled && (rec.version !== (mod.version || "1.0") || (mod.updatedAt && rec.updatedAt !== mod.updatedAt));
  const isGb = !!mod.gbModUrl;
  const isNx = !isGb && !!mod.nexusModId && hasNexusKey;
  if (!isGb && !isNx && !isInstalled) return null;
  const qLabel = queuedOp
    ? queuedOp.kind === "ws-update"
      ? "Chờ cập nhật"
      : queuedOp.kind === "delete" || queuedOp.kind === "extra-delete"
        ? "Chờ gỡ"
        : queuedOp.kind === "priority"
          ? `Chờ P:${queuedOp.priority}`
          : queuedOp.enabled
            ? "Chờ bật"
            : "Chờ tắt"
    : "";
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, {
    children: [
      (isGb || isNx) && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
        type: "button",
        "data-service": "direct",
        disabled: busy,
        style: {
          background: isInstalled && !isOutdated
            ? "rgba(74, 173, 120, 0.22)"
            : isNx
              ? "linear-gradient(180deg, rgba(218,142,53,0.34), rgba(180,104,28,0.22))"
              : "linear-gradient(180deg, rgba(216,179,106,0.34), rgba(182,141,70,0.22))",
          borderColor: isInstalled && !isOutdated
            ? "rgba(104, 211, 152, 0.55)"
            : isNx
              ? "rgba(235, 160, 72, 0.65)"
              : "rgba(216, 179, 106, 0.65)",
          color: isInstalled && !isOutdated ? "#aef0c9" : isNx ? "#ffd9a8" : "#f7e3b5",
          fontWeight: 600
        },
        onClick: () => void installWorkshopMod(mod, autoEnable),
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(isInstalled && !isOutdated ? Check : Download, { size: detail ? 16 : 14 }),
          busy
            ? t2("处理中…", "Đang xử lý…")
            : isOutdated
              ? t2("更新安装", "Cập nhật")
              : isInstalled
                ? t2("已下载", "Đã tải")
                : isNx
                  ? t2("Nexus 一键下载", "Tải Nexus")
                  : t2("一键下载安装", "Tải & Cài")
        ]
      }),
      isInstalled && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
        type: "button",
        disabled: busy,
        title: rec.enabled ? t2("点击在游戏内禁用此 Mod", "Nhấp để tắt mod này trong game") : t2("点击立即启用此 Mod", "Nhấp để bật mod này vào game"),
        style: {
          background: rec.enabled ? "rgba(74, 173, 120, 0.28)" : "rgba(255,255,255,0.06)",
          borderColor: rec.enabled ? "rgba(104, 211, 152, 0.65)" : "rgba(255,255,255,0.16)",
          color: rec.enabled ? "#bdf7d4" : "rgba(235,226,208,0.78)",
          fontWeight: 600
        },
        onClick: () => void toggleWorkshopMod(mod, !rec.enabled),
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Power, { size: detail ? 15 : 13 }),
          rec.enabled ? t2("已启用", "Đang bật") : t2("启用", "Bật")
        ]
      }),
      isInstalled && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
        type: "button",
        disabled: busy,
        title: armDel ? t2("再次点击确认移到回收站", "Nhấp lần nữa để xác nhận gỡ mod") : t2("卸载此 Mod（移到回收站）", "Gỡ mod này (đưa vào Thùng rác / khôi phục file gốc)"),
        style: {
          background: armDel ? "rgba(214, 72, 72, 0.34)" : "rgba(214, 72, 72, 0.14)",
          borderColor: armDel ? "rgba(245, 110, 110, 0.85)" : "rgba(214, 72, 72, 0.42)",
          color: "#ffb4b4",
          fontWeight: armDel ? 700 : 500
        },
        onClick: () => {
          if (!armDel) { setArmDel(true); return; }
          setArmDel(false);
          void uninstallWorkshopMod(mod);
        },
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Trash2, { size: detail ? 15 : 13 }),
          armDel ? t2("确认卸载?", "Xác nhận?") : t2("卸载", "Gỡ")
        ]
      }),
      queuedOp && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", {
        title: "Đã xếp hàng — tự động áp dụng ngay khi thoát game Silver Palace",
        style: {
          display: "inline-flex",
          alignItems: "center",
          gap: "4px",
          padding: "3px 7px",
          borderRadius: "6px",
          fontSize: "11px",
          fontWeight: 600,
          background: "rgba(240, 173, 78, 0.20)",
          border: "1px solid rgba(240, 173, 78, 0.55)",
          color: "#ffd99a"
        },
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Clock, { size: 12 }),
          qLabel
        ]
      })
    ]
  });
}
'''
js = js[:i_uws] + uw_new.replace("\n", nl) + js[i_uwe:]

# 2i-6. Hook syncWorkshop to refresh live installed map + nexus key + auto-update installed mods across ALL 3 sources + auto-download new mods (self-healing idempotent slice)
sw_h_start = '      const badges = next.state === "ready" ? next.notice ?? useWorkshop.getState().badges : void 0;'
sw_h_end   = '  })().catch(() => useWorkshop.setState({ offline: true })).finally(() => {'
assert sw_h_start in js and sw_h_end in js, "syncWorkshop hook anchors not found"
i_swhs = js.index(sw_h_start) + len(sw_h_start)
i_swhe = js.index(sw_h_end, i_swhs)
sw_hook_body = '''      useWorkshop.setState({ catalog: next, badges, offline: false });
    } else if (offline) useWorkshop.setState({ offline: false });
    const [_inst, _hasNx] = await Promise.all([refreshWorkshopInstalled(), refreshNexusKey(), refreshModQueue(), refreshModConflicts()]);
    const _wsSt = useWorkshop.getState();
    if (_wsSt.autoUpdate && !_wsSt.updatingInstalled && next.state === "ready" && Array.isArray(next.items) && _inst) {
      const _outdated = next.items.filter((m) => {
        const rec = _inst[String(m.id)];
        if (!rec) return false;
        const newer = rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt);
        return newer && (!!m.gbModUrl || (_hasNx && !!m.nexusModId));
      });
      const _sig = _outdated.map((m) => `${m.id}:${m.version || ""}:${m.updatedAt || ""}`).sort().join("|");
      if (_outdated.length && _sig !== _wsSt.lastAutoUpdateSig) {
        useWorkshop.setState({ lastAutoUpdateSig: _sig });
        void runWorkshopUpdateInstalled(true, false);
      }
      const _manualNx = !_hasNx ? next.items.filter((m) => {
        const rec = _inst[String(m.id)];
        return !!rec && !!m.nexusModId && !m.gbModUrl && (rec.version !== (m.version || "1.0") || (!!m.updatedAt && rec.updatedAt !== m.updatedAt));
      }) : [];
      const _nxSig = _manualNx.map((m) => `${m.id}:${m.version || ""}:${m.updatedAt || ""}`).sort().join("|");
      if (_manualNx.length && _nxSig !== _wsSt.lastNexusWarnSig) {
        useWorkshop.setState({ lastNexusWarnSig: _nxSig });
        useStore.getState().showToast("info", `Có ${_manualNx.length} mod Nexus đã cài có bản mới — mở tab Nexus Mods hoặc nhập Nexus API Key để cập nhật.`, 4000);
      }
    }
    if (_wsSt.autoDownload && next.state === "ready" && next.notice && (next.notice.added?.length || next.notice.updated?.length) && _wsSt.lastAutoNotice !== next.notice.syncedAt) {
      useWorkshop.setState({ lastAutoNotice: next.notice.syncedAt });
      void runWorkshopBatchDownload("notice", true);
    }'''
js = js[:i_swhs] + nl + sw_hook_body.replace("\n", nl) + nl + js[i_swhe:]

# 2i-7. Replace Downloads({ mod, detail }) cleanly: strip Chinese netdisks (Quark/PikPak), keep DirectModBtn + GameBanana + Nexus + fallback Trang web (idempotent slice!)
dl_fn_start = 'function Downloads({ mod, detail = false }) {'
dl_fn_end   = 'function Workshop({ initialCharacter = "all", initialMod, updates = false }) {'
assert dl_fn_start in js and dl_fn_end in js, "Downloads function slice anchors not found"
i_dls = js.index(dl_fn_start)
i_dle = js.index(dl_fn_end, i_dls)
dl_fn_new = '''function Downloads({ mod, detail = false }) {
  const t2 = useT();
  const isInstalled = useWorkshop((s2) => !!s2.installed[String(mod.id)]);
  const labels2 = { gamebanana: "GameBanana", nexus: "Nexus" };
  const sources2 = (!detail && isInstalled) ? [] : mod.sources.filter((s) => !["quark", "quark-backup", "pikpak"].includes(s.id));
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-links", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx(DirectModBtn, { mod, detail }),
    sources2.map((s) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { onClick: () => void open(mod.id, s.id), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(CloudDownload, { size: 13 }),
      labels2[s.id] || s.id
    ] }, s.id)),
    !detail && !isInstalled && !sources2.length && !(mod.gbModUrl || mod.nexusModId) && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { onClick: () => void open(mod.id), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 13 }),
      t2("作品页", "Trang web")
    ] })
  ] });
}
'''
js = js[:i_dls] + dl_fn_new.replace("\n", nl) + js[i_dle:]

# 2i-8. Multi-Source Workshop state, source tabs (All / Modulus / GameBanana / Nexus), inline Nexus API Key bar, header controls & card source badge (100% idempotent slices!)
ws_body_start = '  const loc = lang === "en" ? "en-US" : "zh-CN";'
ws_body_end   = '  const characters2 = catalog.filter((c) => entries.some((e) => e.card === c) || c.id === target);'
i_wbs = js.index(ws_body_start, js.index('function Workshop(')) + len(ws_body_start)
i_wbe = js.index(ws_body_end, i_wbs)
ws_body_new = '''
  const { catalog: feed, offline, refreshing, badges, autoTranslate, autoUpdate, autoEnable, autoDownload, translating, updatingInstalled, batchDownloading, hasNexusKey, installed } = useWorkshop();
  reactExports.useEffect(() => { void refreshWorkshopInstalled(); void refreshNexusKey(); void refreshModQueue(); void refreshModConflicts(); }, []);
  const [onlyUpdates, setOnlyUpdates] = reactExports.useState(updates);
  const [sourceFilter, setSourceFilter] = reactExports.useState("all");
  const [nxKeyOpen, setNxKeyOpen] = reactExports.useState(false);
  const [nxKeyDraft, setNxKeyDraft] = reactExports.useState("");
  const [query, search] = reactExports.useState("");
  const [target, filter] = reactExports.useState(initialCharacter);
  const [popular, sort] = reactExports.useState(false);
  const [selected, select] = reactExports.useState(initialMod);
  const strip = reactExports.useRef(null);
  reactExports.useEffect(() => {
    void syncWorkshop();
    const row = strip.current;
    const scroll = (e) => {
      if (e.deltaX || !e.deltaY) return;
      const before = row.scrollLeft;
      row.scrollLeft += e.deltaY;
      if (row.scrollLeft !== before) e.preventDefault();
    };
    row.addEventListener("wheel", scroll, { passive: false });
    return () => row.removeEventListener("wheel", scroll);
  }, []);
  const allEntries = reactExports.useMemo(() => (feed?.items ?? []).map((mod) => ({ mod, card: workshopCharacter(mod) })), [feed]);
  const srcCounts = reactExports.useMemo(() => {
    let all = 0, modulus = 0, gamebanana = 0, nexus = 0;
    for (const { mod } of allEntries) {
      const s2 = mod.catalogSource || "modulus";
      if (s2 === "modulus") modulus++;
      else if (s2 === "gamebanana") gamebanana++;
      else if (s2 === "nexus") nexus++;
      if (!mod.dupOfModulus) all++;
    }
    return { all, modulus, gamebanana, nexus };
  }, [allEntries]);
  const outdatedCount = reactExports.useMemo(() => {
    let n = 0;
    for (const { mod } of allEntries) {
      const rec = installed[String(mod.id)];
      if (!rec) continue;
      if (rec.version !== (mod.version || "1.0") || (!!mod.updatedAt && rec.updatedAt !== mod.updatedAt)) n++;
    }
    return n;
  }, [allEntries, installed]);
  const entries = reactExports.useMemo(() => allEntries.filter(({ mod }) => sourceFilter === "all" ? !mod.dupOfModulus : (mod.catalogSource || "modulus") === sourceFilter), [allEntries, sourceFilter]);
  const list = entries.filter(({ mod, card }) => (!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all")).sort(({ mod: a }, { mod: b }) => (popular ? b.downloadCount - a.downloadCount : (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "")) || b.id - a.id);
  const sets = useWorkshopSets(list.map((e) => e.mod));
  const setCount = sets.cards.filter((c) => c.members.length > 1).length;
  const detail = feed?.items.find((item) => item.id === selected);
  const filtered = onlyUpdates || sourceFilter !== "all" || target !== "all" || !!query.trim();
  const clear = () => {
    setOnlyUpdates(false);
    setSourceFilter("all");
    filter("all");
    search("");
  };
'''
js = js[:i_wbs] + ws_body_new.replace("\n", nl) + js[i_wbe:]

# Update Silver Palace Workshop Panel title
ws_title_old = 'className: "spw-filter", title: t2("模序创意工坊", "Kho mod Modulus")'
ws_title_new = 'className: "spw-filter", title: t2("多源创意工坊 · Modulus · GameBanana · Nexus", "Kho mod · Modulus · GameBanana · Nexus")'
if ws_title_old in js:
    js = js.replace(ws_title_old, ws_title_new, 1)

# Workshop header aside controls
ws_aside_start = '        refreshing ? t2("刷新中…", "Đang làm mới…") : t2("全部刷新", "Làm mới tất cả")\n      ] }),'
ws_aside_end   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", onClick: () => void window.silver.openLink("workshop"),'
was_a = ws_aside_start.replace("\n", nl)
wae_a = ws_aside_end.replace("\n", nl)
assert was_a in js and wae_a in js, "Workshop header aside anchors not found"
i_was = js.index(was_a) + len(was_a)
i_wae = js.index(wae_a, i_was)
ws_aside_extra = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: autoTranslate ? "gold" : "ghost", disabled: translating, onClick: () => setWorkshopAutoTranslate(!autoTranslate), title: t2("自动将所有新增 Mod 名称与简介翻译为越南语并缓存", "Tự động dịch toàn bộ tên & mô tả mod mới sang tiếng Việt và lưu cache"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Globe, { size: 13 }),
        translating ? t2("翻译中…", "Đang dịch…") : autoTranslate ? t2("自动翻译：开", "Auto dịch: Bật") : t2("自动翻译：关", "Auto dịch: Tắt")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: autoDownload ? "gold" : "ghost", onClick: () => setWorkshopAutoDownload(!autoDownload), title: t2("检测到工坊新增或更新 Mod 时自动下载并导入 Mod 库", "Tự động tải & cài vào thư viện Mod mỗi khi kho mod có bản mới"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Download, { size: 13 }),
        autoDownload ? t2("自动下载：开", "Auto tải: Bật") : t2("自动下载：关", "Auto tải: Tắt")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", disabled: batchDownloading, onClick: () => void runWorkshopBatchDownload("updates", false), title: t2("立即下载最新或已更新的直连 Mod 到 Mod 库", "Tải ngay các mod mới / bản cập nhật hỗ trợ tải trực tiếp vào thư viện Mod"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(CloudDownload, { size: 13 }),
        batchDownloading ? t2("下载中…", "Đang tải mod…") : t2("下载新 Mod", "Tải mod mới")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "ghost", disabled: translating, onClick: () => void runWorkshopTranslate(true), title: t2("立即重新翻译所有工坊 Mod", "Dịch lại toàn bộ tên & mô tả kho mod"), children: [
        t2("立即翻译", "Dịch ngay")
      ] }),'''
js = js[:i_was] + nl + ws_aside_extra.replace("\n", nl) + nl + js[i_wae:]

# Insert multi-source filter tabs + inline Nexus API Key editor right above spw-strip (idempotent slice)
src_bar_start = '        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "seg", children: [t2("最新更新", "Mới nhất"), t2("下载最多", "Tải nhiều nhất")].map((label, i) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { "aria-pressed": popular === !!i, className: popular === !!i ? "on" : "", onClick: () => sort(!!i), children: label }, i)) })\n      ] }),'
src_bar_end   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-strip", ref: strip, children: ['
sbs_a = src_bar_start.replace("\n", nl)
sbe_a = src_bar_end.replace("\n", nl)
assert sbs_a in js and sbe_a in js, "Workshop source-bar anchors not found"
i_sbs = js.index(sbs_a) + len(sbs_a)
i_sbe = js.index(sbe_a, i_sbs)
ws_src_bar = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center", justifyContent: "space-between", marginTop: "8px" }, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center" }, children: [
          { id: "all", label: t2("全部来源", "Tất cả"), count: srcCounts.all, accent: "#d8b36a" },
          { id: "modulus", label: "Modulus", count: srcCounts.modulus, accent: "#b89bff" },
          { id: "gamebanana", label: "GameBanana", count: srcCounts.gamebanana, accent: "#f2d06b" },
          { id: "nexus", label: "Nexus Mods", count: srcCounts.nexus, accent: "#f09d51" }
        ].map((src) => {
          const active = sourceFilter === src.id;
          return /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            "aria-pressed": active,
            onClick: () => setSourceFilter(src.id),
            style: {
              display: "inline-flex",
              alignItems: "center",
              gap: "6px",
              padding: "4px 10px",
              borderRadius: "6px",
              fontSize: "12px",
              fontWeight: active ? 600 : 500,
              cursor: "pointer",
              background: active ? "rgba(216,179,106,0.22)" : "rgba(255,255,255,0.04)",
              border: `1px solid ${active ? src.accent : "rgba(255,255,255,0.10)"}`,
              color: active ? "#fff4dc" : "rgba(235,226,208,0.82)"
            },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { width: "7px", height: "7px", borderRadius: "50%", background: src.accent, opacity: active ? 1 : 0.7 } }),
              src.label,
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { style: { opacity: 0.72, fontSize: "11px" }, children: src.count })
            ]
          }, src.id);
        }) }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center" }, children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            disabled: updatingInstalled,
            onClick: () => void runWorkshopUpdateInstalled(false, outdatedCount === 0),
            title: t2("检查并更新全部三个来源（Modulus / GameBanana / Nexus）中已安装且有新版本的 Mod，自动保留分类与启用状态", "Kiểm tra & cập nhật tất cả mod đã cài có bản mới trên cả 3 nguồn (Modulus · GameBanana · Nexus), tự giữ nguyên trạng thái bật/tắt"),
            style: {
              display: "inline-flex",
              alignItems: "center",
              gap: "5px",
              padding: "4px 10px",
              borderRadius: "6px",
              fontSize: "11.5px",
              fontWeight: outdatedCount > 0 ? 600 : 500,
              cursor: updatingInstalled ? "wait" : "pointer",
              background: outdatedCount > 0 ? "linear-gradient(180deg, rgba(216,179,106,0.34), rgba(182,141,70,0.22))" : "rgba(255,255,255,0.05)",
              border: `1px solid ${outdatedCount > 0 ? "rgba(216,179,106,0.68)" : "rgba(255,255,255,0.12)"}`,
              color: outdatedCount > 0 ? "#fff0cb" : "rgba(235,226,208,0.85)"
            },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 12 }),
              updatingInstalled
                ? t2("正在更新 Mod…", "Đang cập nhật…")
                : outdatedCount > 0
                  ? t2(`更新已装 Mod (${outdatedCount})`, `Cập nhật mod (${outdatedCount})`)
                  : t2("检查 Mod 更新", "Cập nhật mod")
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            onClick: () => setWorkshopAutoUpdate(!autoUpdate),
            title: t2("开启后每次启动工具箱或刷新工坊时，自动更新已安装的 Modulus / GameBanana / Nexus Mod（游戏运行时自动跳过）", "Khi bật, mỗi lần mở Toolbox hoặc làm mới kho sẽ tự động cập nhật các mod đã cài trên cả 3 nguồn (tự bỏ qua nếu game đang chạy)"),
            style: {
              display: "inline-flex",
              alignItems: "center",
              gap: "5px",
              padding: "4px 9px",
              borderRadius: "6px",
              fontSize: "11.5px",
              cursor: "pointer",
              background: autoUpdate ? "rgba(74, 173, 120, 0.18)" : "rgba(255,255,255,0.04)",
              border: `1px solid ${autoUpdate ? "rgba(104, 211, 152, 0.5)" : "rgba(255,255,255,0.12)"}`,
              color: autoUpdate ? "#aef0c9" : "rgba(235,226,208,0.72)"
            },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Sparkles, { size: 12 }),
              autoUpdate ? t2("自动更新：开", "Auto cập nhật: Bật") : t2("自动更新：关", "Auto cập nhật: Tắt")
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            onClick: () => setWorkshopAutoEnable(!autoEnable),
            title: t2("开启后点击「一键下载安装」下载完 Mod 会自动启用进游戏", "Khi bật, bấm «Tải & Cài» sẽ tự động kích hoạt mod vào game ngay sau khi tải xong"),
            style: {
              display: "inline-flex",
              alignItems: "center",
              gap: "5px",
              padding: "4px 9px",
              borderRadius: "6px",
              fontSize: "11.5px",
              cursor: "pointer",
              background: autoEnable ? "rgba(74, 173, 120, 0.18)" : "rgba(255,255,255,0.04)",
              border: `1px solid ${autoEnable ? "rgba(104, 211, 152, 0.5)" : "rgba(255,255,255,0.12)"}`,
              color: autoEnable ? "#aef0c9" : "rgba(235,226,208,0.72)"
            },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Power, { size: 12 }),
              autoEnable ? t2("下载后自动启用：开", "Auto bật: Bật") : t2("下载后自动启用：关", "Auto bật: Tắt")
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            onClick: () => setNxKeyOpen((v) => !v),
            title: t2("可选：填入个人 Nexus Premium API Key 即可一键直下 Nexus Mod（留空则直接打开网页下载）", "Tùy chọn: nhập Nexus Personal API Key (tài khoản Premium) để tải & tự cập nhật Nexus 1 chạm; để trống sẽ mở trang tải trên trình duyệt"),
            style: {
              display: "inline-flex",
              alignItems: "center",
              gap: "5px",
              padding: "4px 9px",
              borderRadius: "6px",
              fontSize: "11.5px",
              cursor: "pointer",
              background: hasNexusKey ? "rgba(74, 173, 120, 0.18)" : "rgba(240, 157, 81, 0.12)",
              border: `1px solid ${hasNexusKey ? "rgba(104, 211, 152, 0.5)" : "rgba(240, 157, 81, 0.35)"}`,
              color: hasNexusKey ? "#aef0c9" : "#f5c490"
            },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Lock, { size: 12 }),
              hasNexusKey ? t2("Nexus Key 已配置", "Nexus Key ✓") : t2("配置 Nexus API Key", "Nexus API Key")
            ]
          })
        ] })
      ] }),
      nxKeyOpen && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap", marginTop: "6px", padding: "8px 10px", borderRadius: "8px", background: "rgba(0,0,0,0.28)", border: "1px solid rgba(240,157,81,0.28)" }, children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("input", {
          type: "password",
          value: nxKeyDraft,
          onChange: (e) => setNxKeyDraft(e.target.value),
          placeholder: t2("粘贴你的 Nexus Mods Personal API Key（仅存本机，Premium 可一键下载）…", "Dán Nexus Mods Personal API Key (lưu cục bộ, tài khoản Premium tải 1 chạm)…"),
          style: { flex: "1 1 240px", minWidth: "200px", padding: "5px 9px", borderRadius: "6px", border: "1px solid rgba(255,255,255,0.14)", background: "rgba(20,17,15,0.85)", color: "#f6efe2", fontSize: "12px" }
        }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", onClick: async () => { await saveNexusKey(nxKeyDraft); setNxKeyDraft(""); setNxKeyOpen(false); }, children: t2("保存", "Lưu Key") }),
        hasNexusKey && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "crimson", onClick: async () => { await saveNexusKey(""); setNxKeyDraft(""); setNxKeyOpen(false); }, children: t2("清除", "Xóa Key") }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", onClick: () => setNxKeyOpen(false), children: t2("取消", "Đóng") })
      ] }),'''
js = js[:i_sbs] + nl + ws_src_bar.replace("\n", nl) + nl + js[i_sbe:]

# Insert compact source badge inside each card's spw-meta (idempotent slice)
meta_start = '        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-meta", children: ['
meta_end   = '          mod.author && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: ['
assert meta_start in js and meta_end in js, "spw-meta anchors not found"
i_ms = js.index(meta_start) + len(meta_start)
i_me = js.index(meta_end, i_ms)
meta_src_badge = '''          (() => {
            const src = mod.catalogSource || "modulus";
            const cfg = src === "gamebanana"
              ? { label: "GameBanana", bg: "rgba(242,208,107,0.18)", bd: "rgba(242,208,107,0.45)", fg: "#f7de8c" }
              : src === "nexus"
                ? { label: "Nexus", bg: "rgba(240,157,81,0.18)", bd: "rgba(240,157,81,0.45)", fg: "#ffc892" }
                : { label: "Modulus", bg: "rgba(184,155,255,0.16)", bd: "rgba(184,155,255,0.38)", fg: "#d8c7ff" };
            return /* @__PURE__ */ jsxRuntimeExports.jsx("span", {
              style: { padding: "1px 6px", borderRadius: "4px", fontSize: "10.5px", fontWeight: 600, background: cfg.bg, border: `1px solid ${cfg.bd}`, color: cfg.fg },
              children: cfg.label
            });
          })(),'''
js = js[:i_ms] + nl + meta_src_badge.replace("\n", nl) + nl + js[i_me:]

# 2i-9. SilverShelf hides duplicate GameBanana entries already mirrored on Modulus
shelf_old = '    mods: catalog2?.items ?? [],'
shelf_new = '    mods: (catalog2?.items ?? []).filter((m) => !m.dupOfModulus),'
if shelf_old in js:
    js = js.replace(shelf_old, shelf_new, 1)

# 2j. Mod Priority (_P Load Order), Same-Character Conflict Banner & Extra Mods (ASI / Lua / INI) Manager (100% idempotent!)
# 2j-1. Priority dropdown inside SilverCharacterMods row (right before Trash2 button)
scm_prio_anchor = '''                      /* @__PURE__ */ jsxRuntimeExports.jsx(
                        "button",
                        {
                          type: "button",
                          className: "sw-icon is-danger",
                          title: t2("移到回收站", "Chuyển vào Thùng rác"),'''
if 'jsx(ModPrioSelect, { mod, disabled, onSetPriority: props.onSetPriority })' not in js:
    sa = scm_prio_anchor.replace("\n", nl)
    assert sa in js, "SilverCharacterMods Trash2 anchor not found"
    js = js.replace(sa, '                      /* @__PURE__ */ jsxRuntimeExports.jsx(ModPrioSelect, { mod, disabled, onSetPriority: props.onSetPriority }),' + nl + sa, 1)

# 2j-2. Priority row inside PakPanel (SilverUtilityMods)
pak_sig_old = 'function PakPanel({ mod, cards, label, disabled, onToggle, onOpen, onRemove, onAssign, onRename, onNote }) {'
pak_sig_new = 'function PakPanel({ mod, cards, label, disabled, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {'
if pak_sig_old in js:
    js = js.replace(pak_sig_old, pak_sig_new, 1)

pak_row_anchor = '    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spl-buttons", children: [\n      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { disabled, onClick: () => onOpen(mod.name), children: ['
if 'title: t2("加载优先级（_P）", "Độ ưu tiên nạp (_P)")' not in js:
    pra = pak_row_anchor.replace("\n", nl)
    assert pra in js, "PakPanel spl-buttons anchor not found"
    pak_prio_row = '''    /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
      title: t2("加载优先级（_P）", "Độ ưu tiên nạp (_P)"),
      hint: t2("数值越高越靠后挂载，覆盖同资源低优先级 Mod（自动同步重命名 .pak/.ucas/.utoc）。", "Số càng cao càng nạp sau và ghi đè mod thấp hơn (tự đổi tên đồng bộ .pak/.ucas/.utoc)."),
      children: /* @__PURE__ */ jsxRuntimeExports.jsx(ModPrioSelect, { mod, disabled, onSetPriority })
    }),'''
    js = js.replace(pra, pak_prio_row.replace("\n", nl) + nl + pra, 1)

# 2j-3. Inside Workspace (ModsPage$1): add setModPriority handler, sameCharConflicts detector & keepHighestConflict resolver (idempotent slice)
ws_fn_start = '  const workspace = tab === 0 && !!active2;'
ws_fn_end   = '  const switchTab = (i) => {'
assert ws_fn_start in js and ws_fn_end in js, "Workspace helper anchors not found"
i_wfs = js.index(ws_fn_start) + len(ws_fn_start)
i_wfe = js.index(ws_fn_end, i_wfs)
ws_extra_helpers = '''
  const assetConflicts = useWorkshop((s2) => s2.assetConflicts);
  reactExports.useEffect(() => { void refreshModQueue(); void refreshModConflicts(); }, [mods]);
  const keepOnlyConflictMod = async (groupMods, keepName) => {
    const toOff = groupMods.filter((m) => m.name !== keepName);
    let anyQueued = false;
    for (const m of toOff) {
      const res = await change({ action: "toggle", name: m.name, enabled: false });
      if (res?.queued) anyQueued = true;
    }
    void refreshWorkshopInstalled();
    void refreshModConflicts();
    if (!anyQueued) {
      useStore.getState().showToast("ok", `Đã tắt ${toOff.length} mod xung đột và chỉ giữ lại «${prefs.names[keepName] || keepName}»!`, 3200);
    }
  };
  const setModPriority = async (name, priority) => {
    if (!window.silver?.modSetPriority) return;
    const r = await window.silver.modSetPriority({ name, priority }).catch(() => null);
    if (r?.ok && r.value) {
      setMods(r.value);
      if (r.value.queue) useWorkshop.setState({ queue: r.value.queue });
      if (r.value.queued) {
        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng đặt độ ưu tiên «${name}» = ${priority} (tự áp dụng ngay khi thoát game)!`, 3600);
      } else {
        useStore.getState().showToast("ok", `Đã đặt độ ưu tiên nạp «${name}» = ${priority}!`, 2400);
        void refreshWorkshopInstalled();
        void refreshModConflicts();
      }
    } else {
      useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Đổi độ ưu tiên thất bại (hãy đóng game & Launcher trước).", 3400);
    }
  };
  const sameCharConflicts = reactExports.useMemo(() => {
    const covered = new Set((assetConflicts || []).flatMap((g) => (g.mods || []).map((m) => m.name)));
    const byGroup = new Map();
    for (const m of items) {
      if (!m.enabled || !m.group || m.group === "utility" || m.group === "other") continue;
      if (!byGroup.has(m.group)) byGroup.set(m.group, []);
      byGroup.get(m.group).push(m);
    }
    const out = [];
    for (const [gid, arr] of byGroup.entries()) {
      if (arr.length < 2) continue;
      if (arr.every((m) => covered.has(m.name))) continue;
      const sorted = [...arr].sort((a, b) => parseModPrio(b.stem) - parseModPrio(a.stem) || a.name.localeCompare(b.name));
      const card = all.find((c) => c.id === gid);
      out.push({ gid, cardLabel: card ? label(card) : gid, mods: sorted });
    }
    return out;
  }, [items, all, label, assetConflicts]);
  const keepHighestConflict = async (groupMods) => {
    for (const m of groupMods.slice(1)) {
      await change({ action: "toggle", name: m.name, enabled: false });
    }
    useStore.getState().showToast("ok", `Đã tắt ${groupMods.length - 1} mod trùng và giữ lại «${prefs.names[groupMods[0].name] || groupMods[0].name}»!`, 2800);
  };
'''
js = js[:i_wfs] + ws_extra_helpers.replace("\n", nl) + js[i_wfe:]

# Pass onSetPriority to both SilverUtilityMods and SilverCharacterMods
onrem_old = '            onRemove: (name) => void remove(name),'
onrem_new = '            onRemove: (name) => void remove(name),\n            onSetPriority: (name, priority) => void setModPriority(name, priority),'
if 'onSetPriority: (name, priority) => void setModPriority(name, priority),' not in js:
    assert js.count(onrem_old) == 2, f"Workspace onRemove count: {js.count(onrem_old)}"
    js = js.replace(onrem_old, onrem_new.replace("\n", nl))

# 2j-4. Render Same-Character Conflict Warning Banner in tab === 0 (idempotent slice)
conf_start = '              folder + "/" + name\n            ))\n          }\n        ),'
conf_end   = '        tab === 1 ? /* @__PURE__ */ jsxRuntimeExports.jsx(WorkshopAccess,'
cs_a = conf_start.replace("\n", nl)
ce_a = conf_end.replace("\n", nl)
assert cs_a in js and ce_a in js, "Conflict banner anchors not found"
i_cs = js.index(cs_a) + len(cs_a)
i_ce = js.index(ce_a, i_cs)
conf_banner = '''        /* @__PURE__ */ jsxRuntimeExports.jsx(ModQueueBanner, { onApplied: () => void change({ action: "list" }) }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(AssetConflictsBanner, { prefs, disabled, onKeepOnly: keepOnlyConflictMod }),
        tab === 0 && !!sameCharConflicts.length && /* @__PURE__ */ jsxRuntimeExports.jsx(
          Panel$1,
          {
            title: t2("同角色 Mod 冲突提醒", "Cảnh báo xung đột: đang bật nhiều mod cho cùng 1 nhân vật"),
            icon: /* @__PURE__ */ jsxRuntimeExports.jsx(TriangleAlert, { size: 15 }),
            children: sameCharConflicts.map(({ gid, cardLabel, mods: cMods }) => /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: `${cardLabel} (${cMods.length} mod đang bật)`,
                hint: `Đang ưu tiên cao nhất: «${prefs.names[cMods[0].name] || cMods[0].name}» (P:${parseModPrio(cMods[0].stem)}) — đè lên: ${cMods.slice(1).map((m) => `«${prefs.names[m.name] || m.name}» (P:${parseModPrio(m.stem)})`).join(", ")}.`,
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, {
                  size: "sm",
                  variant: "gold",
                  disabled,
                  onClick: () => void keepHighestConflict(cMods),
                  children: t2("仅保留最高优先级", "Chỉ giữ bản ưu tiên cao nhất")
                })
              },
              gid
            ))
          }
        ),'''
js = js[:i_cs] + nl + conf_banner.replace("\n", nl) + nl + js[i_ce:]

# 2j-5. Mount ExtraModsSection (ASI / Lua / INI + Everlight Lua Scripting) inside tab === 2 ("Khởi chạy và cài đặt") (idempotent!)
tab2_old = ' }) : tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, { title: t2("Mod 启动与设置", "Khởi chạy và cài đặt"), en: "PAK", children: ['
tab2_new = ' }) : tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [ /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, { title: t2("Mod 启动与设置", "Khởi chạy và cài đặt"), en: "PAK", children: ['
tab2_end_old = 'label: t2("使用 Mod", "Dùng mod"), onChange: (enabled) => void change({ action: "loader", enabled }) }) })\n        ] }) : active2?.id === "utility" ?'
tab2_end_new = 'label: t2("使用 Mod", "Dùng mod"), onChange: (enabled) => void change({ action: "loader", enabled }) }) })\n        ] }), /* @__PURE__ */ jsxRuntimeExports.jsx(ExtraModsSection, { disabled: disabled || !mods, onRefreshMods: () => void change({ action: "list" }) }) ] }) : active2?.id === "utility" ?'
if 'jsx(ExtraModsSection,' not in js:
    assert tab2_old in js and tab2_end_old.replace("\n", nl) in js, "tab === 2 ExtraModsSection anchors not found"
    js = js.replace(tab2_old, tab2_new, 1)
    js = js.replace(tab2_end_old.replace("\n", nl), tab2_end_new.replace("\n", nl), 1)

# 2j-6. Sync useMods() & Workspace.remove() with in-game mod queue + auto-refresh when queue applies after game exit (idempotent!)
um_change_old = '  async function change(request, onError) {\n    const next = await run(t2("正在处理 Mod…", "Đang cập nhật mod…"), () => window.silver.mods(request), { skipRefresh: true, onError });\n    if (next) setMods(next);\n    return next;\n  }'
um_change_new = '  reactExports.useEffect(() => {\n    const onApplied = () => {\n      if (!root) return;\n      void window.silver.mods({ action: "list" }).then((r) => { if (r?.ok) setMods(r.value); }).catch(() => {});\n    };\n    window.addEventListener("sp-mod-queue-applied", onApplied);\n    return () => window.removeEventListener("sp-mod-queue-applied", onApplied);\n  }, [root]);\n  async function change(request, onError) {\n    const next = await run(t2("正在处理 Mod…", "Đang cập nhật mod…"), () => window.silver.mods(request), { skipRefresh: true, onError });\n    if (next) {\n      setMods(next);\n      void refreshModConflicts();\n      if (next.queue) useWorkshop.setState({ queue: next.queue });\n      if (next.queued) {\n        const act = request.action === "delete" ? "gỡ" : request.enabled ? "bật" : "tắt";\n        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng ${act} «${request.name}» (tự áp dụng ngay khi thoát game)!`, 3600);\n      } else if (next.installedInGame) {\n        useStore.getState().showToast("info", "Game đang chạy — đã giải nén mod vào thư viện Mod (an toàn, có thể xếp hàng bật ngay)!", 3800);\n      }\n    }\n    return next;\n  }'
if 'sp-mod-queue-applied' not in js or 'if (next.queued)' not in js:
    uc_o = um_change_old.replace("\n", nl)
    assert uc_o in js, "useMods change() anchor not found"
    js = js.replace(uc_o, um_change_new.replace("\n", nl), 1)

ws_rem_old = '    if (answer === "confirm" && await change({ action: "delete", name })) {'
ws_rem_new = '    const _delRes = answer === "confirm" ? await change({ action: "delete", name }) : null;\n    if (_delRes && !_delRes.queued) {'
if ws_rem_old in js:
    js = js.replace(ws_rem_old, ws_rem_new.replace("\n", nl), 1)

# 2k. Silvernia Launcher UI Rebrand: remove Azur Promilia, Chinese-only toggles (ZH / Tin tức / Quark / PikPak / Bilibili) (100% idempotent!)
# 2k-1. Lock useFusion to Silver Palace & disable changeGame
uf_start = 'const useFusion = create(() => ({'
uf_end   = 'function changeGame(event) {'
assert uf_start in js and uf_end in js, "useFusion anchors not found"
i_ufs = js.index(uf_start)
i_ufe = js.index(uf_end, i_ufs)
js = js[:i_ufs] + ('const useFusion = create(() => ({\n  silver: true,\n  switching: false\n}));\n').replace("\n", nl) + js[i_ufe:]

cg_orig = 'function changeGame(event) {\n  const current = useFusion.getState();'
cg_new  = 'function changeGame(event) {\n  return;\n  const current = useFusion.getState();'
if cg_orig.replace("\n", nl) in js:
    js = js.replace(cg_orig.replace("\n", nl), cg_new.replace("\n", nl), 1)

# 2k-2. Disable Azur startup edition-news auto-popup modal
en_start = '  reactExports.useEffect(() => {\n    const timer = setTimeout(() => {'
en_end   = 'function refreshGame() {'
ens_a = en_start.replace("\n", nl)
if ens_a in js:
    i_ens = js.index(ens_a)
    i_ene = js.index(en_end, i_ens)
    js = js[:i_ens] + '}\n'.replace("\n", nl) + js[i_ene:]

# 2k-3. Update sidebar NAV, PRIMARY_NAV & SILVER_ICONS: remove Azur "games" tab, add embedded SilverPalaceTools & Wiki Viet Nam workspaces (100% idempotent!)
nav_start = 'const NAV = ['
nav_end   = '];'
assert nav_start in js, "NAV anchor not found"
i_nvs = js.index(nav_start)
i_nve = js.index(nav_end, i_nvs) + len(nav_end)
new_nav = '''const NAV = [
  { page: "home", zh: "开始游戏", en: "Chơi", icon: Gamepad2 },
  { page: "frame", zh: "DLSS5与帧生成", en: "DLSS5 và FG", icon: Sparkles },
  { page: "filters", zh: "画面滤镜", en: "Bộ lọc", icon: Palette },
  { page: "mods", zh: "Mod 管理", en: "Mod", icon: Puzzle },
  { page: "presets", zh: "预设管理", en: "Cấu hình", icon: Bookmark },
  { page: "sptools", zh: "SilverPalaceTools", en: "SilverPalaceTools", icon: Wrench },
  { page: "wikivn", zh: "Wiki Việt Nam", en: "Wiki Việt Nam", icon: MapPin },
  { page: "keys", zh: "快捷键", en: "Phím tắt", icon: Keyboard },
  { page: "diag", zh: "诊断与日志", en: "Chẩn đoán", icon: HeartPulse },
  { page: "restore", zh: "恢复与卸载", en: "Khôi phục", icon: LifeBuoy },
  { page: "update", zh: "软件更新", en: "Cập nhật", icon: RefreshCw },
  { page: "about", zh: "关于", en: "Giới thiệu", icon: Info }
];'''
js = js[:i_nvs] + new_nav.replace("\n", nl) + js[i_nve:]
assert 'page: "games"' not in js[js.index('const NAV = ['):js.index('];', js.index('const NAV = ['))], "NAV still contains games tab"

pnav_start = 'const PRIMARY_NAV = '
pnav_end   = 'const SYSTEM_NAV = '
assert pnav_start in js and pnav_end in js, "PRIMARY_NAV anchor not found"
i_pns = js.index(pnav_start)
i_pne = js.index(pnav_end, i_pns)
js = js[:i_pns] + 'const PRIMARY_NAV = NAV.filter((item) => ["home", "frame", "filters", "mods", "presets", "sptools", "wikivn"].includes(item.page));' + nl + js[i_pne:]

sicon_old = '  presets: Bookmark,\n  keys: HudKeyIcon,'.replace("\n", nl)
sicon_new = '  presets: Bookmark,\n  sptools: Wrench,\n  wikivn: MapPin,\n  keys: HudKeyIcon,'.replace("\n", nl)
if '  sptools: Wrench,' not in js:
    assert sicon_old in js, "SILVER_ICONS anchor not found"
    js = js.replace(sicon_old, sicon_new, 1)

# 2l. Persistent keep-alive embedded workspaces for silverpalacetools.com/vi & silverpalacewikivietnam.com (100% idempotent!)
sc_start = 'const SP_WEB_SITES = {' if 'const SP_WEB_SITES = {' in js else 'function SilverContent({ page }) {'
sc_end   = 'function SilverMain({ page, busy: busy2 }) {'
assert sc_start in js and sc_end in js, "SilverContent slice anchors not found"
i_scs = js.index(sc_start)
i_sce = js.index(sc_end, i_scs)
embedded_web_code = r'''const SP_WEB_SITES = {
  sptools: {
    title: "SilverPalaceTools",
    homeUrl: "https://silverpalacetools.com/vi",
    quick: [
      { label: "Trang chủ", url: "https://silverpalacetools.com/vi" },
      { label: "Bản đồ", url: "https://silverpalacetools.com/vi/map" },
      { label: "Tracker Gacha", url: "https://silverpalacetools.com/vi/tracker" },
      { label: "Tier List", url: "https://silverpalacetools.com/vi/tier-list" },
      { label: "Nhân vật", url: "https://silverpalacetools.com/vi/characters" },
      { label: "Đội hình", url: "https://silverpalacetools.com/vi/team-comps" },
      { label: "Pull Plan", url: "https://silverpalacetools.com/vi/pull-plan" },
      { label: "Planner", url: "https://silverpalacetools.com/vi/planner" },
      { label: "Quay thử", url: "https://silverpalacetools.com/vi/gacha-simulator" },
      { label: "Giftcode", url: "https://silverpalacetools.com/vi/code" },
      { label: "Hướng dẫn", url: "https://silverpalacetools.com/vi/guides" }
    ],
    more: [
      { label: "Thống kê Gacha toàn cầu", url: "https://silverpalacetools.com/vi/tracker/overall" },
      { label: "Thống kê sở hữu nhân vật", url: "https://silverpalacetools.com/vi/tracker/ownership" },
      { label: "Build Card (Hồ sơ)", url: "https://silverpalacetools.com/vi/profile" },
      { label: "Event Planner", url: "https://silverpalacetools.com/vi/event-planner" },
      { label: "Tính lượt quay", url: "https://silverpalacetools.com/vi/pull-calculator" },
      { label: "Motive", url: "https://silverpalacetools.com/vi/motives" },
      { label: "Epiphany", url: "https://silverpalacetools.com/vi/epiphanies" },
      { label: "Implement", url: "https://silverpalacetools.com/vi/implements" },
      { label: "Catalyst", url: "https://silverpalacetools.com/vi/catalysts" },
      { label: "Vật phẩm", url: "https://silverpalacetools.com/vi/items" },
      { label: "Công thức", url: "https://silverpalacetools.com/vi/recipes" },
      { label: "Thành tựu", url: "https://silverpalacetools.com/vi/achievements" },
      { label: "Silvercraft", url: "https://silverpalacetools.com/vi/silvercrafts" },
      { label: "Quái vật", url: "https://silverpalacetools.com/vi/monsters" },
      { label: "Sự kiện", url: "https://silverpalacetools.com/vi/events" },
      { label: "Tin tức", url: "https://silverpalacetools.com/vi/news" },
      { label: "Việt hóa (Trang web)", url: "https://silverpalacetools.com/vi/viet-hoa" }
    ]
  },
  wikivn: {
    title: "Wiki Việt Nam",
    homeUrl: "https://silverpalacewikivietnam.com/",
    quick: [
      { label: "Trang chủ", url: "https://silverpalacewikivietnam.com/" },
      { label: "Bản đồ (5.263)", url: "https://silverpalacewikivietnam.com/map" },
      { label: "Vụ án (27)", url: "https://silverpalacewikivietnam.com/cases" },
      { label: "Tracker Gacha", url: "https://silverpalacewikivietnam.com/tracker" },
      { label: "Tier List", url: "https://silverpalacewikivietnam.com/tier-list" },
      { label: "Đội hình", url: "https://silverpalacewikivietnam.com/best-teams" },
      { label: "Nhân vật", url: "https://silverpalacewikivietnam.com/characters" },
      { label: "Build", url: "https://silverpalacewikivietnam.com/builds" },
      { label: "Giftcode", url: "https://silverpalacewikivietnam.com/codes" },
      { label: "Tra UID", url: "https://silverpalacewikivietnam.com/showcase" },
      { label: "Quay thử", url: "https://silverpalacewikivietnam.com/gacha-simulator" }
    ],
    more: [
      { label: "Cốt truyện", url: "https://silverpalacewikivietnam.com/story" },
      { label: "Hồ sơ Silvernia", url: "https://silverpalacewikivietnam.com/silvernia-files" },
      { label: "Lệnh truy nã (18 mục tiêu)", url: "https://silverpalacewikivietnam.com/bounties" },
      { label: "Nhiệm vụ phụ", url: "https://silverpalacewikivietnam.com/quests" },
      { label: "Motive", url: "https://silverpalacewikivietnam.com/motives" },
      { label: "Epiphany", url: "https://silverpalacewikivietnam.com/epiphanies" },
      { label: "Implement", url: "https://silverpalacewikivietnam.com/implements" },
      { label: "Catalyst", url: "https://silverpalacewikivietnam.com/catalysts" },
      { label: "Tính lượt quay", url: "https://silverpalacewikivietnam.com/pull-count" },
      { label: "Kế hoạch nâng cấp (Planner)", url: "https://silverpalacewikivietnam.com/planner" },
      { label: "Hướng dẫn tổng hợp", url: "https://silverpalacewikivietnam.com/guides" },
      { label: "HD Vị trí trực tiếp (Live Map)", url: "https://silverpalacewikivietnam.com/guides/map-live-position" },
      { label: "Lịch sự kiện", url: "https://silverpalacewikivietnam.com/events" },
      { label: "Tin mới nhất", url: "https://silverpalacewikivietnam.com/news" },
      { label: "Silvercraft", url: "https://silverpalacewikivietnam.com/silvercrafts" },
      { label: "Nguyên liệu", url: "https://silverpalacewikivietnam.com/materials" },
      { label: "Phần thưởng", url: "https://silverpalacewikivietnam.com/rewards" },
      { label: "Kẻ địch", url: "https://silverpalacewikivietnam.com/enemies" },
      { label: "Quà tặng nhân vật", url: "https://silverpalacewikivietnam.com/gifts" },
      { label: "Món ăn", url: "https://silverpalacewikivietnam.com/food" },
      { label: "Hilbert's Hotel", url: "https://silverpalacewikivietnam.com/hilberts-hotel" },
      { label: "Scarlet Gambit", url: "https://silverpalacewikivietnam.com/scarlet-gambit" }
    ]
  }
};
const useWebNav = create(() => ({
  urls: { sptools: SP_WEB_SITES.sptools.homeUrl, wikivn: SP_WEB_SITES.wikivn.homeUrl },
  seq: { sptools: 0, wikivn: 0 },
  visited: { sptools: false, wikivn: false }
}));
function openInAppSite(site, url) {
  useWebNav.setState((st) => ({
    urls: { ...st.urls, [site]: url || SP_WEB_SITES[site].homeUrl },
    seq: { ...st.seq, [site]: (st.seq[site] || 0) + 1 },
    visited: { ...st.visited, [site]: true }
  }));
  useStore$1.getState().setPage(site);
}
function SilverWebPane({ site, active }) {
  const cfg = SP_WEB_SITES[site];
  const reqUrl = useWebNav((s) => s.urls[site]);
  const reqSeq = useWebNav((s) => s.seq[site]);
  const wvRef = reactExports.useRef(null);
  const initUrlRef = reactExports.useRef(reqUrl || cfg.homeUrl);
  const lastSeqRef = reactExports.useRef(reqSeq);
  const [curUrl, setCurUrl] = reactExports.useState(initUrlRef.current);
  const [loading, setLoading] = reactExports.useState(true);
  const [canBack, setCanBack] = reactExports.useState(false);
  const [canFwd, setCanFwd] = reactExports.useState(false);
  reactExports.useEffect(() => {
    const el = wvRef.current;
    if (!el) return;
    const syncNav = () => {
      try {
        const u = el.getURL?.();
        if (u) setCurUrl(u);
        setCanBack(!!el.canGoBack?.());
        setCanFwd(!!el.canGoForward?.());
      } catch {}
    };
    const onStart = () => setLoading(true);
    const onStop = () => { setLoading(false); syncNav(); };
    const onNav = (e) => { if (e?.url) setCurUrl(e.url); syncNav(); };
    el.addEventListener("did-start-loading", onStart);
    el.addEventListener("did-stop-loading", onStop);
    el.addEventListener("did-fail-load", onStop);
    el.addEventListener("did-navigate", onNav);
    el.addEventListener("did-navigate-in-page", onNav);
    return () => {
      el.removeEventListener("did-start-loading", onStart);
      el.removeEventListener("did-stop-loading", onStop);
      el.removeEventListener("did-fail-load", onStop);
      el.removeEventListener("did-navigate", onNav);
      el.removeEventListener("did-navigate-in-page", onNav);
    };
  }, []);
  reactExports.useEffect(() => {
    if (reqSeq === lastSeqRef.current) return;
    lastSeqRef.current = reqSeq;
    const el = wvRef.current;
    if (el && reqUrl) {
      setCurUrl(reqUrl);
      try { el.loadURL(reqUrl); } catch { el.setAttribute("src", reqUrl); }
    }
  }, [reqSeq, reqUrl]);
  const goTo = (url) => {
    if (!url) return;
    setCurUrl(url);
    const el = wvRef.current;
    if (el) {
      try { el.loadURL(url); } catch { el.setAttribute("src", url); }
    }
  };
  const norm = (u) => String(u || "").replace(/\/+$/, "");
  const curNorm = norm(curUrl.split(/[?#]/)[0]);
  const isMap = /\/map(?:$|[/?#])/i.test(curUrl);
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
    className: "sp-web-pane",
    style: { display: active ? "flex" : "none" },
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
        className: "sp-web-bar",
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
            className: "sp-web-nav",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-web-navbtn",
                disabled: !canBack,
                title: "Quay lại",
                onClick: () => { try { wvRef.current?.goBack?.(); } catch {} },
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(ArrowLeft, { size: 14 })
              }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-web-navbtn",
                disabled: !canFwd,
                title: "Đi tiếp",
                onClick: () => { try { wvRef.current?.goForward?.(); } catch {} },
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(ArrowRight, { size: 14 })
              }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-web-navbtn",
                title: "Tải lại trang",
                onClick: () => { try { wvRef.current?.reload?.(); } catch {} },
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(RotateCw, { size: 14, className: loading ? "sp-spin" : "" })
              })
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
            className: "sp-web-pills",
            children: cfg.quick.map((item) => {
              const on = curNorm === norm(item.url);
              return /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: `sp-web-pill ${on ? "on" : ""}`,
                onClick: () => goTo(item.url),
                children: item.label
              }, item.url);
            })
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
            className: "sp-web-actions",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsxs("select", {
                className: "sp-web-select",
                value: "",
                "aria-label": "Tất cả mục " + cfg.title,
                onChange: (e) => { if (e.target.value) goTo(e.target.value); },
                children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "", children: "Thêm mục ▾" }),
                  cfg.more.map((m) => /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: m.url, children: m.label }, m.url))
                ]
              }),
              site === "sptools" && /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-web-pill accent",
                title: "Mở bảng tích hợp cài Việt hóa, Ẩn UID & đổi Font chữ ngay trong Silvernia Launcher",
                onClick: () => useStore$1.getState().setPage("frame"),
                children: "Việt hóa · UID · Font"
              }),
              site === "wikivn" && isMap && /* @__PURE__ */ jsxRuntimeExports.jsx("span", {
                className: "sp-web-badge",
                title: "Hỗ trợ sẵn Vị trí trực tiếp trong Silvernia Launcher — tự chọn cửa sổ game Silver Palace khi bạn bấm Vị trí trực tiếp trên bản đồ",
                children: "Live Map ✓"
              }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sp-web-navbtn",
                title: "Mở trang hiện tại trên trình duyệt ngoài",
                onClick: () => void window.silver?.openWebUrl?.(curUrl),
                children: /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 14 })
              })
            ]
          })
        ]
      }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
        className: "sp-web-stage",
        children: [
          loading && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-web-progress" }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("webview", {
            ref: wvRef,
            src: initUrlRef.current,
            partition: "persist:silvernia-web",
            allowpopups: "true",
            style: { flex: 1, width: "100%", height: "100%", border: "none", background: "#0e0c0a" }
          })
        ]
      })
    ]
  });
}
function SilverContent({ page }) {
  const busy2 = useStore((s) => s.busy);
  const toast = useStore((s) => s.toast);
  const isWeb = page === "sptools" || page === "wikivn";
  const visited = useWebNav((s) => s.visited);
  reactExports.useEffect(() => {
    if (isWeb && !visited[page]) {
      useWebNav.setState((st) => ({ visited: { ...st.visited, [page]: true } }));
    }
  }, [isWeb, page, visited]);
  if (!isWeb && !silverPages[page]) return null;
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "silver-view game-pane", children: [
    !isWeb && /* @__PURE__ */ jsxRuntimeExports.jsx(SilverMain, { page, busy: !!busy2 }, page),
    (visited.sptools || page === "sptools") && /* @__PURE__ */ jsxRuntimeExports.jsx(SilverWebPane, { site: "sptools", active: page === "sptools" }),
    (visited.wikivn || page === "wikivn") && /* @__PURE__ */ jsxRuntimeExports.jsx(SilverWebPane, { site: "wikivn", active: page === "wikivn" }),
    toast && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-toast", children: toast.text })
  ] });
}
'''
js = js[:i_scs] + embedded_web_code.replace("\n", nl) + js[i_sce:]

# 2k-4. Rebrand NAMES$2 to Silvernia Launcher
n2_start = 'const NAMES$2 = {'
n2_end   = 'const GAME_NAMES = {'
assert n2_start in js and n2_end in js, "NAMES$2 anchors not found"
i_n2s = js.index(n2_start)
i_n2e = js.index(n2_end, i_n2s)
new_names2 = '''const NAMES$2 = {
  azur: { zh: "Silvernia Launcher", en: "Silvernia Launcher" },
  silver: { zh: "Silvernia Launcher", en: "Silvernia Launcher" }
};
'''
js = js[:i_n2s] + new_names2.replace("\n", nl) + js[i_n2e:]

# 2k-5. Force Vietnamese ("en") on startup (remove Chinese preference toggle)
lang_init_old = '        const preference = localStorage.getItem("modulus.ui.language.vi");\n        useStore$1.getState().setLang(preference === "zh" ? "zh" : "en");'
lang_init_new = '        useStore$1.getState().setLang("en");\n        void window.silver?.setLang?.("en");'
if lang_init_old.replace("\n", nl) in js:
    js = js.replace(lang_init_old.replace("\n", nl), lang_init_new.replace("\n", nl), 1)
assert 'useStore$1.getState().setLang("en");' in js, "Startup Vietnamese lang force not applied"

# 2k-6. Replace TitleBar cleanly: Silvernia Launcher branding, NO Tin tức, NO Azur Promilia switcher, NO ZH button (idempotent slice!)
tb_start = 'function TitleBar() {'
tb_end   = 'function firstReleaseNote(notes, lang) {'
assert tb_start in js and tb_end in js, "TitleBar slice anchors not found"
i_tbs = js.index(tb_start)
i_tbe = js.index(tb_end, i_tbs)
new_titlebar = '''function TitleBar() {
  const spRoot = useStore((s) => s.status?.game?.dir);
  const t2 = useT$1();
  const page = useStore$1((s) => s.page);
  const setPage = useStore$1((s) => s.setPage);
  const updateInfo = useStore$1((s) => s.updateInfo);
  const updateReady = useStore$1((s) => !!s.updateInfo && s.updateReadyVersion === s.updateInfo.latestVersion);
  const [maximized, setMaximized] = reactExports.useState(false);
  reactExports.useEffect(() => {
    const off = window.toolbox?.onWindowState?.((state) => setMaximized(state.maximized));
    return () => off?.();
  }, []);
  const showUpdatePill = updateInfo?.state === "available" && page !== "update";
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { className: "titlebar", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "brand", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(SilverPalaceEmblem, { size: 38 }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "brand-text", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "brand-title", children: "Silvernia Launcher" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "brand-sub", children: "SILVER PALACE · MFG 6× · MODS" })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "badge-special", children: "SILVER PALACE" })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "titlebar-actions", children: [
      showUpdatePill && /* @__PURE__ */ jsxRuntimeExports.jsxs(
        "button",
        {
          type: "button",
          className: `titlebar-update-pill ${updateReady ? "is-ready" : ""}`,
          title: updateReady ? `v${updateInfo.latestVersion} đã sẵn sàng · nhấp để khởi động lại` : `Phiên bản mới v${updateInfo.latestVersion} đã có · nhấp để cập nhật`,
          onClick: () => setPage("update"),
          children: [
            updateReady ? /* @__PURE__ */ jsxRuntimeExports.jsx(RotateCw, { size: 13 }) : /* @__PURE__ */ jsxRuntimeExports.jsx(CircleArrowUp, { size: 13 }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: updateReady ? t2("重启更新", "Khởi động lại") : `v${updateInfo.latestVersion}` })
          ]
        }
      ),
      /* @__PURE__ */ jsxRuntimeExports.jsx(TitleDownloads, { game: "silver-palace", root: spRoot }, "silver"),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "chrome-btn link", title: "Silvernia Launcher · GitHub", onClick: () => void window.toolbox.openLink("github"), children: /* @__PURE__ */ jsxRuntimeExports.jsx(Code, { size: 15 }) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "chrome-btn", title: t2("最小化", "Thu nhỏ"), "aria-label": t2("最小化", "Thu nhỏ"), onClick: () => void window.toolbox.window("minimize"), children: /* @__PURE__ */ jsxRuntimeExports.jsx(Minus, { size: 16 }) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "chrome-btn", title: maximized ? t2("还原窗口", "Khôi phục") : t2("放大 / 最大化", "Phóng to"), "aria-label": maximized ? t2("还原窗口", "Khôi phục") : t2("放大", "Phóng to"), onClick: () => void window.toolbox.window("maximize"), children: maximized ? /* @__PURE__ */ jsxRuntimeExports.jsx(Minimize2, { size: 14 }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Maximize2, { size: 14 }) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "chrome-btn close", title: t2("关闭", "Đóng"), "aria-label": t2("关闭", "Đóng"), onClick: () => void window.toolbox.window("close"), children: /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 16 }) })
    ] })
  ] });
}
'''
js = js[:i_tbs] + new_titlebar.replace("\n", nl) + js[i_tbe:]

# 2k-7. Strip Chinese Quark/PikPak netdisk buttons & slow-download Quark dialogs across Updates, Filters & Workshop
js = js.replace('const quarkInstaller = (info) => info?.downloads.find((link) => link.type === "quark");', 'const quarkInstaller = () => void 0;', 1)
js = js.replace('available2 && info.downloads.map((link) =>', 'available2 && info.downloads.filter((link) => link.type !== "quark").map((link) =>')
js = js.replace('className: "sp-app-update",\n      title: t2("工具箱本体", "Bộ công cụ"),'.replace("\n", nl), 'className: "sp-app-update",\n      title: "Silvernia Launcher",'.replace("\n", nl), 1)
js = js.replace('async function offerSilverNetdisk(info) {\n  if (info.id === "app") return;'.replace("\n", nl), 'async function offerSilverNetdisk(info) {\n  return;'.replace("\n", nl), 1)
js = js.replace('t2("网页工坊", "Kho mod trực tuyến")', '"GameBanana"', 1)

# Remove Silver FiltersPage & UpdatePage Quark mirror buttons
for qbtn in [
    ',\n                /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", disabled: locked, onClick: () => openFilterNetdisk(), children: [\n                  /* @__PURE__ */ jsxRuntimeExports.jsx(Cloud, { size: 14 }),\n                  " ",\n                  t2("夸克网盘", "Liên kết Quark")\n                ] })',
    ',\n                  /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", onClick: () => openFilterNetdisk(), children: [\n                    /* @__PURE__ */ jsxRuntimeExports.jsx(Cloud, { size: 13 }),\n                    " ",\n                    t2("夸克网盘", "Liên kết Quark")\n                  ] })',
    ',\n                    /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", onClick: () => openFilterNetdisk(), children: [\n                      /* @__PURE__ */ jsxRuntimeExports.jsx(Cloud, { size: 13 }),\n                      " ",\n                      t2("夸克网盘", "Liên kết Quark")\n                    ] })',
    ',\n            /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", onClick: () => openModuleNetdisk("quality-rtx50"), children: [\n              /* @__PURE__ */ jsxRuntimeExports.jsx(Cloud, { size: 13 }),\n              " ",\n              t2("夸克网盘", "Liên kết Quark")\n            ] })',
    ',\n                      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", onClick: () => openModuleNetdisk(offer.id, offer.quark), children: [\n                        /* @__PURE__ */ jsxRuntimeExports.jsx(Cloud, { size: 13 }),\n                        " ",\n                        t2("夸克网盘", "Liên kết Quark")\n                      ] })',
]:
    js = js.replace(qbtn.replace("\n", nl), '')

js = js.replace(
    '"Chưa có thành phần nào để tải. Chọn Làm mới để thử lại hoặc tải gói đồ họa (.sppack) từ Quark rồi chọn Nhập gói."',
    '"Chưa có thành phần nào để tải. Chọn Làm mới để thử lại hoặc chọn Nhập gói (.sppack) thủ công."'
)

# 2k-8. Disable Bilibili-only PAK hint in SilverUtilityMods
bili_old = 'function isBiliPak(stem) {\n  return stem.toLowerCase() === BILI_PAK_STEM.toLowerCase();\n}'
bili_new = 'function isBiliPak() {\n  return false;\n}'
if bili_old.replace("\n", nl) in js:
    js = js.replace(bili_old.replace("\n", nl), bili_new.replace("\n", nl), 1)

js_path.write_text(js, "utf8")
print("Patched localized-index-dbcWqAnE.js (Silvernia Launcher v1.7.5: Silver Palace only, VI-only, no Azur/Quark/PikPak/Bilibili + MFG 6x + FastLaunch + Multi-Source Workshop + In-Game Mod Queue + Priority + Conflicts + ASI/Lua/INI)")
