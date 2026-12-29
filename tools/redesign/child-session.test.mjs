import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { assistantPanel } from './assistant.mjs';
import { childSessionInsertion, childSessionPanel } from './child-session.mjs';
import { taskControls } from './task-controls.mjs';

export const exactInsertionContract = Object.freeze({
  order: childSessionInsertion.order,
  declarationAnchor: childSessionInsertion.declarationAnchor,
  mountAnchor: childSessionInsertion.mountAnchor,
  mountInsertion: childSessionInsertion.mountInsertion,
  ipc: 'silver:childsession args:[{action,confirmToken?}] direct object; no paths'
});

const panelAnchor = '    // ---------------- SPF panel ----------------';
const source = `function SpModTools$ember() {\n${panelAnchor}\n}`;
const asset = readFileSync(new URL('../../app/ui/assets/index-BKBZt0e8.js', import.meta.url), 'utf8');
const settle = () => new Promise(resolve => setImmediate(resolve));
const count = (text, needle) => text.split(needle).length - 1;
const flatten = (node, out = []) => {
  if (Array.isArray(node)) node.forEach(item => flatten(item, out));
  else if (node && typeof node === 'object') { out.push(node); flatten(node.children, out); }
  return out;
};

function transformedSource() {
  return childSessionPanel(taskControls(assistantPanel(source)));
}

function renderPanel(sessionState, options = {}) {
  const calls = [];
  const timers = [];
  const effects = [];
  const prompts = [];
  const prompt = { answer: options.answer || 'cancel' };
  const jsx = (tag, props) => ({ tag, ...props });
  const app = {
    reactExports: {
      useState: init => [init === null ? sessionState : init, () => {}],
      useRef: current => ({ current }),
      useEffect: cb => { options.captureEffects ? effects.push(cb) : cb(); },
    },
    jsxRuntimeExports: { jsx, jsxs: jsx },
    useStore: select => select({ lang: options.lang || 'en', ask: async question => { prompts.push(question); return prompt.answer; } }),
    window: { __TAURI__: { core: { invoke: async (...args) => { calls.push(args); return sessionState; } } } },
    setInterval: cb => { timers.push({ cb, cleared: false }); return timers.length; },
    clearInterval: id => { if (timers[id - 1]) timers[id - 1].cleared = true; },
    document: { hidden: false },
    Btn$1: 'button',
  };
  const code = transformedSource().split('function SilverAssistant')[0];
  const panel = Function(...Object.keys(app), `${code}\nreturn SilverChildSession$ember({disabled:${options.disabled ? 'true' : 'false'}})`)(...Object.values(app));
  return { panel, calls, timers, effects, prompts, prompt, nodes: flatten(panel) };
}

test('prepared renderer contains the panel exactly once and the insertion contract is stable', () => {
  const normalized = asset.replace(/\r\n/g, '\n');
  assert.equal(count(normalized, 'function SilverChildSession$ember({ disabled })'), 1);
  assert.equal(count(normalized, "channel: 'silver:childsession'"), 1);
  assert.equal(count(normalized, childSessionInsertion.mountInsertion), 1);
  assert.ok(normalized.indexOf('function SilverChildSession$ember') < normalized.indexOf(childSessionInsertion.declarationAnchor));
  assert.equal(exactInsertionContract.mountAnchor, "      typeof SilverTaskControls$ember === 'function' && jsx(SilverTaskControls$ember, { key: controlsKey, disabled: busy }),");
  assert.throws(() => childSessionPanel(source), /anchor drift/);
});

test('status is queried once on mount and Start never fires without explicit confirmation', async () => {
  const ticket = { id: 'ticket-1', action: 'start', expiresAt: 1 };
  const sessionState = {
    ok: true, status: 'ready', enabled: true, runtimeVerified: true, active: false,
    consent: { start: ticket }, paths: { launcher: 'L:/Launcher.exe', game: 'L:/game/SilverPalaceClient.exe' }
  };
  const { calls, prompts, prompt, nodes } = renderPanel(sessionState);
  const expected = payload => ['ipc', { channel: 'silver:childsession', args: [payload] }];
  await settle();
  await settle();
  assert.deepEqual(calls, [expected({ action: 'status' })]);
  const start = nodes.find(node => node.children === 'Start');
  assert.ok(start);
  assert.equal(start.disabled, false);
  start.onClick();
  await settle();
  await settle();
  assert.equal(calls.length, 1);
  assert.match(prompts[0].body, /Misclicks, lost progress, sign-in conflicts, or rule violations/);
  prompt.answer = 'confirm';
  start.onClick();
  await settle();
  await settle();
  assert.equal(calls.length, 2);
  const sent = calls[1][1].args[0];
  assert.equal(sent.action, 'start');
  assert.deepEqual(sent.consent, ticket, 'echoes the backend-issued ticket object verbatim');
  assert.equal(sent.launcher, 'L:/Launcher.exe');
  assert.equal(sent.game, 'L:/game/SilverPalaceClient.exe');
  assert.deepEqual(Object.keys(sent).sort(), ['action', 'consent', 'game', 'launcher']);
  assert.equal('confirmToken' in sent, false);
});

test('Enable once explains the admin prompt and Stop carries separate risk confirmation', async () => {
  const sessionState = { ok: true, status: 'running', enabled: true, runtimeVerified: true, active: true, canEnable: true, canStop: true };
  const { calls, prompts, prompt, nodes } = renderPanel(sessionState);
  await settle();
  await settle();
  assert.equal(calls.length, 1);
  const enable = nodes.find(node => node.children === 'Enable once');
  const stop = nodes.find(node => node.children === 'Stop');
  assert.equal(enable.disabled, true);
  assert.equal(stop.disabled, false);
  prompt.answer = 'confirm';
  stop.onClick();
  await settle();
  await settle();
  assert.match(prompts[0].body, /may sign it out and close the agent or game/);
  assert.equal(calls[1][1].args[0].action, 'stop');
  const enableTicket = { id: 'ticket-2', action: 'enable', expiresAt: 1 };
  const disabledState = { ok: true, status: 'disabled', enabled: false, runtimeVerified: true, active: false, consent: { enable: enableTicket } };
  const enabledRender = renderPanel(disabledState, { answer: 'confirm' });
  await settle();
  await settle();
  enabledRender.nodes.find(node => node.children === 'Enable once').onClick();
  await settle();
  await settle();
  assert.match(enabledRender.prompts[0].body, /one administrator prompt/);
  assert.equal(enabledRender.calls[1][1].args[0].action, 'enable');
  assert.deepEqual(enabledRender.calls[1][1].args[0].consent, enableTicket);
  assert.equal('confirmToken' in enabledRender.calls[1][1].args[0], false);
});

test('polling is confined to mounted visible panel lifetime and cleanup stops it', async () => {
  const sessionState = { ok: true, status: 'ready', enabled: true, runtimeVerified: true, active: false };
  const { calls, effects, timers } = renderPanel(sessionState, { captureEffects: true });
  assert.equal(effects.length, 1);
  const cleanup = effects[0]();
  assert.equal(typeof cleanup, 'function');
  await settle();
  await settle();
  assert.equal(calls.length, 1);
  assert.equal(timers.length, 1);
  cleanup();
  assert.equal(timers[0].cleared, true);
  timers[0].cb();
  await settle();
  await settle();
  assert.equal(calls.length, 1);
});

test('disabled, unknown, noRuntime, notSupported, and running codes are honestly shown and fail closed', () => {
  for (const status of ['unknown', 'noRuntime', 'notSupported']) {
    const sessionState = { ok: true, status, enabled: true, runtimeVerified: true, active: false };
    const { nodes } = renderPanel(sessionState, { captureEffects: true });
    assert.equal(nodes.some(node => node.tag === 'code' && node.children === status), true);
    for (const label of ['Enable once', 'Start', 'Stop']) {
      const button = nodes.find(node => node.children === label);
      assert.ok(button);
      assert.equal(button.disabled, true, `${status}:${label}`);
    }
  }
  for (const [status, extra, label, enabled] of [
    ['disabled', { enabled: false, active: false, consent: { enable: { id: 't' } } }, 'Enable once', false],
    ['running', { enabled: true, active: true }, 'Stop', false]
  ]) {
    const sessionState = { ok: true, status, runtimeVerified: true, ...extra };
    const { nodes } = renderPanel(sessionState, { captureEffects: true });
    assert.equal(nodes.some(node => node.tag === 'code' && node.children === status), true);
    assert.equal(nodes.find(node => node.children === label).disabled, enabled);
    assert.equal(nodes.find(node => node.children === 'Start').disabled, true);
  }
});

test('risk confirmation copy is Vietnamese-first with English and Chinese forms', async () => {
  const cases = [
    ['vi', 'Bắt đầu', 'Rủi ro: phiên con mở một phiên Windows riêng'],
    ['en', 'Start', 'Risk: a child session opens a separate Windows session'],
    ['zh', '开始', '风险：子会话会打开独立的 Windows 会话']
  ];
  const sessionState = { ok: true, status: 'ready', enabled: true, runtimeVerified: true, active: false, consent: { start: { id: 't' } }, paths: { launcher: 'L', game: 'G' } };
  for (const [lang, label, needle] of cases) {
    const rendered = renderPanel(sessionState, { lang, answer: 'confirm' });
    await settle();
    await settle();
    const button = rendered.nodes.find(node => node.children === label);
    assert.ok(button);
    button.onClick();
    await settle();
    assert.ok(rendered.prompts[0].body.includes(needle));
  }
});
