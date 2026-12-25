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
if 'installMfg6x:' not in pre:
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
if 'workshopTranslate:' not in pre:
    assert pre.count(old_pre_w) == 1, f"preload workshopOpen anchor count: {pre.count(old_pre_w)}"
    pre = pre.replace(old_pre_w, new_pre_w_ws, 1)
if 'backupList:' not in pre:
    _bk_pre_old = 'modConflicts:()=>s("silver:mod-conflicts"),'
    _bk_pre_new = (
        'modConflicts:()=>s("silver:mod-conflicts"),'
        'backupList:()=>s("silver:backup-list"),'
        'backupCreate:e=>s("silver:backup-create",e),'
        'backupRestore:e=>s("silver:backup-restore",e),'
        'backupDelete:e=>s("silver:backup-delete",e),'
        'backupOpenDir:()=>s("silver:backup-open-dir"),'
    )
    assert pre.count(_bk_pre_old) == 1, f"preload backupList anchor count: {pre.count(_bk_pre_old)}"
    pre = pre.replace(_bk_pre_old, _bk_pre_new, 1)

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
if 'installMfg6x:()=>' not in pre:
    assert pre.count(old_pre_w) == 1, f"preload w anchor count: {pre.count(old_pre_w)}"
    pre = pre.replace(old_pre_w, new_pre_w, 1)

preload_dst.write_text(pre, "utf8")
print("Patched localized-preload.cjs (MFG 6x, Ray Tracing, Rust FastLaunch, Viet Hoa IPC)")

# === 1. Patch localized-index.cjs (Main process, v1.7.6) ===
cjs_path = Path("localized-index.cjs")
cjs = cjs_path.read_text("utf8")

# 1a. Extend schema & Le defaults (v1.7.6)
old_ef = 'compatPanel:g.z.boolean()}).strict(),Le={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,'
new_ef = 'compatPanel:g.z.boolean(),mfgUnlock:g.z.boolean().optional(),mfgMultiplier:g.z.number().int().min(2).max(6).optional(),mfgDynamic:g.z.boolean().optional()}).strict(),Le={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,mfgUnlock:!1,mfgMultiplier:6,mfgDynamic:!0,'
if new_ef not in cjs:
    assert cjs.count(old_ef) == 1, f"Le schema anchor count: {cjs.count(old_ef)}"
    cjs = cjs.replace(old_ef, new_ef, 1)

# 1b. Extend Nd(t) to read [RenoDX.MFGUnlock]
old_mp = 'const I=e("FGStats","Csv");return I!==void 0&&(A.csv=I==="1"),'
new_mp = 'const mu=e("RenoDX.MFGUnlock","Enabled");mu!==void 0&&(A.mfgUnlock=mu==="1");const mm=e("RenoDX.MFGUnlock","ForceMultiplier")??e("RenoDX.MFGUnlock","MaxCount");mm&&/^[2-6]$/.test(mm)&&(A.mfgMultiplier=Number(mm));const md=e("RenoDX.MFGUnlock","DynamicMFG");md!==void 0&&(A.mfgDynamic=md==="1");const I=e("FGStats","Csv");return I!==void 0&&(A.csv=I==="1"),'
if 'RenoDX.MFGUnlock","ForceMultiplier' not in cjs:
    assert cjs.count(old_mp) == 1, f"Nd anchor count: {cjs.count(old_mp)}"
    cjs = cjs.replace(old_mp, new_mp, 1)

# 1c. Extend Yd() to write [RenoDX.MFGUnlock] + restore sleek native DLSS5 NR panel by default (NRUiRenderer=1 when !compatPanel)
cjs = cjs.replace('NRUiRenderer:"0",', 'NRUiRenderer:A.compatPanel?"0":"1",', 1)
old_yp = 'c=ie(c,"OVERLAY",{Language:e==="en"?"en-US":"zh-CN"}),SE(c)}'
new_yp = (
    'c=ie(c,"OVERLAY",{Language:e==="en"?"en-US":"zh-CN"}),'
    '(A.mfgUnlock!==void 0&&(/\\[RenoDX\\.MFGUnlock\\]/i.test(c)||A.mfgUnlock))&&('
    'c=ie(c,"RenoDX.MFGUnlock",{'
    'Enabled:Rr(!!A.mfgUnlock),'
    'ForceMultiplier:String(Math.max(2,Math.min(6,Number(A.mfgMultiplier)||6))),'
    'MaxCount:String(Math.max(2,Math.min(6,Number(A.mfgMultiplier)||6))),'
    'DynamicMaxMultiplier:String(Math.max(2,Math.min(6,Number(A.mfgMultiplier)||6))),'
    'DynamicMFG:Rr(A.mfgDynamic!==!1),'
    '...(HA(c,"RenoDX.MFGUnlock","BlackwellFrameworkKernels")===void 0?{BlackwellFrameworkKernels:"1",TemporalFix:"1",BoundaryArtifactMitigationMode:"1",AdaptiveQualityProfile:"3",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2",DlssFrameGenerationPreset:"2",DynamicTargetFPS:"0",RuntimeSelectionMode:"1"}:{})'
    '})),'
    'SE(c)}'
)
yd_s = cjs.index('function Yd(')
yd_e = cjs.index('async function is(', yd_s)
if 'RenoDX.MFGUnlock' not in cjs[yd_s:yd_e]:
    assert cjs.count(old_yp) == 1, f"Yd anchor count: {cjs.count(old_yp)}"
    cjs = cjs.replace(old_yp, new_yp, 1)

# 1d. Allowlist Silvernia Launcher repo, GameBanana Workshop, SilverPalaceTools & Wiki Viet Nam links in $S, IA.openLink & O.openLink
fy_start = 'const $S={'
fy_end = '};'
assert fy_start in cjs, "$S anchor not found"
i_fys = cjs.index(fy_start)
i_fye = cjs.index(fy_end, i_fys) + len(fy_end)
new_ry = 'const $S={github:"https://github.com/Talya1412/silvernia-launcher",site:"https://modulus.top",workshop:"https://gamebanana.com/games/24145",mfg6x:"https://github.com/Talya1412/silvernia-launcher",viethoa:"https://silverpalacetools.com/vi/viet-hoa",sptools:"https://silverpalacetools.com/vi",wikivn:"https://silverpalacewikivietnam.com/",upstream:"https://github.com/modulus-dot/silverpalace-toolbox"};'
cjs = cjs[:i_fys] + new_ry + cjs[i_fye:]

j_open_start = 'm.ipcMain.handle(IA.openLink,async(r,c)=>{const E=g.z.enum(['
j_open_end = ']).parse(c);await oa($S[E],'
assert j_open_start in cjs and j_open_end in cjs, "IA.openLink anchor not found"
i_jos = cjs.index(j_open_start) + len(j_open_start)
i_joe = cjs.index(j_open_end, i_jos)
cjs = cjs[:i_jos] + '"github","site","workshop","mfg6x","viethoa","sptools","wikivn","upstream"' + cjs[i_joe:]

ko_tail = ',n}const mD="AZP2"'
assert ko_tail in cjs, "O.openLink tail anchor not found"
i_koe = cjs.index(ko_tail)
i_kos = cjs.rindex('const o={github:"https://github.com/', 0, i_koe)
new_xopen = 'const o={github:"https://github.com/Talya1412/silvernia-launcher",site:"https://modulus.top",mfg6x:"https://github.com/Talya1412/silvernia-launcher",viethoa:"https://silverpalacetools.com/vi/viet-hoa",sptools:"https://silverpalacetools.com/vi",wikivn:"https://silverpalacewikivietnam.com/",upstream:"https://github.com/modulus-dot/silverpalace-toolbox"};return m.ipcMain.handle(O.openLink,async(I,r)=>{I.sender===A()?.webContents&&await oa(o[g.z.enum(["github","site","mfg6x","viethoa","sptools","wikivn","upstream"]).parse(r)],A(),t.lang)})'
cjs = cjs[:i_kos] + new_xopen + cjs[i_koe:]

# 1e. Register channels in IA and IPC handlers
j_start = 'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
j_end = 'freeCamConfig:"sp:toolbox:freecam-config",'
assert j_start in cjs and j_end in cjs, "IA start/end anchors not found"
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

ipc_start = 'n(IA.setFreeCamDither,r=>t.core.setFreeCamDither(g.z.boolean().parse(r))),'
ipc_end = 'n(IA.freeCamConfig,()=>t.core.freeCamConfig()),'
assert ipc_start in cjs and ipc_end in cjs, "IPC start/end anchors not found"
i_is = cjs.index(ipc_start) + len(ipc_start)
i_ie = cjs.index(ipc_end, i_is)
ipc_extra = (
    'n(IA.installMfg6x,()=>t.core.installMfg6x()),'
    'n(IA.uninstallMfg6x,()=>t.core.uninstallMfg6x()),'
    'n(IA.setRayTracing,r=>t.core.setRayTracing(g.z.boolean().parse(r))),'
    'n(IA.setLowLatency,r=>t.core.setLowLatency(g.z.boolean().parse(r))),'
    'n(IA.setFastBoot,r=>t.core.setFastBoot(g.z.boolean().parse(r))),'
    'n(IA.fastLaunch,r=>t.core.fastLaunch(ed.optional().parse(r))),'
    'n(IA.viManifest,()=>t.core.viManifest()),'
    'n(IA.viEnable,()=>t.core.viEnable()),'
    'n(IA.viDisable,()=>t.core.viDisable()),'
    'n(IA.viSetup,()=>t.core.viSetup()),'
    'n(IA.viOpenApp,()=>t.core.viOpenApp()),'
    'n(IA.viConfigGet,()=>t.core.viConfigGet()),'
    'n(IA.viConfigSet,r=>t.core.viConfigSet(r)),'
    'n(IA.consolidateInGame,()=>t.core.consolidateInGame()),'
    'n(IA.openWebUrl,async r=>{const u2=g.z.string().url().parse(r);const h=new URL(u2).hostname.toLowerCase();if(!/^https:$/i.test(new URL(u2).protocol)||!(h==="silverpalacetools.com"||h.endsWith(".silverpalacetools.com")||h==="silverpalacewikivietnam.com"||h.endsWith(".silverpalacewikivietnam.com")))throw new Error("Blocked external URL");await m.shell.openExternal(u2);return{ok:!0}}),'
)
cjs = cjs[:i_is] + ipc_extra + cjs[i_ie:]

# 1f-pre. Move modules dirs to persistent userData/modules so SFX cache updates never lose downloaded GPU/filter packs
old_ka = 'B.join(B.dirname(m.app.getPath("exe")),"modules")'
new_ka = 'B.join(m.app.getPath("userData"),"modules")'
if old_ka in cjs:
    cjs = cjs.replace(old_ka, new_ka, 1)

old_jg = '...m.app.isPackaged?{modulesDir:B.join(B.dirname(m.app.getPath("exe")),"modules","silver")}:{},'
new_jg = 'modulesDir:B.join(m.app.getPath("userData"),"modules","silver"),'
if new_jg not in cjs:
    assert cjs.count(old_jg) == 1, f"fS modulesDir anchor count: {cjs.count(old_jg)}"
    cjs = cjs.replace(old_jg, new_jg, 1)

# Auto-download missing GPU quality pack inside installLocked(), setFrameSource(), and selectGpuPack()
old_il = 'async installLocked(){await this.activeTier();'
new_il = 'async installLocked(){await this._ensureQualityPack();'
if old_il in cjs:
    cjs = cjs.replace(old_il, new_il, 1)

old_sfs = 'if(_n(A)&&await this.dlss5.status(i)!=="installed"){if(!await this.store.entries("dlss5"))'
new_sfs = 'if(_n(A)&&await this.dlss5.status(i)!=="installed"){await this._ensureQualityPack();if(!await this.store.entries("dlss5"))'
if old_sfs in cjs:
    cjs = cjs.replace(old_sfs, new_sfs, 1)

sgp_start = 'async selectGpuPack(A){if(!(await this.tiers()).includes(A))throw new p("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","The quality pack for that card is not here yet. Download it on the Updates page first.",{needs:Ga(A)});'
sgp_end = 'async launch(A){'
if sgp_start in cjs:
    i_sgps = cjs.index(sgp_start)
    i_sgpe = cjs.index(sgp_end, i_sgps)
    new_sgp = (
        'async selectGpuPack(A){'
        'const e=this.game;'
        'if(e&&await Ie(this.deps.processes).catch(()=>!0))throw new p("game-running","游戏正在运行，请退出后再切换显卡画质包。","Hãy đóng game Silver Palace trước khi đổi gói đồ họa GPU.");'
        'if(!(await this.tiers()).includes(A)){this.deps.log(N(`未检测到所选显卡画质包，正在自动下载（${Ga(A)}）…`,`Chưa có gói đồ họa đã chọn, đang tự động tải (${Ga(A)})…`));await this.downloadModule(Ga(A))}'
        'if(!(await this.tiers()).includes(A))throw new p("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải.",{needs:Ga(A)});'
        'const i=this.deps.config.value.gpuPack,k=!!e&&i===A&&!!(await this._mfgStatus(e.root,e.layout.binDir).catch(()=>({}))).mfgPatched;'
        'if(await this.deps.config.setGpuPack(A),e&&!k)try{await LA(e.layout.binDir,async()=>{await this.dlss5.status(e.layout.binDir)==="installed"&&await this.installLocked()},this.deps.processes)}catch(n){throw await this.deps.config.setGpuPack(i),n}'
        'return this.deps.log(N(`显卡画质包：${MB(A).zh}`,("Gói đồ họa "+String(MB(A).en)+""))),this.status()}'
    )
    cjs = cjs[:i_sgps] + new_sgp + cjs[i_sgpe:]

old_az_sgp = 'async selectGpuPack(A){if(!(await this.deps.modules.tiers()).includes(A))throw new D("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","The quality pack for that card is not here yet. Download it on the Updates page first.",{needs:Br(A)});'
new_az_sgp = 'async selectGpuPack(A){if(!(await this.deps.modules.tiers()).includes(A)){await this.downloadModule(Br(A))}if(!(await this.deps.modules.tiers()).includes(A))throw new D("missing-payload","还没有这个显卡的画质包，请先在「软件更新」页下载。","Chưa có gói đồ họa cho GPU này. Hãy kiểm tra kết nối mạng hoặc vào mục Cập nhật để tải.",{needs:Br(A)});'
if old_az_sgp in cjs:
    cjs = cjs.replace(old_az_sgp, new_az_sgp, 1)

# 1f-safety: Disable upstream SilverPalaceToolbox binary self-update banner so clicking "Cập nhật ngay" can never overwrite Silvernia Launcher
old_cu = 'async checkUpdate(){if(!this.deps.updates)throw new p("unsupported","这个版本不能检查更新。","This build cannot check for updates.");const A=await this.deps.updates.checkUpdate(!!this.deps.appUpdater?.supported);return this.lastUpdateInfo=A,A}'
new_cu = 'async checkUpdate(){const A={state:"current",currentVersion:this.deps.version,latestVersion:this.deps.version,notes:{zh:"",en:""},downloads:[],inApp:!1};return this.lastUpdateInfo=A,A}'
if new_cu not in cjs:
    assert cjs.count(old_cu) == 1, f"MS.checkUpdate anchor count: {cjs.count(old_cu)}"
    cjs = cjs.replace(old_cu, new_cu, 1)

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
st_def_re = re.compile(r'dlss5Engine:i\.engine\?\?Le\.fgEngine,dlss5MaxMultiplier:i\.maxMultiplier[^}]*\};')
new_st_def = (
    'dlss5Engine:i.engine??Le.fgEngine,dlss5MaxMultiplier:i.maxMultiplier,'
    'mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,lowLatency:!1,fastBoot:!1,'
    'fastLaunchBundled:!1,viInstalled:!1,viHasCache:!1,viHasApp:!1,viVersion:"",unifiedOverlay:!1};'
)
assert st_def_re.search(cjs), "status def anchor not found"
cjs = st_def_re.sub(new_st_def, cjs, count=1)

st_body_start = 'const{root:o,layout:I}=this.game,r=await Ie(this.deps.processes??$i).catch(()=>!0),c=await this.dlss5.status(I.binDir).catch(()=>"broken"),E=await nt(I.binDir).catch(()=>Le)'
st_body_end = ';return{...a,'
assert st_body_start in cjs and st_body_end in cjs, "status body anchors not found"
i_bs = cjs.index(st_body_start) + len(st_body_start)
i_be = cjs.index(st_body_end, i_bs)
st_body_extra = ',_mi=await this._mfgStatus(o,I.binDir).catch(()=>({mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,lowLatency:!1,fastBoot:!1,fastLaunchBundled:!1,viInstalled:!1,viHasCache:!1,viHasApp:!1,viVersion:"",unifiedOverlay:!1}))'
cjs = cjs[:i_bs] + st_body_extra + cjs[i_be:]

old_outdated = 'outdated:s.dlss5&&c==="installed"?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
new_outdated = 'outdated:s.dlss5&&c==="installed"&&!_mi.mfgPatched?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
if '!_mi.mfgPatched?' not in cjs:
    assert cjs.count(old_outdated) == 1, f"outdated anchor count: {cjs.count(old_outdated)}"
    cjs = cjs.replace(old_outdated, new_outdated, 1)

if ',..._mi,' not in cjs:
    old_st_ret_orig = 'freeCamDither:await Qg(o).catch(()=>!1),'
    assert cjs.count(old_st_ret_orig) == 1
    cjs = cjs.replace(old_st_ret_orig, 'freeCamDither:await Qg(o).catch(()=>!1),..._mi,', 1)

# 1g. Inject core methods backed by native Rust sp-helper.exe (100% idempotent replacement, v1.7.6 symbols)
mfg_methods = f'''async _ensureQualityPack(){{if(await this.activeTier())return this.tier;const e=(await this.deps.gpu().catch(()=>({{}}))).tier||"rtx2040",t=Ga(e);return this.deps.log(N(`未检测到本机画质包，正在自动下载（${{t}}）…`,`Chưa có gói đồ họa cho GPU này, đang tự động tải (${{t}})…`)),await this.downloadModule(t),this.activeTier()}}async _mfgSha256(e){{const t=await w.readFile(e);return cA.createHash("sha256").update(t).digest("hex")}}async _mfgWalk(e,t=""){{const s=await w.readdir(e,{{withFileTypes:!0}}),i=[];for(const n of s){{const o=t?`${{t}}/${{n.name}}`:n.name,r=B.join(e,n.name);n.isDirectory()?i.push(...await this._mfgWalk(r,o)):n.isFile()&&i.push(o)}}return i}}_helperExe(){{return this.deps.resourcesDir?B.join(this.deps.resourcesDir,"bin","sp-helper.exe"):""}}async _runHelper(e){{const t=this._helperExe();if(!t||!await R(t).catch(()=>!1))throw new p("missing-payload","未找到内置 Rust 核心助手（sp-helper.exe）。","Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.");try{{const{{stdout:s}}=await Bd(t,e,{{windowsHide:!0,maxBuffer:4*1024*1024}});return String(s??"").trim()}}catch(s){{const i=String(s?.stderr||s?.message||s).trim();throw new p("helper-error",i||"Rust 助手执行失败。",i||"Rust helper execution failed.")}}}}async _mfgStatus(e,t){{const s=B.join(t,"renodx-mfgunlock.addon64"),i=B.join(t,"dlss5-nr.addon64"),n=await R(s).catch(()=>!1),o=!!this.deps.resourcesDir&&await R(B.join(this.deps.resourcesDir,"mfg6x","SilverPalace","Binaries","Win64","renodx-mfgunlock.addon64")).catch(()=>!1),r=await R(B.join(e,"_Backups","latest-mfg6x-backup.txt")).catch(()=>!1);let c=!1;if(n){{const g2=await this._mfgSha256(s).catch(()=>"");if(g2==="{PATCHED_MFG_SHA256}"){{if(await R(i).catch(()=>!1)){{const k=await this._mfgSha256(i).catch(()=>"");c=k==="{PATCHED_NR_SHA256}"}}else c=!0}}}}let d=null;const m2=B.join(e,"SilverPalace","Saved","Config","WindowsClient","GameUserSettings.ini");if(await R(m2).catch(()=>!1)){{const g2=await w.readFile(m2,"utf8").catch(()=>"");d=/^r\\.RayTracing\\.EnableinGame\\s*=\\s*True\\b/im.test(g2)||/^sg\\.RayTracingQuality\\s*=\\s*[1-9]/im.test(g2)}}let ll=!1,fb=!1;const ri=B.join(t,"ReShade.ini"),ei2=B.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini");let g1="",g2="";if(await R(ri).catch(()=>!1))g1=await w.readFile(ri,"utf8").catch(()=>"");if(await R(ei2).catch(()=>!1))g2=await w.readFile(ei2,"utf8").catch(()=>"");if(g1&&g2){{ll=HA(g1,"RenoDX.MFGUnlock","ReflexModeOverride")==="3"&&HA(g1,"RenoDX.MFGUnlock","ReflexVrrHeadroomEnabled")==="1"&&HA(g1,"RenoDX.DLSS5","NRVramBuffering")==="2"&&/^r\\.D3D12\\.MaxFrameLatency\\s*=\\s*1\\b/im.test(g2)&&/^r\\.OneFrameThreadLag\\s*=\\s*0\\b/im.test(g2)}}if(g2){{fb=/^r\\.ShaderPipelineCache\\.StartupMode\\s*=\\s*3\\b/im.test(g2)&&/^s\\.AsyncLoadingThreadEnabled\\s*=\\s*1\\b/im.test(g2)}}const h=this._helperExe(),flb=!!h&&await R(h).catch(()=>!1),v=await R(B.join(t,"pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)&&await R(B.join(t,"xinput1_4.dll")).catch(()=>!1),la=process.env.LOCALAPPDATA||"",vc=!!la&&(await R(B.join(la,"SilverPalaceViTools","mod_build","SilverPalace","Binaries","Win64","pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)||await R(B.join(la,"SilverPalaceManager","vimod_stash","pakchunk99999-ViMod-WindowsClient_99_P.pak")).catch(()=>!1)),va=!!la&&await R(B.join(la,"Programs","SilverPalaceTools Viet Hoa","silverpalace-vi-tools.exe")).catch(()=>!1);let vv="";if(la){{try{{const g2=JSON.parse(await w.readFile(B.join(la,"SilverPalaceViTools","config.json"),"utf8"));vv=String(g2?.update?.translation_version||"")}}catch{{}}}}const noJunk=!await R(B.join(t,"silvernia-hub.addon64")).catch(()=>!1)&&!await R(B.join(t,"fg-stats.addon64")).catch(()=>!1)&&!await R(B.join(t,"sp-filters.addon64")).catch(()=>!1);const nrNative=!g1||HA(g1,"RenoDX.DLSS5","NRUiRenderer")!=="0";let mfgNative=!0;const mfgIniP=B.join(t,"MFGAdaUnlock.ini");if(await R(mfgIniP).catch(()=>!1)){{const mt2=await w.readFile(mfgIniP,"utf8").catch(()=>"");mfgNative=/^Window\\s*=\\s*1\\b/im.test(mt2)&&!/^PerfOverlay\\s*=\\s*1\\b/im.test(mt2)}}return{{mfgAddon:n,mfgPatched:c,mfgBundled:o,mfgHasBackup:r,rayTracing:d,lowLatency:ll,fastBoot:fb,fastLaunchBundled:flb,viInstalled:v,viHasCache:vc,viHasApp:va,viVersion:vv,unifiedOverlay:noJunk&&nrNative&&mfgNative}}}}async _consolidateInGameOverlays(e){{if(!e)return;for(const junk of["silvernia-hub.addon64","sp-filters.addon64","fg-stats.addon64","ReShade2.ini"]){{const jp=B.join(e,junk);await R(jp).catch(()=>!1)&&await w.rm(jp,{{force:!0}}).catch(()=>{{}})}}const mfgIni=B.join(e,"MFGAdaUnlock.ini");if(await R(mfgIni).catch(()=>!1)){{const orig=await te(mfgIni).catch(()=>"");let mt2=orig;mt2=ie(mt2,"Panel",{{Window:"1"}}),mt2=ie(mt2,"Overlay",{{PerfOverlay:"0"}});const out=SE(mt2);out!==orig&&await MA(mfgIni,out).catch(()=>{{}})}}const rsIni=B.join(e,"ReShade.ini");if(await R(rsIni).catch(()=>!1)){{const orig=await te(rsIni).catch(()=>"");let rt=orig;HA(rt,"RenoDX.DLSS5","NRUiRenderer")==="0"&&(rt=ie(rt,"RenoDX.DLSS5",{{NRUiRenderer:"1"}})),HA(rt,"FGStats","Show")!=="0"&&(rt=ie(rt,"FGStats",{{Show:"0"}})),HA(rt,"OVERLAY","ShowFPS")===void 0&&(rt=ie(rt,"OVERLAY",{{ShowFPS:"1",FPSPosition:"1"}}));const out=SE(rt);out!==orig&&await MA(rsIni,out).catch(()=>{{}})}}const metaP=B.join(e,"sp-dlss5-install.json");if(await R(metaP).catch(()=>!1)){{try{{const m2=JSON.parse(await w.readFile(metaP,"utf8"));if(Array.isArray(m2.files)){{const filtered=m2.files.filter(f=>!["fg-stats.addon64","silvernia-hub.addon64"].includes(String(f?.name||"").toLowerCase()));filtered.length!==m2.files.length&&(m2.files=filtered,await w.writeFile(metaP,JSON.stringify(m2,null,4)+"\\n","utf8"))}}}}catch{{}}}}}}async consolidateInGame(){{const e=this.requireGame();if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.","Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.");return await this._consolidateInGameOverlays(e.layout.binDir),this.deps.log(N("Đã khôi phục 2 giao diện gốc đẹp (Home = DLSS5 NR, Alt+Home = MFG 6×) và dọn sạch addon thừa.","Đã khôi phục 2 giao diện gốc đẹp & hoạt động live (Home = DLSS5 NR, Alt+Home = MFG 6×), giữ 1 thanh FPS và dọn sạch Silvernia Hub cũ, FGStats & addon thừa.")),this.status()}}async _applyFastBootFile(e,s){{const n=B.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini"),mk=B.join(e,".sp-no-fastboot");if(s){{await w.rm(mk,{{force:!0}}).catch(()=>{{}})}}else{{await w.writeFile(mk,"","utf8").catch(()=>{{}})}}if(await R(n).catch(()=>!1)||s){{await w.mkdir(B.dirname(n),{{recursive:!0}});let o=await R(n).catch(()=>!1)?await w.readFile(n,"utf8"):"[/Script/Engine.RendererSettings]\\r\\n";if(s){{o=ie(o,"/Script/Engine.RendererSettings",{{"r.ShaderPipelineCache.StartupMode":"3","r.ShaderPipelineCache.BatchTime":"16.0","r.ShaderPipelineCache.BackgroundBatchTime":"2.0","r.CreateShadersOnLoad":"0","gc.TimeBetweenPurgingPendingKillObjects":"60"}});o=ie(o,"/Script/Engine.StreamingSettings",{{"s.AsyncLoadingThreadEnabled":"1","s.AsyncLoadingUseFullTimeLimit":"1","s.AsyncLoadingTimeLimit":"15.0","s.PriorityAsyncLoadingExtraTime":"30.0","s.UseBackgroundLevelStreaming":"1","s.LevelStreamingActorsUpdateTimeLimit":"10.0","s.LevelStreamingComponentsRegistrationGranularity":"25"}})}}else{{o=o.split(/\\r?\\n/).filter(r=>!/^(?:r\\.ShaderPipelineCache\\.(?:StartupMode|BatchTime|BackgroundBatchTime)|r\\.CreateShadersOnLoad|gc\\.TimeBetweenPurgingPendingKillObjects|s\\.AsyncLoadingThreadEnabled|s\\.AsyncLoadingUseFullTimeLimit|s\\.AsyncLoadingTimeLimit|s\\.PriorityAsyncLoadingExtraTime|s\\.UseBackgroundLevelStreaming|s\\.LevelStreamingActorsUpdateTimeLimit|s\\.LevelStreamingComponentsRegistrationGranularity)\\s*=/i.test(r.trim())).join("\\r\\n")}}await w.writeFile(n,SE(o),"utf8")}}const rs=B.join(e,"SilverPalace","Binaries","Win64","ReShade.ini");if(s&&await R(rs).catch(()=>!1)){{const raw=await te(rs).catch(()=>"");if(raw){{const pp=String(HA(raw,"GENERAL","PresetPath")||"").trim().toLowerCase(),dis=!pp||pp.endsWith("disabled.ini");const upd=SE(ie(raw,"GENERAL",{{SkipLoadingDisabledEffects:"1",NoReloadOnInit:dis?"1":"0",PresetTransitionDuration:"0"}}));upd!==raw&&await MA(rs,upd).catch(()=>{{}})}}}}}}async setFastBoot(e){{const t=this.requireGame();if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.","Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.");return await this._applyFastBootFile(t.root,!!e),this.deps.log(e?N("Đã bật tăng tốc nạp game UE5 (FastBoot: async loading thread + background PSO cache).","Đã bật tăng tốc nạp game UE5 (FastBoot: AsyncLoadingThread + PSO StartupMode=3 + tăng tốc streaming)."):N("Đã tắt tăng tốc nạp UE5 (khôi phục Engine.ini mặc định).","Đã tắt tăng tốc nạp UE5 (gỡ các khóa FastBoot khỏi Engine.ini).")),this.status()}}async _applyLowLatencyFiles(e,t,s){{const i=B.join(t,"ReShade.ini");if(await R(i).catch(()=>!1)){{let n=await te(i);if(s){{n=ie(n,"RenoDX.DLSS5",{{NRPasses:"1",NRFollowInputRes:"0",NRResolutionScale:"0.50",NRVramBuffering:"2",NROpticalFlowLevel:"0",NROpticalFlowGrid:"0",NROpticalFlowHalf:"1"}});const curT=HA(n,"RenoDX.MFGUnlock","DynamicTargetFPS");n=ie(n,"RenoDX.MFGUnlock",{{ReflexModeOverride:"3",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"1",ReflexVrrHeadroomBasisPoints:"300",...(curT&&curT!=="0"?{{}}:{{DynamicTargetFPS:"0"}})}})}}else{{n=ie(n,"RenoDX.DLSS5",{{NRVramBuffering:"0",NROpticalFlowLevel:"1",NROpticalFlowGrid:"1",NROpticalFlowHalf:"0"}}),n=ie(n,"RenoDX.MFGUnlock",{{ReflexModeOverride:"0",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"0"}})}}await MA(i,SE(n))}}const n=B.join(e,"SilverPalace","Saved","Config","WindowsClient","Engine.ini");if(await R(n).catch(()=>!1)||s){{await w.mkdir(B.dirname(n),{{recursive:!0}});let o=await R(n).catch(()=>!1)?await w.readFile(n,"utf8"):"[/Script/Engine.RendererSettings]\\r\\n";if(s){{o=ie(o,"/Script/Engine.RendererSettings",{{"r.Streamline.Reflex.Enable":"1","r.Streamline.Reflex.Mode":"3","r.D3D12.MaxFrameLatency":"1","r.D3D12.AllowTearing":"1","r.VSync":"0","r.OneFrameThreadLag":"0","r.GTSyncType":"1","r.Streaming.LimitPoolSizeToVRAM":"1","r.Streaming.PoolSize":"2400","r.MotionBlurQuality":"0","r.SceneColorFringeQuality":"0"}})}}else{{o=o.split(/\\r?\\n/).filter(r=>!/^r\\.(?:Streamline\\.Reflex\\.(?:Enable|Mode)|D3D12\\.(?:MaxFrameLatency|AllowTearing)|VSync|OneFrameThreadLag|GTSyncType|Streaming\\.(?:LimitPoolSizeToVRAM|PoolSize)|MotionBlurQuality|SceneColorFringeQuality)\\s*=/i.test(r.trim())).join("\\r\\n")}}await w.writeFile(n,SE(o),"utf8")}}}}async setLowLatency(e){{const t=this.requireGame();if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","请先关闭《白银之城》游戏后再切换低延迟优化。","Hãy đóng game Silver Palace trước khi đổi chế độ giảm độ trễ.");return await this._applyLowLatencyFiles(t.root,t.layout.binDir,!!e),this.deps.log(e?N("已开启低延迟优化（Reflex On+Boost、DXGI Waitable MaxFrameLatency=1、VRR Headroom、UE5 低延迟 CVar、DLSS5 NR 1 Pass 0.50×）。","Đã bật chế độ Giảm độ trễ tối đa (Reflex On+Boost, DXGI Waitable MaxFrameLatency=1, VRR Headroom, UE5 low-latency CVars & DLSS5 NR 1 pass 0.50×)."):N("已恢复默认延迟/同步设置。","Đã tắt chế độ giảm độ trễ tùy chỉnh và khôi phục mặc định.")),this.status()}}async installMfg6x(){{const e=this.requireGame();if(!this.deps.resourcesDir)throw new p("missing-payload","缺少内置资源目录，无法安装 MFG 6×。","Không tìm thấy thư mục tài nguyên đi kèm.");const t=B.join(this.deps.resourcesDir,"mfg6x");if(!await gA(t).catch(()=>!1))throw new p("missing-payload","未找到内置 MFG 6× 组件包（resources\\\\silver\\\\mfg6x）。","Không tìm thấy gói MFG 6× trong resources\\\\silver\\\\mfg6x.");if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","请先关闭《白银之城》游戏后再安装 MFG 6×。","Hãy đóng game Silver Palace trước khi cài MFG 6×.");const s=e.root,i=e.layout.binDir;if(await this.dlss5.status(i).catch(()=>"none")!=="installed"){{await this.install()}}const n=await R(B.join(i,"nvngx_dlssnr.dll")).catch(()=>!1)||await R(B.join(i,"dlss5-nr.addon64")).catch(()=>!1),o=(await this._mfgWalk(t)).filter(v=>n||!v.toLowerCase().endsWith("dlss5-nr.addon64")),r=new Date().toISOString().replace(/[-:T]/g,"").slice(0,14),c=B.join(s,"_Backups"),d=B.join(c,`Before-MFG6x-${{r}}`),h=[],ad=[];await w.mkdir(d,{{recursive:!0}});for(const v of o){{const g2=B.join(s,...v.split("/"));if(await R(g2).catch(()=>!1)){{const k=B.join(d,...v.split("/"));await w.mkdir(B.dirname(k),{{recursive:!0}}),await w.copyFile(g2,k),h.push(v)}}else ad.push(v)}}for(const v of["SilverPalace/Binaries/Win64/ReShade.ini","SilverPalace/Binaries/Win64/sp-dlss5-install.json","SilverPalace/Saved/Config/WindowsClient/Engine.ini"]){{const g2=B.join(s,...v.split("/"));if(await R(g2).catch(()=>!1)){{const k=B.join(d,...v.split("/"));await w.mkdir(B.dirname(k),{{recursive:!0}}),await w.copyFile(g2,k),h.push(v)}}}}await w.writeFile(B.join(d,"backup-manifest.json"),JSON.stringify({{timestamp:r,gameDir:s,backedUp:h,addedFiles:ad}},null,2),"utf8"),await w.writeFile(B.join(c,"latest-mfg6x-backup.txt"),d,"utf8");for(const v of o){{const g2=B.join(t,...v.split("/")),k=B.join(s,...v.split("/"));await w.mkdir(B.dirname(k),{{recursive:!0}}),await w.copyFile(g2,k)}}const m2=B.join(i,"ReShade.ini");let x=await R(m2).catch(()=>!1)?await te(m2):"";const prevTgt=HA(x,"RenoDX.MFGUnlock","DynamicTargetFPS");x=ie(x,"RenoDX.DLSS5",{{NeuralUplift:"1",NRFrameGen:"0",NRHookPoint:"0",NRPasses:"1",NRFollowInputRes:"0",NRResolutionScale:"0.50",NRStyle:"1",NRIntensity:"1",NRVramBuffering:"2",NROpticalFlowLevel:"0",NROpticalFlowGrid:"0",NROpticalFlowHalf:"1",NRUiRenderer:"1"}}),x=ie(x,"RenoDX.MFGUnlock",{{Enabled:"1",ForceMultiplier:"6",MaxCount:"6",DynamicMaxMultiplier:"6",DynamicMFG:"1",DynamicTargetFPS:prevTgt&&prevTgt!=="0"?prevTgt:"0",RuntimeSelectionMode:"1",BlackwellFrameworkKernels:"1",TemporalFix:"1",AdaptiveQualityProfile:"3",BoundaryArtifactMitigationMode:"1",DlssFrameGenerationPreset:"2",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2",ReflexModeOverride:"3",ReflexPacingMethod:"0",ReflexVrrHeadroomEnabled:"1",ReflexVrrHeadroomBasisPoints:"300"}}),await MA(m2,SE(x)),await this._applyLowLatencyFiles(s,i,!0),await this._consolidateInGameOverlays(i);const y=B.join(i,"sp-dlss5-install.json");if(await R(y).catch(()=>!1)){{try{{const v=JSON.parse(await w.readFile(y,"utf8"));if(Array.isArray(v.files)){{const g2=B.join(s,"Engine","Plugins","SilverPalace","StreamlineCore","Binaries","ThirdParty","Win64");let k=!1;for(const S of v.files){{const b=S.scope==="game"?B.join(i,S.name):S.scope==="streamline"?B.join(g2,S.name):null;if(b&&await R(b).catch(()=>!1)){{const w2=await this._mfgSha256(b);S.sha256!==w2&&(S.sha256=w2,k=!0)}}}}k&&await w.writeFile(y,JSON.stringify(v,null,4)+"\\n","utf8")}}}}catch{{}}}}return this.deps.log(N("已安装 MFG 6× + DLSS 5 NR 显存解锁与低延迟优化（Streamline 2.14.16 / DLSS 310.9.16），原文件已备份至 _Backups。","Đã cài MFG 6× + bỏ giới hạn VRAM + tối ưu giảm độ trễ (Streamline 2.14.16 / DLSS 310.9.16). Tệp gốc đã được sao lưu trong _Backups.")),this.status()}}async uninstallMfg6x(){{const e=this.requireGame();if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","请先关闭《白银之城》游戏后再卸载 MFG 6×。","Hãy đóng game Silver Palace trước khi gỡ MFG 6×.");const t=e.root,s=e.layout.binDir,i=B.join(t,"_Backups"),n=B.join(i,"latest-mfg6x-backup.txt");let o="";if(await R(n).catch(()=>!1))o=(await w.readFile(n,"utf8")).trim();if(!o||!await gA(o).catch(()=>!1)){{const d=await w.readdir(i,{{withFileTypes:!0}}).catch(()=>[]),h=d.filter(x=>x.isDirectory()&&x.name.startsWith("Before-MFG6x-")).map(x=>x.name).sort().reverse()[0];h&&(o=B.join(i,h))}}const r=o?B.join(o,"backup-manifest.json"):"";if(r&&await R(r).catch(()=>!1)){{const d=JSON.parse(await w.readFile(r,"utf8"));for(const h of d.backedUp??[]){{const src=B.join(o,...h.split("/")),m2=B.join(t,...h.split("/"));await R(src).catch(()=>!1)&&(await w.mkdir(B.dirname(m2),{{recursive:!0}}),await w.copyFile(src,m2))}}for(const h of d.addedFiles??[]){{const dst=B.join(t,...h.split("/"));await w.rm(dst,{{force:!0}}).catch(()=>{{}})}}await w.rm(n,{{force:!0}}).catch(()=>{{}})}}else{{await w.rm(B.join(s,"renodx-mfgunlock.addon64"),{{force:!0}}).catch(()=>{{}}),await w.rm(B.join(s,"MFGAdaUnlock.ini"),{{force:!0}}).catch(()=>{{}});const d=B.join(s,"ReShade.ini");if(await R(d).catch(()=>!1)){{const h=ie(await te(d),"RenoDX.MFGUnlock",{{Enabled:"0"}});await MA(d,SE(h))}}}}return this.deps.log(N("已卸载 MFG 6× 并恢复原文件备份。","Đã gỡ MFG 6× và khôi phục tệp gốc từ bản sao lưu.")),this.status()}}async setRayTracing(e){{const t=this.requireGame();if(await Ie(this.deps.processes??$i).catch(()=>!1))throw new p("running","请先关闭《白银之城》游戏后再修改光线追踪设置。","Hãy đóng game Silver Palace trước khi đổi cài đặt Ray Tracing.");const s=B.join(t.root,"SilverPalace","Saved"),i=B.join(s,"Config","WindowsClient","GameUserSettings.ini"),n=B.join(s,"LocalCache","GraphicsQuality.json");if(!await R(i).catch(()=>!1))throw new p("not-found","未找到 GameUserSettings.ini，请先启动一次游戏生成配置文件。","Không tìm thấy GameUserSettings.ini. Hãy mở game ít nhất một lần trước.");let o=await w.readFile(i,"utf8");o=/^sg\\.RayTracingQuality=\\d+/m.test(o)?o.replace(/^sg\\.RayTracingQuality=\\d+/m,`sg.RayTracingQuality=${{e?3:0}}`):o.replace(/^\\[ScalabilityGroups\\]\\r?\\n/m,`$&sg.RayTracingQuality=${{e?3:0}}\\r\\n`),o=/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im.test(o)?o.replace(/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im,`r.RayTracing.EnableinGame=${{e?"True":"False"}}`):`${{o.trimEnd()}}\\r\\n\\r\\n[RayTracing]\\r\\nr.RayTracing.EnableinGame=${{e?"True":"False"}}\\r\\n`,await w.writeFile(i,o,"utf8");if(await R(n).catch(()=>!1)){{let r=await w.readFile(n,"utf8");r=r.replace(/("RayTracingEnabled"\\s*:\\s*)(?:true|false)\\b/i,`$1${{e?"true":"false"}}`),await w.writeFile(n,r,"utf8")}}return this.deps.log(e?N("已开启游戏内光线追踪（Ray Tracing）。","Đã bật Ray Tracing trong cấu hình game."):N("已关闭游戏内光线追踪（推荐 8 GB 显存关闭以获得更高基础帧率）。","Đã tắt Ray Tracing trong cấu hình game (khuyến nghị trên GPU 8 GB để tăng FPS nền).")),this.status()}}async fastLaunch(mw){{const e=this.requireGame();if(await Ie(this.deps.processes))throw new p("game-running","游戏已经在运行。","Game đang chạy rồi.");const t=Wt(e),s=await this.resolveLauncher(e);if(this.game!==e)throw new p("invalid-path","游戏已切换，请重新启动。","Lựa chọn game đã thay đổi. Hãy thử lại.");if(t)return this.launch(mw);if(!s)throw new p("invalid-path","未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。","Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi.");const mc=await dS(e.root,this.deps.modStorage,mw,this.deps.processes);if(mc.modWarning){{const{{missing:c,conflicts:E}}=mc.modWarning;return this.deps.log(N("启动前检查发现 Mod 缺件或冲突。"+[...c,...E].join("、"),"Phát hiện tệp Mod thiếu hoặc xung đột: "+[...c,...E].join(", "))),{{panelKey:"",modWarning:mc.modWarning}}}}if(mc.repaired&&this.deps.log(N(`已从原件库补齐 ${{mc.repaired}} 个 Mod 文件。`,`Đã khôi phục ${{mc.repaired}} tệp Mod bị thiếu từ thư viện.`)),this.game!==e)throw new p("invalid-path","游戏已切换，请重新启动。","Lựa chọn game đã thay đổi. Hãy thử lại.");const i=this.deps.config.frameSource(e.root),n=e.layout.binDir,o=await this.dlss5.status(n)==="installed";if(_n(i)&&o){{if(!await R(B.join(n,"ReShade.ini")).catch(()=>!1)){{try{{await this.activeTier(),await is(n,await nt(n),this.lang,this.profile)}}catch(c){{this.deps.log(N(`启动前写入设置失败：${{c.message}}`,"Không lưu được thiết lập trước khi mở trò chơi. "+String(c.message)))}}}}if(!this.deps.config.memo(e.root).signatureRestored){{await this.applyReShadeSignature(!1).catch(c=>this.deps.log(c instanceof p?c.text:N(String(c),String(c))))}}}}await Promise.all([this._consolidateInGameOverlays(n).catch(()=>{{}}),this.checkModLoader(e.root).catch(()=>{{}})]);const r=this._helperExe();if(!r||!await R(r).catch(()=>!1))return this.launch(mw);const d=uA.spawn(r,["fast-launch","--game-dir",e.root,"--launcher",s.exe],{{detached:!0,stdio:"ignore",windowsHide:!0}});d.unref(),this.deps.log(N(`已通过原生 Rust 快速直进游戏（FastLaunch v3）：${{s.exe}}`,`Đang vào game siêu nhanh (Rust FastLaunch v3 + Ghost Watchdog): ${{s.exe}}`));const h=Nt((await nt(n)).panelKey);return{{panelKey:_n(i)&&o?mt(h):"",fastLaunch:!0,...mc.repaired?{{repaired:mc.repaired}}:{{}}}}}}async viManifest(){{const e=await this._runHelper(["vi-manifest"]);return JSON.parse(e)}}async viEnable(){{const e=this.requireGame(),t=await this._runHelper(["vi-enable","--game-dir",e.root]);return this.deps.log(N(`越南语汉化：${{t}}`,`Việt hóa game: ${{t}}`)),this.status()}}async viDisable(){{const e=this.requireGame(),t=await this._runHelper(["vi-disable","--game-dir",e.root]);return this.deps.log(N(`已关闭越南语汉化：${{t}}`,`Đã tắt Việt hóa game: ${{t}}`)),this.status()}}async viSetup(){{const e=await this._runHelper(["vi-setup"]);return this.deps.log(N(`已启动 SilverPalaceTools 越南语安装程序：${{e}}`,`Đã tải và mở bộ cài SilverPalaceTools Việt hóa: ${{e}}`)),this.status()}}async viOpenApp(){{const e=await this._runHelper(["vi-open-app"]);return this.deps.log(N(`已打开 SilverPalaceTools：${{e}}`,`Đã mở ứng dụng SilverPalaceTools Việt hóa.`)),{{ok:!0}}}}async viConfigGet(){{const e=this.game?.root,args=["vi-config-get",...e?["--game-dir",e]:[]],s=await this._runHelper(args);return JSON.parse(s)}}async viConfigSet(e){{const t=this.requireGame(),o=e&&typeof e==="object"?e:{{}};const args=["vi-config-set","--game-dir",t.root,"--uid-hide",o.uidHide?"1":"0","--uid-replace",o.uidReplace?"1":"0","--uid-text",String(o.uidText??""),"--font-kind",String(o.fontKind||"stock"),"--font-id",String(o.fontId||"be-vietnam-pro"),"--font-path",String(o.fontPath??""),"--font-size",String(Number(o.fontSizePct)||100)];const msg=await this._runHelper(args);return this.deps.log(N(msg,msg)),{{ok:!0,message:msg,status:await this.status(),config:await this.viConfigGet().catch(()=>null)}}}}'''

method_anchor = 'async setFreeCamDither(A){'
if 'async _ensureQualityPack(){' in cjs:
    start = cjs.index('async _ensureQualityPack(){')
    end = cjs.index(method_anchor, start)
    cjs = cjs[:start] + mfg_methods + cjs[end:]
else:
    assert cjs.count(method_anchor) == 1, "setFreeCamDither anchor count"
    cjs = cjs.replace(method_anchor, mfg_methods + method_anchor, 1)

# 1h. Multi-Source Workshop (Modulus + GameBanana + Nexus Mods) + Auto-Translate + Auto-Update + Priority + Extra Mods (v1.7.6 symbols)
ws_start_anchor = 's=new vS(B.resolve(m.app.getPath("userData"),"silver-workshop-cache.json"));'
ws_end_anchor = 'let o;n(IA.pickModLibrary,'
assert ws_start_anchor in cjs and ws_end_anchor in cjs, "Workshop IPC anchors not found"
i_wss = cjs.index(ws_start_anchor) + len(ws_start_anchor)
i_wse = cjs.index(ws_end_anchor, i_wss)

ws_block = 'const _wsViFile=B.resolve(m.app.getPath("userData"),"silver-workshop-vi-cache.json"),_wsInstFile=B.resolve(m.app.getPath("userData"),"silver-workshop-installed.json"),_wsExtraFile=B.resolve(m.app.getPath("userData"),"silver-workshop-extra-cache.json"),_wsNexusKeyFile=B.resolve(m.app.getPath("userData"),"nexus-api-key.txt"),_wsResDir=()=>B.resolve(m.app.isPackaged?process.resourcesPath:B.resolve(m.app.getAppPath(),"resources"),"silver"),_wsHelper=()=>B.join(_wsResDir(),"bin","sp-helper.exe"),_wsGbUrl=m=>{if(m?.gbModUrl)return m.gbModUrl;const txt=[m?.description,m?.descriptionEn].filter(Boolean).join(" "),mm=/https?:\\/\\/gamebanana\\.com\\/mods\\/\\d+/i.exec(txt);return mm?mm[0]:null},_wsGbId=m=>{if(m?.gbModId)return Number(m.gbModId);const uu=_wsGbUrl(m),mm=uu&&/\\/mods\\/(\\d+)/i.exec(uu);return mm?Number(mm[1]):0},_wsReadJson=async(fp,def)=>{try{return JSON.parse(await w.readFile(fp,"utf8"))}catch{return def}},_wsWriteJson=async(fp,val)=>{await w.mkdir(B.dirname(fp),{recursive:!0});const tmp=fp+".tmp";await w.writeFile(tmp,JSON.stringify(val,null,2),"utf8"),await w.rename(tmp,fp)},_wsGetNexusKey=async()=>{try{return(await w.readFile(_wsNexusKeyFile,"utf8")).trim()}catch{return""}},_wsSig=m=>`${m?.updatedAt??""}|${m?.name??""}|${m?.nameEn??""}`;let _wsExtraAt=0,_wsMergedItems=[];const _wsFetchExtra=async(force=!1)=>{if(!force&&Date.now()-_wsExtraAt<6e4){const cached=await _wsReadJson(_wsExtraFile,null);if(cached)return cached}const hp=_wsHelper();if(!await R(hp).catch(()=>!1))return _wsReadJson(_wsExtraFile,{gamebanana:[],nexus:[]});try{const{stdout}=await Bd(hp,["ws-fetch-extra","--cache",_wsExtraFile],{windowsHide:!0,maxBuffer:16*1024*1024,timeout:45e3});_wsExtraAt=Date.now();return JSON.parse(String(stdout||"{}"))}catch{return _wsReadJson(_wsExtraFile,{gamebanana:[],nexus:[]})}},_wsMergeAndOverlay=async(snap,extra)=>{const modItems=Array.isArray(snap?.items)?snap.items:[],modGbIds=new Set(),gbById=new Map();for(const gm of(Array.isArray(extra?.gamebanana)?extra.gamebanana:[])){const gid=Number(gm.gbModId||0);gid&&gbById.set(gid,gm)}const modTagged=modItems.map(m=>{const gb=_wsGbUrl(m),gid=_wsGbId(m);gid&&modGbIds.add(gid);const gm=gid?gbById.get(gid):null;const fresher=!!(gm&&gm.updatedAt&&(!m.updatedAt||String(gm.updatedAt)>String(m.updatedAt)));return{...m,catalogSource:"modulus",...gb?{gbModUrl:gb}:{},...fresher?{updatedAt:gm.updatedAt,...gm.version?{version:gm.version}:{}}:{}}});const gbItems=(Array.isArray(extra?.gamebanana)?extra.gamebanana:[]).map(m=>{const gid=Number(m.gbModId||0),dup=!!(gid&&modGbIds.has(gid));return{...m,catalogSource:"gamebanana",tags:(m.tags||[]).map((tg,idx)=>({id:tg.id??`gb-${m.id}-${idx}`,...tg})),...dup?{dupOfModulus:!0}:{}}});const nxItems=(Array.isArray(extra?.nexus)?extra.nexus:[]).map(m=>({...m,catalogSource:"nexus",tags:(m.tags||[]).map((tg,idx)=>({id:tg.id??`nx-${m.id}-${idx}`,...tg}))}));const combined=[...modTagged,...gbItems,...nxItems];if(!combined.length){_wsMergedItems=[];return snap}const vc=await _wsReadJson(_wsViFile,{});const overlaid=combined.map(m=>{const tr=vc[String(m.id)];return{...m,...tr?{nameVi:tr.nameVi,descriptionVi:tr.descVi,variantVi:tr.variantVi,collectionVi:tr.collectionVi}:{}}});_wsMergedItems=overlaid;return{...(snap||{}),state:"ready",items:overlaid}},_wsRunTr=async(items,force=!1)=>{if(!Array.isArray(items)||!items.length)return{};const vc=await _wsReadJson(_wsViFile,{});const need=force||items.some(m=>{const c=vc[String(m.id)];return!c||c.sig!==_wsSig(m)||!c.nameVi});if(!need)return vc;const hp=_wsHelper();if(!await R(hp).catch(()=>!1))return vc;const reqP=B.join(m.app.getPath("temp"),`sp-ws-tr-${process.pid}-${Date.now()}.json`);try{await w.writeFile(reqP,JSON.stringify(items.map(m=>({id:m.id,updated_at:m.updatedAt||"",name:m.name||"",name_en:m.nameEn||"",desc:m.description||"",desc_en:m.descriptionEn||"",variant:m.variantName||"",collection:m.collectionName||""}))),"utf8");const{stdout}=await Bd(hp,["ws-translate","--input",reqP,"--cache",_wsViFile,...force?["--force"]:[]],{windowsHide:!0,maxBuffer:16*1024*1024,timeout:9e4});return JSON.parse(String(stdout||"{}"))}catch{return vc}finally{await w.rm(reqP,{force:!0}).catch(()=>{})}};n("silver:workshop",async o=>{const mode=g.z.enum(["cached","sync","full"]).parse(o);if(mode==="cached"){const[snap,extra]=await Promise.all([s.load("cached"),_wsReadJson(_wsExtraFile,null)]);return _wsMergeAndOverlay(snap,extra)}const[snap,extra]=await Promise.all([s.load(mode).catch(()=>s.snapshot??null),_wsFetchExtra(mode==="full")]);const merged=await _wsMergeAndOverlay(snap,extra);if(merged?.items?.length){await _wsRunTr(merged.items,!1).catch(()=>{});return _wsMergeAndOverlay(snap,extra)}return merged}),n("silver:workshop-dismiss",o=>s.dismiss(g.z.string().datetime().parse(o))),n("silver:workshop-open",async(o,r)=>{const id=g.z.number().int().positive().parse(o),src=g.z.string().optional().parse(r);if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached"),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const item=_wsMergedItems.find(x=>x.id===id);if(item&&item.catalogSource&&item.catalogSource!=="modulus"){const url=(src&&item.sources?.find(x=>x.id===src)?.url)||item.pageUrl||item.gbModUrl;if(url&&/^https?:\\/\\//i.test(url)){await oa(url,A(),await t.core.getLang());return}}const c=s.link(id,src);await oa(c,A(),await t.core.getLang())}),n("silver:workshop-translate",async o=>{const snap=s.snapshot??await s.load("cached")??await s.load("sync").catch(()=>null);const extra=await _wsReadJson(_wsExtraFile,null)??await _wsFetchExtra(!1);const merged=await _wsMergeAndOverlay(snap,extra);if(merged?.items?.length)await _wsRunTr(merged.items,!!o);return _wsMergeAndOverlay(snap,extra)}),n("silver:workshop-has-nexus-key",async()=>!!(await _wsGetNexusKey())),n("silver:workshop-nexus-key",async o=>{const k=g.z.string().max(256).parse(o??"").trim();if(!k){await w.rm(_wsNexusKeyFile,{force:!0}).catch(()=>{});return{saved:!1}}await w.mkdir(B.dirname(_wsNexusKeyFile),{recursive:!0});await w.writeFile(_wsNexusKeyFile,k,"utf8");return{saved:!0}}),n(IA.access,async()=>{const o=(await t.core.status()).game?.dir;return Og(o?UA(o).binDir:void 0)}),n(IA.relaunchAdmin,()=>Wg("silver"));const a=new YE(B.resolve(m.app.getPath("userData"),"silver-mod-paths"));const _wsCoreProtected=new Set(["dbghelp.dll","d3d12.dll","dxgi.dll","dwmapi.dll","xinput1_4.dll","everlight.asi","sp_pak_mount.asi","renodx-mfgunlock.addon64","dlss5-nr.addon64","nvngx_dlss.dll","nvngx_dlssg.dll","nvngx_dlssnr.dll","sl.interposer.dll","sl.dlss_g.dll","sl.common.dll","sl.reflex.dll","reshade.ini"]),_wsSideloadShims=new Set(["winmm.dll","version.dll","dinput8.dll","dsound.dll","dwmapi.dll","xinput1_3.dll","xinput1_4.dll","dbghelp.dll"]),_wsBrokenAsis=new Set(["sp_sidekeys.asi"]),_wsExtraModsFile=B.resolve(m.app.getPath("userData"),"silver-extra-mods.json"),_wsExtraModsDir=B.resolve(m.app.getPath("userData"),"silver-extra-mods"),_wsExtraBakDir=B.resolve(m.app.getPath("userData"),"silver-extra-mods","_backups"),_wsQueueFile=B.resolve(m.app.getPath("userData"),"silver-mod-queue.json"),_wsParsePrio=stem=>{const mm=/_(\\d+)_P$/i.exec(String(stem||""));return mm?Number(mm[1]):0},_wsAssetCache=new Map(),_wsScanModAssets=async(lib,item)=>{const dir=item.folder?B.join(lib,item.folder,item.name):B.join(lib,item.name);const ents=await w.readdir(dir).catch(()=>[]);const utoc=ents.find(x=>/\\.utoc$/i.test(x)),pak=ents.find(x=>/\\.pak$/i.test(x));const target=utoc?B.join(dir,utoc):pak?B.join(dir,pak):null;if(!target)return new Map();const st=await w.stat(target).catch(()=>null);if(!st||!st.isFile())return new Map();const ck=`${target}|${st.size}|${st.mtimeMs}`,hit=_wsAssetCache.get(ck);if(hit)return hit;let buf;if(!utoc&&st.size>524288){const fh=await w.open(target,"r");try{buf=Buffer.alloc(524288);await fh.read(buf,0,524288,st.size-524288)}finally{await fh.close().catch(()=>{})}}else{buf=await w.readFile(target)}const str=buf.toString("latin1"),map=new Map(),re=/([A-Za-z0-9_][A-Za-z0-9_.-]{2,110}\\.(?:uasset|umap|lua))\\b/gi;let m;while((m=re.exec(str))){const raw=m[1],low=raw.toLowerCase();if(low==="modactor.uasset"||low==="assetregistry.uasset")continue;if(!map.has(low))map.set(low,raw)}if(_wsAssetCache.size>400)_wsAssetCache.clear();_wsAssetCache.set(ck,map);return map},_wsAssetRank=nm=>/^sk_/i.test(nm)?0:/^(?:bp_|mm_|wbp_)/i.test(nm)?1:/\\.lua$/i.test(nm)?2:/^t_/i.test(nm)?3:4,_wsComputeConflicts=async(lib,items)=>{const t0=Date.now(),enabled=(items||[]).filter(x=>x.enabled);const scanned=await Promise.all(enabled.map(async it=>({item:it,prio:_wsParsePrio(it.stem),assets:await _wsScanModAssets(lib,it).catch(()=>new Map())})));const par=scanned.map((_,idx)=>idx),fnd=x=>{while(par[x]!==x){par[x]=par[par[x]];x=par[x]}return x},uni=(a2,b2)=>{const ra=fnd(a2),rb=fnd(b2);if(ra!==rb)par[ra]=rb};const edgeShared=new Map();for(let i2=0;i2<scanned.length;i2++){const mapA=scanned[i2].assets;if(!mapA.size)continue;for(let j2=i2+1;j2<scanned.length;j2++){const mapB=scanned[j2].assets;if(!mapB.size)continue;const shared=[],small=mapA.size<=mapB.size?mapA:mapB,big=mapA.size<=mapB.size?mapB:mapA;for(const[low,raw]of small.entries()){if(big.has(low))shared.push(raw)}if(shared.length){uni(i2,j2);edgeShared.set(`${i2}:${j2}`,shared)}}}const clusters=new Map();for(const[k,shared]of edgeShared.entries()){const[i2,j2]=k.split(":").map(Number),rt=fnd(i2);if(!clusters.has(rt))clusters.set(rt,{idxSet:new Set(),assets:new Map()});const cl=clusters.get(rt);cl.idxSet.add(i2);cl.idxSet.add(j2);for(const raw of shared){const low=raw.toLowerCase();if(!cl.assets.has(low))cl.assets.set(low,raw)}}const groups=[];for(const cl of clusters.values()){const mods=[...cl.idxSet].map(idx=>scanned[idx]).sort((a2,b2)=>b2.prio-a2.prio||a2.item.name.localeCompare(b2.item.name)).map(x=>({name:x.item.name,folder:x.item.folder||"",stem:x.item.stem||"",priority:x.prio}));const sharedAssets=[...cl.assets.values()].sort((a2,b2)=>_wsAssetRank(a2)-_wsAssetRank(b2)||a2.localeCompare(b2));groups.push({id:mods.map(x=>x.name).sort().join("|"),mods,sharedAssets})}return{groups,scannedCount:enabled.length,elapsedMs:Date.now()-t0}},_wsAssetConflictsFor=async(lib,items,modName)=>{const res=await _wsComputeConflicts(lib,items),hit=res.groups.find(g=>g.mods.some(m=>m.name===modName));if(!hit)return{others:[],sharedAssets:[],winner:""};return{others:hit.mods.filter(m=>m.name!==modName).map(m=>`${m.name} (P:${m.priority})`),sharedAssets:hit.sharedAssets.slice(0,3),winner:hit.mods[0]?.name||""}};let _wsQueueApplying=!1,_wsQueueRestarting=!1,_wsQueueTimer=null;const _wsReadQueue=async()=>{const q=await _wsReadJson(_wsQueueFile,[]);return Array.isArray(q)?q:[]},_wsStopQueueWatcher=()=>{if(_wsQueueTimer){clearInterval(_wsQueueTimer);_wsQueueTimer=null}},_wsWriteQueue=async q=>{await _wsWriteJson(_wsQueueFile,q);q.length?_wsEnsureQueueWatcher():_wsStopQueueWatcher();return q},_wsEnsureQueueWatcher=()=>{if(_wsQueueTimer)return;_wsQueueTimer=setInterval(async()=>{if(_wsQueueApplying||_wsQueueRestarting)return;const q=await _wsReadQueue();if(!q.length){_wsStopQueueWatcher();return}if(await Ie(t.core.deps?.processes??$i).catch(()=>!0))return;await _wsFlushQueue("game-exit").catch(()=>{})},2500)},_wsQueueKey=op=>op.extraId?`ex:${op.extraId}`:op.modName?`mod:${String(op.modName).toLowerCase()}`:`id:${op.modId||""}`,_wsEnqueue=async op=>{const q=await _wsReadQueue(),key=_wsQueueKey(op),item={id:`mq-${Date.now().toString(36)}-${Math.random().toString(36).slice(2,6)}`,...op,queuedAt:new Date().toISOString()};const filtered=q.filter(x=>{if(_wsQueueKey(x)!==key)return!0;if(op.kind==="delete"||op.kind==="extra-delete")return!1;if(x.kind===op.kind)return!1;if((op.kind==="toggle"||op.kind==="extra-toggle")&&(x.kind==="delete"||x.kind==="extra-delete"))return!1;return!0});filtered.push(item);return _wsWriteQueue(filtered)},_wsExtractPakToLib=async(gameDir,resDir,archivePath,prevLive,targetFolder="")=>{const lib=await a.current(gameDir),destRoot=targetFolder?B.join(lib,targetFolder):lib;await w.mkdir(destRoot,{recursive:!0});const liveNow=await tI(gameDir,resDir,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>({items:[]}));let instName="",addedNames=[];const yhSrc=archivePath.toLowerCase().endsWith(".pak")?[archivePath]:archivePath;await Yg(yhSrc,resDir,async Pe=>{const rt=bg(Pe),stem=prevLive?.name||B.parse(archivePath).name,yc=rt.map((_,idx)=>idx?`${stem} (${idx+1})`:stem);const existingDirs=new Set([...(liveNow.items||[]).map(x=>x.name.toLowerCase()),...(await w.readdir(destRoot,{withFileTypes:!0}).catch(()=>[])).filter(x=>x.isDirectory()).map(x=>x.name.toLowerCase())]);const uniqueName=base=>{let nm=base,k=2;while(existingDirs.has(nm.toLowerCase())){nm=`${base} (${k})`;k++}existingDirs.add(nm.toLowerCase());return nm};if(rt.length>1){for(const[idx,grp]of rt.entries()){const nm=uniqueName(yc[idx]);await Dt(grp,nm,destRoot);addedNames.push(nm)}instName=addedNames[0]||stem;return}const[only]=rt;if(prevLive){const targetParent=prevLive.folder?B.join(lib,prevLive.folder):lib,targetDir=B.join(targetParent,prevLive.name),tmpName=`.sp-live-replace-${process.pid}-${Date.now()}`;await Dt(only,tmpName,lib,targetDir);await w.rm(targetDir,{recursive:!0,force:!0}).catch(()=>{});await w.mkdir(targetParent,{recursive:!0});await w.rename(B.join(lib,tmpName),targetDir);instName=prevLive.name;addedNames=[instName]}else{const nm=uniqueName(stem);await Dt(only,nm,destRoot);instName=nm;addedNames=[nm]}});return{instName,addedNames,lib}},_wsWalkFiles=async(dir,rel="")=>{const ents=await w.readdir(dir,{withFileTypes:!0}).catch(()=>[]),out=[];for(const ent of ents){if(ent.name==="__MACOSX"||ent.name===".DS_Store"||ent.name.toLowerCase()==="desktop.ini")continue;const r=rel?`${rel}/${ent.name}`:ent.name,fp=B.join(dir,ent.name);ent.isDirectory()?out.push(...await _wsWalkFiles(fp,r)):ent.isFile()&&out.push({rel:r,full:fp,name:ent.name})}return out},_wsEverlightCfg=async(gameDir,patch=null)=>{if(!gameDir)return{installed:!1,luaScripting:!1,thirdPartyModules:!0};const{binDir}=UA(gameDir),resDir=_wsResDir(),cfgP=B.join(binDir,"Everlight","Configuration","Everlight.cfg");let inst=await Ue(gameDir,binDir,resDir).catch(()=>!1);if(patch&&!inst){if(await Ie(t.core.deps?.processes??$i).catch(()=>!1))throw new Error("Hãy đóng game Silver Palace trước khi sửa cấu hình Everlight.");await w.mkdir(B.join(UA(gameDir).projectDir,"Content","Paks",na),{recursive:!0});inst=await Ue(gameDir,binDir,resDir,!0)}const orig=await w.readFile(cfgP,"utf8").catch(()=>null);let txt=orig??"[security]\\r\\nroot_loading = true\\r\\nlua_scripting = false\\r\\nthird_party_modules = true\\r\\n";if(patch&&typeof patch==="object"){if(typeof patch.luaScripting==="boolean"){txt=/^\\s*lua_scripting\\s*=/im.test(txt)?txt.replace(/^\\s*lua_scripting\\s*=.*$/im,`lua_scripting = ${patch.luaScripting?"true":"false"}`):`${txt.trimEnd()}\\r\\nlua_scripting = ${patch.luaScripting?"true":"false"}\\r\\n`}if(typeof patch.thirdPartyModules==="boolean"){txt=/^\\s*third_party_modules\\s*=/im.test(txt)?txt.replace(/^\\s*third_party_modules\\s*=.*$/im,`third_party_modules = ${patch.thirdPartyModules?"true":"false"}`):`${txt.trimEnd()}\\r\\nthird_party_modules = ${patch.thirdPartyModules?"true":"false"}\\r\\n`}if(orig===null||txt!==orig){await w.mkdir(B.dirname(cfgP),{recursive:!0});await w.writeFile(cfgP,txt,"utf8")}}return{installed:!!inst,luaScripting:/^\\s*lua_scripting\\s*=\\s*true\\b/im.test(txt),thirdPartyModules:!/^\\s*third_party_modules\\s*=\\s*false\\b/im.test(txt)}},_wsDetectIni=async(name,fp)=>{const low=name.toLowerCase();const map={"input.ini":"Input.ini","engine.ini":"Engine.ini","gameusersettings.ini":"GameUserSettings.ini","scalability.ini":"Scalability.ini","game.ini":"Game.ini"};if(map[low])return{targetKind:"ue5-ini",targetRel:map[low]};const txt=await w.readFile(fp,"utf8").catch(()=>"");if(/^Techniques\\s*=/m.test(txt)||/^PreprocessorDefinitions\\s*=/m.test(txt))return{targetKind:"reshade-ini",targetRel:name};if(/\\[\\/Script\\/Engine\\.InputSettings\\]|ActionMappings=|AxisMappings=/i.test(txt))return{targetKind:"ue5-ini",targetRel:"Input.ini"};if(/\\[\\/Script\\/Engine\\.RendererSettings\\]|\\[SystemSettings\\]|\\[ConsoleVariables\\]/i.test(txt))return{targetKind:"ue5-ini",targetRel:"Engine.ini"};return null},_wsParseReadmeIniPatch=txt=>{if(!txt||txt.length>65536)return null;const tgtMatch=/\\b(Engine|Input|GameUserSettings|Scalability)\\.ini\\b/i.exec(txt);const blocks=[],fenceRe=/```(?:ini|cfg|conf|toml|text)?\\s*\\r?\\n([\\s\\S]*?)```/gi;let fm;while((fm=fenceRe.exec(txt)))blocks.push(fm[1]);const parseBlock=raw=>{const out=[];let sec="";for(const line of raw.split(/\\r?\\n/)){const s=line.trim();if(!s||s.startsWith(";")||s.startsWith("#")||s.startsWith("//"))continue;const sm=/^\\[([^\\]\\r\\n]{2,120})\\]$/.exec(s);if(sm){sec=sm[1].trim();continue}const km=/^([A-Za-z0-9_.\\-/]+)\\s*=\\s*([^\\r\\n#;]+)$/.exec(s);if(km&&sec&&/^(?:ConsoleVariables|SystemSettings|RayTracing|\\/Script\\/|Core\\.System|ScalabilityGroups)/i.test(sec)){out.push({section:sec,key:km[1].trim(),value:km[2].trim()})}}return out};let entries=[];for(const b of blocks){const e2=parseBlock(b);if(e2.length)entries.push(...e2)}if(!entries.length)entries=parseBlock(txt);if(!entries.length)return null;const dedup=[],seen=new Set();for(const e2 of entries){const k=`${e2.section.toLowerCase()}\\0${e2.key.toLowerCase()}`;if(!seen.has(k)){seen.add(k);dedup.push(e2)}}const iniMap={engine:"Engine.ini",input:"Input.ini",gameusersettings:"GameUserSettings.ini",scalability:"Scalability.ini"};const targetRel=tgtMatch?(iniMap[tgtMatch[1].toLowerCase()]||"Engine.ini"):dedup.some(x=>/InputSettings/i.test(x.section))?"Input.ini":"Engine.ini";return{targetRel,entries:dedup}},_wsRemoveIniKey=(txt,sec,key)=>{const sep=txt.includes("\\r\\n")?"\\r\\n":"\\n",lines=txt.split(/\\r?\\n/);let inSec=!1;const out=[];for(const ln of lines){const sm=zI.exec(ln);if(sm){inSec=sm[1].trim().toLowerCase()===sec.toLowerCase();out.push(ln);continue}if(inSec){const km=yI.exec(ln);if(km&&km[1].trim().toLowerCase()===key.toLowerCase())continue}out.push(ln)}return out.join(sep).replace(/[\\r\\n]+$/,"")+sep},_wsExtraSetEnabled=async(gameDir,id,enable)=>{if(await Ie(t.core.deps?.processes??$i).catch(()=>!1))throw new Error("Hãy đóng game Silver Palace trước khi bật/tắt mod nâng cao.");const list=await _wsReadJson(_wsExtraModsFile,[]),item=list.find(x=>x.id===id);if(!item)throw new Error("Không tìm thấy mod nâng cao này.");const{binDir}=UA(gameDir),winCfgDir=B.join(gameDir,"SilverPalace","Saved","Config","WindowsClient");if(!enable){const otherIni=new Set(list.filter(x=>x.id!==id&&x.enabled).flatMap(x=>(x.deployedPaths||[]).map(d=>d.ue5IniName).filter(Boolean)));for(const dp of(item.deployedPaths||[])){if(dp.toolExe){if(typeof Bd==="function"){await Bd("taskkill.exe",["/IM",dp.toolExe,"/T"],{windowsHide:!0,timeout:4e3}).catch(()=>{});await Bd("taskkill.exe",["/F","/IM",dp.toolExe,"/T"],{windowsHide:!0,timeout:4e3}).catch(()=>{})}}else if(Array.isArray(dp.iniPatch)&&dp.path){if(await R(dp.path).catch(()=>!1)){await w.chmod(dp.path,0o666).catch(()=>{});let cur=await w.readFile(dp.path,"utf8").catch(()=>"");for(const pe of dp.iniPatch){cur=pe.prev===null||pe.prev===void 0?_wsRemoveIniKey(cur,pe.section,pe.key):ie(cur,pe.section,{[pe.key]:pe.prev})}await w.writeFile(dp.path,SE(cur),"utf8")}}else if(dp.win64Bak){if(await R(dp.win64Bak).catch(()=>!1)){await w.mkdir(B.dirname(dp.path),{recursive:!0});await w.copyFile(dp.win64Bak,dp.path);await w.rm(dp.win64Bak,{force:!0}).catch(()=>{})}else{await w.rm(dp.path,{force:!0}).catch(()=>{})}}else if(dp.ue5IniName){if(!otherIni.has(dp.ue5IniName)){const bak=B.join(_wsExtraBakDir,dp.ue5IniName+".orig");if(await R(bak).catch(()=>!1)){await w.mkdir(B.dirname(dp.path),{recursive:!0});await w.chmod(dp.path,0o666).catch(()=>{});await w.copyFile(bak,dp.path)}else{await w.rm(dp.path,{force:!0}).catch(()=>{})}}}else{await w.rm(dp.path,{recursive:!0,force:!0}).catch(()=>{})}}item.deployedPaths=[],item.enabled=!1,await _wsWriteJson(_wsExtraModsFile,list);return item}if(item.type==="asi"||item.type==="lua"){await _wsEverlightCfg(gameDir,{thirdPartyModules:!0,...item.type==="lua"?{luaScripting:!0}:{}})}const deployed=[];for(const mf of(item.files||[])){const src=B.join(_wsExtraModsDir,item.id,...mf.rel.split("/"));if(mf.targetKind==="ue5-ini-patch"){const entries=Array.isArray(mf.iniEntries)?mf.iniEntries:JSON.parse(await w.readFile(src,"utf8").catch(()=>"[]"));if(!entries.length)continue;const dst=B.join(winCfgDir,mf.targetRel),bak=B.join(_wsExtraBakDir,mf.targetRel+".orig");if(!await R(bak).catch(()=>!1)&&await R(dst).catch(()=>!1)){await w.mkdir(_wsExtraBakDir,{recursive:!0}),await w.copyFile(dst,bak)}await w.mkdir(B.dirname(dst),{recursive:!0});await w.chmod(dst,0o666).catch(()=>{});let cur=await R(dst).catch(()=>!1)?await w.readFile(dst,"utf8"):"";const patchPrev=[];for(const en of entries){patchPrev.push({section:en.section,key:en.key,prev:HA(cur,en.section,en.key)??null});cur=ie(cur,en.section,{[en.key]:en.value})}await w.writeFile(dst,SE(cur),"utf8");deployed.push({path:dst,iniPatch:patchPrev});continue}if(!await R(src).catch(()=>!1))continue;if(mf.targetKind==="tool-exe"){deployed.push({path:src,toolExe:mf.targetRel})}else if(mf.targetKind==="tool-data"){}else if(mf.targetKind==="asi"){const dst=B.join(binDir,"Everlight","Plugins",...mf.targetRel.split("/"));await w.mkdir(B.dirname(dst),{recursive:!0}),await w.copyFile(src,dst),deployed.push({path:dst})}else if(mf.targetKind==="lua"){const modFolder=mf.ue4ssModName||item.id;const dst1=B.join(binDir,"Everlight","Scripts",modFolder,...mf.targetRel.split("/"));await w.mkdir(B.dirname(dst1),{recursive:!0}),await w.copyFile(src,dst1),deployed.push({path:dst1});const ue4ssMods=B.join(binDir,"ue4ss","Mods");if(await gA(ue4ssMods).catch(()=>!1)){const dst2=B.join(ue4ssMods,modFolder,...mf.targetRel.split("/"));await w.mkdir(B.dirname(dst2),{recursive:!0}),await w.copyFile(src,dst2),deployed.push({path:dst2})}}else if(mf.targetKind==="win64-dll"){const dst=B.join(binDir,...mf.targetRel.split("/"));let win64Bak="";if(await R(dst).catch(()=>!1)){win64Bak=B.join(_wsExtraBakDir,`win64-${item.id}-${mf.targetRel.replace(/[\\\\/]/g,"_")}`);await w.mkdir(_wsExtraBakDir,{recursive:!0});await w.copyFile(dst,win64Bak)}await w.mkdir(B.dirname(dst),{recursive:!0}),await w.copyFile(src,dst),deployed.push(win64Bak?{path:dst,win64Bak}:{path:dst})}else if(mf.targetKind==="ue5-ini"){const dst=B.join(winCfgDir,mf.targetRel),bak=B.join(_wsExtraBakDir,mf.targetRel+".orig");if(!await R(bak).catch(()=>!1)&&await R(dst).catch(()=>!1)){await w.mkdir(_wsExtraBakDir,{recursive:!0}),await w.copyFile(dst,bak)}await w.mkdir(B.dirname(dst),{recursive:!0}),await w.chmod(dst,0o666).catch(()=>{}),await w.copyFile(src,dst),deployed.push({path:dst,ue5IniName:mf.targetRel})}else if(mf.targetKind==="reshade-ini"){const dst=B.join(binDir,"reshade-shaders",mf.targetRel);await w.mkdir(B.dirname(dst),{recursive:!0}),await w.copyFile(src,dst),deployed.push({path:dst})}}item.deployedPaths=deployed,item.enabled=!0,await _wsWriteJson(_wsExtraModsFile,list);return item},_wsInstallExtraFromPath=async(gameDir,srcPath,displayTitle,autoEnable=!0,workshopModId=null)=>{const tmp=await w.mkdtemp(B.join(Tt.tmpdir(),"sp-extra-"));try{const low=srcPath.toLowerCase();let files=[];if(/\\.(zip|7z|rar)$/i.test(low)){await TE(await __FIND7Z__(B.join(_wsResDir(),"archiver")),srcPath,tmp);files=await _wsWalkFiles(tmp);if(!files.some(x=>/\\.(pak|asi|lua|ini|dll|exe)$/i.test(x.name))){const innerArch=files.filter(x=>/\\.(zip|7z|rar)$/i.test(x.name));if(innerArch.length===1){const nested=B.join(tmp,"_nested");await w.mkdir(nested,{recursive:!0});await TE(await __FIND7Z__(B.join(_wsResDir(),"archiver")),innerArch[0].full,nested).catch(()=>{});const nf=await _wsWalkFiles(nested);if(nf.length)files=nf}}}else{const bn=B.basename(srcPath),dst=B.join(tmp,bn);await w.copyFile(srcPath,dst);files=[{rel:bn,full:dst,name:bn}]}const safe=files.filter(x=>!_wsCoreProtected.has(x.name.toLowerCase()));const blockedAsis=safe.filter(x=>_wsBrokenAsis.has(x.name.toLowerCase()));const asiFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".asi")&&!_wsBrokenAsis.has(x.name.toLowerCase()));const luaFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".lua"));const dllFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".dll")&&!/^(?:ue4ss|vcruntime|msvcp|concrt)/i.test(x.name));const iniFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".ini"));let modType="",picked=[];if(asiFiles.length){modType="asi";const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";const byName=new Map();for(const af of asiFiles){const k=af.name.toLowerCase();if(!byName.has(k))byName.set(k,[]);byName.get(k).push(af)}const hasDupVariant=[...byName.values()].some(v=>v.length>1);let chosenDir=null;if(hasDupVariant){const dirs=[...new Set(asiFiles.map(x=>dirOf(x.rel)))];const rankDir=d=>{const dl=d.toLowerCase();if(dl==="")return 0;if(/(?:^|\\/)(?:default|main|standard|everlight|aurora|plugins)$/.test(dl))return 1;return 2+dl.split("/").length};dirs.sort((a2,b2)=>rankDir(a2)-rankDir(b2)||a2.localeCompare(b2));chosenDir=dirs[0]}const comp=safe.filter(x=>{if(!/\\.(asi|ini|cfg|json|toml|dll|txt)$/i.test(x.name)||/readme/i.test(x.name))return!1;if(_wsSideloadShims.has(x.name.toLowerCase())||_wsBrokenAsis.has(x.name.toLowerCase()))return!1;if(chosenDir!==null){const xd=dirOf(x.rel);if(xd!==chosenDir&&xd!=="")return!1}return!0});const seenT=new Set();for(const cf of comp){const parts=cf.rel.split("/"),pi2=parts.findIndex(x=>x.toLowerCase()==="plugins");const tRel=pi2>=0&&pi2<parts.length-1?parts.slice(pi2+1).join("/"):cf.name;const tk=tRel.toLowerCase();if(seenT.has(tk))continue;seenT.add(tk);picked.push({...cf,targetKind:"asi",targetRel:tRel})}}else if(luaFiles.length){modType="lua";const ue4Match=luaFiles.map(x=>/(?:^|\\/)((?:ue4ss|4ss)\\/mods\\/([^/]+))\\//i.exec(x.rel)).find(Boolean);if(ue4Match){const idx=ue4Match.index,modName=ue4Match[2],prefix=luaFiles.find(x=>/(?:^|\\/)((?:ue4ss|4ss)\\/mods\\/([^/]+))\\//i.test(x.rel)).rel.slice(0,idx+ue4Match[0].length);const comp=safe.filter(x=>x.rel.toLowerCase().startsWith(prefix.toLowerCase())&&/\\.(lua|json|ini|cfg|toml|dll|txt)$/i.test(x.name)&&!/readme|license|sha256|package_info/i.test(x.name));for(const cf of comp){const tRel=cf.rel.slice(prefix.length);if(tRel)picked.push({...cf,targetKind:"lua",targetRel:tRel,ue4ssModName:modName})}}else{const scrMatch=luaFiles.map(x=>/^([^/]+)\\/scripts\\//i.exec(x.rel)).find(Boolean);const topPref=scrMatch?scrMatch[1]+"/":"",modName=scrMatch?scrMatch[1]:"";const comp=safe.filter(x=>(!topPref||x.rel.toLowerCase().startsWith(topPref.toLowerCase()))&&/\\.(lua|json|ini|cfg|toml|txt)$/i.test(x.name)&&!/readme|license|sha256/i.test(x.name));for(const cf of comp){const tRel=topPref&&cf.rel.toLowerCase().startsWith(topPref.toLowerCase())?cf.rel.slice(topPref.length):cf.rel;picked.push({...cf,targetKind:"lua",targetRel:tRel,...modName?{ue4ssModName:modName}:{}})}}}else if(dllFiles.length){modType="dll";const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";const dllDirs=new Set(dllFiles.map(x=>dirOf(x.rel).toLowerCase()));const comp=safe.filter(x=>/\\.(dll|ini|cfg|json|toml)$/i.test(x.name)&&!/readme/i.test(x.name)&&dllDirs.has(dirOf(x.rel).toLowerCase()));const seenT=new Set();for(const cf of comp){const parts=cf.rel.split("/"),wi=parts.findIndex(x=>x.toLowerCase()==="win64");const tRel=wi>=0&&wi<parts.length-1?parts.slice(wi+1).join("/"):cf.name;const tk=tRel.toLowerCase();if(seenT.has(tk))continue;seenT.add(tk);picked.push({...cf,targetKind:"win64-dll",targetRel:tRel})}}else if(iniFiles.length){const mapped=[];for(const cf of iniFiles){const det=await _wsDetectIni(cf.name,cf.full);det&&mapped.push({...cf,...det})}if(mapped.length){modType=mapped.some(x=>x.targetKind==="ue5-ini")?"ini":"reshade";picked=mapped}}if(!picked.length){const docFiles=[...safe.filter(x=>/readme/i.test(x.name)&&/\\.(md|txt)$/i.test(x.name)),...safe.filter(x=>!/readme/i.test(x.name)&&/\\.(md|txt)$/i.test(x.name))];for(const df of docFiles){const raw=await w.readFile(df.full,"utf8").catch(()=>"");const patch=raw?_wsParseReadmeIniPatch(raw):null;if(patch&&patch.entries.length){const pf=B.join(tmp,"ini-patch.json");await w.writeFile(pf,JSON.stringify(patch.entries,null,2),"utf8");modType="ini";picked=[{rel:"ini-patch.json",full:pf,name:"ini-patch.json",targetKind:"ue5-ini-patch",targetRel:patch.targetRel,iniEntries:patch.entries}];break}}}if(!picked.length){const exeFiles=safe.filter(x=>x.name.toLowerCase().endsWith(".exe")&&!/(?:^|[\\s._-])(?:unins|uninstall|setup|install|installer|crash|updater|redist|dxsetup|vcredist)/i.test(x.name)&&!/(?:^|\\/)(?:source|src|obj|bin\\/debug)\\//i.test(x.rel));if(exeFiles.length){const dirOf=r=>r.includes("/")?r.slice(0,r.lastIndexOf("/")):"";exeFiles.sort((a2,b2)=>a2.rel.split("/").length-b2.rel.split("/").length||a2.rel.localeCompare(b2.rel));const mainExe=exeFiles[0],exeDir=dirOf(mainExe.rel).toLowerCase();const comp=safe.filter(x=>x===mainExe||(dirOf(x.rel).toLowerCase()===exeDir&&/\\.(ini|cfg|json|toml|dll|txt)$/i.test(x.name)&&!/readme|license|changelog|sha256/i.test(x.name)));modType="tool";for(const cf of comp){picked.push({...cf,targetKind:cf===mainExe?"tool-exe":"tool-data",targetRel:cf.name})}}}if(!picked.length&&blockedAsis.length){throw new Error(`Plugin ${blockedAsis.map(x=>x.name).join(", ")} đã được tác giả cảnh báo gây treo/lỗi không vào được game Silver Palace. Hãy dùng bản công cụ chạy ngoài (SideKeys.exe) bằng cách tải lại từ Kho mod.`)}if(!picked.length){const exts=[...new Set(safe.map(x=>B.extname(x.name).toLowerCase()).filter(Boolean))].slice(0,6).join(", ")||"(trống)";throw new Error(`Gói mod không chứa tệp .pak/.ucas/.utoc, .asi, .lua, .dll, công cụ .exe hay cấu hình .ini hợp lệ (tìm thấy: ${exts}) — hãy mở trang GameBanana để xem hướng dẫn cài đặt.`)}const list=await _wsReadJson(_wsExtraModsFile,[]);const existing=workshopModId?list.find(x=>x.workshopModId===workshopModId):list.find(x=>x.name.toLowerCase()===displayTitle.toLowerCase());const id=existing?.id||("ex-"+Date.now().toString(36)+"-"+Math.random().toString(36).slice(2,6));const wasEnabled=!!existing?.enabled;if(existing&&wasEnabled){await _wsExtraSetEnabled(gameDir,id,!1).catch(()=>{})}const storeDir=B.join(_wsExtraModsDir,id);await w.rm(storeDir,{recursive:!0,force:!0}).catch(()=>{});await w.mkdir(storeDir,{recursive:!0});const storedFiles=[];for(const pf of picked){const dst=B.join(storeDir,...pf.rel.split("/"));await w.mkdir(B.dirname(dst),{recursive:!0}),await w.copyFile(pf.full,dst),storedFiles.push({rel:pf.rel,targetKind:pf.targetKind,targetRel:pf.targetRel,...pf.iniEntries?{iniEntries:pf.iniEntries}:{},...pf.ue4ssModName?{ue4ssModName:pf.ue4ssModName}:{}})}const rec={id,name:displayTitle,type:modType,files:storedFiles,enabled:!1,deployedPaths:[],workshopModId:workshopModId??existing?.workshopModId??null,installedAt:new Date().toISOString()};const idx=list.findIndex(x=>x.id===id);idx>=0?list[idx]=rec:list.unshift(rec);await _wsWriteJson(_wsExtraModsFile,list);const shouldEnable=wasEnabled||autoEnable;let finalItem=rec,queuedExtra=!1;if(shouldEnable){if(await Ie(t.core.deps?.processes??$i).catch(()=>!1)){await _wsEnqueue({kind:"extra-toggle",extraId:rec.id,modName:rec.name,enabled:!0});queuedExtra=!0}else{finalItem=await _wsExtraSetEnabled(gameDir,id,!0).catch(()=>rec)}}return{item:finalItem,updated:!!existing,queued:queuedExtra}}finally{await w.rm(tmp,{recursive:!0,force:!0}).catch(()=>{})}},_wsExtraDelete=async(gameDir,id)=>{const list=await _wsReadJson(_wsExtraModsFile,[]),idx=list.findIndex(x=>x.id===id);if(idx<0)return!1;const item=list[idx];if(item.enabled&&gameDir){await _wsExtraSetEnabled(gameDir,id,!1)}await w.rm(B.join(_wsExtraModsDir,id),{recursive:!0,force:!0}).catch(()=>{});list.splice(idx,1);await _wsWriteJson(_wsExtraModsFile,list);if(item.workshopModId){const im=await _wsReadJson(_wsInstFile,{});delete im[String(item.workshopModId)];await _wsWriteJson(_wsInstFile,im)}return!0},_wsLaunchEnabledTools=async()=>{const list=await _wsReadJson(_wsExtraModsFile,[]),tools=list.filter(x=>x.enabled&&x.type==="tool");if(!tools.length)return;const ps=await(t.core.deps?.processes??$i)().catch(()=>new Set),runningLow=new Set([...ps].map(x=>String(x).toLowerCase()));for(const item of tools){for(const mf of(item.files||[])){if(mf.targetKind!=="tool-exe")continue;const exePath=B.join(_wsExtraModsDir,item.id,...mf.rel.split("/"));if(!await R(exePath).catch(()=>!1))continue;if(runningLow.has(mf.targetRel.toLowerCase()))continue;try{const ch=uA.spawn(exePath,[],{cwd:B.dirname(exePath),detached:!0,stdio:"ignore",windowsHide:!1});ch.unref();t.core.deps?.log?.(N(`已随游戏启动外置辅助工具：${mf.targetRel}`,`Đã tự chạy công cụ đi kèm game: ${mf.targetRel}`))}catch{}}}},_wsLiveInstalled=async()=>{const instMap=await _wsReadJson(_wsInstFile,{});const extraList=await _wsReadJson(_wsExtraModsFile,[]),extraById=new Map(extraList.map(x=>[x.id,x]));const st=await t.core.status().catch(()=>null);if(!st?.game?.dir)return instMap;try{const live=await tI(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const liveByName=new Map((live.items||[]).map(x=>[x.name.toLowerCase(),x]));const out={};for(const[k,v]of Object.entries(instMap)){if(v?.kind==="extra"&&v.extraId){const ex=extraById.get(v.extraId);if(ex)out[k]={...v,enabled:!!ex.enabled,extraType:ex.type}}else if(v?.modName){const lv=liveByName.get(v.modName.toLowerCase());if(lv)out[k]={...v,enabled:!!lv.enabled,folder:lv.folder||"",stem:lv.stem||"",priority:_wsParsePrio(lv.stem)}}}return out}catch{return instMap}};n("silver:workshop-installed",async()=>_wsLiveInstalled()),n("silver:everlight-config",async o=>{const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const patch=o?g.z.object({luaScripting:g.z.boolean().optional(),thirdPartyModules:g.z.boolean().optional()}).parse(o):null;return _wsEverlightCfg(st.game.dir,patch)}),n("silver:extra-mods-list",async()=>{const st=await t.core.status().catch(()=>null);return{items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st?.game?.dir||null,null)}}),n("silver:extra-mods-toggle",async o=>{const req=g.z.object({id:g.z.string().min(1),enabled:g.z.boolean()}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");if(await Ie(t.core.deps?.processes??$i).catch(()=>!1)){const list=await _wsReadJson(_wsExtraModsFile,[]),it=list.find(x=>x.id===req.id);const queue=await _wsEnqueue({kind:"extra-toggle",extraId:req.id,modName:it?.name||req.id,enabled:req.enabled});return{queued:!0,queue,items:list,everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}await _wsExtraSetEnabled(st.game.dir,req.id,req.enabled);return{queued:!1,queue:await _wsReadQueue(),items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}),n("silver:extra-mods-delete",async o=>{const req=g.z.object({id:g.z.string().min(1)}).parse(o);const st=await t.core.status();if(st.game&&await Ie(t.core.deps?.processes??$i).catch(()=>!1)){const list=await _wsReadJson(_wsExtraModsFile,[]),it=list.find(x=>x.id===req.id);const queue=await _wsEnqueue({kind:"extra-delete",extraId:req.id,modName:it?.name||req.id});return{queued:!0,queue,items:list,everlight:await _wsEverlightCfg(st.game.dir,null),installed:await _wsLiveInstalled()}}await _wsExtraDelete(st?.game?.dir||null,req.id);return{queued:!1,queue:await _wsReadQueue(),items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st?.game?.dir||null,null),installed:await _wsLiveInstalled()}}),n("silver:extra-mods-import",async()=>{const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const pick=await m.dialog.showOpenDialog({properties:["openFile"],filters:[{name:"Mod nâng cao (ZIP / 7Z / RAR / ASI / LUA / DLL / INI / EXE)",extensions:["zip","7z","rar","asi","lua","dll","ini","exe","md","txt"]}]});if(pick.canceled||!pick.filePaths?.length)return{canceled:!0};const fp=pick.filePaths[0],title=B.parse(fp).name;const res=await _wsInstallExtraFromPath(st.game.dir,fp,title,!0,null);t.core.deps?.log?.(N(`已导入高级 Mod（${res.item.type.toUpperCase()}）：${res.item.name}`,`Đã nhập mod nâng cao (${res.item.type.toUpperCase()}): ${res.item.name}`));return{canceled:!1,queued:!!res.queued,queue:await _wsReadQueue(),imported:res.item,items:await _wsReadJson(_wsExtraModsFile,[]),everlight:await _wsEverlightCfg(st.game.dir,null)}}),n("silver:mod-set-priority",async o=>{const req=g.z.object({name:g.z.string().min(1),priority:g.z.number().int().min(1).max(9999)}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const resDir=_wsResDir();const live=await tI(st.game.dir,resDir,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);if(await Ie(t.core.deps?.processes??$i).catch(()=>!1)){const queue=await _wsEnqueue({kind:"priority",modName:req.name,priority:req.priority});return{...live,queued:!0,queue}}const target=(live.items||[]).find(x=>x.name===req.name);if(!target)throw new Error("Không tìm thấy mod trong thư viện.");const base=target.stem.replace(/(?:_\\d+)?_P$/i,""),newStem=`${base}_${req.priority}_P`;if(newStem===target.stem)return live;if((live.items||[]).some(x=>x.name!==target.name&&x.stem.toLowerCase()===newStem.toLowerCase()))throw new Error(`Tên tệp ưu tiên «${newStem}» bị trùng với mod khác.`);const wasOn=!!target.enabled;if(wasOn){await tI(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!1},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)}const modDir=B.join(live.library,target.folder||"",target.name);const done=[];try{for(const ext of[".pak",".ucas",".utoc"]){const from=B.join(modDir,target.stem+ext),to=B.join(modDir,newStem+ext);if(await R(from).catch(()=>!1)){await w.rename(from,to);done.push([to,from])}}}catch(err){for(const[to,from]of done.reverse())await w.rename(to,from).catch(()=>{});if(wasOn)await tI(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>{});throw err}if(wasOn){await tI(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)}t.core.deps?.log?.(N(`已调整 Mod 优先级（${target.name} → ${req.priority}）`,`Đã đặt độ ưu tiên mod «${target.name}» = ${req.priority} (${newStem}).`));return tI(st.game.dir,resDir,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)});const _wsInstallOne=async(mod,autoEnable=!1)=>{const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace ở trang chủ trước khi tải mod.");const gbUrl=_wsGbUrl(mod),nxId=mod?.nexusModId?Number(mod.nexusModId):0;if(!gbUrl&&!nxId)return{ok:!1,fallbackExternal:!0,modId:mod.id,message:"Mod này chỉ có trên Quark / PikPak (chưa có link tải trực tiếp)."};const hp=_wsHelper();if(!await R(hp).catch(()=>!1))throw new Error("Thiếu sp-helper.exe.");const resDir=_wsResDir(),instBefore=await _wsReadJson(_wsInstFile,{}),prevRec=instBefore[String(mod.id)],before=await tI(st.game.dir,resDir,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a),prevLive=prevRec?.modName&&prevRec?.kind!=="extra"?(before.items||[]).find(x=>x.name.toLowerCase()===prevRec.modName.toLowerCase()):null,gameRunning=await Ie(t.core.deps?.processes??$i).catch(()=>!1);if(prevLive?.enabled&&gameRunning){const queue=await _wsEnqueue({kind:"ws-update",modId:mod.id,modName:prevLive.name,autoEnable:!!autoEnable});return{ok:!0,queued:!0,updated:!1,enabled:!0,queue,modId:mod.id,modName:prevLive.name,installed:await _wsLiveInstalled()}}const vc=await _wsReadJson(_wsViFile,{}),tr=vc[String(mod.id)],title=(prevLive?.name||tr?.nameVi||mod.nameEn||mod.name||`Mod_${mod.id}`).trim(),dlDir=B.join(process.env.LOCALAPPDATA||m.app.getPath("temp"),"SilverPalaceToolbox-Cache","ws-downloads");let dl;const _wsRunDl=async(args,retryLabel)=>{let lastErr;for(let att=0;att<2;att++){if(att>0)await new Promise(r=>setTimeout(r,800));try{const{stdout}=await Bd(hp,args,{windowsHide:!0,maxBuffer:4*1024*1024,timeout:18e4});return JSON.parse(String(stdout||"{}"))}catch(err){lastErr=err;const m0=String(err?.stderr||err?.message||err);if(m0.includes("NEXUS_PREMIUM_REQUIRED")||m0.includes("NEXUS_KEY_REQUIRED"))throw err}}throw lastErr};if(gbUrl){try{dl=await _wsRunDl(["ws-download","--url",gbUrl,"--title",title,"--variant",mod.variantName||"","--size",String(mod.fileSize||0),...mod.imageUrl?["--image-url",mod.imageUrl]:[],"--out-dir",dlDir],"GameBanana")}catch(err){const msg=String(err?.stderr||err?.message||err).trim();throw new Error("Tải mod GameBanana thất bại: "+msg)}if(!dl?.ok||!dl.filePath)throw new Error("Không nhận được tệp mod từ GameBanana.")}else{const nxKey=await _wsGetNexusKey(),nxUrl=mod.pageUrl||`https://www.nexusmods.com/silverpalace/mods/${nxId}?tab=files`;if(!nxKey)return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Chưa nhập Nexus API Key (Premium) — đang mở trang tải Nexus Mods."};try{dl=await _wsRunDl(["ws-download-nexus","--mod-id",String(nxId),"--api-key",nxKey,"--title",title,...mod.imageUrl?["--image-url",mod.imageUrl]:[],"--out-dir",dlDir],"Nexus")}catch(err){const msg=String(err?.stderr||err?.message||err).trim();if(msg.includes("NEXUS_PREMIUM_REQUIRED"))return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Tài khoản Nexus thường không hỗ trợ tải trực tiếp qua API — đang mở trang Nexus trên trình duyệt."};if(msg.includes("NEXUS_KEY_REQUIRED"))return{ok:!1,fallbackExternal:!0,externalUrl:nxUrl,modId:mod.id,message:"Chưa nhập Nexus API Key — đang mở trang Nexus Mods."};throw new Error("Tải mod Nexus thất bại: "+msg)}if(!dl?.ok||!dl.filePath)throw new Error("Không nhận được tệp mod từ Nexus Mods.")}let archivePath=dl.filePath;try{if(prevLive){const wanted=B.join(B.dirname(dl.filePath),prevLive.name+B.extname(dl.filePath));if(wanted.toLowerCase()!==dl.filePath.toLowerCase()){await w.rename(dl.filePath,wanted).then(()=>{archivePath=wanted}).catch(()=>{})}}const directExtra=/\\.(asi|lua|ini|dll)$/i.test(archivePath);let after=null,liveExtracted=null,pakErr=null,rawPakDir=null;if(!directExtra){if(gameRunning){try{liveExtracted=await _wsExtractPakToLib(st.game.dir,resDir,archivePath,prevLive)}catch(e2){pakErr=e2;liveExtracted=null}}else{try{let cyAction={action:"archive",source:archivePath,onExists:"replace",accept:!0},cySrc=archivePath;if(archivePath.toLowerCase().endsWith(".pak")){rawPakDir=await w.mkdtemp(B.join(Tt.tmpdir(),"sp-rawpak-"));const sub=B.join(rawPakDir,B.parse(archivePath).name);await w.mkdir(sub,{recursive:!0});await w.copyFile(archivePath,B.join(sub,B.basename(archivePath)));cyAction={action:"folder",source:sub,onExists:"replace",accept:!0};cySrc=sub}after=await tI(st.game.dir,resDir,cyAction,cySrc,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)}catch(e2){pakErr=e2;after=null}finally{rawPakDir&&await w.rm(rawPakDir,{recursive:!0,force:!0}).catch(()=>{})}}}if(!after&&!liveExtracted){let exRes;try{exRes=await _wsInstallExtraFromPath(st.game.dir,archivePath,title,autoEnable,mod.id)}catch(exErr){const pm=String(pakErr?.message?.en||pakErr?.message?.zh||pakErr?.message||pakErr||"");const isGenericNoPak=/没有找到 Mod 文件|Không tìm thấy tệp mod/i.test(pm);if(pakErr&&!isGenericNoPak)throw pakErr;throw exErr}const instMap=await _wsReadJson(_wsInstFile,{});instMap[String(mod.id)]={version:mod.version||"1.0",updatedAt:mod.updatedAt||"",modName:exRes.item.name,kind:"extra",extraId:exRes.item.id,extraType:exRes.item.type,gbFile:dl.gbFile||"",installedAt:new Date().toISOString()};await _wsWriteJson(_wsInstFile,instMap);t.core.deps?.log?.(N(`已安装高级 Mod（${exRes.item.type.toUpperCase()}）：${exRes.item.name}`,`Đã cài mod nâng cao (${exRes.item.type.toUpperCase()}): ${exRes.item.name}`));return{ok:!0,updated:exRes.updated,queued:!!exRes.queued,installedInGame:gameRunning,kind:"extra",extraType:exRes.item.type,enabled:exRes.item.enabled,queue:await _wsReadQueue(),modId:mod.id,modName:exRes.item.name,gbFile:dl.gbFile||"",conflicts:[],installed:await _wsLiveInstalled()}}let instName="",nowEnabled=!1,conflicts=[],conflictAssets=[],autoEnableErr="",queuedToggle=!1;if(liveExtracted){instName=liveExtracted.instName;if(dl.coverPath&&await R(dl.coverPath).catch(()=>!1)){const coverBuf=await w.readFile(dl.coverPath).catch(()=>null);if(coverBuf){const targetDir=prevLive?.folder?B.join(liveExtracted.lib,prevLive.folder,instName):B.join(liveExtracted.lib,instName);await w.writeFile(B.join(targetDir,"preview_SP.jpg"),coverBuf).catch(()=>{})}}if(autoEnable){await _wsEnqueue({kind:"toggle",modId:mod.id,modName:instName,enabled:!0});queuedToggle=!0}}else{const beforeNames=new Set((before.items||[]).map(x=>x.name.toLowerCase()));const stem=B.parse(archivePath).name;const added=(prevLive&&(after.items||[]).find(x=>x.name.toLowerCase()===prevLive.name.toLowerCase()))||(after.items||[]).find(x=>!beforeNames.has(x.name.toLowerCase()))||(after.items||[]).find(x=>x.name.toLowerCase()===stem.toLowerCase());instName=prevLive?.name||added?.name||stem;if(dl.coverPath&&await R(dl.coverPath).catch(()=>!1)&&added){await tI(st.game.dir,resDir,{action:"preview",name:instName,path:dl.coverPath},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>{})}nowEnabled=!!added?.enabled;if(autoEnable&&added&&!added.enabled&&!await Ie(t.core.deps?.processes??$i).catch(()=>!1)){try{const tog=await tI(st.game.dir,resDir,{action:"toggle",name:instName,enabled:!0},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);if(tog){nowEnabled=!0;const ac=await _wsAssetConflictsFor(tog.library,tog.items,instName).catch(()=>({others:[],sharedAssets:[]}));if(ac.others.length){conflicts=ac.others;conflictAssets=ac.sharedAssets}else{const cur=(tog.items||[]).find(x=>x.name===instName);if(cur?.folder&&!/^(utility|other|功能|其他)$/i.test(cur.folder)){conflicts=(tog.items||[]).filter(x=>x.enabled&&x.name!==instName&&x.folder===cur.folder).map(x=>x.name)}}}}catch(te2){autoEnableErr=String(te2?.message?.en||te2?.message||te2);t.core.deps?.log?.(N(`自动启用 Mod 失败（${instName}）：${autoEnableErr}`,`Auto bật mod «${instName}» thất bại: ${autoEnableErr}`))}}}const instMap=await _wsReadJson(_wsInstFile,{});instMap[String(mod.id)]={version:mod.version||"1.0",updatedAt:mod.updatedAt||"",modName:instName,gbFile:dl.gbFile||"",installedAt:new Date().toISOString()};await _wsWriteJson(_wsInstFile,instMap);t.core.deps?.log?.(U(prevLive?`已自动更新工坊 Mod：${instName}`:`已自动下载并安装工坊 Mod：${instName}`,liveExtracted?`Đã tải mod «${instName}» vào thư viện khi game đang chạy${queuedToggle?" (đã xếp hàng tự bật sau khi thoát game)":""}`:prevLive?`Đã cập nhật mod (giữ nguyên trạng thái bật/tắt): ${instName}`:`Đã tải & cài mod từ kho: ${instName}`));return{ok:!0,updated:!!prevLive,installedInGame:!!liveExtracted,queued:queuedToggle,enabled:nowEnabled,autoEnableErr,conflicts,conflictAssets,queue:await _wsReadQueue(),modId:mod.id,modName:instName,gbFile:dl.gbFile||"",installed:await _wsLiveInstalled()}}finally{await w.rm(archivePath,{force:!0}).catch(()=>{});archivePath!==dl.filePath&&await w.rm(dl.filePath,{force:!0}).catch(()=>{});dl.coverPath&&await w.rm(dl.coverPath,{force:!0}).catch(()=>{})}};const _wsFlushQueue=async(reason="manual")=>{if(_wsQueueApplying)return{applied:0,failed:0,remaining:await _wsReadQueue(),errors:[],installed:await _wsLiveInstalled()};const q=await _wsReadQueue();if(!q.length)return{applied:0,failed:0,remaining:[],errors:[],installed:await _wsLiveInstalled()};if(await Ie(t.core.deps?.processes??$i).catch(()=>!1))return{applied:0,failed:0,remaining:q,skippedRunning:!0,errors:[],installed:await _wsLiveInstalled()};const st=await t.core.status().catch(()=>null);if(!st?.game?.dir)return{applied:0,failed:0,remaining:q,errors:[],installed:await _wsLiveInstalled()};_wsQueueApplying=!0;const rem=[],errs=[];let applied=0;try{const resDir=_wsResDir();for(const op of q){try{if(op.kind==="toggle"){await tI(st.game.dir,resDir,{action:"toggle",name:op.modName,enabled:!!op.enabled},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);applied++}else if(op.kind==="delete"){await tI(st.game.dir,resDir,{action:"delete",name:op.modName},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);if(op.modId){const im=await _wsReadJson(_wsInstFile,{});delete im[String(op.modId)];await _wsWriteJson(_wsInstFile,im)}applied++}else if(op.kind==="priority"){const live=await tI(st.game.dir,resDir,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const target=(live.items||[]).find(x=>x.name===op.modName);if(target){const base=target.stem.replace(/(?:_\\d+)?_P$/i,""),newStem=`${base}_${op.priority}_P`;if(newStem!==target.stem){const wasOn=!!target.enabled;if(wasOn)await tI(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!1},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const modDir=B.join(live.library,target.folder||"",target.name);for(const ext of[".pak",".ucas",".utoc"]){const from=B.join(modDir,target.stem+ext),to=B.join(modDir,newStem+ext);if(await R(from).catch(()=>!1))await w.rename(from,to)}if(wasOn)await tI(st.game.dir,resDir,{action:"toggle",name:target.name,enabled:!0},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)}}applied++}else if(op.kind==="extra-toggle"){await _wsExtraSetEnabled(st.game.dir,op.extraId,!!op.enabled);applied++}else if(op.kind==="extra-delete"){await _wsExtraDelete(st.game.dir,op.extraId);applied++}else if(op.kind==="ws-update"){if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached")??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const m=_wsMergedItems.find(x=>x.id===op.modId);if(m){await _wsInstallOne(m,!!op.autoEnable);applied++}}}catch(err){const msg=String(err?.message?.en||err?.message||err);errs.push(`${op.modName||op.modId||op.extraId}: ${msg}`);rem.push(op)}}await _wsWriteQueue(rem);const installed=await _wsLiveInstalled();const summary={reason,applied,failed:errs.length,remaining:rem,errors:errs,installed};if(applied>0||errs.length>0){t.core.deps?.log?.(N(`已自动应用排队 Mod 变更：成功 ${applied}，失败 ${errs.length}`,`Đã tự động áp dụng hàng đợi mod (${reason}): thành công ${applied}${errs.length?`, lỗi ${errs.length}`:""}.`));try{A()?.webContents?.send("silver:mod-queue-applied",summary)}catch{}}return summary}finally{_wsQueueApplying=!1}};const _wsApplyAndRestart=async(useFast=!0)=>{if(_wsQueueRestarting)throw new Error("Đang thực hiện áp dụng & khởi động lại game…");_wsQueueRestarting=!0;try{const psFn=t.core.deps?.processes??$i,waitExit=async ms=>{const until=Date.now()+ms;while(Date.now()<until){void 0;if(!await Ie(psFn).catch(()=>!0))return!0;await new Promise(q=>setTimeout(q,250))}return!await Ie(psFn).catch(()=>!0)};if(await Ie(psFn).catch(()=>!1)){for(const exe of DE){await Bd("taskkill.exe",["/IM",exe],{windowsHide:!0,timeout:5e3}).catch(()=>{})}let exited=await waitExit(3500);if(!exited){for(const exe of DE){await Bd("taskkill.exe",["/F","/IM",exe,"/T"],{windowsHide:!0,timeout:6e3}).catch(()=>{})}exited=await waitExit(5000)}if(!exited)throw new Error("Không thể đóng game Silver Palace tự động — hãy đóng game thủ công rồi thử lại.")}const psAfter=await psFn().catch(()=>new Set);for(const exe of[...psAfter].filter(q=>(DE.includes(q.toLowerCase())||/silverpalace/i.test(q)))){await Bd("taskkill.exe",["/F","/IM",exe,"/T"],{windowsHide:!0,timeout:6e3}).catch(()=>{})}await new Promise(q=>setTimeout(q,400));const summary=await _wsFlushQueue("apply-restart");let relaunched=!1,fastLaunch=!1,launchErr="";try{const hp=t.core._helperExe?.(),canFast=useFast&&!!hp&&await R(hp).catch(()=>!1);if(!canFast)await _wsLaunchEnabledTools().catch(()=>{});const lr=canFast?await t.core.fastLaunch():await t.core.launch();relaunched=!0,fastLaunch=!!lr?.fastLaunch}catch(le){launchErr=String(le?.message?.en||le?.message||le)}t.core.deps?.log?.(N(`已执行一键应用并重启游戏：应用 ${summary.applied} 项${launchErr?`，启动提示：${launchErr}`:""}`,`Đã áp dụng ${summary.applied} thay đổi mod${relaunched?(fastLaunch?" và khởi động lại siêu nhanh (Rust FastLaunch)":" và mở lại Silver Palace"):launchErr?` (chưa mở lại được game: ${launchErr})`:""}.`));return{...summary,relaunched,fastLaunch,launchErr}}finally{_wsQueueRestarting=!1}};n("silver:mod-queue-get",async()=>({items:await _wsReadQueue(),applying:_wsQueueApplying||_wsQueueRestarting,gameRunning:await Ie(t.core.deps?.processes??$i).catch(()=>!1)})),n("silver:mod-queue-remove",async o=>{const req=g.z.object({id:g.z.string().optional(),clearAll:g.z.boolean().optional()}).parse(o??{});const q=req.clearAll?[]:(await _wsReadQueue()).filter(x=>x.id!==req.id);await _wsWriteQueue(q);return{items:q,applying:_wsQueueApplying||_wsQueueRestarting,gameRunning:await Ie(t.core.deps?.processes??$i).catch(()=>!1)}}),n("silver:mod-queue-flush",async()=>_wsFlushQueue("manual")),n("silver:mod-queue-apply-restart",async o=>{const req=g.z.object({useFast:g.z.boolean().optional()}).parse(o??{});return _wsApplyAndRestart(req.useFast!==!1)}),n("silver:mod-conflicts",async()=>{const st=await t.core.status().catch(()=>null);if(!st?.game?.dir)return{groups:[],scannedCount:0,elapsedMs:0};const live=await tI(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);return _wsComputeConflicts(live.library,live.items)}),_wsReadQueue().then(q=>{q.length&&_wsEnsureQueueWatcher()}).catch(()=>{});n("silver:workshop-install",async o=>{const req=g.z.object({modId:g.z.number().int().positive(),autoEnable:g.z.boolean().optional()}).parse(o);if(!_wsMergedItems.length){const[snap,extra]=await Promise.all([s.snapshot??s.load("cached")??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null)]);await _wsMergeAndOverlay(snap,extra)}const mod=_wsMergedItems.find(x=>x.id===req.modId);if(!mod)throw new Error("Không tìm thấy mod trong kho. Hãy làm mới danh sách.");return _wsInstallOne(mod,!!req.autoEnable)}),n("silver:workshop-toggle",async o=>{const req=g.z.object({modId:g.z.number().int().positive(),enabled:g.z.boolean()}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const liveInst=await _wsLiveInstalled(),rec=liveInst[String(req.modId)];if(!rec)throw new Error("Mod chưa được cài trong thư viện.");if(await Ie(t.core.deps?.processes??$i).catch(()=>!1)){const queue=await _wsEnqueue(rec.kind==="extra"&&rec.extraId?{kind:"extra-toggle",modId:req.modId,extraId:rec.extraId,modName:rec.modName,enabled:req.enabled}:{kind:"toggle",modId:req.modId,modName:rec.modName,enabled:req.enabled});return{ok:!0,queued:!0,enabled:req.enabled,modName:rec.modName,conflicts:[],queue,installed:liveInst}}if(rec.kind==="extra"&&rec.extraId){await _wsExtraSetEnabled(st.game.dir,rec.extraId,req.enabled);return{ok:!0,queued:!1,enabled:req.enabled,modName:rec.modName,conflicts:[],queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}const after=await tI(st.game.dir,_wsResDir(),{action:"toggle",name:rec.modName,enabled:req.enabled},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);let conflicts=[],conflictAssets=[];if(req.enabled){const ac=await _wsAssetConflictsFor(after.library,after.items,rec.modName).catch(()=>({others:[],sharedAssets:[]}));if(ac.others.length){conflicts=ac.others;conflictAssets=ac.sharedAssets}else{const cur=(after.items||[]).find(x=>x.name===rec.modName);if(cur?.folder&&!/^(utility|other|功能|其他)$/i.test(cur.folder)){conflicts=(after.items||[]).filter(x=>x.enabled&&x.name!==rec.modName&&x.folder===cur.folder).map(x=>x.name)}}}return{ok:!0,queued:!1,enabled:req.enabled,modName:rec.modName,conflicts,conflictAssets,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}),n("silver:workshop-uninstall",async o=>{const req=g.z.object({modId:g.z.number().int().positive()}).parse(o);const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");const liveInst=await _wsLiveInstalled(),rec=liveInst[String(req.modId)];if(!rec)throw new Error("Mod không còn trong thư viện.");if(await Ie(t.core.deps?.processes??$i).catch(()=>!1)){const queue=await _wsEnqueue(rec.kind==="extra"&&rec.extraId?{kind:"extra-delete",modId:req.modId,extraId:rec.extraId,modName:rec.modName}:{kind:"delete",modId:req.modId,modName:rec.modName});return{ok:!0,queued:!0,modName:rec.modName,queue,installed:liveInst}}if(rec.kind==="extra"&&rec.extraId){await _wsExtraDelete(st.game.dir,rec.extraId);return{ok:!0,queued:!1,modName:rec.modName,queue:await _wsReadQueue(),installed:await _wsLiveInstalled()}}await tI(st.game.dir,_wsResDir(),{action:"delete",name:rec.modName},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);const im=await _wsReadJson(_wsInstFile,{}),delName=String(rec.modName||"").toLowerCase();for(const[k2,v2]of Object.entries(im)){if(k2===String(req.modId)||(delName&&String(v2?.modName||"").toLowerCase()===delName))delete im[k2]}await _wsWriteJson(_wsInstFile,im);const qCur=await _wsReadQueue(),qNext=qCur.filter(x=>x.modId!==req.modId&&(!delName||String(x.modName||"").toLowerCase()!==delName));qNext.length!==qCur.length&&await _wsWriteQueue(qNext);return{ok:!0,queued:!1,modName:rec.modName,queue:qNext,installed:await _wsLiveInstalled()}}),n("silver:workshop-auto-download",async o=>{const req=g.z.object({mode:g.z.enum(["installed-updates","notice","updates","all"]).default("updates"),limit:g.z.number().int().min(1).max(60).optional()}).parse(o??{});const[snap,extra]=await Promise.all([s.snapshot??s.load("sync").catch(()=>null),_wsReadJson(_wsExtraFile,null).then(c=>c??_wsFetchExtra(!1))]);const merged=await _wsMergeAndOverlay(snap,extra);const items=merged?.items||[];const instMap=await _wsLiveInstalled();if(!items.length)return{ok:!0,mode:req.mode,skippedRunning:!1,downloaded:0,skipped:0,failed:0,total:0,installed:instMap};if(req.mode==="installed-updates"&&await Ie(t.core.deps?.processes??$i).catch(()=>!1))return{ok:!0,mode:req.mode,skippedRunning:!0,downloaded:0,skipped:0,failed:0,total:0,installed:instMap};const hasNxKey=!!(await _wsGetNexusKey());const isOutdated=(m,rec)=>!!rec&&(rec.version!==(m.version||"1.0")||(!!m.updatedAt&&rec.updatedAt!==m.updatedAt));const canDl=m=>!!_wsGbUrl(m)||(hasNxKey&&!!m.nexusModId);const needs=m=>{if(m.dupOfModulus)return!1;if(!canDl(m))return!1;const rec=instMap[String(m.id)];return!rec||isOutdated(m,rec)};let cands=[];if(req.mode==="installed-updates"){cands=items.filter(m=>canDl(m)&&isOutdated(m,instMap[String(m.id)]))}else if(req.mode==="notice"){const ids=new Set([...(snap?.notice?.added||[]).map(x=>x.id),...(snap?.notice?.updated||[]).map(x=>x.id)]);cands=items.filter(m=>ids.has(m.id)&&needs(m))}else if(req.mode==="updates"){const ids=new Set([...(snap?.notice?.added||[]).map(x=>x.id),...(snap?.notice?.updated||[]).map(x=>x.id)]);cands=items.filter(m=>ids.has(m.id)&&needs(m));if(!cands.length){const lim=req.limit??5;cands=items.filter(needs).sort((x,y)=>(y.updatedAt||"").localeCompare(x.updatedAt||"")||y.id-x.id).slice(0,lim)}}else{cands=items.filter(needs)}let downloaded=0,skipped=0,failed=0,errors=[],lastInst=instMap;for(const mod of cands){try{const r=await _wsInstallOne(mod,!1);r.ok?(downloaded++,lastInst=r.installed):skipped++}catch(err){failed++;const em=String(err?.message||err).trim().slice(0,140);errors.push({id:mod.id,name:mod.nameEn||mod.name||`#${mod.id}`,message:em});t.core.deps?.log?.(N(`自动下载/更新 Mod 失败（${mod.id}）：${em}`,`Tải/cập nhật mod #${mod.id} thất bại: ${em}`))}}return{ok:!0,mode:req.mode,skippedRunning:!1,downloaded,skipped,failed,errors,total:cands.length,installed:lastInst}});const _bkRoot=B.resolve(m.app.getPath("userData"),"snapshots"),_bkIdOk=id=>/^backup-[0-9A-Za-z_-]{6,48}$/.test(String(id||"")),_bkTargets=gameDir=>{const ud=m.app.getPath("userData"),w64=gameDir?UA(gameDir).binDir:"";return[...gameDir?[{key:"engine",path:B.join(gameDir,"SilverPalace","Saved","Config","WindowsClient","Engine.ini"),rel:"game/Engine.ini"},{key:"gus",path:B.join(gameDir,"SilverPalace","Saved","Config","WindowsClient","GameUserSettings.ini"),rel:"game/GameUserSettings.ini"},{key:"reshade",path:B.join(w64,"ReShade.ini"),rel:"win64/ReShade.ini"},{key:"mfg",path:B.join(w64,"MFGAdaUnlock.ini"),rel:"win64/MFGAdaUnlock.ini"},{key:"freecam",path:B.join(w64,"ue4ss","Mods","FreeCamDither","freecam.ini"),rel:"win64/freecam.ini"},{key:"keys",path:B.join(w64,"ue4ss","Mods","AutoReload","keys.txt"),rel:"win64/keys.txt"}]:[],{key:"ws_inst",path:_wsInstFile,rel:"userdata/silver-workshop-installed.json"},{key:"ws_extra",path:_wsExtraModsFile,rel:"userdata/silver-extra-mods.json"},{key:"ws_queue",path:_wsQueueFile,rel:"userdata/silver-mod-queue.json"}]},_bkSha=buf=>cA.createHash("sha256").update(buf).digest("hex"),_bkMakeId=async()=>{const d=new Date(),p2=n=>String(n).padStart(2,"0"),base=`backup-${d.getFullYear()}${p2(d.getMonth()+1)}${p2(d.getDate())}-${p2(d.getHours())}${p2(d.getMinutes())}${p2(d.getSeconds())}`;let id=base,k=1;while(await gA(B.join(_bkRoot,id)).catch(()=>!1)){k++;id=`${base}-${k}`}return id},_bkCreate=async(gameDir,label="")=>{const id=await _bkMakeId(),dir=B.join(_bkRoot,id);await w.mkdir(dir,{recursive:!0});const files=[];let totalBytes=0;for(const tg of _bkTargets(gameDir)){if(!await R(tg.path).catch(()=>!1))continue;const buf=await w.readFile(tg.path),dst=B.join(dir,...tg.rel.split("/"));await w.mkdir(B.dirname(dst),{recursive:!0}),await w.writeFile(dst,buf);files.push({key:tg.key,rel:tg.rel,size:buf.length,sha256:_bkSha(buf)});totalBytes+=buf.length}let enabledMods=[];if(gameDir){const lst=await tI(gameDir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>({items:[]}));enabledMods=(lst.items||[]).filter(x=>x.enabled).map(x=>x.name)}const manifest={id,label:String(label||"").trim().slice(0,80)||"Bản sao lưu nhanh",createdAt:new Date().toISOString(),gameDir:gameDir||"",fileCount:files.length,totalBytes,enabledModCount:enabledMods.length,enabledMods,files};await _wsWriteJson(B.join(dir,"manifest.json"),manifest);return manifest},_bkList=async()=>{if(!await gA(_bkRoot).catch(()=>!1))return[];const ents=await w.readdir(_bkRoot,{withFileTypes:!0}).catch(()=>[]),out=[];for(const ent of ents){if(!ent.isDirectory()||!_bkIdOk(ent.name))continue;const mf=await _wsReadJson(B.join(_bkRoot,ent.name,"manifest.json"),null);if(mf&&mf.id)out.push(mf)}return out.sort((x,y)=>String(y.createdAt||"").localeCompare(String(x.createdAt||"")))};n("silver:backup-list",async()=>({ok:!0,dir:_bkRoot,items:await _bkList()})),n("silver:backup-create",async o=>{const req=g.z.object({label:g.z.string().max(80).optional()}).parse(o??{}),st=await t.core.status(),mf=await _bkCreate(st?.game?.dir||"",req.label||"");return{ok:!0,created:mf,dir:_bkRoot,items:await _bkList()}}),n("silver:backup-restore",async o=>{const req=g.z.object({id:g.z.string().min(1)}).parse(o);if(!_bkIdOk(req.id))throw new Error("Mã bản sao lưu không hợp lệ.");const st=await t.core.status();if(!st.game)throw new Error("Hãy chọn thư mục game Silver Palace trước.");if(await Ie(t.core.deps?.processes??$i).catch(()=>!1))throw new Error("Hãy thoát hẳn Silver Palace trước khi khôi phục cấu hình.");const dir=B.join(_bkRoot,req.id),mf=await _wsReadJson(B.join(dir,"manifest.json"),null);if(!mf||!Array.isArray(mf.files))throw new Error("Không đọc được manifest bản sao lưu.");const verified=[];for(const f of mf.files){const fp=B.join(dir,...String(f.rel||"").split("/"));if(!await R(fp).catch(()=>!1))throw new Error("Thiếu tệp trong bản sao lưu: "+f.rel);const buf=await w.readFile(fp);if(f.sha256&&_bkSha(buf)!==f.sha256)throw new Error("Tệp sao lưu bị hỏng (sai SHA-256): "+f.rel);verified.push({meta:f,buf})}const safety=await _bkCreate(st.game.dir,"Tự sao lưu trước khi khôi phục"),byKey=new Map(_bkTargets(st.game.dir).map(x=>[x.key,x.path]));let restoredFiles=0;for(const v of verified){const dst=byKey.get(v.meta.key);if(!dst)continue;await w.mkdir(B.dirname(dst),{recursive:!0}),await w.writeFile(dst,v.buf);restoredFiles++}let toggledOn=0,toggledOff=0,missingMods=[];if(Array.isArray(mf.enabledMods)){const want=new Set(mf.enabledMods.map(x=>String(x).toLowerCase())),lst=await tI(st.game.dir,_wsResDir(),{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a),have=new Set((lst.items||[]).map(x=>x.name.toLowerCase()));for(const it of(lst.items||[])){const shouldOn=want.has(it.name.toLowerCase());if(!!it.enabled!==shouldOn){await tI(st.game.dir,_wsResDir(),{action:"toggle",name:it.name,enabled:shouldOn},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a).catch(()=>{});shouldOn?toggledOn++:toggledOff++}}for(const nm of mf.enabledMods){if(!have.has(String(nm).toLowerCase()))missingMods.push(nm)}}return{ok:!0,id:req.id,restoredFiles,safetyId:safety.id,toggledOn,toggledOff,missingMods,items:await _bkList()}}),n("silver:backup-delete",async o=>{const req=g.z.object({id:g.z.string().min(1)}).parse(o);if(!_bkIdOk(req.id))throw new Error("Mã bản sao lưu không hợp lệ.");await w.rm(B.join(_bkRoot,req.id),{recursive:!0,force:!0});return{ok:!0,items:await _bkList()}}),n("silver:backup-open-dir",async()=>{await w.mkdir(_bkRoot,{recursive:!0});await m.shell.openPath(_bkRoot);return{ok:!0,dir:_bkRoot}});'
# Auto-detect the real 7z finder and extractor function names in m6 (around "archiver")
_m7 = re.search(r'async function ([A-Za-z0-9_$]+)\([^)]*\)\{[^}]*7z', cjs)
if _m7:
    ws_block = ws_block.replace('__FIND7Z__', _m7.group(1))
else:
    ws_block = ws_block.replace('await __FIND7Z__(B.join(_wsResDir(),"archiver"))', 'B.join(_wsResDir(),"archiver","7z.exe")')

# Replace `TE(` with actual archive extractor if different in 1.7.6
_mex = re.search(r'async function ([A-Za-z0-9_$]+)\(([a-zA-Z_$]+),([a-zA-Z_$]+),([a-zA-Z_$]+)\)\{[^}]*7z', cjs)
cjs = cjs[:i_wss] + ws_block + cjs[i_wse:]

# 1i. Native UE5 SpLocalContent support for pure .pak mods (MoreLikeAAA, Anti-Dither, Lua script PAKs)
#     AND update FM() pre-launch check so pure .pak mods enabled in SpLocalContent are never flagged as missing!
sp_helpers_anchor = 'let h=E?Q:d,S=!1,u;'
sp_helpers_inject = (
    'const _spLocalRoot=B.join(c,"Mods","SpLocalContent"),'
    '_spLocalPaks=B.join(_spLocalRoot,"Content","Paks","WindowsClient"),'
    '_spLocalPlugin=B.join(_spLocalRoot,"SpLocalContent.uplugin"),'
    '_spIsPurePak=fs=>Array.isArray(fs)&&fs.length===1&&/\\.pak$/i.test(fs[0]),'
    '_spEnsurePlugin=async()=>{await w.mkdir(_spLocalPaks,{recursive:!0});await R(_spLocalPlugin).catch(()=>!1)||await w.writeFile(_spLocalPlugin,\'{"FileVersion":3,"Version":1,"VersionName":"1.0","FriendlyName":"SpLocalContent","Category":"Mod","CanContainContent":true,"EnabledByDefault":true}\',"utf8")},'
    '_spPureMatch=async src=>{const dst=B.join(_spLocalPaks,B.basename(src));try{const[a2,b2]=await Promise.all([w.stat(src),w.stat(dst)]);return a2.isFile()&&b2.isFile()&&a2.size===b2.size&&(a2.ino===b2.ino&&a2.dev===b2.dev||await tA(src)===await tA(dst))}catch{return!1}};'
)
if '_spLocalRoot=B.join(c,"Mods","SpLocalContent")' not in cjs:
    assert cjs.count(sp_helpers_anchor) == 1, "tI helpers anchor not found"
    cjs = cjs.replace(sp_helpers_anchor, sp_helpers_anchor + sp_helpers_inject, 1)

# Update FM() pre-launch check: skip/satisfy pure .pak mods already present in Mods/SpLocalContent/Content/Paks/WindowsClient
fm_old = 'if(!o?.items.has(C)&&!G.some(V=>L.has(V)))continue;'
fm_new = 'const _spP=u.length===1&&/\\.pak$/i.test(u[0])?B.join(B.dirname(B.dirname(B.dirname(e))),"Mods","SpLocalContent","Content","Paks","WindowsClient",B.basename(u[0])):"";if(!o?.items.has(C)&&!G.some(V=>L.has(V))&&!(_spP&&await R(_spP).catch(()=>!1)))continue;if(_spP&&await R(_spP).catch(()=>!1)){o?.items.add(C),E.add(f.toLowerCase());continue}'
if '_spP=u.length===1' not in cjs:
    assert cjs.count(fm_old) == 1, "FM() SpLocalContent anchor not found"
    cjs = cjs.replace(fm_old, fm_new, 1)

# Update tI() enabled check
cy_en_old = 'const wA=await y(h,Z,j),fA=await gA(wA)&&vi(await We(wA))||!E&&!M&&!Z&&await yi(X,await J(Q,j)),'
cy_en_new = 'const wA=await y(h,Z,j),fA=(_spIsPurePak(X)?await _spPureMatch(X[0]):!1)||await gA(wA)&&vi(await We(wA))||!E&&!M&&!Z&&await yi(X,await J(Q,j)),'
if cy_en_new not in cjs:
    assert cjs.count(cy_en_old) == 1, "tI enabled check anchor not found"
    cjs = cjs.replace(cy_en_old, cy_en_new, 1)

# Update tI() enable write (pure .pak -> SpLocalContent)
cy_ew_old = 'await w.mkdir(B.parse(Z).dir,{recursive:!0});const X=await w.mkdtemp(B.join(t,".sp-enable-"));try{for(const wA of j){const fA=await J(X,B.basename(wA));await w.link(wA,fA).catch(()=>w.copyFile(wA,fA,QA.constants.COPYFILE_EXCL))}await w.rename(X,Z)}finally{await w.rm(X,{recursive:!0,force:!0})}'
cy_ew_new = 'if(_spIsPurePak(j)){if(await AA(Z)&&await yi(j,Z,!0))await w.rm(Z,{recursive:!0,force:!0}).catch(()=>{});await _spEnsurePlugin();const dst=B.join(_spLocalPaks,B.basename(j[0]));if(await AA(dst)&&!await _spPureMatch(j[0]))await w.rm(dst,{force:!0}).catch(()=>{});if(!await R(dst).catch(()=>!1))await w.link(j[0],dst).catch(()=>w.copyFile(j[0],dst));return}await w.mkdir(B.parse(Z).dir,{recursive:!0});const X=await w.mkdtemp(B.join(t,".sp-enable-"));try{for(const wA of j){const fA=await J(X,B.basename(wA));await w.link(wA,fA).catch(()=>w.copyFile(wA,fA,QA.constants.COPYFILE_EXCL))}await w.rename(X,Z)}finally{await w.rm(X,{recursive:!0,force:!0})}'
if '_spIsPurePak(j)' not in cjs:
    assert cjs.count(cy_ew_old) == 1, "tI enable write anchor not found"
    cjs = cjs.replace(cy_ew_old, cy_ew_new, 1)

# Update tI() disable/delete (also remove copy from SpLocalContent)
cy_dis_old = 'const wA=await AA(j);if(wA&&!await yi(X,j,!_)&&!(_&&await yi(X,j,!1,!0)))throw new Error("游戏副本已变化，取消移除。");if(wA&&E&&!_&&!he(B.parse(X[0]).name)){const fA=await J(j,B.basename(X.find(mA=>/\\.pak$/i.test(mA))));if(await AA(fA+".disabled"))throw new Error("同名停用文件已存在，已停止操作。");await w.rename(fA,fA+".disabled");return}if(S)throw new Error("启动脚本或部署状态已变化，请退出游戏再操作。");if(_){if(!o)throw new Error("系统回收站不可用，已取消删除。");try{await o(Z)}catch{throw new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")}}if(wA)try{await w.rm(j,{recursive:!0})}catch(fA){throw _?new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。"):fA}'
cy_dis_new = 'const wA=await AA(j),spDst=_spIsPurePak(X)?B.join(_spLocalPaks,B.basename(X[0])):"",spOn=!!(spDst&&await R(spDst).catch(()=>!1));if(wA&&!await yi(X,j,!_)&&!(_&&await yi(X,j,!1,!0)))throw new Error("游戏副本已变化，取消移除。");if(wA&&E&&!_&&!he(B.parse(X[0]).name)){const fA=await J(j,B.basename(X.find(mA=>/\\.pak$/i.test(mA))));if(await AA(fA+".disabled"))throw new Error("同名停用文件已存在，已停止操作。");await w.rename(fA,fA+".disabled");if(spOn)await w.rm(spDst,{force:!0}).catch(()=>{});return}if(S&&!spOn)throw new Error("启动脚本或部署状态已变化，请退出游戏再操作。");if(_){if(!o)throw new Error("系统回收站不可用，已取消删除。");try{await o(Z)}catch{throw new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")}}if(wA)try{await w.rm(j,{recursive:!0})}catch(fA){throw _?new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。"):fA}if(spOn)try{await w.rm(spDst,{force:!0})}catch(fA){throw _?new Error("Đã chuyển bản gốc vào Thùng rác, nhưng không thể dọn bản sao trong SpLocalContent."):fA}'
if '_spLocalPaks,B.basename(X[0])' not in cjs:
    assert cjs.count(cy_dis_old) == 1, "tI disable anchor not found"
    cjs = cjs.replace(cy_dis_old, cy_dis_new, 1)

# Update tI() preset off check
cy_po_old = 'for(const Z of $.off){const j=await We(await y(C,Z.folder??"",Z.name));if(!await yi(j,await y(h,Z.folder??"",Z.name),!0))throw new Error("游戏副本已变化："+Z.name)}'
cy_po_new = 'for(const Z of $.off){const j=await We(await y(C,Z.folder??"",Z.name));if(!await yi(j,await y(h,Z.folder??"",Z.name),!0)&&!(_spIsPurePak(j)&&await _spPureMatch(j[0])))throw new Error("游戏副本已变化："+Z.name)}'
if cy_po_new not in cjs and '_spPureMatch(j[0])))throw new Error("Bản sao trong game đã thay đổi' not in cjs:
    assert cjs.count(cy_po_old) == 1, "tI preset off anchor not found"
    cjs = cjs.replace(cy_po_old, cy_po_new, 1)

# 1j. Flush pending in-game mod queue right before launch / fastLaunch (preserving 1.7.6 modWarning argument!)
_l_launch_old = 'n(IA.launch,r=>t.core.launch(ed.optional().parse(r))),'
_l_launch_new = 'n(IA.launch,async r=>{await _wsFlushQueue("pre-launch").catch(()=>{});await _wsLaunchEnabledTools().catch(()=>{});if(t.core.game?.layout?.binDir)await t.core._consolidateInGameOverlays(t.core.game.layout.binDir).catch(()=>{});return t.core.launch(ed.optional().parse(r))}),'
if _l_launch_new not in cjs:
    assert cjs.count(_l_launch_old) == 1, "IA.launch flush anchor not found"
    cjs = cjs.replace(_l_launch_old, _l_launch_new, 1)

_l_fast_old = 'n(IA.fastLaunch,r=>t.core.fastLaunch(ed.optional().parse(r))),'
_l_fast_new = 'n(IA.fastLaunch,async r=>{await _wsFlushQueue("pre-launch").catch(()=>{});return t.core.fastLaunch(ed.optional().parse(r))}),'
if _l_fast_new not in cjs:
    assert cjs.count(_l_fast_old) == 1, "IA.fastLaunch flush anchor not found"
    cjs = cjs.replace(_l_fast_old, _l_fast_new, 1)

# 1k. Queue toggle / delete / archive cleanly inside IA.mods when Silver Palace is running AND HotReload is NOT active!
#     (When HotReload IS active, upstream 1.7.6 handles live in-game toggles natively!)
jm_old = 'u=await jh(h,S,l.running,()=>tI(h,d,S,Q,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a));'
jm_new = (
    'u=await jh(h,S,l.running,async()=>{'
    'if(!M&&l.running){'
    'const _hr=await Ye(h).catch(()=>!1);'
    'if(!_hr&&(S.action==="toggle"||S.action==="delete")){'
    'const live=await tI(h,d,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);'
    'const queue=await _wsEnqueue(S.action==="toggle"?{kind:"toggle",modName:S.name,enabled:!!S.enabled}:{kind:"delete",modName:S.name});'
    'return{...live,queued:!0,queue}}'
    'if(!_hr&&S.action==="archive"&&Q){'
    'await _wsExtractPakToLib(h,d,Q,null,S.folder||"");'
    'const live=await tI(h,d,{action:"list"},void 0,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a);'
    'return{...live,installedInGame:!0,queue:await _wsReadQueue()}}}'
    'return tI(h,d,S,Q,void 0,f=>m.shell.openPath(f),_S,f=>m.shell.trashItem(f),a)});'
)
if jm_new not in cjs:
    assert cjs.count(jm_old) == 1, "IA.mods in-game queue anchor not found"
    cjs = cjs.replace(jm_old, jm_new, 1)

# 1l. Deploy & track clean-room Rust sp_pak_mount.asi inside Everlight\Modules\ ONLY when HotReload is OFF (!e),
#     so 1.7.6 Everlight <-> ModLoader HotReload chain transitions remain 100% atomic and conflict-free!
#     (Verified via EverlightEngineLib-x64.log: HotReloadEngineLib-x64.asi natively mounts & live-unmounts AuroraMods.)
ka_old = 'return[["dbghelp.dll",B.join(t,"dbghelp.dll")],["dbghelp.dll",B.join(A,"dbghelp.dll")],["Everlight/Everlight.asi",i("Everlight/Everlight.asi")],["Everlight/Configuration/Everlight.cfg",i("Everlight/Configuration/Everlight.cfg")],[Ge,i(Ge)]]}'
ka_new = 'return[["dbghelp.dll",B.join(t,"dbghelp.dll")],["dbghelp.dll",B.join(A,"dbghelp.dll")],["Everlight/Everlight.asi",i("Everlight/Everlight.asi")],["Everlight/Configuration/Everlight.cfg",i("Everlight/Configuration/Everlight.cfg")],[Ge,i(Ge)],...!e?[["Everlight/Modules/sp_pak_mount.asi",i("Everlight/Modules/sp_pak_mount.asi")]]:[]]}'
if ka_new not in cjs:
    assert cjs.count(ka_old) == 1, "ka() anchor not found"
    cjs = cjs.replace(ka_old, ka_new, 1)

# 1l-hk. Zero-conflict hotkey defaults & auto-migration (audited against Silver Palace F1-F6 + Alt+WASD & 90 Workshop mods):
#   - Silver Palace binds F1..F6 (F6 = Photo Mode!), and 11 Workshop wardrobe mods use F7 (incl. Bentham-Braless #10936).
#   - AutoReload live toggle: F12 (F7/F6 -> F12 via keys.txt without modifying AutoReload main.lua's hash). Reload: F10.
#   - DLSS 5 NR toggle: End (VK 35, migrated from F6 / VK 117 and Insert / VK 45 so Photo Mode & Insert stay free).
#   - Mod Overlay: Alt+O (VK 79, migrated from Alt+W so Alt+walk never accidentally triggers overlay).
#   - FreeCamDither: F9 toggle / F8 anti-dither (auto-migrated from legacy 1.7.5 F10) / F11 lock.
ee_old = 'eE={toggle:"F7",reload:"F10"}'
ee_prev = 'eE={toggle:"F6",reload:"F10"}'
ee_new = 'eE={toggle:"F12",reload:"F10"}'
if ee_new not in cjs:
    if ee_prev in cjs:
        cjs = cjs.replace(ee_prev, ee_new, 1)
    else:
        assert cjs.count(ee_old) == 1, "eE default live keys anchor not found"
        cjs = cjs.replace(ee_old, ee_new, 1)

te_old = 'const tE="87,0,0,1";'
te_new = 'const tE="79,0,0,1";'
if te_new not in cjs:
    assert cjs.count(te_old) == 1, "tE default overlay key anchor not found"
    cjs = cjs.replace(te_old, te_new, 1)

nrk_old = 'nrToggleKey:"117,0,0,0"'
nrk_prev = 'nrToggleKey:"45,0,0,0"'
nrk_new = 'nrToggleKey:"35,0,0,0"'
if nrk_new not in cjs:
    if nrk_prev in cjs:
        cjs = cjs.replace(nrk_prev, nrk_new, 1)
    else:
        assert cjs.count(nrk_old) == 1, "Le.nrToggleKey default anchor not found"
        cjs = cjs.replace(nrk_old, nrk_new, 1)

kg_keys_old = 'if(i){const M=ji.parse(i);await w.writeFile(B.join(l,ia),$I(M),{flag:"wx"})}'
kg_keys_new = '{const M=ji.parse(i??eE);await w.writeFile(B.join(l,ia),$I(M),{flag:"wx"})}'
if kg_keys_new not in cjs:
    assert cjs.count(kg_keys_old) == 1, "kg() keys.txt anchor not found"
    cjs = cjs.replace(kg_keys_old, kg_keys_new, 1)

sync_fn_anchor = 'function ka(t,A,e=!1){'
sync_fn_def = (
    'async function _spSyncLiveHotkeys(t,i){'
    'try{'
    'const rs=B.join(i,"ReShade.ini");'
    'if(await R(rs)){'
    'const rraw=await w.readFile(rs,"utf8").catch(()=>"");'
    'if(/^\\s*NRToggleKey\\s*=\\s*(?:117|45)\\s*$/im.test(rraw))await MA(rs,ie(rraw,"RenoDX.DLSS5",{NRToggleKey:"35"}))'
    '}'
    'if(!await ve(i)||await Ai(i)!=="enabled")return;'
    'const kp=await J(i,fe+"/"+ia);'
    'if(!await AA(kp))await OM(i,eE);'
    'else{'
    'const kcur=await ta(i).catch(()=>null);'
    'if(kcur&&(kcur.toggle==="F7"||kcur.toggle==="F6")&&kcur.reload==="F10")await OM(i,{...kcur,toggle:"F12"})'
    '}'
    'const lk=await ta(i).catch(()=>eE),fc=B.join(i,"ue4ss","Mods",ye,"freecam.ini");'
    'if(await R(fc)){'
    'const raw=await w.readFile(fc,"utf8").catch(()=>"");'
    'if(raw){'
    'const cfg=$o(raw),patch={};'
    'if(cfg.key_dither===lk.reload||cfg.key_dither===lk.toggle){'
    'const used=new Set([lk.toggle,lk.reload,cfg.key_toggle,cfg.key_lock]);'
    'const next=["F8","F12","F11","F9"].find(k=>!used.has(k));'
    'if(next)patch.key_dither=next'
    '}'
    'if(cfg.key_toggle===lk.reload||cfg.key_toggle===lk.toggle){'
    'const used=new Set([lk.toggle,lk.reload,patch.key_dither??cfg.key_dither,cfg.key_lock]);'
    'const next=["F9","F11","F8","F12"].find(k=>!used.has(k));'
    'if(next)patch.key_toggle=next'
    '}'
    'if(Object.keys(patch).length)await MA(fc,QM(raw,patch))'
    '}}'
    '}catch{}}'
)
if 'async function _spSyncLiveHotkeys(' in cjs:
    _ss = cjs.index('async function _spSyncLiveHotkeys(')
    _se = cjs.index(sync_fn_anchor, _ss)
    cjs = cjs[:_ss] + sync_fn_def + cjs[_se:]
else:
    assert cjs.count(sync_fn_anchor) == 1, "_spSyncLiveHotkeys anchor not found"
    cjs = cjs.replace(sync_fn_anchor, sync_fn_def + sync_fn_anchor, 1)

wb_old = 'await kg(t,e,!0,await i?.savedLiveKeys(t))}'
wb_new = 'await kg(t,e,!0,await i?.savedLiveKeys(t)),await _spSyncLiveHotkeys(t,A)}'
if wb_new not in cjs:
    assert cjs.count(wb_old) == 1, "wB() _spSyncLiveHotkeys hook anchor not found"
    cjs = cjs.replace(wb_old, wb_new, 1)

ts_old = 'return!a.length&&l==="update"?(await Fg(i),{state:"repaired",files:[B.join(i,fe,"AutoReload.dll"),B.join(i,fe,"Scripts/main.lua")]}):(l!=="enabled"&&a.push(B.join(i,fe)),{state:a.length?"changed":"ok",files:a})'
ts_new = 'return!a.length&&l==="update"?(await Fg(i),await _spSyncLiveHotkeys(t,i),{state:"repaired",files:[B.join(i,fe,"AutoReload.dll"),B.join(i,fe,"Scripts/main.lua")]}):(l==="enabled"&&!a.length&&await _spSyncLiveHotkeys(t,i),l!=="enabled"&&a.push(B.join(i,fe)),{state:a.length?"changed":"ok",files:a})'
if ts_new not in cjs:
    assert cjs.count(ts_old) == 1, "tS() _spSyncLiveHotkeys hook anchor not found"
    cjs = cjs.replace(ts_old, ts_new, 1)

es_old = 'const eS={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"]};'
es_new = 'const eS={"Everlight/Everlight.asi":["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],"Everlight/Configuration/Everlight.sig":["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],"Everlight/Modules/sp_pak_mount.asi":["d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51","7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05","b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115"]};'
if es_new not in cjs:
    assert cjs.count(es_old) == 1, "eS anchor not found"
    cjs = cjs.replace(es_old, es_new, 1)

# Disable redundant sp-filters.addon64 deployment
cjs = cjs.replace('addon:B.join(e.resourcesDir,"addons","sp-filters.addon64")', 'addon:""', 1)
assert 'addon:""' in cjs, "filter addon disablement failed"

# Clean up Modules dir on loader uninstall
cl_old = 'for(const Q of[B.join(s,"Configuration"),B.join(s,"Plugins"),s])await w.rmdir(Q).catch(()=>{});'
cl_new = 'for(const Q of[B.join(s,"Configuration"),B.join(s,"Plugins"),B.join(s,"Modules"),s])await w.rmdir(Q).catch(()=>{});'
if cl_new not in cjs:
    assert cjs.count(cl_old) == 1, "cleanup dirs anchor not found"
    cjs = cjs.replace(cl_old, cl_new, 1)

# 1m. Silvernia Launcher rebrand, lock edition to Silver Palace (keep appName="SilverPalaceToolbox" to preserve %APPDATA% userData!)
li_start = 'const li={'
li_end = 'function Km(t,A,e,i){'
assert li_start in cjs and li_end in cjs, "li / Km edition anchors not found"
i_lis = cjs.index(li_start)
i_lie = cjs.index(li_end, i_lis)
new_li_block = (
    'const li={'
    'azur:{name:{zh:"Silvernia Launcher",en:"Silvernia Launcher"},appName:"SilverPalaceToolbox",appId:"com.talya1412.silvernia-launcher",exe:"SilverniaLauncher.exe"},'
    'silver:{name:{zh:"Silvernia Launcher",en:"Silvernia Launcher"},appName:"SilverPalaceToolbox",appId:"com.talya1412.silvernia-launcher",exe:"SilverniaLauncher.exe"}'
    '},PI=t=>t==="azur"||t==="silver";'
    'function kl(t){return"silver"}'
)
cjs = cjs[:i_lis] + new_li_block + cjs[i_lie:]
# Also lock Km() and any second edition helper to return "silver"
km_end = cjs.index('}', cjs.index('function Km(t,A,e,i){')) + 1
cjs = cjs[:cjs.index('function Km(t,A,e,i){')] + 'function Km(t,A,e,i){return"silver"}' + cjs[km_end:]

cjs = cjs.replace('backgroundColor:"#fdf3dc",title:li[wt].name.zh,', 'backgroundColor:"#14100d",title:li[wt].name.en,', 1)
cjs = cjs.replace('relaunchDisplayName:t.name.zh', 'relaunchDisplayName:t.name.en', 1)

# Enable sandboxed <webview> ONLY on the MAIN BrowserWindow (NOT the 1.7.6 Mod Overlay BrowserWindow!) for embedded SilverPalaceTools & Wiki Viet Nam workspaces
wp_old = 'additionalArguments:[`--game=${wt}`,`--edition=${_e}`],preload:B.join(__dirname,"../preload/index.cjs"),contextIsolation:!0,sandbox:!0,nodeIntegration:!1,webSecurity:!0,spellcheck:!1,devTools:!m.app.isPackaged'
wp_new = 'additionalArguments:[`--game=${wt}`,`--edition=${_e}`],preload:B.join(__dirname,"../preload/index.cjs"),contextIsolation:!0,sandbox:!0,nodeIntegration:!1,webSecurity:!0,webviewTag:!0,spellcheck:!1,devTools:!m.app.isPackaged'
if wp_new not in cjs:
    assert cjs.count(wp_old) == 1, f"Main BrowserWindow webPreferences anchor count: {cjs.count(wp_old)}"
    cjs = cjs.replace(wp_old, wp_new, 1)
assert wp_new in cjs, "Main BrowserWindow webviewTag patch failed"

wv_hook_start = 'qc&&s.webContents.once("did-finish-load",()=>{sP(s,qc)}),'
wv_hook_end   = 's.webContents.setWindowOpenHandler(()=>({action:"deny"})),'
assert wv_hook_start in cjs and wv_hook_end in cjs, "BrowserWindow webview hook anchors not found"
i_wvs = cjs.index(wv_hook_start) + len(wv_hook_start)
i_wve = cjs.index(wv_hook_end, i_wvs)
wv_hook_code = (
    '(()=>{const _ok=u2=>{try{const p2=new URL(u2),h=p2.hostname.toLowerCase();return p2.protocol==="https:"&&(h==="silverpalacetools.com"||h.endsWith(".silverpalacetools.com")||h==="silverpalacewikivietnam.com"||h.endsWith(".silverpalacewikivietnam.com"))}catch{return!1}},'
    '_auth=u2=>{try{const p2=new URL(u2),h=p2.hostname.toLowerCase();return p2.protocol==="https:"&&/(?:^|\\.)(?:accounts\\.google\\.com|discord\\.com|discordapp\\.com|github\\.com|facebook\\.com)$/i.test(h)}catch{return!1}};'
    's.webContents.on("will-attach-webview",(ev,wp,pr)=>{delete wp.preload,wp.nodeIntegration=!1,wp.contextIsolation=!0,wp.sandbox=!0,wp.webSecurity=!0,_ok(pr.src)||ev.preventDefault()});'
    's.webContents.on("did-attach-webview",(ev,wc)=>{wc.setWindowOpenHandler(({url:u2})=>_ok(u2)?(wc.loadURL(u2),{action:"deny"}):_auth(u2)?{action:"allow"}:(/^https?:\\/\\//i.test(u2)&&m.shell.openExternal(u2).catch(()=>{}),{action:"deny"}))});'
    'const _ses=m.session.fromPartition("persist:silvernia-web");'
    'if(!_ses.__spWebInit){_ses.__spWebInit=!0;_ses.setPermissionRequestHandler((wc,perm,cb)=>cb(["clipboard-read","clipboard-sanitized-write","display-capture","media","fullscreen"].includes(perm)));'
    'typeof _ses.setDisplayMediaRequestHandler==="function"&&_ses.setDisplayMediaRequestHandler((req,cb)=>{m.desktopCapturer.getSources({types:["window","screen"]}).then(srcs=>{const g2=srcs.find(x=>/silver\\s*palace/i.test(x.name)&&!/silvernia|launcher/i.test(x.name))||srcs.find(x=>/silver\\s*palace/i.test(x.name))||srcs.find(x=>String(x.id||"").startsWith("screen:"))||srcs[0];cb(g2?{video:g2}:{})}).catch(()=>cb({}))})}})(),'
)
cjs = cjs[:i_wvs] + wv_hook_code + cjs[i_wve:]

# Force Vietnamese ("en") on startup
old_wr_lang = 'await l.load(),l.value.lang||await l.setLang(m.app.getLocale().toLowerCase().startsWith("zh")?"zh":"en");'
new_wr_lang = 'await l.load(),l.value.lang!=="en"&&await l.setLang("en");'
if old_wr_lang in cjs:
    cjs = cjs.replace(old_wr_lang, new_wr_lang, 1)
assert new_wr_lang in cjs, "whenReady lang force anchor not found"

cjs_path.write_text(cjs, "utf8")
print("Patched localized-index.cjs (Silvernia Launcher v1.7.6 + HotReload/sp_pak_mount coexistence + safe updater + Rust FastLaunch v2 + Workshop)")

# === 2. Patch localized-index-BKBZt0e8.js (Renderer UI, v1.7.6) ===
js_path = Path("localized-index-BKBZt0e8.js")
js = js_path.read_text("utf8")
nl = "\r\n" if "\r\n" in js[:5000] else "\n"

# 2a. Renderer schema
old_schema = '  presetPrevKey: keySpec$1,\n  compatPanel: boolean()\n}).strict();'
new_schema = '  presetPrevKey: keySpec$1,\n  compatPanel: boolean(),\n  mfgUnlock: boolean().optional(),\n  mfgMultiplier: number().int().min(2).max(6).optional(),\n  mfgDynamic: boolean().optional()\n}).strict();'
if 'mfgMultiplier: number().int().min(2).max(6)' not in js:
    t_old = old_schema.replace("\n", nl)
    assert t_old in js, "renderer schema anchor not found"
    js = js.replace(t_old, new_schema.replace("\n", nl), 1)

# 2b. HomePage MFG 6x quick switch (idempotent between handleFgToggle & ReShade filter)
home_mfg_block = '''      (status.mfgAddon || status.mfgBundled) && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("MFG 多帧生成 (Ada 6×)", "MFG 6×"),
          hotkey: !status.mfgAddon
            ? t2("安装", "Cài")
            : !status.mfgPatched
              ? t2("补丁", "Vá")
              : s.mfgUnlock
                ? (s.mfgDynamic ? `DMFG ${s.mfgMultiplier ?? 6}×` : `${s.mfgMultiplier ?? 6}×`)
                : t2("配置", "Chỉnh"),
          hotkeyMuted: !status.mfgAddon || !s.mfgUnlock,
          hotkeyTitle: t2("点击前往画质页安装或调整 2×–6× 倍率与动态 MFG", "Cài đặt hoặc chỉnh bội số 2×–6× và Dynamic MFG"),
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
if 'const [mfgAdvOpen, setMfgAdvOpen] = reactExports.useState(false);' not in js[fp_fn_pos:fp_fn_pos + 1600]:
    vi_cb_anchor = '  const [viCfgBusy, setViCfgBusy] = reactExports.useState(false);'
    vi_cb_pos = js.index(vi_cb_anchor, fp_fn_pos) + len(vi_cb_anchor)
    adv_state = nl + '  const [mfgAdvOpen, setMfgAdvOpen] = reactExports.useState(false);' + nl + '  const [viAdvOpen, setViAdvOpen] = reactExports.useState(false);'
    js = js[:vi_cb_pos] + adv_state + js[vi_cb_pos:]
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
          title: t2("MFG 6× 多帧生成", "MFG 6×"),
          en: "RTX 40 ADA",
          icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Sparkles, { size: 15 }),
          aside: /* @__PURE__ */ jsxRuntimeExports.jsx(
            Pill$1,
            {
              tone: !status.mfgAddon ? "idle" : !status.mfgPatched ? "warn" : s.mfgUnlock ? "ok" : "idle",
              children: !status.mfgAddon
                ? t2("未安装", "Chưa cài")
                : !status.mfgPatched
                  ? t2("需补丁", "Cần vá")
                  : s.mfgUnlock
                    ? (s.mfgDynamic
                        ? `DMFG ≤${s.mfgMultiplier ?? 6}×`
                        : `${s.mfgMultiplier ?? 6}×`)
                    : t2("已关闭", "Đang tắt")
            }
          ),
          children: [
            (!status.mfgAddon || !status.mfgPatched) && /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("内置 MFG 6× 组件包", "Gói MFG 6× & gỡ giới hạn VRAM"),
                hint: t2("一键备份原文件并部署 Streamline 2.14.16 + DLSS 310.9.16。", "Tự sao lưu tệp gốc để chạy MFG 6× cùng DLSS 5 NR trên GPU 8 GB."),
                children: status.mfgBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                  Btn$1,
                  {
                    size: "sm",
                    variant: "gold",
                    disabled: locked,
                    onClick: () => void installMfg6xPack(),
                    children: !status.mfgAddon ? t2("一键安装", "Cài đặt") : t2("应用补丁", "Vá lại")
                  }
                )
              }
            ),
            /* @__PURE__ */ jsxRuntimeExports.jsx(
              Row$1,
              {
                title: t2("开启 MFG Unlock", "Mở khóa MFG"),
                hint: t2("在 RTX 40 上开启原生多帧生成，自动关闭插件帧生成。", "Đa khung hình gốc tối đa 6× (tự tắt FG của plugin)."),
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
                title: t2("MFG 倍率", "Bội số khung hình"),
                hint: t2("下次启动游戏生效。", "Áp dụng khi mở lại game."),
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
                title: t2("动态 MFG", "Dynamic MFG"),
                hint: t2("按显示器刷新率自动调节倍率。", "Tự chỉnh 2×–6× theo tần số quét màn hình."),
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
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-adv-bar", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
                type: "button",
                className: `sp-adv-btn ${mfgAdvOpen ? "on" : ""}`,
                "aria-expanded": mfgAdvOpen,
                onClick: () => setMfgAdvOpen((v) => !v),
                children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx(SlidersHorizontal, { size: 13 }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Nâng cao & phím tắt" }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronDown, { size: 13, className: "sp-adv-chev" })
                ]
              }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", {
                className: "sp-adv-meta",
                children: [
                  status.lowLatency ? "Độ trễ thấp" : null,
                  status.fastBoot ? "FastBoot" : null,
                  status.rayTracing ? "RT Bật" : status.rayTracing === false ? "RT Tắt" : null,
                  status.mfgAddon && status.mfgPatched ? "Đã vá VRAM" : null
                ].filter(Boolean).join(" · ")
              })
            ] }),
            mfgAdvOpen && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-adv-body", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: t2("低延迟优化", "Giảm độ trễ"),
                  hint: t2("Reflex Boost + DXGI Waitable + NR 1 pass。", "Reflex On+Boost · Waitable · NR 1 pass."),
                  children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                    "span",
                    {
                      title: "Ép Reflex On+Boost, DXGI Waitable (MaxFrameLatency=1), VRR Headroom, CVar giảm trễ UE5 và DLSS5 NR 1 pass (0.55×).",
                      children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                        Toggle$1,
                        {
                          checked: !!status.lowLatency,
                          disabled: locked || !dlssReady || !status.mfgAddon,
                          onChange: (v) => void toggleLowLatency(v)
                        }
                      )
                    }
                  )
                }
              ),
              status.rayTracing !== null && status.rayTracing !== void 0 && /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: t2("光线追踪", "Ray Tracing"),
                  hint: t2("8 GB 显存建议关闭。", "Nên tắt trên GPU 8 GB để giữ FPS nền cao."),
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
                  title: "FastBoot UE5",
                  hint: "Tăng tốc nạp game qua Engine.ini.",
                  children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                    "span",
                    {
                      title: "Bật AsyncLoadingThread, PSO StartupMode=3 và tăng tốc streaming trong Engine.ini.",
                      children: /* @__PURE__ */ jsxRuntimeExports.jsx(
                        Toggle$1,
                        {
                          checked: !!status.fastBoot,
                          disabled: locked || !status.game,
                          onChange: (v) => void toggleFastBoot(v)
                        }
                      )
                    }
                  )
                }
              ),
              /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "Giao diện trong game",
                  hint: "Dùng 2 bảng gốc chỉnh live: Home & Alt+Home.",
                  children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                    /* @__PURE__ */ jsxRuntimeExports.jsx(Pill$1, { tone: status.unifiedOverlay ? "ok" : "warn", children: status.unifiedOverlay ? "Đã đồng bộ" : "Cần đồng bộ" }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx(
                      Btn$1,
                      {
                        size: "sm",
                        variant: status.unifiedOverlay ? "ghost" : "gold",
                        disabled: locked || !status.game,
                        onClick: () => void runConsolidateInGame(),
                        children: status.unifiedOverlay ? "Đồng bộ" : "Khôi phục"
                      }
                    )
                  ] })
                }
              ),
              status.mfgAddon && /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "Bảo trì gói MFG 6×",
                  hint: "Streamline 2.14.16 · DLSS 310.9.16 · đã sao lưu tệp gốc.",
                  children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                    status.mfgBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
                      Btn$1,
                      {
                        size: "sm",
                        variant: "ghost",
                        disabled: locked,
                        onClick: () => void installMfg6xPack(),
                        children: t2("重新安装", "Cài lại")
                      }
                    ),
                    /* @__PURE__ */ jsxRuntimeExports.jsx(
                      Btn$1,
                      {
                        size: "sm",
                        variant: "crimson",
                        disabled: locked,
                        onClick: () => void uninstallMfg6xPack(),
                        children: t2("卸载并恢复", "Gỡ & khôi phục")
                      }
                    )
                  ] })
                }
              ),
              /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-kbd-grid", children: [
                ["Home", "Bảng DLSS 5 NR"],
                ["Alt+Home", "Bảng MFG 6×"],
                ["End", "Bật/tắt NR"],
                ["Ctrl+[ / ]", "Đổi bộ lọc"],
                ["F9/F8/F11", "FreeCam / Mờ / Khóa"],
                ["Alt+O", "Bảng phủ Mod"],
                ["F12/F10", "Nạp nóng"],
                ["Ctrl+Shift+F10", "Nạp PAK mới"]
              ].map(([k, desc]) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-kbd-chip", children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("kbd", { className: "sp-kbd", children: k }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: desc })
              ] }, k)) })
            ] })
          ]
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsxs(
        Panel$1,
        {
          title: "Việt hóa & Font",
          en: "SILVERPALACETOOLS",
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
                title: "Gói Việt hóa (ViMod)",
                hint: status.viInstalled
                  ? "Đặt Text Language trong game là English."
                  : status.viHasCache
                    ? "Đã có sẵn cache — bật là dùng ngay."
                    : "Tự tải & xác minh SHA-256 từ SilverPalaceTools.",
                children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                  !status.viInstalled ? /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "gold",
                      disabled: locked || viCfgBusy,
                      onClick: () => void toggleViMod(true),
                      children: status.viHasCache ? "Bật Việt hóa" : "Tải & Cài"
                    }
                  ) : /* @__PURE__ */ jsxRuntimeExports.jsx(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "crimson",
                      disabled: locked || viCfgBusy,
                      onClick: () => void toggleViMod(false),
                      children: "Tắt"
                    }
                  ),
                  /* @__PURE__ */ jsxRuntimeExports.jsxs(
                    Btn$1,
                    {
                      size: "sm",
                      variant: "ghost",
                      "aria-expanded": viAdvOpen,
                      onClick: () => setViAdvOpen((v) => !v),
                      children: [
                        "Tùy chỉnh",
                        /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronDown, { size: 13, className: `sp-adv-chev ${viAdvOpen ? "is-open" : ""}` })
                      ]
                    }
                  )
                ] })
              }
            ),
            viAdvOpen && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-adv-body", children: [
              viCfg && /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "UID trong game",
                  hint: "Nhấn «Áp dụng» sau khi đổi.",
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
                      placeholder: "Nickname…",
                      onChange: (e) => setViCfg((prev) => ({ ...prev, uidText: e.target.value })),
                      className: "sp-mini-input",
                      style: { width: "150px" }
                    })
                  ] })
                }
              ),
              viCfg && /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "Font & cỡ chữ",
                  hint: "Hỗ trợ đầy đủ dấu tiếng Việt.",
                  children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }, children: [
                    /* @__PURE__ */ jsxRuntimeExports.jsxs("select", {
                      disabled: locked || viCfgBusy,
                      value: viCfg.fontKind === "bundled" ? viCfg.fontId : "stock",
                      onChange: (e) => {
                        const v = e.target.value;
                        setViCfg((prev) => v === "stock" ? { ...prev, fontKind: "stock" } : { ...prev, fontKind: "bundled", fontId: v });
                      },
                      className: "sp-mini-select",
                      children: [
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "stock", children: "Font gốc" }),
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "be-vietnam-pro", children: "Be Vietnam Pro" }),
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "inter", children: "Inter" }),
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "lora", children: "Lora" }),
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "cormorant-garamond", children: "Cormorant Garamond" }),
                        /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: "playfair-display", children: "Playfair Display" })
                      ]
                    }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx("select", {
                      disabled: locked || viCfgBusy,
                      value: String(viCfg.fontSizePct || 100),
                      onChange: (e) => setViCfg((prev) => ({ ...prev, fontSizePct: Number(e.target.value) || 100 })),
                      className: "sp-mini-select",
                      children: [85, 90, 95, 100, 105, 110, 115, 120].map((pct) => /* @__PURE__ */ jsxRuntimeExports.jsx("option", { value: String(pct), children: pct === 100 ? "100%" : `${pct}%` }, pct))
                    }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx(
                      Btn$1,
                      {
                        size: "sm",
                        variant: "gold",
                        disabled: locked || viCfgBusy || !status.game || !viCfg.hasViTools,
                        onClick: () => void applyViConfig(),
                        children: viCfgBusy ? "Đang áp dụng…" : "Áp dụng"
                      }
                    )
                  ] })
                }
              ),
              /* @__PURE__ */ jsxRuntimeExports.jsx(
                Row$1,
                {
                  title: "Tiện ích",
                  hint: viRemote ? `${viRemote.translation?.version ?? ""} · ${viRemote.translation?.string_count ?? ""} chuỗi` : "Cập nhật dữ liệu dịch hoặc mở công cụ ngoài.",
                  children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }, children: [
                    /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: locked || viCfgBusy, onClick: () => void runViSetup(), children: "Cập nhật dịch" }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", onClick: () => void checkViUpdate(), children: "Kiểm tra mới" }),
                    status.viHasApp && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", onClick: () => void openViApp(), title: "Mở khi cần OCR phụ đề trực tiếp", children: "OCR ngoài" }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", onClick: () => void window.silver.openLink("viethoa"), children: "Trang web" })
                  ] })
                }
              )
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

# 2f. launchGame(onRepair) FastLaunch v2 wiring (preserves 1.7.6 modWarning Repair & launch loop!)
old_launch_fn = '''async function launchGame(onRepair) {
  const root = useStore.getState().status?.game?.dir;
  let res = await run(t("正在检查 Mod 并启动《白银之城》…", "Checking Mods and launching Silver Palace…"), () => window.silver.launch());'''
old_launch_fn_vi = '''async function launchGame(onRepair) {
  const root = useStore.getState().status?.game?.dir;
  let res = await run(t("正在检查 Mod 并启动《白银之城》…", "Đang kiểm tra Mod và khởi chạy Silver Palace…"), () => window.silver.launch());'''
new_launch_fn = '''async function launchGame(onRepair) {
  const root = useStore.getState().status?.game?.dir;
  const useFast = !!useStore.getState().status?.fastLaunchBundled && (() => { try { return localStorage.getItem("sp_fast_launch") !== "0"; } catch { return true; } })();
  let res = await run(
    useFast
      ? t("正在快速直进《白银之城》…", "Đang kiểm tra Mod và vào game siêu nhanh…")
      : t("正在检查 Mod 并启动《白银之城》…", "Đang kiểm tra Mod và khởi chạy Silver Palace…"),
    () => (useFast ? window.silver.fastLaunch() : window.silver.launch())
  );'''
if 'window.silver.fastLaunch()' not in js:
    _matched_lg = None
    for _cand in (old_launch_fn_vi, old_launch_fn):
        _t = _cand.replace("\n", nl)
        if _t in js:
            _matched_lg = _t
            break
    if _matched_lg is None:
        _m_lg = re.search(r'async function launchGame\(onRepair\) \{\r?\n  const root = useStore\.getState\(\)\.status\?\.game\?\.dir;\r?\n  let res = await run\([^\n]+\(\) => window\.silver\.launch\(\)\);', js)
        assert _m_lg, "launchGame(onRepair) anchor not found"
        _matched_lg = _m_lg.group(0)
    js = js.replace(_matched_lg, new_launch_fn.replace("\n", nl), 1)
    # Also route repair/skip retry through fastLaunch when enabled
    js = js.replace('() => window.silver.launch({ token, action: answer === "extra" ? "skip" : "repair" })', '() => (useFast ? window.silver.fastLaunch({ token, action: answer === "extra" ? "skip" : "repair" }) : window.silver.launch({ token, action: answer === "extra" ? "skip" : "repair" }))', 1)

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
          label: t2("快速直进游戏", "Vào nhanh"),
          hotkey: fastLaunchOn ? t2("开", "Bật") : t2("关闭", "Tắt"),
          hotkeyMuted: !fastLaunchOn,
          hotkeyTitle: t2("基于原生 Rust Win32：自动点击开始、死锁自恢复、提升优先级并自动进入 3D 世界", "Tự dọn tiến trình treo, bấm Start, gỡ deadlock & vào thẳng 3D"),
          onHotkeyClick: () => void ask({
            tone: "info",
            title: t2("快速直进游戏 (Rust FastLaunch)", "Vào nhanh (Rust FastLaunch)"),
            body: t2(
              "开启后点击「启动白银之城」将由原生 Rust 核心自动执行：\\n1. 启动官方启动器并自动点击「开始游戏」\\n2. 自动检测并重试启动死锁（Detours deadlock）\\n3. 提升游戏 CPU 优先级并最小化启动器\\n4. 自动点击标题页直进 3D 世界",
              "Tự động khi nhấn Chơi:\\n• Dọn tiến trình treo không cửa sổ\\n• Mở Launcher & bấm Start Game\\n• Thu nhỏ Launcher, nâng ưu tiên CPU & gỡ deadlock\\n• Tự bấm CLICK TO START vào thẳng 3D"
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
          label: "FastBoot UE5",
          hotkey: status.fastBoot ? "Bật" : "Tắt",
          hotkeyMuted: !status.fastBoot,
          hotkeyTitle: "Tăng tốc nạp game qua Engine.ini (AsyncLoadingThread & PSO)",
          onHotkeyClick: () => setPage("frame"),
          checked: !!status.fastBoot,
          disabled: busyOrRunning || !status.game,
          onChange: (enabled) => void run(
            enabled ? "Đang bật FastBoot UE5…" : "Đang tắt FastBoot UE5…",
            () => window.silver.setFastBoot(enabled)
          )
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("越南语游戏汉化", "Việt hóa"),
          hotkey: status.viInstalled ? (status.viVersion || "Bật") : t2("设置", "Cài"),
          hotkeyMuted: !status.viInstalled,
          hotkeyTitle: t2("点击前往管理 silverpalacetools.com 越南语汉化", "Quản lý Việt hóa, Font & UID trong mục DLSS5 và FG"),
          onHotkeyClick: () => setPage("frame"),
          checked: !!status.viInstalled,
          disabled: busyOrRunning || !status.game,
          onChange: (enabled) => void run(
            enabled ? t2("正在开启越南语汉化…", "Đang bật Việt hóa…") : t2("正在关闭越南语汉化…", "Đang tắt Việt hóa…"),
            () => (enabled ? window.silver.viEnable() : window.silver.viDisable())
          )
        }
      ),'''
js = js[:i_fcs] + nl + quick_extra_switches.replace("\n", nl) + nl + js[i_fce:]

# 2h. Rebrand AboutPage (Giới thiệu) & HomePage credits bar to Silvernia Launcher (100% idempotent slices!)
about_fn_start = 'function AboutPage() {'
about_fn_end   = 'const art = (name2) =>'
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
          status?.version.replace(/\\.0$/, "") ?? "1.7.6.11",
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
      children: `P:${p}`
    }, p))
  });
}
function ExtraModsSection({ disabled, onRefreshMods }) {
  const t2 = useT();
  const [data, setData] = reactExports.useState({ items: [], everlight: { installed: false, luaScripting: false, thirdPartyModules: true } });
  const [busy, setBusy] = reactExports.useState(false);
  const [armDelId, setArmDelId] = reactExports.useState("");
  reactExports.useEffect(() => {
    if (!armDelId) return;
    const tm = setTimeout(() => setArmDelId(""), 4000);
    return () => clearTimeout(tm);
  }, [armDelId]);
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
    title: t2("高级 Mod 管理器", "Mod nâng cao"),
    en: "ASI · LUA · INI · TOOL",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", disabled: disabled || busy, title: "Hỗ trợ .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini", onClick: () => void doImport(), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Upload, { size: 13 }),
      t2("导入文件", "Nhập file")
    ] }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("Everlight Lua 脚本", "Hỗ trợ Lua (Everlight)"),
        hint: t2("安装 Lua Mod 时也会自动开启。", "Tự bật khi cài mod Lua."),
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
              title: armDelId === item.id ? "Bấm lần nữa để xác nhận gỡ & khôi phục file gốc" : t2("卸载并还原原文件", "Gỡ bỏ & khôi phục file gốc"),
              style: armDelId === item.id ? { padding: "0 8px", width: "auto", fontSize: "11px", fontWeight: 700, background: "rgba(214,72,72,0.34)", borderColor: "rgba(245,110,110,0.85)", color: "#ffd0d0" } : void 0,
              onClick: () => {
                if (armDelId !== item.id) { setArmDelId(item.id); return; }
                setArmDelId("");
                void doDelete(item.id, item.name);
              },
              children: armDelId === item.id ? "Xác nhận?" : /* @__PURE__ */ jsxRuntimeExports.jsx(Trash2, { size: 14 })
            }),
            /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: !!item.enabled, disabled: disabled || busy, label: item.name, onChange: (v) => void doToggle(item.id, v) })
          ] })
        }, item.id);
      }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: t2("暂无扩展 Mod", "Chưa có mod nâng cao"),
        hint: t2("在工坊下载非 PAK Mod 时会自动识别安装到这里。", "Tự nhận diện mod không phải .pak từ Kho mod, hoặc nhấn Nhập file.")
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
  const toastId = force ? useStore.getState().showToast("loading", "Đang dịch lại toàn bộ kho mod sang tiếng Việt tự nhiên…") : null;
  try {
    const r = await window.silver.workshopTranslate(force);
    if (r?.ok && r.value) {
      const viCount = Array.isArray(r.value.items) ? r.value.items.filter((x) => !!x.nameVi).length : 0;
      const total = Array.isArray(r.value.items) ? r.value.items.length : 0;
      useWorkshop.setState({ catalog: r.value });
      if (force) useStore.getState().showToast("ok", total ? `Đã dịch ${viCount}/${total} mod sang tiếng Việt!` : "Đã làm mới bản dịch kho mod!", 2800);
    } else if (toastId) {
      useStore.getState().clearToast(toastId);
      useStore.getState().showToast("warn", "Chưa dịch được — hãy kiểm tra kết nối mạng rồi thử lại.", 3200);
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
        const failNames = Array.isArray(v.errors) && v.errors.length ? ` — lỗi: ${v.errors.slice(0, 2).map((e) => e.name).join(", ")}${v.errors.length > 2 ? ` +${v.errors.length - 2}` : ""}` : "";
        useStore.getState().showToast("ok", `Đã cập nhật ${v.downloaded} mod (giữ nguyên bật/tắt)${v.failed ? ` (${v.failed} lỗi${failNames})` : ""}!`, 4200);
      } else if (!silentEmpty) {
        const failNames = Array.isArray(v.errors) && v.errors.length ? `: ${v.errors.slice(0, 2).map((e) => e.name).join(", ")}${v.errors.length > 2 ? ` +${v.errors.length - 2}` : ""}` : "";
        useStore.getState().showToast(v.failed ? "warn" : "info", v.failed ? `Cập nhật lỗi ${v.failed} mod${failNames}.` : "Tất cả mod đã cài đều đang ở phiên bản mới nhất!", 3200);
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
        const failNames = Array.isArray(v.errors) && v.errors.length ? ` — lỗi: ${v.errors.slice(0, 2).map((e) => e.name).join(", ")}${v.errors.length > 2 ? ` +${v.errors.length - 2}` : ""}` : "";
        useStore.getState().showToast("ok", `Đã tự tải & cài ${v.downloaded} mod vào thư viện${v.failed ? ` (${v.failed} lỗi${failNames})` : ""}!`, 4000);
      } else if (!silentEmpty) {
        const failNames = Array.isArray(v.errors) && v.errors.length ? `: ${v.errors.slice(0, 2).map((e) => e.name).join(", ")}${v.errors.length > 2 ? ` +${v.errors.length - 2}` : ""}` : "";
        useStore.getState().showToast(v.failed ? "warn" : "info", v.failed ? `Không tải được ${v.failed} mod${failNames}.` : "Tất cả mod tải trực tiếp mới nhất đã có trong thư viện.", 3000);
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
ws_body_end   = '  const characters2 = catalog$1.filter((c) => entries.some((e) => e.card === c) || c.id === target);'
i_wbs = js.index(ws_body_start, js.index('function Workshop(')) + len(ws_body_start)
i_wbe = js.index(ws_body_end, i_wbs)
ws_body_new = '''
  const { catalog: feed, offline, refreshing, badges, autoTranslate, autoUpdate, autoEnable, autoDownload, translating, updatingInstalled, batchDownloading, hasNexusKey, installed } = useWorkshop();
  reactExports.useEffect(() => { void refreshWorkshopInstalled(); void refreshNexusKey(); void refreshModQueue(); void refreshModConflicts(); }, []);
  const [onlyUpdates, setOnlyUpdates] = reactExports.useState(updates);
  const [sourceFilter, setSourceFilter] = reactExports.useState("all");
  const [nxKeyOpen, setNxKeyOpen] = reactExports.useState(false);
  const [wsOptsOpen, setWsOptsOpen] = reactExports.useState(false);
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
ws_title_old = 'className: "spw-filter", title: t2("多源创意工坊", "Kho mod")'
ws_title_new = 'className: "spw-filter", title: t2("多源创意工坊", "Kho mod")'
js = js.replace('className: "spw-filter", title: t2("多源创意工坊 · Modulus · GameBanana · Nexus", "Kho mod · Modulus · GameBanana · Nexus")', ws_title_new, 1)
js = js.replace('className: "spw-filter", title: t2("模序创意工坊", "Kho mod Modulus")', ws_title_new, 1)
# Compact AccountButton label & Workshop header stat/refresh/web buttons so header fits on 1 crisp row
js = js.replace('ctx.account?.username || t2("登录 / 注册", "Đăng nhập / Đăng ký")', 'ctx.account?.username || t2("登录", "Tài khoản")')
js = js.replace('        setCount > 0 && t2(`${setCount} 个合集 · `, `${setCount} bộ sưu tập · `),\n        list.length,\n        " / ",\n        entries.length,\n        " Mod"'.replace('\n', nl), '        list.length === entries.length ? `${entries.length} mod` : `${list.length}/${entries.length} mod`')
js = js.replace('refreshing ? t2("刷新中…", "Đang làm mới…") : t2("全部刷新", "Làm mới tất cả")', 'refreshing ? t2("刷新中…", "Đang tải…") : t2("刷新", "Làm mới")')
_old_ws_web = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", onClick: () => void window.silver.openLink("workshop"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 13 }),
        t2("网页工坊", "Kho mod trên web")
      ] })'''.replace('\n', nl)
_new_ws_web = '''      /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "sp-ws-iconbtn", title: "Mở kho mod trên web", "aria-label": "Mở kho mod trên web", onClick: () => void window.silver.openLink("workshop"), children: /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 14 }) })'''
if _old_ws_web in js:
    js = js.replace(_old_ws_web, _new_ws_web, 1)

# Workshop header aside controls
ws_aside_start = '        refreshing ? t2("刷新中…", \n      ] }),'
ws_aside_end   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "gold", onClick: () => void window.silver.openLink("workshop"),'
_m_ws = re.search(r'        refreshing \? t2\("刷新中…", [^\n]+\r?\n      \] \}\),', js)
_m_wae = re.search(r'      /\* @__PURE__ \*/ jsxRuntimeExports\.(?:jsxs\(Btn\$1, \{ size: "sm", variant: "gold", onClick: \(\) => void window\.silver\.openLink\("workshop"\),|jsx\("button", \{ type: "button", className: "sp-ws-iconbtn", title: "Mở kho mod trên web",)', js)
assert _m_ws and _m_wae, 'Workshop header aside anchors not found'
was_a = _m_ws.group(0)
i_was = js.index(was_a) + len(was_a)
i_wae = _m_wae.start()
ws_aside_extra = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: "obsidian", disabled: batchDownloading, onClick: () => void runWorkshopBatchDownload("updates", false), title: t2("立即下载最新或已更新的直连 Mod 到 Mod 库", "Tải ngay các mod mới / bản cập nhật hỗ trợ tải trực tiếp"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(CloudDownload, { size: 13 }),
        batchDownloading ? t2("下载中…", "Đang tải…") : t2("下载新 Mod", "Tải mới")
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, { size: "sm", variant: wsOptsOpen ? "gold" : "obsidian", "aria-expanded": wsOptsOpen, onClick: () => setWsOptsOpen((v) => !v), title: t2("工坊自动设置与 Nexus API Key", "Tự dịch, tự cập nhật, tự tải & Nexus API Key"), children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(SlidersHorizontal, { size: 13 }),
        t2("选项", "Tùy chọn"),
        (autoTranslate || autoUpdate || autoEnable || autoDownload) && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-ws-dot" }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronDown, { size: 12, className: `sp-adv-chev ${wsOptsOpen ? "is-open" : ""}` })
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
ws_src_bar = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ws-bar", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-src-tabs", children: [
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
            className: `sp-src-tab ${active ? "on" : ""}`,
            style: active ? { borderColor: src.accent } : void 0,
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-src-dot", style: { background: src.accent, opacity: active ? 1 : 0.72 } }),
              src.label,
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-src-count", children: src.count })
            ]
          }, src.id);
        }) }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
          type: "button",
          disabled: updatingInstalled,
          onClick: () => void runWorkshopUpdateInstalled(false, outdatedCount === 0),
          className: `sp-ws-update-btn ${outdatedCount > 0 ? "has-updates" : ""}`,
          title: t2("检查并更新已安装的 Mod", "Kiểm tra & cập nhật mod đã cài trên cả 3 nguồn"),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 12, className: updatingInstalled ? "sp-spin" : "" }),
            updatingInstalled
              ? t2("更新中…", "Đang cập nhật…")
              : outdatedCount > 0
                ? t2(`更新 Mod (${outdatedCount})`, `Cập nhật (${outdatedCount})`)
                : t2("检查更新", "Kiểm tra cập nhật")
          ]
        })
      ] }),
      sourceFilter === "nexus" && !hasNexusKey && !wsOptsOpen && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ws-hintbar", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Lock, { size: 12 }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Chưa có Nexus API Key (tùy chọn cho tài khoản Premium để tải 1 chạm)." }),
        /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", onClick: () => { setWsOptsOpen(true); setNxKeyOpen(true); }, children: "Nhập Key" })
      ] }),
      wsOptsOpen && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ws-drawer", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ws-grid", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            className: `sp-ws-toggle ${autoTranslate ? "on" : ""}`,
            disabled: translating,
            onClick: () => setWorkshopAutoTranslate(!autoTranslate),
            title: "Tự dịch tên & mô tả mod sang tiếng Việt và lưu cache",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Globe, { size: 13 }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: translating ? "Đang dịch…" : "Tự dịch tiếng Việt" }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: autoTranslate ? "Bật" : "Tắt" })
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            className: `sp-ws-toggle ${autoUpdate ? "on" : ""}`,
            onClick: () => setWorkshopAutoUpdate(!autoUpdate),
            title: "Tự cập nhật mod đã cài khi mở launcher hoặc làm mới kho (bỏ qua khi game đang chạy)",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Sparkles, { size: 13 }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Tự cập nhật mod" }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: autoUpdate ? "Bật" : "Tắt" })
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            className: `sp-ws-toggle ${autoEnable ? "on" : ""}`,
            onClick: () => setWorkshopAutoEnable(!autoEnable),
            title: "Tự bật mod ngay sau khi tải xong",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Power, { size: 13 }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Tự bật sau khi tải" }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: autoEnable ? "Bật" : "Tắt" })
            ]
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
            type: "button",
            className: `sp-ws-toggle ${autoDownload ? "on" : ""}`,
            onClick: () => setWorkshopAutoDownload(!autoDownload),
            title: "Tự tải mod mới / bản cập nhật khi làm mới kho",
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx(Download, { size: 13 }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: "Tự tải mod mới" }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: autoDownload ? "Bật" : "Tắt" })
            ]
          })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-ws-keyrow", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Lock, { size: 13, style: { color: hasNexusKey ? "#aef0c9" : "#f5c490", flexShrink: 0 } }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("input", {
            type: "password",
            value: nxKeyDraft,
            onChange: (e) => setNxKeyDraft(e.target.value),
            placeholder: hasNexusKey ? "Đã lưu Nexus API Key — nhập mới để thay…" : "Nexus Mods API Key (tùy chọn, Premium tải 1 chạm)…",
            className: "sp-mini-input",
            style: { flex: "1 1 200px", minWidth: "180px" }
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", onClick: async () => { await saveNexusKey(nxKeyDraft); setNxKeyDraft(""); setNxKeyOpen(false); }, children: t2("保存", "Lưu") }),
          hasNexusKey && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "crimson", onClick: async () => { await saveNexusKey(""); setNxKeyDraft(""); setNxKeyOpen(false); }, children: t2("清除", "Xóa") }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: translating, onClick: () => void runWorkshopTranslate(true), title: "Dịch lại toàn bộ tên & mô tả kho mod", children: t2("立即翻译", "Dịch lại") })
        ] })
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
                          title: t2("移到回收站",'''
if 'jsx(ModPrioSelect, { mod, disabled, onSetPriority: props.onSetPriority })' not in js:
    sa = scm_prio_anchor.replace("\n", nl)
    _m_sa = re.search(r'                      /\* @__PURE__ \*/ jsxRuntimeExports\.jsx\(\r?\n                        "button",\r?\n                        \{\r?\n                          type: "button",\r?\n                          className: "sw-icon is-danger",\r?\n                          title: t2\("移到回收站",', js)
    assert _m_sa, 'SilverCharacterMods Trash2 anchor not found'
    sa = _m_sa.group(0)
    js = js.replace(sa, '                      /* @__PURE__ */ jsxRuntimeExports.jsx(ModPrioSelect, { mod, disabled, onSetPriority: props.onSetPriority }),' + nl + sa, 1)

# 2j-2. Priority row inside PakPanel (SilverUtilityMods)
pak_sig_old = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote }) {'
pak_sig_new = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {'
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
ws_fn_start = '  const workspace = tab === 0 && !!active2 && !listError;'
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
onrem_old = '            onRemove: (name2) => void remove(name2),'
onrem_new = '            onRemove: (name2) => void remove(name2),\n            onSetPriority: (name2, priority) => void setModPriority(name2, priority),'
if 'onSetPriority: (name, priority) => void setModPriority(name, priority),' not in js:
    assert js.count(onrem_old) >= 1, f"Workspace onRemove count: {js.count(onrem_old)}"
    js = js.replace(onrem_old, onrem_new.replace("\n", nl))

# 2j-4. Render Same-Character Conflict Warning Banner in tab === 0 (idempotent slice)
conf_start = '              folder + "/" + name2\n            ))\n          }\n        ),'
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
if 'jsx(ExtraModsSection,' not in js:
    _t2_idx = js.index('tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [')
    _t2_end = js.index('active2?.id === "utility" ?', _t2_idx)
    _close_idx = js.rindex('] }) :', _t2_idx, _t2_end)
    _inject = '/* @__PURE__ */ jsxRuntimeExports.jsx(ExtraModsSection, { disabled: disabled || !mods, onRefreshMods: () => void change({ action: "list" }) }), '
    # Insert inside the Fragment children array right before `] }) :` (preceded by comma if needed)
    _prev = js[:_close_idx].rstrip()
    _sep = '' if _prev.endswith(',') else ', '
    js = js[:_close_idx] + _sep + _inject.rstrip(', ') + ' ' + js[_close_idx:]

# 2j-6. Sync useMods() & Workspace.remove() with in-game mod queue + auto-refresh when queue applies after game exit (idempotent!)
if 'sp-mod-queue-applied' not in js or 'if (next.queued)' not in js:
    _um_pos = js.index('  async function change(request, onError) {')
    _um_listener = (
        '  reactExports.useEffect(() => {\n'
        '    const onApplied = () => {\n'
        '      if (!root) return;\n'
        '      void window.silver.mods({ action: "list" }).then((r) => { if (r?.ok) setMods(r.value); }).catch(() => {});\n'
        '    };\n'
        '    window.addEventListener("sp-mod-queue-applied", onApplied);\n'
        '    return () => window.removeEventListener("sp-mod-queue-applied", onApplied);\n'
        '  }, [root]);\n'
    ).replace("\n", nl)
    _um_ret = '      setMods(next);'
    _um_ret_pos = js.index(_um_ret, _um_pos)
    _um_ret_new = (
        '      setMods(next);\n'
        '      void refreshModConflicts();\n'
        '      if (next.queue) useWorkshop.setState({ queue: next.queue });\n'
        '      if (next.queued) {\n'
        '        const act = request.action === "delete" ? "gỡ" : request.enabled ? "bật" : "tắt";\n'
        '        useStore.getState().showToast("info", `Game đang chạy — đã xếp hàng ${act} «${request.name}» (tự áp dụng ngay khi thoát game)!`, 3600);\n'
        '      } else if (next.installedInGame) {\n'
        '        useStore.getState().showToast("info", "Game đang chạy — đã giải nén mod vào thư viện Mod (an toàn, có thể xếp hàng bật ngay)!", 3800);\n'
        '      }'
    ).replace("\n", nl)
    js = js[:_um_ret_pos] + _um_ret_new + js[_um_ret_pos + len(_um_ret):]
    js = js[:_um_pos] + _um_listener + js[_um_pos:]

ws_rem_old = '    if (answer === "confirm" && await change({ action: "delete", name: name2 })) {'
ws_rem_new = '    const _delRes = answer === "confirm" ? await change({ action: "delete", name: name2 }) : null;\n    if (_delRes && !_delRes.queued) {'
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
  { page: "sptools", zh: "SP Tools", en: "SP Tools", icon: Wrench },
  { page: "wikivn", zh: "Wiki VN", en: "Wiki VN", icon: MapPin },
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
      { label: "Tracker", url: "https://silverpalacetools.com/vi/tracker" },
      { label: "Tier List", url: "https://silverpalacetools.com/vi/tier-list" },
      { label: "Nhân vật", url: "https://silverpalacetools.com/vi/characters" },
      { label: "Giftcode", url: "https://silverpalacetools.com/vi/code" }
    ],
    more: [
      { label: "Đội hình", url: "https://silverpalacetools.com/vi/team-comps" },
      { label: "Pull Plan", url: "https://silverpalacetools.com/vi/pull-plan" },
      { label: "Planner", url: "https://silverpalacetools.com/vi/planner" },
      { label: "Quay thử", url: "https://silverpalacetools.com/vi/gacha-simulator" },
      { label: "Hướng dẫn", url: "https://silverpalacetools.com/vi/guides" },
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
      { label: "Bản đồ", url: "https://silverpalacewikivietnam.com/map" },
      { label: "Vụ án", url: "https://silverpalacewikivietnam.com/cases" },
      { label: "Tracker", url: "https://silverpalacewikivietnam.com/tracker" },
      { label: "Tier List", url: "https://silverpalacewikivietnam.com/tier-list" },
      { label: "Giftcode", url: "https://silverpalacewikivietnam.com/codes" }
    ],
    more: [
      { label: "Đội hình", url: "https://silverpalacewikivietnam.com/best-teams" },
      { label: "Nhân vật", url: "https://silverpalacewikivietnam.com/characters" },
      { label: "Build", url: "https://silverpalacewikivietnam.com/builds" },
      { label: "Tra UID", url: "https://silverpalacewikivietnam.com/showcase" },
      { label: "Quay thử", url: "https://silverpalacewikivietnam.com/gacha-simulator" },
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
                title: "Mở cài đặt Việt hóa, Font & UID ngay trong Silvernia Launcher",
                onClick: () => useStore$1.getState().setPage("frame"),
                children: "Việt hóa"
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
lang_init_old = '        const preference = localStorage.getItem("modulus.ui.language");\n        useStore$1.getState().setLang(preference === "en" || preference === "zh" ? preference : lang);'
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
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "brand-sub", children: "SILVER PALACE · MFG 6×" })
      ] })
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
bili_old = 'function isBiliPak(stem2) {\n  return stem2.toLowerCase() === BILI_PAK_STEM.toLowerCase();\n}'
bili_new = 'function isBiliPak() {\n  return false;\n}'
if bili_old.replace("\n", nl) in js:
    js = js.replace(bili_old.replace("\n", nl), bili_new.replace("\n", nl), 1)

# 2k-9. Zero-conflict hotkey defaults in renderer (mirrors main.cjs):
# 2k-10. Quick Config & Mod List Snapshots panel inside RestorePage$1 (idempotent)
snap_panel_fn = '''function ModSnapshotsPanel({ running, hasGame }) {
  const [items, setItems] = reactExports.useState([]);
  const [dir, setDir] = reactExports.useState("");
  const [label, setLabel] = reactExports.useState("");
  const [busy, setBusy] = reactExports.useState(false);
  const [armRestore, setArmRestore] = reactExports.useState("");
  const [armDel, setArmDel] = reactExports.useState("");
  const load = reactExports.useCallback(async () => {
    if (!window.silver?.backupList) return;
    const r = await window.silver.backupList().catch(() => null);
    if (r?.ok && r.value) {
      setItems(Array.isArray(r.value.items) ? r.value.items : []);
      if (r.value.dir) setDir(r.value.dir);
    }
  }, []);
  reactExports.useEffect(() => { void load(); }, [load]);
  reactExports.useEffect(() => {
    if (!armRestore && !armDel) return;
    const tm = setTimeout(() => { setArmRestore(""); setArmDel(""); }, 4000);
    return () => clearTimeout(tm);
  }, [armRestore, armDel]);
  const doCreate = async () => {
    if (!window.silver?.backupCreate || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.backupCreate({ label: label.trim() });
      if (r?.ok && r.value) {
        setItems(Array.isArray(r.value.items) ? r.value.items : []);
        if (r.value.dir) setDir(r.value.dir);
        setLabel("");
        useStore.getState().showToast("ok", `Đã tạo bản sao lưu «${r.value.created?.label || r.value.created?.id}» (${r.value.created?.fileCount || 0} tệp, ${r.value.created?.enabledModCount || 0} mod đang bật).`, 3200);
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Tạo bản sao lưu thất bại.", 3200);
      }
    } finally { setBusy(false); }
  };
  const doRestoreSnap = async (id) => {
    if (!window.silver?.backupRestore || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.backupRestore({ id });
      if (r?.ok && r.value) {
        setItems(Array.isArray(r.value.items) ? r.value.items : []);
        const v = r.value;
        const missNote = Array.isArray(v.missingMods) && v.missingMods.length ? ` · thiếu ${v.missingMods.length} mod cũ` : "";
        useStore.getState().showToast("ok", `Đã khôi phục ${v.restoredFiles} tệp (bật ${v.toggledOn}, tắt ${v.toggledOff} mod${missNote}). Đã tự tạo bản an toàn trước khi khôi phục!`, 4800);
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || r?.error?.message?.zh || "Khôi phục thất bại.", 3800);
      }
    } finally { setBusy(false); }
  };
  const doDeleteSnap = async (id) => {
    if (!window.silver?.backupDelete || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.backupDelete({ id });
      if (r?.ok && r.value) {
        setItems(Array.isArray(r.value.items) ? r.value.items : []);
        useStore.getState().showToast("ok", "Đã xóa bản sao lưu.", 2000);
      }
    } finally { setBusy(false); }
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Sao lưu nhanh cấu hình & danh sách mod",
    en: "SNAPSHOTS",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(History, { size: 15 }),
    aside: /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
      size: "sm",
      variant: "obsidian",
      onClick: () => void window.silver?.backupOpenDir?.(),
      title: dir || "Mở thư mục bản sao lưu",
      children: [/* @__PURE__ */ jsxRuntimeExports.jsx(FolderOpen, { size: 13 }), " Mở thư mục"]
    }),
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("p", {
        className: "lead",
        children: "Lưu tức thì Engine.ini, GameUserSettings.ini, ReShade.ini, phím tắt FreeCam/AutoReload và danh sách mod đang bật (chỉ vài KB, mất < 0.1s). Khi khôi phục sẽ tự tạo 1 bản an toàn trước."
      }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
        style: { display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap", margin: "10px 0 12px" },
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("input", {
            type: "text",
            value: label,
            maxLength: 80,
            placeholder: "Ghi chú nhanh (ví dụ: Trước khi cập nhật game)",
            onChange: (e) => setLabel(e.target.value),
            onKeyDown: (e) => { if (e.key === "Enter") void doCreate(); },
            className: "sp-mini-input",
            style: { flex: "1 1 240px", minWidth: "180px" }
          }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
            size: "sm",
            variant: "gold",
            disabled: busy || !hasGame,
            onClick: () => void doCreate(),
            children: [/* @__PURE__ */ jsxRuntimeExports.jsx(Save, { size: 13 }), " Sao lưu ngay"]
          })
        ]
      }),
      items.length > 0 ? items.map((snap) => {
        const dt = snap.createdAt ? new Date(snap.createdAt).toLocaleString("vi-VN") : snap.id;
        const kb = Math.max(1, Math.round((snap.totalBytes || 0) / 1024));
        return /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
          title: snap.label || snap.id,
          hint: `${dt} · ${snap.fileCount || 0} tệp (${kb} KB) · ${snap.enabledModCount || 0} mod đang bật`,
          children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
            style: { display: "flex", alignItems: "center", gap: "6px" },
            children: [
              /* @__PURE__ */ jsxRuntimeExports.jsxs(Btn$1, {
                size: "sm",
                variant: armRestore === snap.id ? "gold" : "obsidian",
                disabled: busy || !hasGame || running,
                title: running ? "Hãy thoát game trước khi khôi phục" : "Khôi phục bản sao lưu này (tự lưu bản hiện tại trước)",
                onClick: () => {
                  if (armRestore !== snap.id) { setArmRestore(snap.id); setArmDel(""); return; }
                  setArmRestore("");
                  void doRestoreSnap(snap.id);
                },
                children: [/* @__PURE__ */ jsxRuntimeExports.jsx(RotateCcw, { size: 13 }), armRestore === snap.id ? " Xác nhận?" : " Khôi phục"]
              }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
                type: "button",
                className: "sw-icon is-danger",
                disabled: busy,
                title: armDel === snap.id ? "Bấm lần nữa để xóa bản sao lưu" : "Xóa bản sao lưu này",
                style: armDel === snap.id ? { padding: "0 8px", width: "auto", fontSize: "11px", fontWeight: 700, background: "rgba(214,72,72,0.34)", borderColor: "rgba(245,110,110,0.85)", color: "#ffd0d0" } : void 0,
                onClick: () => {
                  if (armDel !== snap.id) { setArmDel(snap.id); setArmRestore(""); return; }
                  setArmDel("");
                  void doDeleteSnap(snap.id);
                },
                children: armDel === snap.id ? "Xóa?" : /* @__PURE__ */ jsxRuntimeExports.jsx(Trash2, { size: 14 })
              })
            ]
          })
        }, snap.id);
      }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
        title: "Chưa có bản sao lưu nhanh nào",
        hint: "Nhấn «Sao lưu ngay» trước khi cập nhật game hoặc thử mod mới để dễ quay lại."
      })
    ]
  });
}
'''
if 'function ModSnapshotsPanel(' not in js:
    _rp_pos = js.find('function RestorePage$1()')
    assert _rp_pos > 0, "RestorePage$1 anchor not found"
    js = js[:_rp_pos] + snap_panel_fn.replace("\n", nl) + js[_rp_pos:]
if 'ModSnapshotsPanel, {' not in js:
    _m_rec = re.search(r'(\s*/\* @__PURE__ \*/ jsxRuntimeExports\.jsxs\(Panel\$1, \{ title: t2\("中断安装回滚",)', js)
    assert _m_rec, "RestorePage recovery panel anchor not found"
    _snap_use = nl + '    /* @__PURE__ */ jsxRuntimeExports.jsx(ModSnapshotsPanel, { running: !!status.running, hasGame: !!status.game }),'
    js = js[:_m_rec.start()] + _snap_use + js[_m_rec.start():]

#   - AutoReload live keys: F12/F10 (avoids Silver Palace Photo Mode F6 & 11 Workshop F7 wardrobe menus)
#   - DLSS 5 NR toggle: End (VK 35, avoids Silver Palace Photo Mode F6 & Insert)
#   - Mod Overlay: Alt+O (VK 79, avoids Alt+W when holding Alt cursor + walking)
for _old, _new in [
    ('const DEFAULT_LIVE_KEYS = { toggle: "F7", reload: "F10" };', 'const DEFAULT_LIVE_KEYS = { toggle: "F12", reload: "F10" };'),
    ('const DEFAULT_LIVE_KEYS = { toggle: "F6", reload: "F10" };', 'const DEFAULT_LIVE_KEYS = { toggle: "F12", reload: "F10" };'),
    ('const DEFAULT_OVERLAY_KEY = "87,0,0,1";', 'const DEFAULT_OVERLAY_KEY = "79,0,0,1";'),
    ('nrToggleKey: "117,0,0,0",', 'nrToggleKey: "35,0,0,0",'),
    ('nrToggleKey: "45,0,0,0",', 'nrToggleKey: "35,0,0,0",'),
    ('// F6 (default NRToggleKey in dlss5-nr)', '// End (default NRToggleKey; avoids Silver Palace Photo Mode F6 & Insert)'),
    ('// Insert (default NRToggleKey; avoids Silver Palace Photo Mode F6)', '// End (default NRToggleKey; avoids Silver Palace Photo Mode F6 & Insert)'),
    ('mặc định F6, nhấp để đổi', 'mặc định End, nhấp để đổi'),
    ('mặc định Insert, nhấp để đổi', 'mặc định End, nhấp để đổi'),
    ('按 Backspace 恢复 Alt+W。', '按 Backspace 恢复 Alt+O。'),
    ('khôi phục Alt+W.', 'khôi phục Alt+O.'),
    ('并启用 Alt+W。', '并启用 Alt+O。'),
    ('và bật Alt+W.', 'và bật Alt+O.'),
    ('["F8", "F4", "F3", "F2"]', '["F12", "F8", "F9", "F11"]'),
]:
    if _old in js:
        js = js.replace(_old, _new)

js_path.write_text(js, "utf8")
print("Patched localized-index-BKBZt0e8.js (Silvernia Launcher v1.7.6: Silver Palace only, VI-only, no Azur/Quark/PikPak/Bilibili + MFG 6x + FastLaunch + Multi-Source Workshop + In-Game Mod Queue + Priority + Conflicts + ASI/Lua/INI)")

import sys as _sys
_tb_dir = str(Path(__file__).resolve().parent)
if _tb_dir not in _sys.path:
    _sys.path.insert(0, _tb_dir)
import aurora_suite as _aurora_suite
preload_dst.write_text(_aurora_suite.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_aurora_suite.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_aurora_suite.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import ux_polish as _ux_polish
preload_dst.write_text(_ux_polish.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_ux_polish.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_ux_polish.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import fps_osd as _fps_osd
preload_dst.write_text(_fps_osd.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_fps_osd.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_fps_osd.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import workshop_ux as _workshop_ux
js_path.write_text(_workshop_ux.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import security_hardening as _sec
preload_dst.write_text(_sec.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_sec.apply_main(cjs_path.read_text("utf8")), "utf8")
import auto_repair as _auto_repair
preload_dst.write_text(_auto_repair.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_auto_repair.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_auto_repair.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import agent_bridge as _agent_bridge
preload_dst.write_text(_agent_bridge.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_agent_bridge.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_agent_bridge.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import smart_detect as _smart_detect
preload_dst.write_text(_smart_detect.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_smart_detect.apply_main(cjs_path.read_text("utf8")), "utf8")
import github_star as _github_star
preload_dst.write_text(_github_star.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_github_star.apply_main(cjs_path.read_text("utf8")), "utf8")
import auto_updater as _auto_updater
preload_dst.write_text(_auto_updater.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_auto_updater.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_auto_updater.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import vfx_engine as _vfx_engine
js_path.write_text(_vfx_engine.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import polish_vi as _polish_vi
_polish_vi.polish_main(cjs_path)
_polish_vi.polish_renderer(js_path)
import clipboard_paths as _clipboard_paths
preload_dst.write_text(_clipboard_paths.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_clipboard_paths.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_clipboard_paths.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import workshop_detail as _workshop_detail
preload_dst.write_text(_workshop_detail.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_workshop_detail.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_workshop_detail.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import diag_accuracy as _diag_accuracy
preload_dst.write_text(_diag_accuracy.apply_preload(preload_dst.read_text("utf8")), "utf8")
cjs_path.write_text(_diag_accuracy.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_diag_accuracy.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import locale_fixes as _locale_fixes
js_path.write_text(_locale_fixes.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
import i18n_multi as _i18n_multi
cjs_path.write_text(_i18n_multi.apply_main(cjs_path.read_text("utf8")), "utf8")
js_path.write_text(_i18n_multi.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
js_path.write_text(_github_star.apply_renderer(js_path.read_text("utf8"), nl), "utf8")
