from pathlib import Path
import re

# Known SHA-256 hashes of the VRAM-bypass patched add-ons
PATCHED_MFG_SHA256 = "87a6141ca3d2f95a734f30c585a32a61b66d0e21f380b413a73807f4a96bf060"
PATCHED_NR_SHA256  = "dfb4f167e9fb7e56a3fa9a9637e2469c1fc7fdb08fa06484f8857c7fde06360b"

# === 0. Patch out/preload/index.cjs -> localized-preload.cjs ===
preload_src = Path("out/preload/index.cjs")
preload_dst = Path("localized-preload.cjs")
pre = preload_src.read_text("utf8")

old_pre_t = 'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
new_pre_t = (
    'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
    'installMfg6x:"sp:toolbox:install-mfg6x",'
    'uninstallMfg6x:"sp:toolbox:uninstall-mfg6x",'
    'setRayTracing:"sp:toolbox:set-ray-tracing",'
    'fastLaunch:"sp:toolbox:fast-launch",'
)
if 'fastLaunch:' not in pre:
    if 'installMfg6x:' in pre:
        pre = pre.replace('setRayTracing:"sp:toolbox:set-ray-tracing",', 'setRayTracing:"sp:toolbox:set-ray-tracing",fastLaunch:"sp:toolbox:fast-launch",', 1)
    else:
        assert pre.count(old_pre_t) == 1, f"preload t anchor count: {pre.count(old_pre_t)}"
        pre = pre.replace(old_pre_t, new_pre_t, 1)

old_pre_w = 'setFreeCamDither:e=>s(t.setFreeCamDither,e),'
new_pre_w = (
    'setFreeCamDither:e=>s(t.setFreeCamDither,e),'
    'installMfg6x:()=>s(t.installMfg6x),'
    'uninstallMfg6x:()=>s(t.uninstallMfg6x),'
    'setRayTracing:e=>s(t.setRayTracing,e),'
    'fastLaunch:()=>s(t.fastLaunch),'
)
if 'fastLaunch:()=>' not in pre:
    if 'installMfg6x:()=>' in pre:
        pre = pre.replace('setRayTracing:e=>s(t.setRayTracing,e),', 'setRayTracing:e=>s(t.setRayTracing,e),fastLaunch:()=>s(t.fastLaunch),', 1)
    else:
        assert pre.count(old_pre_w) == 1, f"preload w anchor count: {pre.count(old_pre_w)}"
        pre = pre.replace(old_pre_w, new_pre_w, 1)

preload_dst.write_text(pre, "utf8")
print("Patched localized-preload.cjs with MFG 6x installer & Ray Tracing IPC bridges")

# === 1. Patch localized-index.cjs (Main process) ===
cjs_path = Path("localized-index.cjs")
cjs = cjs_path.read_text("utf8")

# 1a. Extend Ef schema & Lt defaults (Silver settings)
old_ef = 'compatPanel:p.z.boolean()}).strict(),Lt={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,'
new_ef = 'compatPanel:p.z.boolean(),mfgUnlock:p.z.boolean().optional(),mfgMultiplier:p.z.number().int().min(2).max(6).optional(),mfgDynamic:p.z.boolean().optional()}).strict(),Lt={frameGen:!1,nr:!0,fgEngine:"xess",fgMultiplier:2,fgDynamic:!1,mfgUnlock:!1,mfgMultiplier:6,mfgDynamic:!0,'
if new_ef not in cjs:
    assert cjs.count(old_ef) == 1, f"Ef anchor count: {cjs.count(old_ef)}"
    cjs = cjs.replace(old_ef, new_ef, 1)

# 1b. Extend mp(a) to read [RenoDX.MFGUnlock]
old_mp = 'const c=t("FGStats","Csv");return c!==void 0&&(e.csv=c==="1"),'
new_mp = 'const mu=t("RenoDX.MFGUnlock","Enabled");mu!==void 0&&(e.mfgUnlock=mu==="1");const mm=t("RenoDX.MFGUnlock","ForceMultiplier")??t("RenoDX.MFGUnlock","MaxCount");mm&&/^[2-6]$/.test(mm)&&(e.mfgMultiplier=Number(mm));const md=t("RenoDX.MFGUnlock","DynamicMFG");md!==void 0&&(e.mfgDynamic=md==="1");const c=t("FGStats","Csv");return c!==void 0&&(e.csv=c==="1"),'
if 'RenoDX.MFGUnlock","ForceMultiplier' not in cjs:
    assert cjs.count(old_mp) == 1, f"mp anchor count: {cjs.count(old_mp)}"
    cjs = cjs.replace(old_mp, new_mp, 1)

# 1c. Extend yp() to update [RenoDX.MFGUnlock] when present in ReShade.ini or explicitly toggled
old_yp = 'h=_e(h,"OVERLAY",{Language:t==="en"?"en-US":"zh-CN"}),yd(h)}'
new_yp = (
    'h=_e(h,"OVERLAY",{Language:t==="en"?"en-US":"zh-CN"}),'
    '(e.mfgUnlock!==void 0&&(/\\[RenoDX\\.MFGUnlock\\]/i.test(h)||e.mfgUnlock))&&('
    'h=_e(h,"RenoDX.MFGUnlock",{'
    'Enabled:sc(!!e.mfgUnlock),'
    'ForceMultiplier:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'MaxCount:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'DynamicMaxMultiplier:String(Math.max(2,Math.min(6,Number(e.mfgMultiplier)||6))),'
    'DynamicMFG:sc(e.mfgDynamic!==!1),'
    '...(Fe(h,"RenoDX.MFGUnlock","BlackwellFrameworkKernels")===void 0?{BlackwellFrameworkKernels:"1",TemporalFix:"1",BoundaryArtifactMitigationMode:"1",AdaptiveQualityProfile:"3",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2",DlssFrameGenerationPreset:"2",DynamicTargetFPS:"0",RuntimeSelectionMode:"1"}:{})'
    '})),'
    'yd(h)}'
)
if 'RenoDX.MFGUnlock' not in cjs[cjs.index('function yp('):cjs.index('async function ai(')]:
    assert cjs.count(old_yp) == 1, f"yp anchor count: {cjs.count(old_yp)}"
    cjs = cjs.replace(old_yp, new_yp, 1)
else:
    cjs = cjs.replace('RuntimeSelectionMode:"0"}:{})', 'RuntimeSelectionMode:"1"}:{})', 1)

# 1d. Register new channel names in J and IPC handlers
old_j = 'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
new_j = (
    'setFreeCamDither:"sp:toolbox:set-freecam-dither",'
    'installMfg6x:"sp:toolbox:install-mfg6x",'
    'uninstallMfg6x:"sp:toolbox:uninstall-mfg6x",'
    'setRayTracing:"sp:toolbox:set-ray-tracing",'
    'fastLaunch:"sp:toolbox:fast-launch",'
)
if 'fastLaunch:"sp:toolbox:fast-launch"' not in cjs:
    if 'installMfg6x:"sp:toolbox:install-mfg6x"' in cjs:
        cjs = cjs.replace('setRayTracing:"sp:toolbox:set-ray-tracing",', 'setRayTracing:"sp:toolbox:set-ray-tracing",fastLaunch:"sp:toolbox:fast-launch",', 1)
    else:
        assert cjs.count(old_j) == 1, f"J anchor count: {cjs.count(old_j)}"
        cjs = cjs.replace(old_j, new_j, 1)

old_ipc = 't(J.setFreeCamDither,o=>a.core.setFreeCamDither(p.z.boolean().parse(o))),'
new_ipc = (
    't(J.setFreeCamDither,o=>a.core.setFreeCamDither(p.z.boolean().parse(o))),'
    't(J.installMfg6x,()=>a.core.installMfg6x()),'
    't(J.uninstallMfg6x,()=>a.core.uninstallMfg6x()),'
    't(J.setRayTracing,o=>a.core.setRayTracing(p.z.boolean().parse(o))),'
    't(J.fastLaunch,()=>a.core.fastLaunch()),'
)
if 't(J.fastLaunch,' not in cjs:
    if 't(J.installMfg6x,' in cjs:
        cjs = cjs.replace('t(J.setRayTracing,o=>a.core.setRayTracing(p.z.boolean().parse(o))),', 't(J.setRayTracing,o=>a.core.setRayTracing(p.z.boolean().parse(o))),t(J.fastLaunch,()=>a.core.fastLaunch()),', 1)
    else:
        assert cjs.count(old_ipc) == 1, f"IPC bind anchor count: {cjs.count(old_ipc)}"
        cjs = cjs.replace(old_ipc, new_ipc, 1)

# 1e. Extend status() defaults & return object with mfgAddon, mfgPatched, mfgBundled, mfgHasBackup, rayTracing, fastLaunchBundled
old_st_def_orig = 'dlss5Engine:s.engine,dlss5MaxMultiplier:s.maxMultiplier};'
old_st_def_v1   = 'dlss5Engine:s.engine,dlss5MaxMultiplier:s.maxMultiplier,mfgAddon:!1};'
old_st_def_v2   = 'dlss5Engine:s.engine,dlss5MaxMultiplier:s.maxMultiplier,mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null};'
new_st_def = (
    'dlss5Engine:s.engine,dlss5MaxMultiplier:s.maxMultiplier,'
    'mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,fastLaunchBundled:!1};'
)
if 'fastLaunchBundled:!1};' not in cjs:
    if old_st_def_v2 in cjs:
        cjs = cjs.replace(old_st_def_v2, new_st_def, 1)
    elif old_st_def_v1 in cjs:
        cjs = cjs.replace(old_st_def_v1, new_st_def, 1)
    else:
        assert cjs.count(old_st_def_orig) == 1, f"status def anchor count: {cjs.count(old_st_def_orig)}"
        cjs = cjs.replace(old_st_def_orig, new_st_def, 1)

# Inject `mfgInfo` computation right before `return{...o,game:` and suppress false `outdated` when mfgPatched
old_st_body = (
    'const{root:r,layout:c}=this.game,d=await ht(this.deps.processes??qa).catch(()=>!0),'
    'h=await this.dlss5.status(c.binDir).catch(()=>"broken"),u=await bs(c.binDir).catch(()=>Lt);'
    'return{...o,'
)
new_st_body = (
    'const{root:r,layout:c}=this.game,d=await ht(this.deps.processes??qa).catch(()=>!0),'
    'h=await this.dlss5.status(c.binDir).catch(()=>"broken"),u=await bs(c.binDir).catch(()=>Lt),'
    '_mi=await this._mfgStatus(r,c.binDir).catch(()=>({mfgAddon:!1,mfgPatched:!1,mfgBundled:!1,mfgHasBackup:!1,rayTracing:null,fastLaunchBundled:!1}));'
    'return{...o,'
)
if '_mi=await this._mfgStatus(' not in cjs:
    assert cjs.count(old_st_body) == 1, f"status body anchor count: {cjs.count(old_st_body)}"
    cjs = cjs.replace(old_st_body, new_st_body, 1)
elif 'rayTracing:null}));' in cjs:
    cjs = cjs.replace('rayTracing:null}));', 'rayTracing:null,fastLaunchBundled:!1}));', 1)

old_outdated = 'outdated:n.dlss5&&h==="installed"?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
new_outdated = 'outdated:n.dlss5&&h==="installed"&&!_mi.mfgPatched?await this.dlss5.outdated(this.paths()).catch(()=>!1):!1,'
if '!_mi.mfgPatched?' not in cjs:
    assert cjs.count(old_outdated) == 1, f"outdated anchor count: {cjs.count(old_outdated)}"
    cjs = cjs.replace(old_outdated, new_outdated, 1)

old_st_ret_v1   = 'freeCamDither:await dh(r).catch(()=>!1),mfgAddon:await A(l.join(c.binDir,"renodx-mfgunlock.addon64")).catch(()=>!1),'
old_st_ret_orig = 'freeCamDither:await dh(r).catch(()=>!1),'
new_st_ret = 'freeCamDither:await dh(r).catch(()=>!1),..._mi,'
if ',..._mi,' not in cjs:
    if old_st_ret_v1 in cjs:
        cjs = cjs.replace(old_st_ret_v1, new_st_ret, 1)
    else:
        assert cjs.count(old_st_ret_orig) == 1, f"status ret anchor count: {cjs.count(old_st_ret_orig)}"
        cjs = cjs.replace(old_st_ret_orig, new_st_ret, 1)

# 1f. Add core methods: _mfgSha256, _mfgWalk, _mfgStatus, installMfg6x, uninstallMfg6x, setRayTracing
mfg_methods = f'''async _mfgSha256(e){{const t=await f.readFile(e);return se.createHash("sha256").update(t).digest("hex")}}async _mfgWalk(e,t=""){{const s=await f.readdir(e,{{withFileTypes:!0}}),i=[];for(const n of s){{const o=t?`${{t}}/${{n.name}}`:n.name,r=l.join(e,n.name);n.isDirectory()?i.push(...await this._mfgWalk(r,o)):n.isFile()&&i.push(o)}}return i}}async _mfgStatus(e,t){{const s=l.join(t,"renodx-mfgunlock.addon64"),i=l.join(t,"dlss5-nr.addon64"),n=await A(s).catch(()=>!1),o=!!this.deps.resourcesDir&&await A(l.join(this.deps.resourcesDir,"mfg6x","SilverPalace","Binaries","Win64","renodx-mfgunlock.addon64")).catch(()=>!1),r=await A(l.join(e,"_Backups","latest-mfg6x-backup.txt")).catch(()=>!1);let c=!1;if(n){{const h=await this._mfgSha256(s).catch(()=>"");if(h==="{PATCHED_MFG_SHA256}"){{if(await A(i).catch(()=>!1)){{const u=await this._mfgSha256(i).catch(()=>"");c=u==="{PATCHED_NR_SHA256}"}}else c=!0}}}}let d=null;const m=l.join(e,"SilverPalace","Saved","Config","WindowsClient","GameUserSettings.ini");if(await A(m).catch(()=>!1)){{const h=await f.readFile(m,"utf8").catch(()=>"");d=/^r\\.RayTracing\\.EnableinGame\\s*=\\s*True\\b/im.test(h)||/^sg\\.RayTracingQuality\\s*=\\s*[1-9]/im.test(h)}}return{{mfgAddon:n,mfgPatched:c,mfgBundled:o,mfgHasBackup:r,rayTracing:d,fastLaunchBundled:!!this.deps.resourcesDir&&await A(l.join(this.deps.resourcesDir,"scripts","FastLaunch-SilverPalace.ps1")).catch(()=>!1)}}}}async installMfg6x(){{const e=this.requireGame();if(!this.deps.resourcesDir)throw new R("missing-payload","缺少内置资源目录，无法安装 MFG 6×。","Bundled resources folder is unavailable.");const t=l.join(this.deps.resourcesDir,"mfg6x");if(!await A(t).catch(()=>!1))throw new R("missing-payload","未找到内置 MFG 6× 组件包（resources\\\\silver\\\\mfg6x）。","Bundled MFG 6x payload was not found in resources\\\\silver\\\\mfg6x.");if(await ht(this.deps.processes??qa).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再安装 MFG 6×。","Hãy đóng game Silver Palace trước khi cài MFG 6×.");const s=e.root,i=e.layout.binDir,n=await A(l.join(i,"nvngx_dlssnr.dll")).catch(()=>!1)||await A(l.join(i,"dlss5-nr.addon64")).catch(()=>!1),o=(await this._mfgWalk(t)).filter(v=>n||!v.toLowerCase().endsWith("dlss5-nr.addon64")),r=new Date().toISOString().replace(/[-:T]/g,"").slice(0,14),c=l.join(s,"_Backups"),d=l.join(c,`Before-MFG6x-${{r}}`),h=[],u=[];await f.mkdir(d,{{recursive:!0}});for(const v of o){{const g=l.join(s,...v.split("/"));if(await A(g).catch(()=>!1)){{const k=l.join(d,...v.split("/"));await f.mkdir(l.dirname(k),{{recursive:!0}}),await f.copyFile(g,k),h.push(v)}}else u.push(v)}}for(const v of["SilverPalace/Binaries/Win64/ReShade.ini","SilverPalace/Binaries/Win64/sp-dlss5-install.json"]){{const g=l.join(s,...v.split("/"));if(await A(g).catch(()=>!1)){{const k=l.join(d,...v.split("/"));await f.mkdir(l.dirname(k),{{recursive:!0}}),await f.copyFile(g,k),h.push(v)}}}}await f.writeFile(l.join(d,"backup-manifest.json"),JSON.stringify({{timestamp:r,gameDir:s,backedUp:h,addedFiles:u}},null,2),"utf8"),await f.writeFile(l.join(c,"latest-mfg6x-backup.txt"),d,"utf8");for(const v of o){{const g=l.join(t,...v.split("/")),k=l.join(s,...v.split("/"));await f.mkdir(l.dirname(k),{{recursive:!0}}),await f.copyFile(g,k)}}const m=l.join(i,"ReShade.ini");let x=await A(m).catch(()=>!1)?await Oe(m):"";x=_e(x,"RenoDX.DLSS5",{{NeuralUplift:"1",NRFrameGen:"0",NRHookPoint:"0",NRPasses:"2",NRResolutionScale:"0.65",NRStyle:"1",NRIntensity:"1",NRVramBuffering:"0"}}),x=_e(x,"RenoDX.MFGUnlock",{{Enabled:"1",ForceMultiplier:"6",MaxCount:"6",DynamicMaxMultiplier:"6",DynamicMFG:"1",DynamicTargetFPS:"0",RuntimeSelectionMode:"1",BlackwellFrameworkKernels:"1",TemporalFix:"1",AdaptiveQualityProfile:"3",BoundaryArtifactMitigationMode:"1",DlssFrameGenerationPreset:"2",ExperimentalAdaptiveQuality:"1",LatencyGuardMode:"2"}}),await pe(m,yd(x));const y=l.join(i,"sp-dlss5-install.json");if(await A(y).catch(()=>!1)){{try{{const v=JSON.parse(await f.readFile(y,"utf8"));if(Array.isArray(v.files)){{const g=l.join(s,"Engine","Plugins","SilverPalace","StreamlineCore","Binaries","ThirdParty","Win64");let k=!1;for(const S of v.files){{const b=S.scope==="game"?l.join(i,S.name):S.scope==="streamline"?l.join(g,S.name):null;if(b&&await A(b).catch(()=>!1)){{const w=await this._mfgSha256(b);S.sha256!==w&&(S.sha256=w,k=!0)}}}}k&&await f.writeFile(y,JSON.stringify(v,null,4)+"\\n","utf8")}}}}catch{{}}}}return this.deps.log(O("已安装 MFG 6× + DLSS 5 NR 显存解锁补丁（Streamline 2.14.16 / DLSS 310.9.16），原文件已备份至 _Backups。","Đã cài MFG 6× + bỏ giới hạn VRAM DLSS 5 NR (Streamline 2.14.16 / DLSS 310.9.16). Tệp gốc đã được sao lưu trong _Backups.")),this.status()}}async uninstallMfg6x(){{const e=this.requireGame();if(await ht(this.deps.processes??qa).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再卸载 MFG 6×。","Hãy đóng game Silver Palace trước khi gỡ MFG 6×.");const t=e.root,s=e.layout.binDir,i=l.join(t,"_Backups"),n=l.join(i,"latest-mfg6x-backup.txt");let o="";if(await A(n).catch(()=>!1))o=(await f.readFile(n,"utf8")).trim();if(!o||!await A(o).catch(()=>!1)){{const d=await f.readdir(i,{{withFileTypes:!0}}).catch(()=>[]),h=d.filter(u=>u.isDirectory()&&u.name.startsWith("Before-MFG6x-")).map(u=>u.name).sort().reverse()[0];h&&(o=l.join(i,h))}}const r=o?l.join(o,"backup-manifest.json"):"";if(r&&await A(r).catch(()=>!1)){{const d=JSON.parse(await f.readFile(r,"utf8"));for(const h of d.backedUp??[]){{const u=l.join(o,...h.split("/")),m=l.join(t,...h.split("/"));await A(u).catch(()=>!1)&&(await f.mkdir(l.dirname(m),{{recursive:!0}}),await f.copyFile(u,m))}}for(const h of d.addedFiles??[]){{const u=l.join(t,...h.split("/"));await f.rm(u,{{force:!0}}).catch(()=>{{}})}}await f.rm(n,{{force:!0}}).catch(()=>{{}})}}else{{await f.rm(l.join(s,"renodx-mfgunlock.addon64"),{{force:!0}}).catch(()=>{{}}),await f.rm(l.join(s,"MFGAdaUnlock.ini"),{{force:!0}}).catch(()=>{{}});const d=l.join(s,"ReShade.ini");if(await A(d).catch(()=>!1)){{const h=_e(await Oe(d),"RenoDX.MFGUnlock",{{Enabled:"0"}});await pe(d,yd(h))}}}}return this.deps.log(O("已卸载 MFG 6× 并恢复原文件备份。","Đã gỡ MFG 6× và khôi phục tệp gốc từ bản sao lưu.")),this.status()}}async setRayTracing(e){{const t=this.requireGame();if(await ht(this.deps.processes??qa).catch(()=>!1))throw new R("running","请先关闭《白银之城》游戏后再修改光线追踪设置。","Hãy đóng game Silver Palace trước khi đổi cài đặt Ray Tracing.");const s=l.join(t.root,"SilverPalace","Saved"),i=l.join(s,"Config","WindowsClient","GameUserSettings.ini"),n=l.join(s,"LocalCache","GraphicsQuality.json");if(!await A(i).catch(()=>!1))throw new R("not-found","未找到 GameUserSettings.ini，请先启动一次游戏生成配置文件。","Không tìm thấy GameUserSettings.ini. Hãy mở game ít nhất một lần trước.");let o=await f.readFile(i,"utf8");o=/^sg\\.RayTracingQuality=\\d+/m.test(o)?o.replace(/^sg\\.RayTracingQuality=\\d+/m,`sg.RayTracingQuality=${{e?3:0}}`):o.replace(/^\\[ScalabilityGroups\\]\\r?\\n/m,`$&sg.RayTracingQuality=${{e?3:0}}\\r\\n`),o=/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im.test(o)?o.replace(/^r\\.RayTracing\\.EnableinGame=(?:True|False)/im,`r.RayTracing.EnableinGame=${{e?"True":"False"}}`):`${{o.trimEnd()}}\\r\\n\\r\\n[RayTracing]\\r\\nr.RayTracing.EnableinGame=${{e?"True":"False"}}\\r\\n`,await f.writeFile(i,o,"utf8");if(await A(n).catch(()=>!1)){{let r=await f.readFile(n,"utf8");r=r.replace(/("RayTracingEnabled"\\s*:\\s*)(?:true|false)\\b/i,`$1${{e?"true":"false"}}`),await f.writeFile(n,r,"utf8")}}return this.deps.log(e?O("已开启游戏内光线追踪（Ray Tracing）。","Đã bật Ray Tracing trong cấu hình game."):O("已关闭游戏内光线追踪（推荐 8 GB 显存关闭以获得更高基础帧率）。","Đã tắt Ray Tracing trong cấu hình game (khuyến nghị trên GPU 8 GB để tăng FPS nền).")),this.status()}}async fastLaunch(){{const e=this.requireGame();if(await ht(this.deps.processes))throw new R("game-running","游戏已经在运行。","The game is already running.");const t=ta(e),s=await this.resolveLauncher(e);if(this.game!==e)throw new R("invalid-path","游戏已切换，请重新启动。","Game selection changed. Please try again.");if(t)return this.launch();if(!s)throw new R("invalid-path","未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。","On Home, choose the official Launcher.exe for this installation.");const i=this.deps.config.frameSource(e.root),n=e.layout.binDir,o=await this.dlss5.status(n)==="installed";if(ei(i)&&o){{try{{await this.activeTier(),await De(n,async()=>ai(n,await bs(n),this.lang,this.profile),this.deps.processes)}}catch(c){{this.deps.log(O(`启动前写入设置失败：${{c.message}}`,"Không lưu được thiết lập trước khi mở trò chơi. "+String(c.message)))}}await this.filters?.ensureAddon(n).catch(()=>{{}}),await De(n,()=>this.applyReShadeSignature(!1),this.deps.processes).catch(c=>this.deps.log(c instanceof R?c.text:O(String(c),String(c))))}}await this.checkModLoader(e.root);const r=this.deps.resourcesDir?l.join(this.deps.resourcesDir,"scripts","FastLaunch-SilverPalace.ps1"):"";if(!r||!await A(r).catch(()=>!1))return this.launch();const c=l.join(this.deps.dataDir,"FastLaunch.log"),d=me.spawn("powershell.exe",["-NoProfile","-ExecutionPolicy","Bypass","-WindowStyle","Minimized","-File",r,"-GameDir",e.root,"-LauncherExe",s.exe,"-LogFile",c],{{detached:!0,stdio:"ignore",windowsHide:!0}});d.unref(),this.deps.log(O(`已启动快速直进模式（FastLaunch）：${{s.exe}}`,`Đang vào game siêu nhanh (FastLaunch): ${{s.exe}}`));const h=Va((await bs(n)).panelKey);return{{panelKey:ei(i)&&o?ji(h):"",fastLaunch:!0}}}}'''

method_anchor = 'async setFreeCamDither(e){'
if 'async installMfg6x(){' not in cjs:
    assert cjs.count(method_anchor) == 1, f"setFreeCamDither anchor count: {cjs.count(method_anchor)}"
    cjs = cjs.replace(method_anchor, mfg_methods + method_anchor, 1)
else:
    # Idempotent update if re-running on already-patched file
    start = cjs.index('async _mfgSha256(e){')
    end = cjs.index(method_anchor, start)
    cjs = cjs[:start] + mfg_methods + cjs[end:]

cjs_path.write_text(cjs, "utf8")
print("Patched localized-index.cjs with built-in MFG 6x installer, uninstaller, and Ray Tracing toggle")

# === 2. Patch localized-index-DVYq6viX.js (Renderer UI) ===
js_path = Path("localized-index-DVYq6viX.js")
js = js_path.read_text("utf8")

# 2a. Update renderer schema object
old_schema = '  compatPanel: boolean()\n}).strict();'
new_schema = '  compatPanel: boolean(),\n  mfgUnlock: boolean().optional(),\n  mfgMultiplier: number().int().min(2).max(6).optional(),\n  mfgDynamic: boolean().optional()\n}).strict();'
if 'mfgMultiplier: number().int().min(2).max(6)' not in js:
    if old_schema.replace('\n', '\r\n') in js:
        js = js.replace(old_schema.replace('\n', '\r\n'), new_schema.replace('\n', '\r\n'), 1)
    else:
        assert old_schema in js, "renderer schema anchor not found"
        js = js.replace(old_schema, new_schema, 1)

# 2b. HomePage MFG 6x quick switch (replace previous v1 block or insert fresh)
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

# Find and replace cleanly between stock handleFgToggle and ReShade filter HomeSwitch (100% idempotent)
home_start_anchor = '          onChange: (v) => void handleFgToggle(v)\n        }\n      ),'
home_end_anchor   = '      /* @__PURE__ */ jsxRuntimeExports.jsx(\n        HomeSwitch,\n        {\n          label: t2("ReShade 画面滤镜",'
nl = "\r\n" if "\r\n" in js[:5000] else "\n"
hs = home_start_anchor.replace("\n", nl)
he = home_end_anchor.replace("\n", nl)
assert hs in js and he in js, "HomePage start/end anchors not found"
i_hs = js.index(hs) + len(hs)
i_he = js.index(he, i_hs)
js = js[:i_hs] + nl + home_mfg_block.replace("\n", nl) + nl + js[i_he:]

# 2c. Add FramePage$1 action handlers (installMfg6xPack, uninstallMfg6xPack, toggleRayTracing) + upgraded MFG 6x Panel
frame_handlers_anchor = '  const panelKey = keyLabel$1(parseKeySpec$1(s.panelKey), "Home");'
frame_handlers_code = '''  const panelKey = keyLabel$1(parseKeySpec$1(s.panelKey), "Home");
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
  };'''

nl = "\r\n" if "\r\n" in js[:5000] else "\n"
if 'const installMfg6xPack =' not in js:
    assert frame_handlers_anchor in js, "frame_handlers_anchor not found"
    js = js.replace(frame_handlers_anchor, frame_handlers_code.replace("\n", nl), 1)
else:
    h_re = re.compile(r'  const panelKey = keyLabel\$1\(parseKeySpec\$1\(s\.panelKey\), "Home"\);.*?  const toggleRayTracing = async \(next\) => \{.*?\r?\n  \};', re.DOTALL)
    assert h_re.search(js), "existing frame handlers block not found"
    js = h_re.sub(frame_handlers_code.replace("\n", nl), js, count=1)

frame_mfg_panel = '''      (status.mfgAddon || status.mfgBundled) && /* @__PURE__ */ jsxRuntimeExports.jsxs(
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
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "note info", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "note-title", children: t2("使用说明与快捷键", "Hướng dẫn & Phím tắt") }),
              t2(
                "请先安装上方 ReShade DLSS5，再点击「一键安装 MFG 6×」并在游戏内开启原生 DLSS 帧生成。快捷键：Home（ReShade）、Alt+Home（MFG 面板）、Alt+F8（性能监控）、F6（DLSS5 NR）。",
                "Hãy cài ReShade DLSS5 ở trên rồi bấm «Cài MFG 6× + Vá VRAM», sau đó bật DLSS Frame Generation trong game. Phím tắt: Home (ReShade), Alt+Home (bảng MFG), Alt+F8 (overlay FPS), F6 (DLSS5 NR)."
              )
            ] })
          ]
        }
      ),'''

frame_start_anchor = '    status.frameSource === "dlss5" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: ['
frame_end_anchor   = '      /* @__PURE__ */ jsxRuntimeExports.jsxs(\n        Panel$1,\n        {\n          title: t2("ReShade DLSS5 参数调校",'
fs_a = frame_start_anchor.replace("\n", nl)
fe_a = frame_end_anchor.replace("\n", nl)
assert fs_a in js and fe_a in js, "FramePage start/end anchors not found"
i_fs = js.index(fs_a) + len(fs_a)
i_fe = js.index(fe_a, i_fs)
js = js[:i_fs] + nl + frame_mfg_panel.replace("\n", nl) + nl + js[i_fe:]

# 2d. Update OSD preview FPS number on FramePage
old_osd = 'jsxRuntimeExports.jsx("b", { children: s.frameGen ? 58 * s.fgMultiplier : 58 })'
new_osd = 'jsxRuntimeExports.jsx("b", { children: (status.mfgAddon && s.mfgUnlock) ? 58 * (s.mfgMultiplier ?? 6) : s.frameGen ? 58 * s.fgMultiplier : 58 })'
if old_osd in js:
    js = js.replace(old_osd, new_osd, 1)

# 2e. Wire FastLaunch into launchGame() and QuickTuningHud (HomePage)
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
      useStore.getState().setFooter(t("已启动快速直进模式：自动点击开始、死锁自恢复并自动进入 3D 世界。", "Đang vào game siêu nhanh: tự bấm Start, gỡ deadlock và tự vào thế giới 3D."));
      return;
    }
    if (useStore.getState().status?.game?.launchVia === "launcher") {
      useStore.getState().setFooter(t("已打开官方启动器，请在启动器内点击「开始游戏」。", "Đã mở trình khởi chạy chính thức. Nhấn Chơi ở đó."));
      return;
    }'''
if 'window.silver.fastLaunch()' not in js:
    target_lf = old_launch_fn.replace("\n", nl)
    assert target_lf in js, "launchGame anchor not found"
    js = js.replace(target_lf, new_launch_fn.replace("\n", nl), 1)

# Add fastLaunchOn state hook inside QuickTuningHud
qth_anchor = '  const setPage = useStore((s2) => s2.setPage);\n  const dlssReady = usesReShade$1(status.frameSource) && status.dlss5 === "installed";'
qth_new = '  const setPage = useStore((s2) => s2.setPage);\n  const [fastLaunchOn, setFastLaunchOn] = reactExports.useState(() => { try { return localStorage.getItem("sp_fast_launch") !== "0"; } catch { return true; } });\n  const dlssReady = usesReShade$1(status.frameSource) && status.dlss5 === "installed";'
if 'const [fastLaunchOn, setFastLaunchOn]' not in js:
    target_qth = qth_anchor.replace("\n", nl)
    assert target_qth in js, "QuickTuningHud state anchor not found"
    js = js.replace(target_qth, qth_new.replace("\n", nl), 1)

# Add FastLaunch HomeSwitch right after FreeCam HomeSwitch
fc_anchor = '          onChange: (enabled) => void handleFreeCamToggle(enabled)\n        }\n      ),'
fast_switch = '''          onChange: (enabled) => void handleFreeCamToggle(enabled)
        }
      ),
      status.fastLaunchBundled && /* @__PURE__ */ jsxRuntimeExports.jsx(
        HomeSwitch,
        {
          label: t2("快速直进游戏", "Vào game siêu nhanh"),
          hotkey: fastLaunchOn ? t2("自动进3D", "Tự vào 3D") : t2("关闭", "Tắt"),
          hotkeyMuted: !fastLaunchOn,
          hotkeyTitle: t2("自动点击官方启动器「开始游戏」、检测并恢复启动死锁、提升游戏优先级、最小化启动器并自动点击标题页进入 3D 世界", "Tự bấm Start trên Launcher, tự gỡ deadlock khi mở game, nâng ưu tiên CPU, thu nhỏ Launcher và tự bấm CLICK TO START vào thẳng thế giới 3D"),
          onHotkeyClick: () => void ask({
            tone: "info",
            title: t2("快速直进游戏 (FastLaunch)", "Vào game siêu nhanh (FastLaunch)"),
            body: t2(
              "开启后点击「启动白银之城」将自动执行：\\n1. 启动官方启动器并自动点击「开始游戏」\\n2. 自动检测并重试启动死锁（Detours deadlock）\\n3. 游戏窗口出现后自动提升 CPU 优先级并最小化启动器\\n4. 检测到蓝色标题页后自动点击进入 3D 世界",
              "Khi bật, nhấn «Chơi Silver Palace» sẽ tự động:\\n1. Mở Launcher chính thức và tự bấm Start Game\\n2. Tự phát hiện & khởi động lại nếu gặp deadlock lúc mở game\\n3. Nâng ưu tiên CPU lên AboveNormal và thu nhỏ Launcher để giảm tải GPU/VRAM\\n4. Tự bấm CLICK TO START khi vào màn hình tiêu đề để vào thẳng thế giới 3D"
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
      ),'''
if 'status.fastLaunchBundled &&' not in js:
    target_fc = fc_anchor.replace("\n", nl)
    assert target_fc in js, "FreeCam HomeSwitch anchor not found"
    js = js.replace(target_fc, fast_switch.replace("\n", nl), 1)

js_path.write_text(js, "utf8")
print("Patched localized-index-DVYq6viX.js with built-in MFG 6x installer, uninstaller, Ray Tracing, and FastLaunch UI")
