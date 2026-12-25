#!/usr/bin/env node
// prepare-ui.mjs <appDir> — extracts out/renderer from <appDir>/resources/app.asar into app/ui,
// inserts bridge.js (shim + unmodified preload) before the module script. UI is generated, git-ignored.
import fs from 'fs';
import path from 'path';

const appDir = process.argv[2];
if (!appDir) { console.error('usage: prepare-ui.mjs <appDir>'); process.exit(2); }
const asarPath = path.join(appDir, 'resources', 'app.asar');
const repoRoot = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')), '..');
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

const files = readAsar(asarPath);
const renderer = [...files.keys()].filter((k) => k.startsWith('out/renderer/'));
const preloadKey = 'out/preload/index.cjs';
if (!renderer.length) { console.error('no out/renderer in asar'); process.exit(1); }
if (!files.has(preloadKey)) { console.error('no preload in asar'); process.exit(1); }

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
fs.writeFileSync(indexPath, html);

const template = fs.readFileSync(path.join(repoRoot, 'app', 'bridge.js'), 'utf8');
const preloadSource = files.get(preloadKey).toString('utf8');
if (!template.includes('/*__PRELOAD_SOURCE__*/')) { console.error('bridge.js template missing marker'); process.exit(1); }
const bridge = template.replace('/*__PRELOAD_SOURCE__*/', () => preloadSource);
fs.writeFileSync(path.join(outDir, 'bridge.js'), bridge);
console.log('ui prepared:', renderer.length + 1, 'files,', Math.round((fs.statSync(indexPath).size + bridge.length) / 1024) + 'k html+bridge');
