import assert from 'node:assert/strict';
import test from 'node:test';
import { assistantPanel } from './assistant.mjs';

const anchor = '    // ---------------- SPF panel ----------------';
const source = `function SpModTools$ember() {\n${anchor}\n}`;

test('assistant transform requires one Mod Tools panel and follows CRLF', () => {
  const out = assistantPanel(source.replaceAll('\n', '\r\n'));
  assert.doesNotMatch(out, /(?<!\r)\n/);
  assert.match(out, /jx\.jsx\(SilverAssistant, \{ disabled \}\)/);
  assert.throws(() => assistantPanel(''), /anchor drift/);
  assert.throws(() => assistantPanel(source + anchor), /anchor drift/);
});

test('only status on mount; an explicit confirmation precedes configure', async () => {
  const calls = [];
  let answer = 'cancel';
  const jsx = (tag, props) => ({ tag, ...props });
  const state = { install: 'present', edition: 'full', reference: true, version: '0.0.35', ok: true };
  const app = {
    reactExports: {
      useState: init => [init === null ? state : init, () => {}],
      useRef: current => ({ current }),
      useEffect: cb => cb(),
    },
    jsxRuntimeExports: { jsx, jsxs: jsx },
    useStore: select => select({ lang: 'en', ask: async () => answer }),
    window: { __TAURI__: { core: { invoke: async (...args) => { calls.push(args); return { ok: true, value: state }; } } } },
    Btn$1: 'button', Panel$1: 'panel',
  };
  const code = assistantPanel(source).split('function SpModTools$ember')[0];
  const panel = Function(...Object.keys(app), `${code}\nreturn SilverAssistant({disabled:false})`)(...Object.values(app));
  const settle = () => new Promise(resolve => setImmediate(resolve));
  await settle();
  const expected = action => ['ipc', { channel: 'silver:assistant', args: [{ action }] }];
  assert.deepEqual(calls, [expected('status')]);
  const buttons = panel.children.children.find(c => c?.className === 'button-row').children;
  const open = buttons.find(c => c?.children === 'Open standalone');
  open.onClick();
  await settle();
  assert.equal(calls.length, 1);
  answer = 'confirm';
  open.onClick();
  await settle();
  assert.deepEqual(calls, [expected('status'), expected('configure')]);
});
