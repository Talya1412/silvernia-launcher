import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { runInNewContext } from 'node:vm';
import { setImmediate } from 'node:timers/promises';
import { packDrop } from './pack-drop.mjs';

const bundle = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(bundle) && readFileSync(bundle, 'utf8');
const preview = source && (source.includes('function spPackListen()') ? source : packDrop(source));
const integration = (name, fn) => test(name, { skip: !preview && 'requires generated preview.3 fixture' }, fn);

integration('preview transforms in memory; missing or duplicate anchors fail closed', () => {
  const parse = spawnSync(process.execPath, ['--input-type=module', '--check'], { input: preview });
  assert.equal(parse.status, 0, parse.stderr.toString());
  assert.throws(() => packDrop(preview), /anchor drift/);
  if (source !== preview) {
    assert.equal(packDrop(source.replace(/\r\n/g, '\n')), preview.replace(/\r\n/g, '\n'));
    assert.throws(() => packDrop(source + source), /anchor drift/);
  }
  assert.match(preview, /!installed \? .*sp-pack-download/);
  assert.match(preview, /onClick: \(\) => void pickTier\(tier\)/);
});

function harness(label = 'main') {
  const calls = [], dialogs = [], paths = new Map();
  const fusion = { silver: true };
  const state = {
    lang: 'en', status: {}, showToast() {}, setFilterStatus() {},
    async ask(dialog) { dialogs.push(dialog); return state.answer; }
  };
  const invoke = channel => arg => { calls.push([channel, arg]); return {}; };
  const view = {
    label,
    async listen(name, fn) {
      assert.equal(name, 'silver-pack-drop');
      view.forward = path => fn({ payload: path });
      return () => {};
    }
  };
  const window = {
    __TAURI__: { webview: { getCurrentWebview: () => view } },
    silver: {
      pathForFile: file => paths.get(file) || '',
      importModule: invoke('importModule'), filterImportPack: invoke('filterImportPack'),
      downloadModule: invoke('downloadModule')
    },
    addEventListener(type, fn, capture) {
      assert.equal(type, 'drop');
      assert.equal(capture, true);
      window.drop = fn;
    }
  };
  const context = {
    window, useFusion: { getState: () => fusion }, useStore: { getState: () => state },
    useStore$1: { getState: () => ({}) }, jsxRuntimeExports: { jsx: (_, props) => props },
    run: (_, fn) => fn(), refreshFilters() {}, checkFilters$1() {}, checkModules$1() {}
  };
  const code = preview.slice(preview.indexOf('function spPackText('), preview.indexOf('function App() {'));
  runInNewContext(code + '\nspPackListen();', context);
  function drop(path, native = true) {
    const file = { name: path, path };
    if (native) paths.set(file, path);
    const event = {
      dataTransfer: { files: [file] },
      preventDefault() { this.prevented = true; },
      stopPropagation() { this.stopped = true; }
    };
    window.drop(event);
    return !!(event.prevented && event.stopped);
  }
  return { calls, dialogs, drop, state, fusion, view, window, action: context.spPackAction };
}

integration('main native paths only; other drops, games and external webviews untouched', async () => {
  const h = harness();
  assert.equal(harness('external').window.drop, undefined);
  for (const path of ['C:\\mod.zip', 'D:\\p.ini', 'C:\\bg.png', 'C:\\a.sppack.exe', 'file:///x.sppack', 'x.sppack']) {
    assert.equal(h.drop(path), false);
  }
  assert.equal(h.drop('D:\\fake.sppack', false), false);
  h.fusion.silver = false;
  assert.equal(h.drop('C:\\x.sppack'), false);
  h.fusion.silver = true;
  h.state.busy = true;
  h.drop('C:\\x.sppack');
  assert.equal(h.dialogs.length, 0);
  h.state.busy = false;
  h.state.answer = 'cancel';
  assert.equal(h.drop('C:\\x.sppack'), true);
  await setImmediate();
  assert.equal(h.dialogs[0].confirm, 'Import pack');
  assert.deepEqual(h.calls, []);
});

integration('confirmed native and overlay imports route by basename; direct GPU download is confirmed', async () => {
  const h = harness();
  h.state.answer = 'confirm';
  h.drop('C:\\Downloads\\quality.SPPACK');
  h.drop('C:\\Downloads\\ReShade-Filters.sppack');
  h.view.forward('C:\\滤镜包.sppack');
  h.view.forward('D:\\update.SPPATCH');
  await setImmediate();
  h.state.lang = 'vi';
  await h.action({ id: 'quality-rtx50' });
  assert.equal(h.dialogs.at(-1).confirm, 'Tải gói');
  h.state.lang = 'zh';
  h.state.answer = 'cancel';
  await h.action({ id: 'quality-rtx2040' });
  assert.equal(h.dialogs.at(-1).confirm, '下载画质包');
  assert.deepEqual(h.calls, [
    ['importModule', 'C:\\Downloads\\quality.SPPACK'],
    ['filterImportPack', 'C:\\Downloads\\ReShade-Filters.sppack'],
    ['filterImportPack', 'C:\\滤镜包.sppack'],
    ['filterImportPack', 'D:\\update.SPPATCH'],
    ['downloadModule', 'quality-rtx50']
  ]);
});
