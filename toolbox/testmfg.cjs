const fs = require('fs');
const fsp = require('fs/promises');
const path = require('path');
const crypto = require('crypto');
const os = require('os');
const assert = require('assert');
const ac = require('acorn');

const preload = fs.readFileSync('localized-preload.cjs', 'utf8');
const cjs = fs.readFileSync('localized-index.cjs', 'utf8');
const js = fs.readFileSync('localized-index-dbcWqAnE.js', 'utf8');

ac.parse(preload, { ecmaVersion: 'latest', sourceType: 'script' });
ac.parse(cjs, { ecmaVersion: 'latest', sourceType: 'script' });
ac.parse(js, { ecmaVersion: 'latest', sourceType: 'module' });
console.log('AST parse OK (preload + main + renderer)');

// Verify preload & IPC bindings + AboutPage repo link
for (const key of ['installMfg6x', 'uninstallMfg6x', 'setRayTracing', 'setLowLatency', 'fastLaunch', 'viManifest', 'viEnable', 'viDisable', 'viSetup', 'viOpenApp']) {
  assert(preload.includes(key + ':'), `Missing preload key: ${key}`);
  assert(cjs.includes(`J.${key},`), `Missing main IPC handler: ${key}`);
}
assert(cjs.includes('mfg6x:"https://github.com/Talya1412/silverpalace-mfg6x"'), 'Missing Talya1412 repo in openLink allowlist');
assert(cjs.includes('viethoa:"https://silverpalacetools.com/vi/viet-hoa"'), 'Missing silverpalacetools.com in openLink allowlist');
for (const wsKey of ['workshopTranslate', 'workshopInstalled', 'workshopInstall', 'workshopAutoDownload', 'workshopNexusKey', 'workshopHasNexusKey', 'workshopToggle', 'workshopUninstall', 'modSetPriority', 'extraModsList', 'extraModsToggle', 'extraModsDelete', 'extraModsImport', 'everlightConfig', 'modQueueGet', 'modQueueRemove', 'modQueueFlush', 'modQueueApplyRestart', 'modConflicts', 'onModQueueApplied']) {
  assert(preload.includes(wsKey + ':'), `Missing preload workshop key: ${wsKey}`);
}
for (const wsChan of ['silver:workshop-translate', 'silver:workshop-installed', 'silver:workshop-install', 'silver:workshop-auto-download', 'silver:workshop-nexus-key', 'silver:workshop-has-nexus-key', 'silver:workshop-toggle', 'silver:workshop-uninstall', 'silver:mod-set-priority', 'silver:extra-mods-list', 'silver:extra-mods-toggle', 'silver:extra-mods-delete', 'silver:extra-mods-import', 'silver:everlight-config', 'silver:mod-queue-get', 'silver:mod-queue-remove', 'silver:mod-queue-flush', 'silver:mod-queue-apply-restart', 'silver:mod-conflicts', 'silver:mod-queue-applied']) {
  assert(cjs.includes(`"${wsChan}"`), `Missing main workshop IPC channel: ${wsChan}`);
}
assert(cjs.includes('ws-fetch-extra') && cjs.includes('ws-download-nexus') && cjs.includes('installed-updates') && cjs.includes('_wsLiveInstalled') && cjs.includes('_wsInstallExtraFromPath') && cjs.includes('_wsEverlightCfg'), 'Missing GameBanana/Nexus + Auto-Update + Extra Mods logic in main process');
assert(cjs.includes('_wsExtractPakToLib') && cjs.includes('_wsFlushQueue') && cjs.includes('_wsApplyAndRestart') && cjs.includes('_wsEnsureQueueWatcher') && cjs.includes('_wsFlushQueue("pre-launch")') && cjs.includes('installedInGame:!0'), 'Missing In-Game Mod Download & Auto-Apply Queue logic in main process');
assert(cjs.includes('_wsScanModAssets') && cjs.includes('_wsComputeConflicts') && cjs.includes('_wsAssetConflictsFor'), 'Missing real .utoc/.pak asset-level conflict scanner in main process');
assert(cjs.includes('_spLocalRoot=l.join(h,"Mods","SpLocalContent")') && cjs.includes('_spEnsurePlugin') && cjs.includes('_spCloseIdleLauncher') && cjs.includes('autoEnableErr'), 'Missing SpLocalContent + Idle Launcher auto-close + autoEnableErr in main process');
assert(js.includes('v.autoEnableErr'), 'Missing autoEnableErr warning toast in renderer');
assert(js.includes('const wsAutoTr = '), 'Missing wsAutoTr declaration in renderer (would crash VariantPicker!)');
assert(js.includes('ModQueueBanner') && js.includes('refreshModQueue') && js.includes('flushModQueue') && js.includes('applyAndRestartModQueue') && js.includes('ensureModQueueListener') && js.includes('sp-mod-queue-applied') && js.includes('queuedOp'), 'Missing In-Game Mod Queue UI components in renderer');
assert(js.includes('AssetConflictsBanner') && js.includes('refreshModConflicts') && js.includes('assetConflicts') && js.includes('keepOnlyConflictMod'), 'Missing AssetConflictsBanner UI in renderer');
assert(js.includes('DirectModBtn') && js.includes('setWorkshopAutoTranslate') && js.includes('setWorkshopAutoDownload') && js.includes('setWorkshopAutoUpdate') && js.includes('setWorkshopAutoEnable') && js.includes('runWorkshopUpdateInstalled'), 'Missing Workshop Auto-Translate, Auto-Update, Auto-Enable & Auto-Download UI components');
assert(js.includes('toggleWorkshopMod') && js.includes('uninstallWorkshopMod') && js.includes('ModPrioSelect') && js.includes('sameCharConflicts') && js.includes('ExtraModsSection'), 'Missing Workshop Toggle/Uninstall, Priority, Conflict Banner & Extra Mods UI');
assert(js.includes('setSourceFilter') && js.includes('"GameBanana"') && js.includes('"Nexus Mods"') && js.includes('saveNexusKey'), 'Missing Multi-Source GameBanana + Nexus Mods UI');
assert(!js.includes('mod.nameEn, workshopTitle(mod, lang),'), 'Unfixed ReferenceError `lang` inside matchesWorkshopMod');
assert(js.includes('Talya1412/silverpalace-mfg6x'), 'Missing Talya1412 repo button in AboutPage');
assert(js.includes('silverpalacetools.com'), 'Missing silverpalacetools.com button in UI');

// 1. Test ReShade.ini Kp() & qp() round-trip (v1.7.5)
const ltStart = cjs.indexOf('zt={frameGen:');
const ltEnd = cjs.indexOf(',Nd=u.z.enum', ltStart);
const ltExpr = cjs.slice(ltStart, ltEnd);

const feStart = cjs.indexOf('const Rr=/^');
const ypEnd = cjs.indexOf('async function pi(', feStart);
const iniSlice = cjs.slice(feStart, ypEnd);

const fn = new Function('const ' + ltExpr + ';\n' + iniSlice + '\nreturn { Lt: zt, mp: Kp, yp: qp, Fe: je, _e: Be, yd: Xd, _s: qs };');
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
const mEnd = cjs.indexOf('async setFreeCamDither(e){', mStart);
assert(mStart > 0 && mEnd > mStart, 'Could not locate injected MFG methods');
assert(cjs.includes('const ai=()=>l.join(L.app.getPath("userData"),"modules");'), 'Missing persistent userData/modules ai patch');
assert(cjs.includes('function py(){return{toolboxDir:tu(),modulesDir:l.join(L.app.getPath("userData"),"modules","silver"),'), 'Missing persistent userData/modules/silver py() patch');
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
  'p', 'l', 'Q', 'F', 'ie', 'Ge', 'we', 'je', 'Be', 'Xd', 'wt', 'oi', 'R', 'U', 'Kn',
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
  const resourcesSilver = path.resolve('../../outputs/SilverPalace-VI-1.7.5/resources/silver');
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
    const acFn = new Function('p', 'l', 'const ' + cjs.slice(acStart, acEnd) + '\nreturn { _wsComputeConflicts, _wsAssetConflictsFor };');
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
    assert(cjs.includes('l.join(i,"Modules"),i]'), 'hn() must clean up Everlight/Modules directory');
    assert(cjs.includes('sp_pak_mount.log'), 'Xg() must recognize sp_pak_mount.log mount confirmations');
    assert(cjs.includes('"sp_pak_mount.asi"'), '_wsCoreProtected must protect sp_pak_mount.asi');
    const asiPath = path.join(resourcesSilver, 'mod-loader', 'Everlight', 'Modules', 'sp_pak_mount.asi');
    const asiHdr = await fsp.readFile(asiPath);
    assert(asiHdr.length > 50_000 && asiHdr[0] === 0x4d && asiHdr[1] === 0x5a, 'Bundled sp_pak_mount.asi must be a valid PE DLL');
    // Runtime verify Xg() parses Everlight.log + sp_pak_mount.log without falling through
    const xgStart = cjs.indexOf('async function Xg(a){');
    const xgEnd = cjs.indexOf('async function Jc(a){', xgStart);
    assert(xgStart > 0 && xgEnd > xgStart, 'Could not locate Xg()');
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
    console.log('sp_pak_mount.asi bundle & Everlight integration tests PASSED!');
  } finally {
    await fsp.rm(tmp, { recursive: true, force: true });
  }
})().catch(err => { console.error(err); process.exit(1); });
