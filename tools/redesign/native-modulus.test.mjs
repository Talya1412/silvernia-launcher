import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { nativeModulus } from './native-modulus.mjs';

const button = `function ModulusButton({ mod }) {
  const lang = useStore((s) => s.lang);
  const url = modulusPage(mod);
  if (!url) return null;
  const label = mod
    ? lang === "zh" ? "在 MODULUS 查看" : lang === "vi" ? "Xem trên MODULUS" : "View on MODULUS"
    : lang === "zh" ? "登录 MODULUS" : lang === "vi" ? "Đăng nhập MODULUS" : "Sign in to MODULUS";
  return jsxRuntimeExports.jsx("button", {
    type: "button", className: "modulus-access", title: label,
    onClick: (e) => {
      e.stopPropagation();
      openInAppSite("modulus", url);
    },
    children: label
  });
}`;
const account = `function ModulusAccount() {
  const ctx = reactExports.useContext(Access);
  return jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
    ctx && jsxRuntimeExports.jsx(DownloadButton, { game: ctx.game, onClick: ctx.manage }),
    jsxRuntimeExports.jsx(ModulusButton, {})
  ] });
}`;
const source = `${button}\n${account}`;

test('native MODULUS transform is exact-once, CRLF-aware, mounted, and keeps public fallback', () => {
  const out = nativeModulus(source.replaceAll('\n', '\r\n'));
  assert.doesNotMatch(out, /(?<!\r)\n/);
  assert.match(out, /function NativeModulusAccount\(/);
  assert.match(out, /jsxRuntimeExports\.jsx\(NativeModulusAccount, \{\}\),\r?\n    jsxRuntimeExports\.jsx\(ModulusButton, \{\}\)/);
  assert.match(out, /jsxRuntimeExports\.jsx\(NativeModulusDownload, \{ modId: mod\.id \}\)/);
  assert.match(out, /openInAppSite\("modulus", url\)/);
  assert.equal(out.split('channel: "silver:modulus"').length, 2);
  assert.doesNotMatch(out, /useEffect|localStorage|sessionStorage|console\./);
  assert.throws(() => nativeModulus(''), /anchor drift/);
  assert.throws(() => nativeModulus(source + button), /anchor drift/);
  for (const text of ['MODULUS 账号', 'Tài khoản MODULUS', 'MODULUS account', '登录', 'Đăng nhập', 'Sign in']) {
    assert.ok(out.includes(text), text);
  }
});

test('IPC sends only one direct object and returns no credential or raw service data', async () => {
  const out = nativeModulus(source);
  const block = out.split('function silverModulusText(')[1].split('function useNativeModulus(')[0];
  const calls = [];
  const payload = { action: 'login', identifier: 'user@example.test', password: 'secret' };
  const context = {
    window: { __TAURI__: { core: { invoke: async (...args) => {
      calls.push(args);
      return { ok: true, value: {
        ok: true, signedIn: true, username: 'user', savedName: 'mod.zip', directory: 'D:\\Silvernia\\downloads',
        password: 'secret', token: 'token', url: 'https://unexpected.example/', message: 'raw service data'
      } };
    } } } }
  };
  const api = runInNewContext(`function silverModulusText(${block}\n({ silverModulusIpc })`, context);
  const reply = await api.silverModulusIpc(payload);
  assert.deepEqual(structuredClone(calls), [['ipc', { channel: 'silver:modulus', args: [payload] }]]);
  assert.deepEqual(structuredClone(reply), { ok: true, signedIn: true, username: 'user', savedName: 'mod.zip', directory: 'D:\\Silvernia\\downloads' });
  assert.equal(JSON.stringify(reply).includes('secret'), false);
  assert.equal(JSON.stringify(reply).includes('token'), false);
  assert.equal(JSON.stringify(reply).includes('https:'), false);
});

test('IPC error replies are reduced to bounded stable codes', async () => {
  const out = nativeModulus(source);
  const block = out.split('function silverModulusText(')[1].split('function useNativeModulus(')[0];
  const api = runInNewContext(`function silverModulusText(${block}\n({ silverModulusIpc })`, {
    window: { __TAURI__: { core: { invoke: async () => ({ ok: false, error: { code: 'STATE', message: 'https://signed-url/secret' } }) } } }
  });
  assert.deepEqual(structuredClone(await api.silverModulusIpc({ action: 'status' })), { ok: false, code: 'state' });
});
