#!/usr/bin/env node
// prepare-assets.mjs <appDir> — generates the git-ignored app/ assets from a packed
// Silvernia 1.7.6.11 app dir:
//   app/ui              — out/renderer of resources/app.asar + bridge.js (as before)
//   app/resources/silver — mod-loader / HotReload / freecam-dither payload trees copied
//                          byte-for-byte, plus embedded/ binaries extracted from the
//                          bundle's base64 `_r` table (hot-mode wrapper/loader,
//                          AutoReload.dll, main.lua). Every file is verified against
//                          tools/silver-manifest.sha256; any mismatch aborts.
import fs from 'fs';
import path from 'path';
import crypto from 'crypto';
import { fileURLToPath } from 'node:url';
import { upgradeSidebarCurrentPage } from './sidebar-current-page.mjs';
import { upgradeAnnouncementDedupe } from './announcements-dedupe.mjs';
import { upgradeReleaseNotesSummary } from './release-note-summary.mjs';
import { upgradeScreenshotThumbnailCache } from './screenshot-thumbnail-cache.mjs';
import { upgradeScreenshotListRequest } from './screenshot-list-request.mjs';
import { upgradeScreenshotDateLocale } from './screenshot-date-locale.mjs';
import { upgradeAboutVersion } from './about-version-upgrade.mjs';
import { upgradeFooterVersion } from './footer-version-upgrade.mjs';
import { upgradeAccountDateLocale } from './account-date-locale.mjs';
import { upgradeLangSwitcher } from './lang-switcher-upgrade.mjs';
import { upgradeWorkshopRenderer } from './workshop-markup-upgrade.mjs';
import { upgradeStatusChipsI18n } from './status-chips-i18n.mjs';
import { redesign } from './redesign/index.mjs';
import { upgrade, upgradeStyles, previewFive, previewFiveStyles } from './redesign/upgrade.mjs';
import { launchPreload } from './redesign/launch-guard.mjs';
import { installFreecam } from './redesign/freecam-assets.mjs';

const legacyUi = process.argv.includes('--legacy-ui') || process.env.SLN_LEGACY_UI === '1';
const appDir = process.argv[2];
if (!appDir) { console.error('usage: prepare-assets.mjs <appDir>'); process.exit(2); }
const asarPath = path.join(appDir, 'resources', 'app.asar');
const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const outDir = path.join(repoRoot, 'app', 'ui');

function readAsar(file) {
  const b = fs.readFileSync(file);
  const headerSize = b.readUInt32LE(12);
  const header = JSON.parse(b.subarray(16, 16 + headerSize).toString('utf8'));
  const dataOff = 8 + b.readUInt32LE(4);
  const files = new Map();
  (function walk(d, p) {
    for (const [k, v] of Object.entries(d.files)) {
      if (v.files) walk(v, p + k + '/');
      else if (v.offset !== undefined) files.set(p + k, b.subarray(dataOff + Number(v.offset), dataOff + Number(v.offset) + v.size));
    }
  })(header, '');
  return files;
}

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex');
}

function loadManifest() {
  const p = path.join(repoRoot, 'tools', 'silver-manifest.sha256');
  const map = new Map();
  for (const line of fs.readFileSync(p, 'utf8').split(/\r?\n/)) {
    const m = /^([a-f0-9]{64})\s\s(.+)$/.exec(line.trim());
    if (m) map.set(m[2], m[1]);
  }
  return map;
}

// ---------- part 1: UI (unchanged prepare-ui logic) ----------
const files = readAsar(asarPath);
const renderer = [...files.keys()].filter((k) => k.startsWith('out/renderer/'));
const preloadKey = 'out/preload/index.cjs';
if (!renderer.length) { console.error('no out/renderer in asar'); process.exit(1); }
if (!files.has(preloadKey)) { console.error('no preload in asar'); process.exit(1); }

// Validate the 1.7.6.11 anchors before replacing the generated UI.
const copyText = fs.readFileSync(path.join(repoRoot, 'toolbox', 'copy_text.js'), 'utf8');
const matches = renderer.filter(k => k.endsWith('.js') && files.get(k).includes('async function spCopy('));
if (matches.length !== 1) throw Error('Expected one clipboard renderer, found ' + matches.length);
const [entry] = matches;
const source = files.get(entry).toString('utf8');
const start = source.indexOf('async function copyText(text) {');
const end = source.indexOf('async function spCopy(');
if (start < 0 || end <= start) throw Error('Unexpected clipboard helpers in ' + entry);
const nl = source.includes('\r\n') ? '\r\n' : '\n';
files.set(entry, Buffer.from(source.slice(0, start) + copyText.replace(/\r?\n/g, nl) + source.slice(end)));

const languageSwitcher = fs.readFileSync(path.join(repoRoot, 'toolbox', 'lang_switcher_ui.js'), 'utf8');
const workshopTemplate = fs.readFileSync(path.join(repoRoot, 'toolbox', 'workshop_detail_ui.js'), 'utf8');
const aboutBuildVersion = JSON.parse(fs.readFileSync(path.join(repoRoot, 'app', 'tauri.conf.json'), 'utf8')).version;
let aboutPanels = 0;
for (const k of renderer) {
  const buf = files.get(k);
  if (!k.endsWith('.js')) continue;
  if (buf.includes('function SpLangSwitcher() {')) {
    files.set(k, Buffer.from(upgradeLangSwitcher(buf.toString('utf8'), languageSwitcher)));
  }
  if (buf.includes('function Sidebar() {')) {
    files.set(k, Buffer.from(upgradeSidebarCurrentPage(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function parseAnnouncementsPayload(raw) {')) {
    files.set(k, Buffer.from(upgradeAnnouncementDedupe(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function releaseNotesSummary(notes, lang) {')) {
    files.set(k, Buffer.from(upgradeReleaseNotesSummary(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function ScreenshotManagerPanel({ modsList }) {')) {
    files.set(k, Buffer.from(upgradeScreenshotThumbnailCache(files.get(k).toString('utf8'))));
    files.set(k, Buffer.from(upgradeScreenshotListRequest(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function ScreenshotManagerPanel({ modsList }) {') && buf.includes('globalThis.__SP_LOC =')) {
    files.set(k, Buffer.from(upgradeScreenshotDateLocale(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function accountDate(value, lang) {') && buf.includes('globalThis.__SP_LOC =')) {
    files.set(k, Buffer.from(upgradeAccountDateLocale(files.get(k).toString('utf8'))));
  }
  if (buf.includes('function spHtmlUnits(html)')) {
    files.set(k, Buffer.from(upgradeWorkshopRenderer(files.get(k).toString('utf8'), workshopTemplate)));
  }
  if (buf.includes('status.lowLatency ? "Độ trễ thấp"') || buf.includes('t2("低延迟", "Độ trễ thấp")')) {
    files.set(k, Buffer.from(upgradeStatusChipsI18n(files.get(k).toString('utf8'))));
  }
  if (buf.includes('className: "about-sub", children: [')) {
    files.set(k, Buffer.from(upgradeAboutVersion(files.get(k).toString('utf8'), aboutBuildVersion)));
    files.set(k, Buffer.from(upgradeFooterVersion(files.get(k).toString('utf8'), aboutBuildVersion)));
    if (!legacyUi) {
      const redesigned = redesign(files.get(k).toString('utf8'));
      const fixture = path.join(repoRoot, 'target', 'redesign-fixture', 'index-BKBZt0e8.js');
      fs.mkdirSync(path.dirname(fixture), { recursive: true });
      fs.writeFileSync(fixture, redesigned);
      const preview4 = upgrade(redesigned);
      const preview4Fixture = path.join(repoRoot, 'target', 'preview4-fixture', 'index-BKBZt0e8.js');
      fs.mkdirSync(path.dirname(preview4Fixture), { recursive: true });
      fs.writeFileSync(preview4Fixture, preview4);
      files.set(k, Buffer.from(previewFive(preview4)));
    }
    aboutPanels++;
  }
}
if (aboutPanels !== 1) throw new Error('Expected exactly one packed About panel');

fs.rmSync(outDir, { recursive: true, force: true });
for (const k of renderer) {
  const rel = k.slice('out/renderer/'.length);
  const dest = path.join(outDir, rel);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.writeFileSync(dest, files.get(k));
}

const indexPath = path.join(outDir, 'index.html');
let html = fs.readFileSync(indexPath, 'utf8');
if (html.includes('bridge.js')) { console.error('already prepared?'); process.exit(1); }
html = html.replace(/(<script type="module")/, '<script src="bridge.js"></script>\n    $1');
html = html.replace(/connect-src 'self'/, "connect-src 'self' ipc: http://ipc.localhost");
if (!legacyUi) {
  fs.copyFileSync(path.join(repoRoot, 'app', 'redesign', 'redesign.css'), path.join(outDir, 'redesign.css'));
  for (const name of upgradeStyles) fs.appendFileSync(path.join(outDir, 'redesign.css'), '\n' + fs.readFileSync(path.join(repoRoot, 'app', 'redesign', name + '.css'), 'utf8'));
  for (const name of previewFiveStyles) fs.appendFileSync(path.join(outDir, 'redesign.css'), '\n' + fs.readFileSync(path.join(repoRoot, 'app', 'redesign', name + '.css'), 'utf8'));
  html = html.replace('</head>', '<link rel="stylesheet" href="redesign.css">\n</head>');
}
fs.writeFileSync(indexPath, html);

const template = fs.readFileSync(path.join(repoRoot, 'app', 'bridge.js'), 'utf8');
const preloadSource = files.get(preloadKey).toString('utf8');
if (preloadSource.includes('__rec')) { console.error('instrumented test build, use a clean packed app dir'); process.exit(1); }
if (!template.includes('/*__PRELOAD_SOURCE__*/')) { console.error('bridge.js template missing marker'); process.exit(1); }
const guardedPreload = legacyUi ? preloadSource : launchPreload(preloadSource);
const bridge = template.replace('/*__PRELOAD_SOURCE__*/', () => guardedPreload);
fs.writeFileSync(path.join(outDir, 'bridge.js'), bridge);
console.log('ui prepared:', renderer.length + 1, 'files,', Math.round((fs.statSync(indexPath).size + bridge.length) / 1024) + 'k html+bridge');

// ---------- part 2: silver payloads ----------
const manifest = loadManifest();
const silverOut = path.join(repoRoot, 'app', 'resources', 'silver');
fs.rmSync(silverOut, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 });

const trees = ['mod-loader', 'HotReload', 'freecam-dither', 'anti-dither', 'mfg6x', 'filters', 'addons', 'scripts', 'archiver', 'bilibili', 'licenses'];
const written = new Map();
for (const tree of trees) {
  const srcDir = path.join(appDir, 'resources', 'silver', tree);
  if (!fs.statSync(srcDir, { throwIfNoEntry: false })?.isDirectory()) {
    console.error('missing payload tree:', srcDir);
    process.exit(1);
  }
  (function walk(d) {
    for (const ent of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, ent.name);
      if (ent.isDirectory()) { walk(p); continue; }
      const rel = tree + '/' + path.relative(srcDir, p).replace(/\\/g, '/');
      const dest = path.join(silverOut, rel);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      const bytes = fs.readFileSync(p);
      fs.writeFileSync(dest, bytes);
      written.set(rel, sha256(bytes));
    }
  })(srcDir);
}

// icon.ico: single file at the silver root, same manifest verification
{
  const bytes = fs.readFileSync(path.join(appDir, 'resources', 'silver', 'icon.ico'));
  const dest = path.join(silverOut, 'icon.ico');
  fs.writeFileSync(dest, bytes);
  written.set('icon.ico', sha256(bytes));
}

// embedded binaries: the `_r` table in the bundle (base64) + the lua template literal
const bundle = files.get('out/main/index.cjs').toString('utf8');
function grabStringKey(key, source) {
  const re = new RegExp('[,{]' + key + ':"');
  const m = re.exec(source);
  if (!m) return null;
  let j = m.index + m[0].length;
  let s = '';
  for (;; j++) {
    const c = source[j];
    if (c === '\\') { s += c + source[j + 1]; j++; continue; }
    if (c === '"') break;
    s += c;
  }
  return JSON.parse('"' + s + '"');
}
const ri = bundle.indexOf('var _r={wrapper:');
if (ri < 0) { console.error('no _r table in bundle'); process.exit(1); }
const rseg = bundle.slice(ri, ri + 930000);

const blobs = [
  ['wrapper', 'embedded/dbghelp-wrapper.dll'],
  ['loader', 'embedded/everlight-hot.asi'],
  ['dll', 'embedded/AutoReload.dll'],
];
for (const [key, rel] of blobs) {
  const v = grabStringKey(key, rseg);
  if (!v) { console.error('missing _r.' + key); process.exit(1); }
  const bytes = Buffer.from(v, 'base64');
  const dest = path.join(silverOut, rel);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.writeFileSync(dest, bytes);
  written.set(rel, sha256(bytes));
}
// lua: template literal, evaluated with exact JS semantics
const lm = /[,{]lua:`/.exec(rseg);
if (!lm) { console.error('no _r.lua'); process.exit(1); }
let j = lm.index + lm[0].length;
let raw = '';
for (;; j++) {
  const c = rseg[j];
  if (c === '\\') { raw += c + rseg[j + 1]; j++; continue; }
  if (c === '`') break;
  raw += c;
}
if (raw.includes('${')) { console.error('lua template has interpolation — refusing'); process.exit(1); }
const luaVal = eval('`' + raw + '`');
{
  const dest = path.join(silverOut, 'embedded/main.lua');
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  const bytes = Buffer.from(luaVal, 'utf8');
  fs.writeFileSync(dest, bytes);
  written.set('embedded/main.lua', sha256(bytes));
}

// Validate the original and replacement scripts, then check the shipped bytes.
installFreecam(outDir);
const freecamScript = 'freecam-dither/ue4ss/Mods/FreeCamDither/Scripts/main.lua';
written.set(freecamScript, sha256(fs.readFileSync(path.join(silverOut, freecamScript))));

// ---------- verify against the manifest ----------
let bad = 0;
for (const [rel, expect] of manifest) {
  const actual = written.get(rel);
  if (!actual) { console.error('manifest file not produced:', rel); bad++; continue; }
  if (actual !== expect) { console.error('sha256 mismatch:', rel, actual, '!=', expect); bad++; }
}
for (const rel of written.keys()) {
  if (!manifest.has(rel)) { console.error('produced file missing from manifest:', rel); bad++; }
}
if (bad) {
  fs.rmSync(silverOut, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 });
  console.error('silver payload verification failed — output removed');
  process.exit(1);
}
console.log('silver payloads prepared:', written.size, 'files, all sha256-verified');

// ---------- top-level resources/licenses ----------
// electron ships resources/licenses (7-zip, optiscaler, reshade) alongside
// resources/silver/licenses — copy byte-for-byte from the same clean tree.
{
  const licSrc = path.join(appDir, 'resources', 'licenses');
  const licOut = path.join(repoRoot, 'app', 'resources', 'licenses');
  if (!fs.statSync(licSrc, { throwIfNoEntry: false })?.isDirectory()) {
    console.error('missing licenses tree:', licSrc);
    process.exit(1);
  }
  fs.rmSync(licOut, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 });
  (function walk(d) {
    for (const ent of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, ent.name);
      if (ent.isDirectory()) { walk(p); continue; }
      const dest = path.join(licOut, path.relative(licSrc, p));
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      fs.copyFileSync(p, dest);
    }
  })(licSrc);
  console.log('licenses prepared');
}

// ---------- our own sp-helper build (not part of the sha manifest) ----------
{
  const triple = 'x86_64-pc-windows-gnu';
  const cands = [
    path.join(repoRoot, 'target', triple, 'release', 'sp-helper.exe'),
    path.join(repoRoot, 'target', triple, 'debug', 'sp-helper.exe'),
  ];
  const src = cands.find((c) => fs.existsSync(c));
  const destDir = path.join(silverOut, 'bin');
  fs.mkdirSync(destDir, { recursive: true });
  if (src) {
    fs.copyFileSync(src, path.join(destDir, 'sp-helper.exe'));
    console.log('sp-helper copied from', path.relative(repoRoot, src));
  } else {
    console.error('WARNING: no sp-helper.exe build found (target/' + triple + '/{release,debug}); run cargo build --target ' + triple + ' --bin sp-helper — bin/sp-helper.exe NOT refreshed');
  }
}
