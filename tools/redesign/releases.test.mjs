import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { releases } from './releases.mjs';

// Only read the generated preview.3 renderer; never execute the bundle or
// touch a real preload, user profile, or GitHub endpoint.
const renderer = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(renderer) && readFileSync(renderer, 'utf8');
const preview = { skip: !source && 'Requires generated preview.3 renderer' };

test('updater rejects an absent renderer', () => {
  assert.throws(() => releases(''), /anchor drift/);
});

test('preview.3 anchors match exactly once under both newline conventions', preview, () => {
  for (const eol of ['\n', '\r\n']) {
    const text = source.replace(/\r?\n/g, eol);
    const result = releases(text);
    assert.equal(result.split('className: "sp-release-channel"').length, 2);
    if (eol === '\r\n') assert.doesNotMatch(result, /(?<!\r)\n/);
    assert.throws(() => releases(result), /anchor drift/);
    assert.throws(() => releases(text + text), /anchor drift/);
    assert.throws(() => releases(text.replace('function UpdatePage$1(', 'function Other(')), /anchor drift/);
  }
});

test('channel defaults to stable, writes a partial patch, clears old releases, and handles rejected saves', preview, async () => {
  const text = releases(source);
  const panel = text.slice(text.indexOf('function SilverniaAutoUpdatePanel()'), text.indexOf('function SilverUpdatePage()'));
  const jsx = (tag, props) => ({ tag, ...props });
  const hooks = [], writes = [], changes = [];
  let cursor, mount, reject;
  const react = {
    useState(initial) {
      const i = cursor++;
      if (!(i in hooks)) hooks[i] = initial;
      return [hooks[i], value => { hooks[i] = value; }];
    },
    useCallback: fn => fn,
    useEffect: fn => { mount = fn; }
  };
  const state = { lang: 'en', status: { version: '2.0.0' } };
  const silver = {
    appUpdatePrefsGet: async () => ({ ok: true, value: { autoCheck: false, autoDownload: true } }),
    appUpdatePrefsSet: async patch => {
      writes.push(patch);
      return { ok: !reject, value: { autoCheck: false, autoDownload: true, ...patch } };
    }
  };
  const scope = {
    reactExports: react, jsxRuntimeExports: { jsx, jsxs: jsx }, window: { silver },
    useStore: fn => fn(state), useStore$1: { setState: v => changes.push(v) }, useT: () => zh => zh,
    Panel$1: 'panel', Btn$1: 'btn', Row$1: 'row', Pill$1: 'pill', Toggle$1: 'toggle', RotateCw: '', RefreshCw: ''
  };
  const render = Function(...Object.keys(scope), panel + '\nreturn SilverniaAutoUpdatePanel;')(...Object.values(scope));
  const rows = () => { cursor = 0; return render().children; };
  const control = () => rows().find(row => row?.children?.tag === 'select').children;
  const flush = () => new Promise(resolve => setImmediate(resolve));
  assert.equal(control().disabled, true);
  mount();
  await flush();
  assert.equal(control().value, 'stable');
  for (const [lang, title] of [['en', 'Release channel'], ['vi', 'Kênh cập nhật'], ['zh', '更新频道']]) {
    state.lang = lang;
    assert.equal(control()['aria-label'], title);
  }
  control().onChange({ target: { value: 'preview' } });
  await flush();
  assert.deepEqual(writes, [{ channel: 'preview' }]);
  assert.deepEqual(changes, [{ updateInfo: null, updateReadyVersion: null }]);
  assert.equal(control().value, 'preview');
  reject = true;
  control().onChange({ target: { value: 'stable' } });
  await flush();
  assert.equal(control().value, 'preview');
  assert.ok(rows().some(row => row?.className === 'sp-upd-err'));
});

test('installed-only components are not labeled current without a catalog', preview, () => {
  const text = releases(source);
  const page = text.slice(text.indexOf('function UpdatePage$1('), text.indexOf('function ReleaseNotes({ notes })'));
  Function(page);
  const code = page.slice(page.indexOf('const componentStatus ='), page.indexOf('const catalog2 ='));
  const status = Function('lang', 'jsxRuntimeExports', code + '\nreturn componentStatus;')('en', { jsx: (_, p) => p.children.join('') });
  const local = { version: '1.0' };
  assert.equal(status(local), 'Installed v1.0 · Not checked');
  assert.equal(status(local, { state: 'current' }), 'Installed v1.0 · Up to date');
  assert.equal(status(local, { state: 'update', version: '2.0' }), 'Installed v1.0 · Update available → v2.0');
  assert.equal(status(null, { state: 'missing' }), 'Not installed');
});
