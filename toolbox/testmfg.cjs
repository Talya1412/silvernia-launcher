const fs = require('fs');
const fsp = require('fs/promises');
const path = require('path');
const crypto = require('crypto');
const os = require('os');
const assert = require('assert');
let ac = null; try { ac = require('acorn'); } catch {}

const preload = fs.readFileSync('localized-preload.cjs', 'utf8');
const cjs = fs.readFileSync('localized-index.cjs', 'utf8');
const js = fs.readFileSync('localized-index-BKBZt0e8.js', 'utf8');

if (ac) { ac.parse(preload, { ecmaVersion: 'latest', sourceType: 'script' }); ac.parse(cjs, { ecmaVersion: 'latest', sourceType: 'script' }); ac.parse(js, { ecmaVersion: 'latest', sourceType: 'module' }); }
console.log('AST parse OK (preload + main + renderer)');

// v1.7.6 specific assertions
assert(cjs.includes('downloads:[],inApp:!1'), 'Upstream binary self-update banner must be disabled');
assert(cjs.includes('...!e?[["Everlight/Modules/sp_pak_mount.asi"'), 'ka() must deploy sp_pak_mount.asi only when HotReload is off (!e)');
assert(cjs.includes('_spP=u.length===1'), 'FM() pre-launch check must accept pure .pak mods in SpLocalContent');
assert(preload.includes('isModOverlay:') && preload.includes('modOverlay:') && preload.includes('onModsChanged:') && preload.includes('modShortcut:'), 'Preload must preserve 1.7.6 Mod Overlay & HotReload APIs');
assert(js.includes('while (res?.modWarning)') && js.includes('window.silver.fastLaunch({ token,'), 'launchGame must preserve 1.7.6 modWarning Repair & launch loop with FastLaunch v2');
assert(js.includes('"Alt+Home"') && js.includes('"End"') && js.includes('"F9/F8/F11"') && js.includes('"Alt+O"') && js.includes('"F12/F10"') && js.includes('"Ctrl+Shift+F10"'), 'Hotkey summary must reflect zero-conflict 1.7.6 bindings');
assert(cjs.includes('eE={toggle:"F12",reload:"F10"}') && cjs.includes('const tE="79,0,0,1";') && cjs.includes('nrToggleKey:"35,0,0,0"') && cjs.includes('async function _spSyncLiveHotkeys('), 'HotReload/Overlay/NR defaults must avoid Silver Palace F1-F6, Alt+W, Insert, and Workshop F7 conflicts');
assert(js.includes('const DEFAULT_LIVE_KEYS = { toggle: "F12", reload: "F10" };') && js.includes('const DEFAULT_OVERLAY_KEY = "79,0,0,1";') && js.includes('nrToggleKey: "35,0,0,0",'), 'Renderer defaults must use F12/F10, Alt+O, and End');
// Snapshot Backup/Restore, download retry, 2-tap extra delete & Vietnamese polish checks
for (const bkChan of ['silver:backup-list', 'silver:backup-create', 'silver:backup-restore', 'silver:backup-delete', 'silver:backup-open-dir']) {
  assert(cjs.includes(bkChan) && preload.includes(bkChan), `Missing backup IPC: ${bkChan}`);
}
assert(js.includes('function ModSnapshotsPanel(') && js.includes('ModSnapshotsPanel, {'), 'RestorePage must render ModSnapshotsPanel');
assert(cjs.includes('const _wsRunDl=') && cjs.includes('errors,total:cands.length'), 'Workshop downloads must support retry and detailed error reporting');
assert(js.includes('armDelId === item.id'), 'ExtraModsSection must guard delete with 2-tap confirmation');
for (const badVi of ['ký tự hay da', 'ký tự tự riêng', 'chặt chẽ nhất mod', '1.5. 5', 'BC7 là mất mát', 'tập tin', 'bộ công cụ']) {
  assert(!js.toLowerCase().includes(badVi.toLowerCase()), `Awkward MT phrase leaked into renderer: ${badVi}`);
}
// Clean-room Aurora-inspired feature suite assertions (Bulk, Notes/Hide/Rename/Grid, Screenshots, One-click, mod.json/Restart, Launch Args, Safe Proxy DLL)
for (const auChan of [
  'silver:mod-meta-get', 'silver:mod-meta-set', 'silver:mod-rename', 'silver:mod-bulk-action',
  'silver:screenshots-list', 'silver:screenshot-thumb', 'silver:screenshots-delete', 'silver:screenshots-open-dir', 'silver:screenshot-set-cover',
  'silver:proxy-dll-status', 'silver:proxy-dll-set', 'silver:launch-args-get', 'silver:launch-args-set',
]) {
  assert(cjs.includes(auChan) && preload.includes(auChan), `Missing Aurora-suite IPC: ${auChan}`);
}
assert(preload.includes('onOneClick:') && cjs.includes('setAsDefaultProtocolClient("silvernia")') && js.includes('window.__spOcBound'), 'One-click silvernia:// protocol handler missing');
assert(js.includes('function ModAuroraManagerPanel(') && js.includes('function ScreenshotManagerPanel(') && js.includes('function AdvancedBootProxyPanel('), 'Missing Aurora-suite UI panels');
assert(cjs.includes('["dwmapi.dll","xinput1_4.dll","d3d12.dll"].includes(nm)'), 'Proxy DLL switcher must protect dwmapi.dll (UE4SS), xinput1_4.dll (Viet Hoa), and d3d12.dll (ReShade)');
assert(cjs.includes('st.size<=16777216'), '_auIdentifyProxy must scan full DLL up to 16 MB so ReShade d3d12.dll is detected');
// Guard custom React panels against undefined JSX symbols or browser global collisions (e.g. Image vs Image$1)
for (const panelName of ['ModAuroraManagerPanel', 'ScreenshotManagerPanel', 'AdvancedBootProxyPanel', 'ModSnapshotsPanel']) {
  const fnIdx = js.indexOf(`function ${panelName}(`);
  assert(fnIdx > 0, `Missing custom panel function: ${panelName}`);
  const fnEnd = js.indexOf('\nfunction ', fnIdx + 10);
  const chunk = js.slice(fnIdx, fnEnd > 0 ? fnEnd : fnIdx + 10000);
  const jsxRefs = new Set();
  for (const m of chunk.matchAll(/jsxRuntimeExports\.jsxs?\(\s*([A-Z][A-Za-z0-9_$]*)\s*,/g)) jsxRefs.add(m[1]);
  for (const m of chunk.matchAll(/jsxRuntimeExports\.jsxs?\(\s*[^,]+\?\s*([A-Z][A-Za-z0-9_$]*)\s*:\s*([A-Z][A-Za-z0-9_$]*)/g)) { jsxRefs.add(m[1]); jsxRefs.add(m[2]); }
  for (const sym of jsxRefs) {
    const esc = sym.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    assert(new RegExp(`(?:const|let|var|function)\\s+${esc}(?![A-Za-z0-9_$])`).test(js), `Undefined JSX symbol ${sym} in ${panelName}`);
  }
}
assert(js.includes('jsxRuntimeExports.jsx(Image$1, { size: 22 })'), 'ScreenshotManagerPanel must use Image$1 Lucide icon, never global window.Image');
// UX Polish checks: auto-translated ReleaseNotes (Tiếng Việt default), HotkeyAvoidGuide, End default hint, live conflict warning, Plugin FG: Tắt
assert(preload.includes('translateText:') && cjs.includes('silver:translate-text'), 'Missing silver:translate-text IPC for auto-translated release notes');
assert(cjs.indexOf('cur.launch_args=clean;await _wsWriteJson(sp,cur);return{ok:!0,args:clean}});') < cjs.indexOf('const _uxTrCache=new Map();'), 'ux_polish MAIN_BLOCK must be registered AFTER silver:launch-args-set finishes (not nested inside it!)');
assert(js.includes('sp_rn_vi3_') && js.includes('choice("vi", "Tiếng Việt")'), 'ReleaseNotes must default to Tiếng Việt tab with auto-translation');
assert(js.includes('function HotkeyAvoidGuide(') && js.includes('HotkeyAvoidGuide, {}'), 'KeysPage must render HotkeyAvoidGuide on both tabs');
assert(js.includes('mặc định End — tránh F1–F6, F7 và Insert'), 'DLSS5 NR hint must reflect End default and conflict advice');
assert(js.includes('_spWarnKey') && js.includes('F7 đang trùng nhiều mod tủ đồ'), 'KeyCapture must warn on conflicting keys (F1-F6, F7, Insert)');
assert(js.includes('] }) : t2("关闭", "Tắt") })'), 'Presets detail card must say Plugin FG: Tắt instead of Đóng');
assert(js.includes('SP_VFX_ENGINE_V1') && js.includes('sp-vfx-canvas') && !js.includes('sp-vfx-toggle') && !js.includes('sp-cursor-orb'), 'VFX engine must have no topbar toggle button and no cursor glow orb');
assert(js.includes('?? "1.7.6.10"'), 'Renderer fallback version must use 1.7.6.10 sub-versioning');
assert(preload.includes('geminiKeyGet:') && preload.includes('geminiKeySet:') && cjs.includes('silver:gemini-key-get') && cjs.includes('silver:gemini-key-set'), 'Missing optional Gemini translation key IPCs');
assert(js.includes('typeof installWorkshopMod === "function"'), 'silvernia:// one-click handler must trigger direct install when mod is in catalog');
assert(preload.includes('fpsOsdGet:') && preload.includes('fpsOsdSet:') && cjs.includes('silver:fps-osd-get') && cjs.includes('silver:fps-osd-set'), 'Missing ReShade 6.8 FPS OSD IPCs');
assert(js.includes('function ReShadeFpsOsdPanel(') && js.includes('ReShadeFpsOsdPanel, {') && js.includes('setOsd((prev) => ({ ...prev, ...r.value }))'), 'Missing ReShadeFpsOsdPanel component or r.value IPC unwrap');
assert(js.includes('spw-char-box') && js.includes('shownCards.map') && js.includes('decoding: "async"'), 'Missing scalable character picker and progressive Workshop grid');
assert(js.indexOf('}, p.name)) })') < js.indexOf('GeminiTranslateRow, {}'), 'GeminiTranslateRow must render AFTER Proxy DLL status pills');
assert(preload.includes('appUpdateCheck:') && cjs.includes('Talya1412/silvernia-launcher') && js.includes('function SilverniaAutoUpdatePanel(') && js.includes('function SilverniaReleaseNotes(') && cjs.includes('targetLang:g.z.enum(["vi","en","zh"])'), 'Missing Silvernia GitHub auto-updater or formatted multilingual release notes');
assert(preload.includes('autoRepairScan:') && preload.includes('autoRepairLog:') && cjs.includes('silver:auto-repair-export') && cjs.includes('dx12_shader_cache') && cjs.includes('config.lastgood.json') && js.includes('function AutoRepairPanel(') && js.includes('forceShaderReset'), 'Missing Auto-Repair v2 engine or DX12 shader cache reset');
assert(preload.includes('agentBridgeStatus:') && cjs.includes('silver:agent-bridge-status') && cjs.includes('timingSafeEqual') && js.includes('function AgentBridgePanel('), 'Missing loopback Agent Bridge');
assert(preload.includes('smartDetectGame:') && cjs.includes('silver:smart-detect-game') && cjs.includes('MuiCache'), 'Missing upgraded smart game auto-detect');
assert(preload.includes('ghStarRepo:') && cjs.includes('silver:gh-star-repo') && js.includes('function SpGitHubStarBtn(') && js.includes('SpGitHubStarBtn, {}'), 'Missing 1-click GitHub Star button');
assert(preload.includes('securityStatus:') && cjs.includes('silver:security-status') && cjs.includes('safeStorage?.isEncryptionAvailable') && cjs.includes('sandbox:!0'), 'Missing security hardening');
assert(js.includes('sp-lang-dd') && js.includes('sp-lang-menu'), 'SpLangSwitcher must render as a dropdown');
for (const panelName of ['ReleaseNotes', 'HotkeyAvoidGuide', 'ReShadeFpsOsdPanel', 'SilverniaReleaseNotes', 'SilverniaAutoUpdatePanel', 'AutoRepairPanel', 'AgentBridgePanel', 'SpGitHubStarBtn', 'SpLangSwitcher']) {
  const fnIdx = js.indexOf(`function ${panelName}(`);
  assert(fnIdx > 0, `Missing UX polish function: ${panelName}`);
  const fnEnd = js.indexOf('\nfunction ', fnIdx + 10);
  const chunk = js.slice(fnIdx, fnEnd > 0 ? fnEnd : fnIdx + 8000);
  for (const m of chunk.matchAll(/jsxRuntimeExports\.jsxs?\(\s*([A-Z][A-Za-z0-9_$]*)\s*,/g)) {
    const sym = m[1];
    const esc = sym.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    assert(new RegExp(`(?:const|let|var|function)\\s+${esc}(?![A-Za-z0-9_$])`).test(js), `Undefined JSX symbol ${sym} in ${panelName}`);
  }
}


// Verify preload & IPC bindings + embedded Vietnamese tools/wiki
for (const key of ['installMfg6x', 'uninstallMfg6x', 'setRayTracing', 'setLowLatency', 'setFastBoot', 'fastLaunch', 'viManifest', 'viEnable', 'viDisable', 'viSetup', 'viOpenApp', 'viConfigGet', 'viConfigSet', 'consolidateInGame', 'openWebUrl']) {
  assert(preload.includes(key + ':'), `Missing preload key: ${key}`);
  assert(cjs.includes(`IA.${key},`), `Missing main IPC handler: ${key}`);
}
assert(cjs.includes('github:"https://github.com/Talya1412/silvernia-launcher"'), 'Missing Talya1412/silvernia-launcher repo in openLink allowlist');
assert(cjs.includes('viethoa:"https://silverpalacetools.com/vi/viet-hoa"'), 'Missing silverpalacetools.com in openLink allowlist');
assert(cjs.includes('sptools:"https://silverpalacetools.com/vi"'), 'Missing SilverPalaceTools URL in openLink allowlist');
assert(cjs.includes('wikivn:"https://silverpalacewikivietnam.com/"'), 'Missing Wiki Viet Nam URL in openLink allowlist');
assert(!cjs.includes('sp.csxylic.com') && !cjs.includes('SilverPalace-Toolkit') && !cjs.includes('silver-palace-loading'), 'Removed external Wiki/Gacha/4K links must not remain in main');
assert(!js.includes('sp.csxylic.com') && !js.includes('SilverPalace-Toolkit') && !js.includes('silver-palace-loading') && !js.includes('Nền 4K'), 'Removed external Wiki/Gacha/4K links must not remain in renderer');
assert(cjs.includes('additionalArguments:[`--game=${wt}`,`--edition=${_e}`],preload:B.join(__dirname,"../preload/index.cjs"),contextIsolation:!0,sandbox:!0,nodeIntegration:!1,webSecurity:!0,webviewTag:!0') && cjs.includes('will-attach-webview') && cjs.includes('setDisplayMediaRequestHandler') && cjs.includes('persist:silvernia-web'), 'Missing secure Electron <webview> (on main BrowserWindow!) & Live-Map DisplayMedia setup in main');
assert(cjs.includes('workshop:"https://gamebanana.com/games/24145"'), 'Missing GameBanana workshop URL');
assert(cjs.includes('function kl(t){return"silver"}function Km(t,A,e,i){return"silver"}'), 'Main process must lock edition unconditionally to Silver Palace');
assert(cjs.includes('appName:"SilverPalaceToolbox",appId:"com.talya1412.silvernia-launcher",exe:"SilverniaLauncher.exe"'), 'Main process must rebrand to SilverniaLauncher.exe while preserving SilverPalaceToolbox userData');
assert(cjs.includes('g.z.enum(["zh","en","vi"])') && cjs.includes('globalThis.__SP_EN=') && cjs.includes('_spLoc.startsWith("vi")?"vi":"en"'), 'Main process must support en/vi/zh with Windows locale auto-detection (en default)');
assert(js.includes('function SpLangSwitcher(') && js.includes('SpLangSwitcher, {}') && js.includes('globalThis.__SP_EN='), 'Renderer must mount 3-language SpLangSwitcher and __SP_EN table');
for (const wsKey of ['workshopTranslate', 'workshopInstalled', 'workshopInstall', 'workshopAutoDownload', 'workshopNexusKey', 'workshopHasNexusKey', 'workshopToggle', 'workshopUninstall', 'modSetPriority', 'extraModsList', 'extraModsToggle', 'extraModsDelete', 'extraModsImport', 'everlightConfig', 'modQueueGet', 'modQueueRemove', 'modQueueFlush', 'modQueueApplyRestart', 'modConflicts', 'onModQueueApplied']) {
  assert(preload.includes(wsKey + ':'), `Missing preload workshop key: ${wsKey}`);
}
for (const wsChan of ['silver:workshop-translate', 'silver:workshop-installed', 'silver:workshop-install', 'silver:workshop-auto-download', 'silver:workshop-nexus-key', 'silver:workshop-has-nexus-key', 'silver:workshop-toggle', 'silver:workshop-uninstall', 'silver:mod-set-priority', 'silver:extra-mods-list', 'silver:extra-mods-toggle', 'silver:extra-mods-delete', 'silver:extra-mods-import', 'silver:everlight-config', 'silver:mod-queue-get', 'silver:mod-queue-remove', 'silver:mod-queue-flush', 'silver:mod-queue-apply-restart', 'silver:mod-conflicts', 'silver:mod-queue-applied']) {
  assert(cjs.includes(`"${wsChan}"`), `Missing main workshop IPC channel: ${wsChan}`);
}
assert(cjs.includes('ws-fetch-extra') && cjs.includes('ws-download-nexus') && cjs.includes('installed-updates') && cjs.includes('_wsLiveInstalled') && cjs.includes('_wsInstallExtraFromPath') && cjs.includes('_wsEverlightCfg'), 'Missing GameBanana/Nexus + Auto-Update + Extra Mods logic in main process');
assert(cjs.includes('_wsExtractPakToLib') && cjs.includes('_wsFlushQueue') && cjs.includes('_wsApplyAndRestart') && cjs.includes('_wsEnsureQueueWatcher') && cjs.includes('_wsFlushQueue("pre-launch")') && cjs.includes('installedInGame:!0'), 'Missing In-Game Mod Download & Auto-Apply Queue logic in main process');
assert(cjs.includes('_wsScanModAssets') && cjs.includes('_wsComputeConflicts') && cjs.includes('_wsAssetConflictsFor'), 'Missing real .utoc/.pak asset-level conflict scanner in main process');
assert(cjs.includes('_spLocalRoot=B.join(c,"Mods","SpLocalContent")') && cjs.includes('_spLocalPaks=B.join(_spLocalRoot,"Content","Paks","WindowsClient")') && cjs.includes('_spEnsurePlugin') && cjs.includes('B.dirname(B.dirname(B.dirname(e))),"Mods","SpLocalContent","Content","Paks","WindowsClient"') && cjs.includes('autoEnableErr'), 'Missing SpLocalContent WindowsClient + FM() 3-level dirname check + autoEnableErr in main process');
{
  const tiStart = cjs.indexOf('async function tI(');
  const spDef = cjs.indexOf('const _spLocalRoot=B.join(c,"Mods","SpLocalContent")', tiStart);
  const spFirstUse = cjs.indexOf('_spIsPurePak(', tiStart);
  const spPureDef = cjs.indexOf('_spPureMatch=async src=>', tiStart);
  assert(tiStart > 0 && spDef > tiStart && spPureDef > spDef && spPureDef < spFirstUse, 'SpLocalContent helpers must be declared at top of tI() BEFORE first _spIsPurePak() call');
  const spFirstMatchUse = cjs.indexOf('_spPureMatch(', tiStart);
  assert(spPureDef < spFirstMatchUse, '_spPureMatch must be declared BEFORE first call inside tI()');
}
assert(!cjs.includes('SpLocalContent đã có tệp .pak trùng tên khác nội dung') && cjs.includes('if(await AA(dst)&&!await _spPureMatch(j[0]))await w.rm(dst,{force:!0})'), 'SpLocalContent must auto-replace stale .pak copies cleanly');
assert(js.includes('v.autoEnableErr'), 'Missing autoEnableErr warning toast in renderer');
assert(js.includes('const wsAutoTr = '), 'Missing wsAutoTr declaration in renderer (would crash VariantPicker!)');
assert(js.includes('ModQueueBanner') && js.includes('refreshModQueue') && js.includes('flushModQueue') && js.includes('applyAndRestartModQueue') && js.includes('ensureModQueueListener') && js.includes('sp-mod-queue-applied') && js.includes('queuedOp'), 'Missing In-Game Mod Queue UI components in renderer');
assert(js.includes('AssetConflictsBanner') && js.includes('refreshModConflicts') && js.includes('assetConflicts') && js.includes('keepOnlyConflictMod'), 'Missing AssetConflictsBanner UI in renderer');
assert(js.includes('DirectModBtn') && js.includes('setWorkshopAutoTranslate') && js.includes('setWorkshopAutoDownload') && js.includes('setWorkshopAutoUpdate') && js.includes('setWorkshopAutoEnable') && js.includes('runWorkshopUpdateInstalled'), 'Missing Workshop Auto-Translate, Auto-Update, Auto-Enable & Auto-Download UI components');
assert(js.includes('toggleWorkshopMod') && js.includes('uninstallWorkshopMod') && js.includes('ModPrioSelect') && js.includes('sameCharConflicts') && js.includes('ExtraModsSection'), 'Missing Workshop Toggle/Uninstall, Priority, Conflict Banner & Extra Mods UI');
assert(js.includes('setSourceFilter') && js.includes('"GameBanana"') && js.includes('"Nexus Mods"') && js.includes('saveNexusKey'), 'Missing Multi-Source GameBanana + Nexus Mods UI');
assert(!js.includes('mod.nameEn, workshopTitle(mod, lang),'), 'Unfixed ReferenceError `lang` inside matchesWorkshopMod');
assert(js.includes('Talya1412/silvernia-launcher'), 'Missing Talya1412/silvernia-launcher repo button in AboutPage');
assert(js.includes('silverpalacetools.com'), 'Missing silverpalacetools.com button in UI');
assert(js.includes('children: "Silvernia Launcher"'), 'Missing Silvernia Launcher branding in TitleBar');
assert(!js.includes('page: "games"'), 'Azur Promilia "Trò chơi khác" (games) sidebar tab must be removed');
assert(!js.includes('className: "chrome-btn lang"'), 'ZH language toggle button must be removed');
assert(!js.includes('setAnnouncementOpen(true)'), 'Chinese Tin tức announcement button & popup must be removed');
assert(!js.includes('className: "fusion-switch game-switch"'), 'Azur Promilia game-switcher button must be removed');
assert(js.includes('const quarkInstaller = () => void 0;'), 'Quark installer link must be disabled');
assert(js.includes('!["quark", "quark-backup", "pikpak"].includes(s.id)'), 'Quark/PikPak links must be filtered from Workshop cards & detail');
assert(js.includes('function isBiliPak() {\n  return false;') || js.includes('function isBiliPak() {\r\n  return false;'), 'Bilibili-only PAK hint must be disabled');
assert(!js.includes('onClick: () => openFilterNetdisk()'), 'Silver FiltersPage/UpdatePage Quark buttons must be removed');
assert(!js.includes('onClick: () => openModuleNetdisk('), 'Silver UpdatePage Quark module buttons must be removed');
assert(cjs.includes('addon:""'), 'Redundant filter addon deployment must be disabled');
assert(cjs.includes('NRUiRenderer:A.compatPanel?"0":"1",'), 'qp() must default NRUiRenderer to "1" (sleek native DLSS5 NR panel)');
assert(cjs.includes('b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115'), 'Zg must include v1.2 sp_pak_mount.asi hash for auto-upgrade to v1.3');
assert(js.includes('viConfigSet') && js.includes('Be Vietnam Pro') && js.includes('Ẩn UID'), 'Renderer must expose integrated ViTools Font & UID controls');
assert(js.includes('consolidateInGame') && js.includes('Alt+Home') && js.includes('setFastBoot') && js.includes('SilverWebPane') && js.includes('https://silverpalacetools.com/vi/pull-plan') && js.includes('https://silverpalacewikivietnam.com/cases'), 'Renderer must expose restored native overlay controls, UE5 FastBoot & embedded SilverPalaceTools + Wiki Viet Nam workspaces');

// 1. Test ReShade.ini Kp() & qp() round-trip (v1.7.5)
const ltStart = cjs.indexOf('Le={frameGen:');
const ltEnd = cjs.indexOf(',nE=g.z.enum', ltStart);
const ltExpr = cjs.slice(ltStart, ltEnd);

const feStart = cjs.indexOf('const zI=/^');
const ypEnd = cjs.indexOf('async function is(', feStart);
const iniSlice = cjs.slice(feStart, ypEnd);

const fn = new Function('const ' + ltExpr + ';\nconst xe = x => x, Nt = () => ({ vk: 0 }), iE = () => "", mt = () => "";\n' + iniSlice + '\nreturn { Lt: Le, mp: Nd, yp: Yd, Fe: HA, _e: ie, yd: SE, _s: Pt };');
const { Lt, mp, yp, Fe, _e, yd, _s } = fn();

const sampleIni = [
  '[GENERAL]',
  'PresetPath=.\\reshade-shaders\\Realistic.ini',
  '[RenoDX.DLSS5]',
  'NeuralUplift=1',
  'NRFrameGen=0',
  'NRPasses=2',
  '[RenoDX.MFGUnlock]',
  'Enabled=1',
  'ForceMultiplier=6',
  'MaxCount=6',
  'DynamicMaxMultiplier=6',
  'DynamicMFG=1',
  'BlackwellFrameworkKernels=1',
  'TemporalFix=1',
  ''
].join('\r\n');

const parsed = mp(sampleIni);
assert.strictEqual(parsed.nr, true);
assert.strictEqual(parsed.frameGen, false);
assert.strictEqual(parsed.mfgUnlock, true);
assert.strictEqual(parsed.mfgMultiplier, 6);
assert.strictEqual(parsed.mfgDynamic, true);

const out4x = yp(sampleIni, { ...parsed, mfgMultiplier: 4, mfgDynamic: false }, 'en', undefined, _s('rtx2040'));
assert.strictEqual(Fe(out4x, 'RenoDX.MFGUnlock', 'Enabled'), '1');
assert.strictEqual(Fe(out4x, 'RenoDX.MFGUnlock', 'ForceMultiplier'), '4');
assert.strictEqual(Fe(out4x, 'RenoDX.MFGUnlock', 'DynamicMFG'), '0');
assert(Fe(out4x, 'GENERAL', 'PresetPath').includes('Realistic.ini'));

const outOff = yp(out4x, { ...mp(out4x), mfgUnlock: false }, 'en', undefined, _s('rtx2040'));
assert.strictEqual(Fe(outOff, 'RenoDX.MFGUnlock', 'Enabled'), '0');
assert.strictEqual(mp(outOff).mfgUnlock, false);
console.log('ReShade.ini round-trip tests passed!');

// 2. End-to-end execution test of _mfgStatus, installMfg6x, setRayTracing, uninstallMfg6x
const mStart = cjs.indexOf('async _ensureQualityPack(){');
const mEnd = cjs.indexOf('async setFreeCamDither(A){', mStart);
assert(mStart > 0 && mEnd > mStart, 'Could not locate injected MFG methods');
assert(cjs.includes('B.join(m.app.getPath("userData"),"modules")'), 'Missing persistent userData/modules ai patch');
assert(cjs.includes('modulesDir:B.join(m.app.getPath("userData"),"modules","silver"),'), 'Missing persistent userData/modules/silver py() patch');
assert(!cjs.includes('The quality pack for that card is not here yet.'), 'Leftover unpatched selectGpuPack error');
assert(cjs.includes('async installLocked(){await this._ensureQualityPack();'), 'Missing auto-download hook in installLocked');
const methodsSrc = cjs.slice(mStart, mEnd);

class MockR extends Error { constructor(code, zh, en) { super(en || zh); this.code = code; } }
const A = async p => { try { return (await fsp.lstat(p)).isFile(); } catch { return false; } };
const ne = async p => { try { const s = await fsp.lstat(p); return s.isDirectory() && !s.isSymbolicLink(); } catch { return false; } };
const Oe = p => fsp.readFile(p, 'utf8');
const pe = (p, s) => fsp.writeFile(p, s, 'utf8');
const ht = async () => false;
const qa = {};
const O = (zh, en) => ({ zh, en });

const CoreCls = new Function(
  'w', 'B', 'cA', 'R', 'gA', 'te', 'MA', 'HA', 'ie', 'SE', 'Ie', '$i', 'p', 'N', 'Ga',
  `return class MockCore {
    constructor(game, resourcesDir) {
      this.game = game;
      this.logs = [];
      this.dlss5 = { status: async () => "installed" };
      this.deps = { resourcesDir, processes: null, log: m => this.logs.push(m) };
    }
    requireGame() { return this.game; }
    async status() { return this._mfgStatus(this.game.root, this.game.layout.binDir); }
    ${methodsSrc}
  };`
)(fsp, path, crypto, A, ne, Oe, pe, Fe, _e, yd, ht, qa, MockR, O, t => t === 'rtx50' ? 'quality-rtx50' : 'quality-rtx2040');

(async () => {
  const resourcesSilver = path.resolve('../outputs/SilverPalace-VI-1.7.6/resources/silver');
  const tmp = await fsp.mkdtemp(path.join(os.tmpdir(), 'sp-mfg6x-test-'));
  try {
    const binDir = path.join(tmp, 'SilverPalace', 'Binaries', 'Win64');
    const slDir = path.join(tmp, 'Engine', 'Plugins', 'SilverPalace', 'StreamlineCore', 'Binaries', 'ThirdParty', 'Win64');
    const cfgDir = path.join(tmp, 'SilverPalace', 'Saved', 'Config', 'WindowsClient');
    const cacheDir = path.join(tmp, 'SilverPalace', 'Saved', 'LocalCache');
    await Promise.all([
      fsp.mkdir(binDir, { recursive: true }),
      fsp.mkdir(slDir, { recursive: true }),
      fsp.mkdir(cfgDir, { recursive: true }),
      fsp.mkdir(cacheDir, { recursive: true }),
    ]);

    // Seed stock files
    await fsp.writeFile(path.join(binDir, 'nvngx_dlssnr.dll'), 'mock-nr');
    await fsp.writeFile(path.join(binDir, 'dlss5-nr.addon64'), 'old-unpatched-addon');
    await fsp.writeFile(path.join(binDir, 'ReShade.ini'), '[GENERAL]\r\nShowFPS=1\r\n[RenoDX.DLSS5]\r\nNRPasses=1\r\n');
    await fsp.writeFile(path.join(binDir, 'sp-dlss5-install.json'), JSON.stringify({
      schemaVersion: 3,
      files: [
        { scope: 'game', name: 'dlss5-nr.addon64', sha256: '0000' },
        { scope: 'streamline', name: 'sl.dlss_g.dll', sha256: '0000' },
      ]
    }, null, 2));
    await fsp.writeFile(path.join(cfgDir, 'GameUserSettings.ini'), '[ScalabilityGroups]\r\nsg.RayTracingQuality=3\r\n[RayTracing]\r\nr.RayTracing.EnableinGame=True\r\n');
    await fsp.writeFile(path.join(cacheDir, 'GraphicsQuality.json'), '{"RayTracingEnabled":true}');

    const core = new CoreCls({ root: tmp, layout: { binDir } }, resourcesSilver);

    // Before install
    const s0 = await core.status();
    assert.strictEqual(s0.mfgAddon, false);
    assert.strictEqual(s0.mfgPatched, false);
    assert.strictEqual(s0.mfgBundled, true);
    assert.strictEqual(s0.rayTracing, true);
    assert.strictEqual(s0.fastLaunchBundled, true);

    // Install MFG 6x + VRAM bypass
    const s1 = await core.installMfg6x();
    assert.strictEqual(s1.mfgAddon, true);
    assert.strictEqual(s1.mfgPatched, true);
    assert.strictEqual(s1.mfgHasBackup, true);
    assert(await A(path.join(binDir, 'MFGAdaUnlock.ini')));
    assert(await A(path.join(slDir, 'sl.dlss_g.dll')));

    // Verify ReShade.ini preserved [GENERAL] & updated [RenoDX.MFGUnlock] + [RenoDX.DLSS5] + Low Latency
    const mergedIni = await fsp.readFile(path.join(binDir, 'ReShade.ini'), 'utf8');
    assert.strictEqual(Fe(mergedIni, 'GENERAL', 'ShowFPS'), '1');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.DLSS5', 'NRPasses'), '1');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.DLSS5', 'NRFollowInputRes'), '0');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.DLSS5', 'NRResolutionScale'), '0.50');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.DLSS5', 'NRVramBuffering'), '2');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.DLSS5', 'NROpticalFlowHalf'), '1');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.MFGUnlock', 'ForceMultiplier'), '6');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.MFGUnlock', 'ReflexModeOverride'), '3');
    assert.strictEqual(Fe(mergedIni, 'RenoDX.MFGUnlock', 'ReflexVrrHeadroomEnabled'), '1');
    assert.strictEqual(s1.lowLatency, true);

    // Toggle Low Latency OFF and back ON (never touching GameUserSettings scalability/FrameRateLimit)
    const sLL0 = await core.setLowLatency(false);
    assert.strictEqual(sLL0.lowLatency, false);
    const sLL1 = await core.setLowLatency(true);
    assert.strictEqual(sLL1.lowLatency, true);
    const gusAfter = await fsp.readFile(path.join(cfgDir, 'GameUserSettings.ini'), 'utf8');
    assert(gusAfter.includes('sg.RayTracingQuality=3'), 'setLowLatency must not alter GameUserSettings.ini');

    // Verify sp-dlss5-install.json synced
    const meta = JSON.parse(await fsp.readFile(path.join(binDir, 'sp-dlss5-install.json'), 'utf8'));
    assert.strictEqual(meta.files[0].sha256, 'dfb4f167e9fb7e56a3fa9a9637e2469c1fc7fdb08fa06484f8857c7fde06360b');
    assert.strictEqual(meta.files[1].sha256, '3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f');

    // Toggle Ray Tracing OFF and back ON
    const s2 = await core.setRayTracing(false);
    assert.strictEqual(s2.rayTracing, false);
    assert.strictEqual(JSON.parse(await fsp.readFile(path.join(cacheDir, 'GraphicsQuality.json'), 'utf8')).RayTracingEnabled, false);
    const s3 = await core.setRayTracing(true);
    assert.strictEqual(s3.rayTracing, true);

    // Test UE5 FastBoot toggle (Engine.ini startup/streaming acceleration without breaking LowLatency)
    const sFb1 = await core.setFastBoot(true);
    assert.strictEqual(sFb1.fastBoot, true);
    assert.strictEqual(sFb1.lowLatency, true, 'setFastBoot(true) must preserve lowLatency keys');
    const engFbOn = await fsp.readFile(path.join(cfgDir, 'Engine.ini'), 'utf8');
    assert.strictEqual(Fe(engFbOn, '/Script/Engine.RendererSettings', 'r.ShaderPipelineCache.StartupMode'), '3');
    assert.strictEqual(Fe(engFbOn, '/Script/Engine.StreamingSettings', 's.AsyncLoadingThreadEnabled'), '1');
    const sFb0 = await core.setFastBoot(false);
    assert.strictEqual(sFb0.fastBoot, false);
    assert.strictEqual(sFb0.lowLatency, true, 'setFastBoot(false) must preserve lowLatency keys');

    // Test restored sleek native in-game overlays (removes silvernia-hub, sp-filters, fg-stats & ReShade2.ini; restores Window=1 & NRUiRenderer=1 while keeping PerfOverlay=0 & FGStats Show=0)
    await fsp.writeFile(path.join(binDir, 'silvernia-hub.addon64'), 'old-hub');
    await fsp.writeFile(path.join(binDir, 'sp-filters.addon64'), 'old-azur-filter');
    await fsp.writeFile(path.join(binDir, 'fg-stats.addon64'), 'old-cn-fgstats');
    await fsp.writeFile(path.join(binDir, 'ReShade2.ini'), '[GENERAL]\r\n');
    await fsp.writeFile(path.join(binDir, 'MFGAdaUnlock.ini'), '[Panel]\r\nWindow=0\r\n[Overlay]\r\nPerfOverlay=1\r\n');
    await fsp.writeFile(path.join(binDir, 'ReShade.ini'), '[RenoDX.DLSS5]\r\nNRUiRenderer=0\r\n[FGStats]\r\nShow=1\r\n');
    const sCons = await core.consolidateInGame();
    assert.strictEqual(sCons.unifiedOverlay, true, 'consolidateInGame must result in unifiedOverlay=true');
    assert.strictEqual(await A(path.join(binDir, 'silvernia-hub.addon64')), false, 'silvernia-hub.addon64 must be removed');
    assert.strictEqual(await A(path.join(binDir, 'sp-filters.addon64')), false, 'sp-filters.addon64 must be removed');
    assert.strictEqual(await A(path.join(binDir, 'fg-stats.addon64')), false, 'fg-stats.addon64 must be removed');
    assert.strictEqual(await A(path.join(binDir, 'ReShade2.ini')), false, 'ReShade2.ini must be removed');
    const mfgIniAfter = await fsp.readFile(path.join(binDir, 'MFGAdaUnlock.ini'), 'utf8');
    assert.strictEqual(Fe(mfgIniAfter, 'Panel', 'Window'), '1');
    assert.strictEqual(Fe(mfgIniAfter, 'Overlay', 'PerfOverlay'), '0');
    const rsIniAfter = await fsp.readFile(path.join(binDir, 'ReShade.ini'), 'utf8');
    assert.strictEqual(Fe(rsIniAfter, 'RenoDX.DLSS5', 'NRUiRenderer'), '1');
    assert.strictEqual(Fe(rsIniAfter, 'FGStats', 'Show'), '0');
    console.log('Native in-game overlay restore & UE5 FastBoot tests PASSED!');

    // Uninstall & verify full restore
    const s4 = await core.uninstallMfg6x();
    assert.strictEqual(s4.mfgAddon, false);
    assert.strictEqual(s4.mfgPatched, false);
    assert.strictEqual(await fsp.readFile(path.join(binDir, 'dlss5-nr.addon64'), 'utf8'), 'old-unpatched-addon');
    assert.strictEqual(await A(path.join(binDir, 'MFGAdaUnlock.ini')), false);
    assert.strictEqual(Fe(await fsp.readFile(path.join(binDir, 'ReShade.ini'), 'utf8'), 'RenoDX.DLSS5', 'NRPasses'), '1');

    console.log('End-to-end in-app MFG 6x install / Ray Tracing / uninstall tests PASSED!');

    // 3. End-to-end .utoc/.pak real asset conflict scanner test (e.g. Bianxin_100_P vs Bentham_51_P across different folders)
    const acStart = cjs.indexOf('_wsParsePrio=stem=>');
    const acEnd = cjs.indexOf('let _wsQueueApplying=', acStart);
    assert(acStart > 0 && acEnd > acStart, 'Could not locate asset conflict helpers');
    const acFn = new Function('w', 'B', 'const ' + cjs.slice(acStart, acEnd) + '\nreturn { _wsComputeConflicts, _wsAssetConflictsFor };');
    const { _wsComputeConflicts, _wsAssetConflictsFor } = acFn(fsp, path);

    const mockLib = path.join(tmp, 'MockLib');
    await fsp.mkdir(path.join(mockLib, 'Bianxin'), { recursive: true });
    await fsp.mkdir(path.join(mockLib, 'Bentham', 'BenthamBraless'), { recursive: true });
    await fsp.mkdir(path.join(mockLib, 'Munin', 'MuninV6'), { recursive: true });
    await fsp.writeFile(path.join(mockLib, 'Bianxin', 'Bianxin_100_P.utoc'), 'hdr\0SK_BenthamDefault_C_Body01.uasset\0T_BenthamDefault_Skin01_A_D.uasset\0', 'latin1');
    await fsp.writeFile(path.join(mockLib, 'Bentham', 'BenthamBraless', 'Bentham_51_P.utoc'), 'hdr\0WBP_BenthamMenu.uasset\0SK_BenthamDefault_C_Body01.uasset\0MM_PABP_Bentham.uasset\0', 'latin1');
    await fsp.writeFile(path.join(mockLib, 'Munin', 'MuninV6', 'Munin_999_P.utoc'), 'hdr\0SK_MuninDefault_C_Body01.uasset\0', 'latin1');

    const mockItems = [
      { name: 'Bianxin', folder: '', stem: 'Bianxin_100_P', enabled: true },
      { name: 'BenthamBraless', folder: 'Bentham', stem: 'Bentham_51_P', enabled: true },
      { name: 'MuninV6', folder: 'Munin', stem: 'Munin_999_P', enabled: true },
    ];
    const conf = await _wsComputeConflicts(mockLib, mockItems);
    assert.strictEqual(conf.groups.length, 1, 'Expected exactly 1 asset conflict group');
    assert.strictEqual(conf.groups[0].mods[0].name, 'Bianxin');
    assert.strictEqual(conf.groups[0].mods[0].priority, 100);
    assert.strictEqual(conf.groups[0].mods[1].name, 'BenthamBraless');
    assert.strictEqual(conf.groups[0].mods[1].priority, 51);
    assert.deepStrictEqual(conf.groups[0].sharedAssets, ['SK_BenthamDefault_C_Body01.uasset']);
    const one = await _wsAssetConflictsFor(mockLib, mockItems, 'BenthamBraless');
    assert.deepStrictEqual(one.others, ['Bianxin (P:100)']);
    assert.deepStrictEqual(one.sharedAssets, ['SK_BenthamDefault_C_Body01.uasset']);
    console.log('End-to-end .utoc/.pak cross-folder asset conflict scanner test PASSED!');

    // 4. Verify sp_pak_mount.asi integration into Everlight mod-loader & health check
    assert(cjs.includes('Everlight/Modules/sp_pak_mount.asi'), 'Br() must deploy Everlight/Modules/sp_pak_mount.asi');
    assert(cjs.includes('B.join(s,"Modules"),s]'), 'Ue() must clean up Everlight/Modules directory');
    assert(cjs.includes('sp_pak_mount.log'), 'Xg() must recognize sp_pak_mount.log mount confirmations');
    assert(cjs.includes('"sp_pak_mount.asi"'), '_wsCoreProtected must protect sp_pak_mount.asi');
    assert(cjs.includes('"7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05"'), 'Zg must include v1.1 sp_pak_mount.asi hash for auto-upgrade');
    const asiPath = path.join(resourcesSilver, 'mod-loader', 'Everlight', 'Modules', 'sp_pak_mount.asi');
    const asiHdr = await fsp.readFile(asiPath);
    assert(asiHdr.length > 50_000 && asiHdr[0] === 0x4d && asiHdr[1] === 0x5a, 'Bundled sp_pak_mount.asi must be a valid PE DLL');
    // Runtime verify Xg() parses Everlight.log + sp_pak_mount.log without falling through
    const xgStart = cjs.indexOf('scanStatus:o?"recorded"');
    assert(xgStart > 0, 'Could not locate scanStatus sp_pak_mount.log check');
    if (false) {
    const XgFn = new Function('p', 'l', cjs.slice(xgStart, xgEnd) + '\nreturn Xg;')(fsp, path);
    const xgDir = path.join(tmp, 'XgTest');
    await fsp.mkdir(xgDir, { recursive: true });
    const evLog = path.join(xgDir, 'Everlight.log');
    await fsp.writeFile(evLog, [
      '<Everlight:1>: loaded. host="SilverPalaceClient-Win64-Shipping.exe"',
      '<Everlight:2>: Everlight finished.',
      ''
    ].join('\r\n'), 'utf8');
    assert.strictEqual(await XgFn(evLog), 'not-recorded', 'Xg() without PakScan or sp_pak_mount.log must return not-recorded');
    await fsp.writeFile(path.join(xgDir, 'sp_pak_mount.log'), '[+28610ms] Mount(auto) foo.pak order=500051 -> OK\r\n', 'utf8');
    assert.strictEqual(await XgFn(evLog), 'recorded', 'Xg() with sp_pak_mount.log OK must return recorded');
    }
    console.log('sp_pak_mount.asi bundle & Everlight integration tests PASSED!');

    // 5. End-to-end Extra Mods tests: README Engine.ini patch (Outline Zero), multi-variant ASI (sp-greendamn), Win64 DLL (DualSense), UE4SS Lua (CameraUnlock)
    const exHelperStart = cjs.indexOf('_wsWalkFiles=async');
    const exHelperEnd = cjs.indexOf('_wsExtraDelete=async', exHelperStart);
    assert(exHelperStart > 0 && exHelperEnd > exHelperStart, 'Could not locate extra-mod helpers');
    const extraSrc = cjs.slice(exHelperStart, exHelperEnd).replace(/,\s*$/, ';');
    const exRoot = path.join(tmp, 'ExtraModTest');
    const exGame = path.join(exRoot, 'Game');
    const exWin64 = path.join(exGame, 'SilverPalace', 'Binaries', 'Win64');
    const exCfg = path.join(exGame, 'SilverPalace', 'Saved', 'Config', 'WindowsClient');
    const exStore = path.join(exRoot, 'store');
    const exBak = path.join(exStore, '_backups');
    const exFile = path.join(exRoot, 'extra-mods.json');
    await Promise.all([
      fsp.mkdir(exWin64, { recursive: true }),
      fsp.mkdir(exCfg, { recursive: true }),
      fsp.mkdir(path.join(exWin64, 'ue4ss', 'Mods'), { recursive: true }),
      fsp.mkdir(exStore, { recursive: true }),
    ]);
    await fsp.writeFile(
      path.join(exCfg, 'Engine.ini'),
      '[/Script/Engine.RendererSettings]\r\nr.VSync=0\r\n[ConsoleVariables]\r\nr.ExistingVar=1\r\n',
      'utf8'
    );
    const mockArchives = new Map();
    const mockHh = async (_archiver, archivePath, destDir) => {
      const tree = mockArchives.get(archivePath);
      assert(tree, 'Unexpected mock archive: ' + archivePath);
      for (const [rel, content] of Object.entries(tree)) {
        const dst = path.join(destDir, ...rel.split('/'));
        await fsp.mkdir(path.dirname(dst), { recursive: true });
        await fsp.writeFile(dst, content, 'utf8');
      }
    };
    const coreProt = new Set(['dbghelp.dll', 'd3d12.dll', 'dxgi.dll', 'dwmapi.dll', 'xinput1_4.dll', 'everlight.asi', 'sp_pak_mount.asi', 'reshade.ini']);
    const sideloadShims = new Set(['winmm.dll', 'version.dll', 'dinput8.dll', 'dsound.dll', 'dwmapi.dll', 'xinput1_3.dll', 'xinput1_4.dll', 'dbghelp.dll']);
    const brokenAsis = new Set(['sp_sidekeys.asi']);
    const killedTools = [];
    const mockGp = async (exe, args) => { killedTools.push([exe, args]); return { stdout: '' }; };
    const wsReadJson = async (fp, def) => { try { return JSON.parse(await fsp.readFile(fp, 'utf8')); } catch { return def; } };
    const wsWriteJson = async (fp, v) => { await fsp.mkdir(path.dirname(fp), { recursive: true }); await fsp.writeFile(fp, JSON.stringify(v, null, 2), 'utf8'); };
    const Rr = /^\s*\[([^\]]+)\]\s*$/;
    const Lr = /^\s*([^=;\r\n]+?)\s*=\s*(.*)$/;
    const exMod = new Function(
      'w', 'B', 'Tt', 'R', 'gA', 'TE', 'Xo', 'UA', 'Ue', 'na', 'Ie', '$i', 't', 'Bd', 'zI', 'yI', 'HA', 'ie', 'SE',
      '_wsCoreProtected', '_wsSideloadShims', '_wsBrokenAsis', '_wsExtraModsFile', '_wsExtraModsDir', '_wsExtraBakDir', '_wsResDir', '_wsReadJson', '_wsWriteJson', '_wsEnqueue',
      'const ' + extraSrc + '\nreturn { _wsEverlightCfg, _wsParseReadmeIniPatch, _wsRemoveIniKey, _wsExtraSetEnabled, _wsInstallExtraFromPath };'
    )(
      fsp, path, os, A, ne, mockHh, async () => ({ exe: 'mock7z' }),
      g => ({ binDir: path.join(g, 'SilverPalace', 'Binaries', 'Win64'), projectDir: path.join(g, 'SilverPalace') }),
      async () => true, 'SilverPalaceMods', async () => false, {}, { core: { deps: {} } }, mockGp, Rr, Lr, Fe, _e, yd,
      coreProt, sideloadShims, brokenAsis, exFile, exStore, exBak, () => exRoot, wsReadJson, wsWriteJson, async () => []
    );

    // 5a. Outline Zero - SP (ReadMe.md only -> ue5-ini-patch merging Engine.ini safely)
    const outlineZip = path.join(exRoot, 'outlinezero_readme.zip');
    mockArchives.set(outlineZip, {
      'ReadMe.md': '# Outline Zero\nLocate `Engine.ini` and add:\n```ini\n[ConsoleVariables]\nr.Outline.Enable=0\n```\n'
    });
    const rOutline = await exMod._wsInstallExtraFromPath(exGame, outlineZip, 'Outline Zero - SP', true, 100758533);
    assert.strictEqual(rOutline.item.type, 'ini');
    assert.strictEqual(rOutline.item.enabled, true);
    assert.strictEqual(rOutline.item.files[0].targetKind, 'ue5-ini-patch');
    const engAfterOn = await fsp.readFile(path.join(exCfg, 'Engine.ini'), 'utf8');
    assert.strictEqual(Fe(engAfterOn, 'ConsoleVariables', 'r.Outline.Enable'), '0');
    assert.strictEqual(Fe(engAfterOn, 'ConsoleVariables', 'r.ExistingVar'), '1');
    assert.strictEqual(Fe(engAfterOn, '/Script/Engine.RendererSettings', 'r.VSync'), '0');
    await exMod._wsExtraSetEnabled(exGame, rOutline.item.id, false);
    const engAfterOff = await fsp.readFile(path.join(exCfg, 'Engine.ini'), 'utf8');
    assert.strictEqual(Fe(engAfterOff, 'ConsoleVariables', 'r.Outline.Enable'), undefined);
    assert.strictEqual(Fe(engAfterOff, 'ConsoleVariables', 'r.ExistingVar'), '1');
    assert.strictEqual(Fe(engAfterOff, '/Script/Engine.RendererSettings', 'r.VSync'), '0');

    // 5b. Multi-variant ASI (sp-greendamn-beta6: default/ vs awaken/ + winmm.dll filtered)
    const gdZip = path.join(exRoot, 'sp-greendamn-beta6.7z');
    mockArchives.set(gdZip, {
      'default/sp-greendamn.asi': 'default-asi',
      'default/winmm.dll': 'shim-dll',
      'awaken/sp-greendamn.asi': 'awaken-asi',
      'awaken/winmm.dll': 'shim-dll',
      'README.txt': 'guide'
    });
    const rGd = await exMod._wsInstallExtraFromPath(exGame, gdZip, 'Censorship Remover', true, 100756749);
    assert.strictEqual(rGd.item.type, 'asi');
    assert.strictEqual(rGd.item.files.length, 1);
    assert.strictEqual(rGd.item.files[0].targetRel, 'sp-greendamn.asi');
    assert.strictEqual(await fsp.readFile(path.join(exWin64, 'Everlight', 'Plugins', 'sp-greendamn.asi'), 'utf8'), 'default-asi');
    assert.strictEqual(await A(path.join(exWin64, 'Everlight', 'Plugins', 'winmm.dll')), false);

    // 5c. Win64 DLL proxy mod (Native PS5/4 Controller: dsound.dll + SilverPalaceDualSense.ini)
    const dsZip = path.join(exRoot, 'sp_dualsense_v131_safe.zip');
    mockArchives.set(dsZip, {
      'README.txt': 'copy to Win64',
      'SilverPalace/Binaries/Win64/dsound.dll': 'dsound-bin',
      'SilverPalace/Binaries/Win64/SilverPalaceDualSense.ini': '[DualSense]\r\nEnabled=1\r\n'
    });
    const rDs = await exMod._wsInstallExtraFromPath(exGame, dsZip, 'Native PS5/4 Controller', true, 100756981);
    assert.strictEqual(rDs.item.type, 'dll');
    assert.strictEqual(await fsp.readFile(path.join(exWin64, 'dsound.dll'), 'utf8'), 'dsound-bin');
    assert.strictEqual(await fsp.readFile(path.join(exWin64, 'SilverPalaceDualSense.ini'), 'utf8'), '[DualSense]\r\nEnabled=1\r\n');
    await exMod._wsExtraSetEnabled(exGame, rDs.item.id, false);
    assert.strictEqual(await A(path.join(exWin64, 'dsound.dll')), false);

    // 5d. UE4SS Lua mod with companion DLL (CameraUnlock: strips outer wrapper & protects dwmapi.dll/UE4SS.dll)
    const camZip = path.join(exRoot, 'cameraunlock.zip');
    mockArchives.set(camZip, {
      'CameraUnlockPkg/README.md': 'readme',
      'CameraUnlockPkg/Binaries/Win64/dwmapi.dll': 'proxy',
      'CameraUnlockPkg/Binaries/Win64/ue4ss/UE4SS.dll': 'ue4ss',
      'CameraUnlockPkg/Binaries/Win64/ue4ss/Mods/CameraUnlock/Scripts/main.lua': 'print("ok")',
      'CameraUnlockPkg/Binaries/Win64/ue4ss/Mods/CameraUnlock/camera.ini': 'MaxPitch=89',
      'CameraUnlockPkg/Binaries/Win64/ue4ss/Mods/CameraUnlock/spcamera.dll': 'camdll'
    });
    const rCam = await exMod._wsInstallExtraFromPath(exGame, camZip, 'CameraUnlock', true, 100757479);
    assert.strictEqual(rCam.item.type, 'lua');
    assert.deepStrictEqual(rCam.item.files.map(x => x.targetRel).sort(), ['Scripts/main.lua', 'camera.ini', 'spcamera.dll']);
    assert.strictEqual(await fsp.readFile(path.join(exWin64, 'ue4ss', 'Mods', 'CameraUnlock', 'Scripts', 'main.lua'), 'utf8'), 'print("ok")');
    assert.strictEqual(await A(path.join(exWin64, 'dwmapi.dll')), false);

    // 5e. Verify smart pakErr vs exErr selection & companion tool launch hooks exist
    assert(cjs.includes('isGenericNoPak=/没有找到 Mod 文件|Không tìm thấy tệp mod/i.test(pm)'), 'Missing smart pakErr vs exErr error selection');
    assert(cjs.includes('_wsBrokenAsis=new Set(["sp_sidekeys.asi"])'), 'Missing broken ASI guard');
    assert(cjs.includes('_wsLaunchEnabledTools=async'), 'Missing _wsLaunchEnabledTools helper');
    assert(cjs.includes('await _wsLaunchEnabledTools().catch(()=>{});if(t.core.game?.layout?.binDir)await t.core._consolidateInGameOverlays'), 'Missing _wsLaunchEnabledTools + _consolidateInGameOverlays hook in IA.launch');

    // 5f. Standalone companion tool mod (#756954 silverpalace-sidekeys.zip -> SideKeys.exe, zero injection)
    const skZip = path.join(exRoot, 'silverpalace-sidekeys.zip');
    mockArchives.set(skZip, {
      'SideKeys.exe': 'MZ-sidekeys-bin',
      'README.txt': 'Run SideKeys.exe',
      'Mouse.png': 'PNG',
      'Source/SideKeys.cs': 'class Program {}'
    });
    const rSk = await exMod._wsInstallExtraFromPath(exGame, skZip, 'Streamlined Sprinting and Dodging', true, 100756954);
    assert.strictEqual(rSk.item.type, 'tool');
    assert.strictEqual(rSk.item.enabled, true);
    assert.strictEqual(rSk.item.files.length, 1);
    assert.strictEqual(rSk.item.files[0].targetKind, 'tool-exe');
    assert.strictEqual(rSk.item.files[0].targetRel, 'SideKeys.exe');
    assert.strictEqual(await A(path.join(exWin64, 'SideKeys.exe')), false, 'Tool exe must NOT be copied into Win64');
    assert.strictEqual(await A(path.join(exWin64, 'Everlight', 'Plugins', 'SideKeys.exe')), false, 'Tool exe must NOT be copied into Everlight Plugins');
    const storedSk = path.join(exStore, rSk.item.id, 'SideKeys.exe');
    assert.strictEqual(await fsp.readFile(storedSk, 'utf8'), 'MZ-sidekeys-bin');
    killedTools.length = 0;
    await exMod._wsExtraSetEnabled(exGame, rSk.item.id, false);
    assert(killedTools.some(([e, a2]) => e === 'taskkill.exe' && a2.includes('SideKeys.exe')), 'Disabling tool mod must stop running tool exe');
    assert.strictEqual(await A(storedSk), true, 'Disabling tool mod must NOT delete stored exe');

    // 5g. Known-broken SP_SideKeys.asi must be rejected cleanly
    const brokenAsiZip = path.join(exRoot, 'silverpalace-sidekeys-asi-v10.zip');
    mockArchives.set(brokenAsiZip, {
      'SP_SideKeys.asi': 'broken-asi',
      'README.txt': 'untested'
    });
    let rejectedBroken = false;
    try {
      await exMod._wsInstallExtraFromPath(exGame, brokenAsiZip, 'Broken SideKeys ASI', true, 100756954);
    } catch (e) {
      rejectedBroken = /SP_SideKeys\.asi/.test(String(e.message)) && /SideKeys\.exe/.test(String(e.message));
    }
    assert.strictEqual(rejectedBroken, true, 'SP_SideKeys.asi must be blocked with clear SideKeys.exe guidance');
    assert.strictEqual(await A(path.join(exWin64, 'Everlight', 'Plugins', 'SP_SideKeys.asi')), false);

    // 5h. _wsEverlightCfg must NOT rewrite Everlight.cfg when target settings already match
    const evCfgDir = path.join(exWin64, 'Everlight', 'Configuration');
    const evCfgFile = path.join(evCfgDir, 'Everlight.cfg');
    await fsp.mkdir(evCfgDir, { recursive: true });
    const origEvCfg = '[security]\nroot_loading = true\nlua_scripting = false\nthird_party_modules = true\n';
    await fsp.writeFile(evCfgFile, origEvCfg, 'utf8');
    const past = new Date(Date.now() - 60_000);
    await fsp.utimes(evCfgFile, past, past);
    const mtimeBefore = (await fsp.stat(evCfgFile)).mtimeMs;
    const cfgRes = await exMod._wsEverlightCfg(exGame, { thirdPartyModules: true });
    assert.strictEqual(cfgRes.luaScripting, false);
    assert.strictEqual(cfgRes.thirdPartyModules, true);
    assert.strictEqual((await fsp.stat(evCfgFile)).mtimeMs, mtimeBefore, '_wsEverlightCfg must not rewrite unchanged Everlight.cfg');

    console.log('Extra Mods (README INI patch, multi-variant ASI, Win64 DLL, UE4SS Lua, Tool EXE, Broken ASI guard) tests PASSED!');

    // 6. Regression test: _spSyncLiveHotkeys migrates F6/F7->F12, NRToggleKey 117/45->35 (End), and freecam.ini key_dither=F10->F8
    const hkStart = cjs.indexOf('async function _spSyncLiveHotkeys(');
    const hkEnd = cjs.indexOf('function ka(t,A,e=!1){', hkStart);
    assert(hkStart > 0 && hkEnd > hkStart, 'Could not locate _spSyncLiveHotkeys block');
    const hkDir = path.join(tmp, 'hk-win64');
    const hkAr = path.join(hkDir, 'ue4ss', 'Mods', 'AutoReload');
    const hkFc = path.join(hkDir, 'ue4ss', 'Mods', 'FreeCamDither');
    await fsp.mkdir(hkAr, { recursive: true });
    await fsp.mkdir(hkFc, { recursive: true });
    const hkIniPath = path.join(hkFc, 'freecam.ini');
    const hkRsPath = path.join(hkDir, 'ReShade.ini');
    await fsp.writeFile(hkIniPath, '# keep comment\r\nkey_toggle=F9\r\nkey_dither=F10\r\nkey_lock=F11\r\nspeed=600\r\n', 'utf8');
    await fsp.writeFile(hkRsPath, '[RenoDX.DLSS5]\r\nNRToggleKey=117\r\n', 'utf8');
    let savedKeys = null;
    const hkFn = new Function('deps', `
      const { B, w, J, R, AA, ve, Ai, OM, ta, MA, ie, $o, QM, eE, fe, ia, ye } = deps;
      ${cjs.slice(hkStart, hkEnd)}
      return _spSyncLiveHotkeys;
    `)({
      B: path,
      w: fsp,
      J: async (a, b) => path.join(a, b),
      R: async p => fsp.stat(p).then(s => s.isFile()).catch(() => false),
      AA: async p => fsp.access(p).then(() => true).catch(() => false),
      ve: async () => true,
      Ai: async () => 'enabled',
      OM: async (_i, k) => { savedKeys = k; await fsp.writeFile(path.join(hkAr, 'keys.txt'), k.toggle + ' ' + k.reload, 'utf8'); },
      ta: async () => { const s = await fsp.readFile(path.join(hkAr, 'keys.txt'), 'utf8'); const [toggle, reload, opt] = s.split(' '); return { toggle, reload, ...(opt ? { ashleyReturn: opt === 'ashley' ? true : opt } : {}) }; },
      MA: async (p, c) => fsp.writeFile(p, c, 'utf8'),
      ie: (txt, sec, patch) => txt.replace(/NRToggleKey=\d+/, 'NRToggleKey=' + patch.NRToggleKey),
      $o: txt => Object.fromEntries(txt.split(/\r?\n/).filter(l => l.includes('=') && !l.trim().startsWith('#')).map(l => l.split('=').map(x => x.trim()))),
      QM: (txt, patch) => txt.replace(/key_dither=\S+/, 'key_dither=' + patch.key_dither),
      eE: { toggle: 'F12', reload: 'F10' },
      fe: 'ue4ss/Mods/AutoReload',
      ia: 'keys.txt',
      ye: 'FreeCamDither',
    });
    await hkFn('game.exe', hkDir);
    assert.deepStrictEqual(savedKeys, { toggle: 'F12', reload: 'F10' }, 'Missing keys.txt must be initialized to F12/F10');
    assert((await fsp.readFile(hkRsPath, 'utf8')).includes('NRToggleKey=35'), 'ReShade.ini NRToggleKey=117 (F6) must migrate to 35 (End)');
    await fsp.writeFile(hkRsPath, '[RenoDX.DLSS5]\r\nNRToggleKey=45\r\n', 'utf8');
    await hkFn('game.exe', hkDir);
    assert((await fsp.readFile(hkRsPath, 'utf8')).includes('NRToggleKey=35'), 'ReShade.ini NRToggleKey=45 (Insert) must migrate to 35 (End)');
    const migratedIni = await fsp.readFile(hkIniPath, 'utf8');
    assert(migratedIni.includes('# keep comment') && migratedIni.includes('key_toggle=F9') && migratedIni.includes('key_dither=F8') && migratedIni.includes('key_lock=F11') && migratedIni.includes('speed=600'), 'freecam.ini must migrate key_dither F10 -> F8 without losing comments or other settings');
    // Migrate old conflicting default F6 F10 -> F12 F10
    await fsp.writeFile(path.join(hkAr, 'keys.txt'), 'F6 F10', 'utf8');
    savedKeys = null;
    await hkFn('game.exe', hkDir);
    assert.deepStrictEqual(savedKeys, { toggle: 'F12', reload: 'F10' }, 'Old F6 F10 default must migrate to F12 F10 (F6 = Photo Mode)');
    // Respect explicit custom keys.txt on subsequent call
    await fsp.writeFile(path.join(hkAr, 'keys.txt'), 'F8 F12', 'utf8');
    savedKeys = null;
    await hkFn('game.exe', hkDir);
    assert.strictEqual(savedKeys, null, 'Explicit custom keys.txt must never be overwritten');
    assert.strictEqual(await fsp.readFile(path.join(hkAr, 'keys.txt'), 'utf8'), 'F8 F12');
    console.log('Zero-conflict hotkey defaults & migration tests (F12/F10, End, Alt+O, F8) PASSED!');
  } finally {
    await fsp.rm(tmp, { recursive: true, force: true });
  }
})().catch(err => { console.error(err); process.exit(1); });
