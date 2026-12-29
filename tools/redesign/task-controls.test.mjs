import assert from 'node:assert/strict';
import test from 'node:test';
import { assistantPanel } from './assistant.mjs';
import { taskControls } from './task-controls.mjs';

const anchor = '    // ---------------- SPF panel ----------------';
const source = `function SpModTools$ember() {\n${anchor}\n}`;
const availability = {
  daily: { window: true, foreground: false, modes: ['window', 'foreground'] },
  coffee: { window: true, foreground: true },
  vine: { window: true, foreground: true }
};
const settle = () => new Promise(resolve => setImmediate(resolve));
const flatten = (node, out = []) => {
  if (Array.isArray(node)) node.forEach(item => flatten(item, out));
  else if (node && typeof node === 'object') { out.push(node); flatten(node.children, out); }
  return out;
};

function renderControls(taskState, options = {}) {
  const calls = [];
  const timers = [];
  const effects = [];
  const prompt = { answer: options.answer || 'cancel' };
  const jsx = (tag, props) => ({ tag, ...props });
  const app = {
    reactExports: {
      useState: init => [init === null ? taskState : init, () => {}],
      useRef: current => ({ current }),
      useEffect: cb => { options.captureEffects ? effects.push(cb) : cb(); },
    },
    jsxRuntimeExports: { jsx, jsxs: jsx },
    useStore: select => select({ lang: 'en', ask: async () => prompt.answer }),
    window: { __TAURI__: { core: { invoke: async (...args) => { calls.push(args); return taskState; } } } },
    setInterval: cb => { timers.push({ cb, cleared: false }); return timers.length; },
    clearInterval: id => { if (timers[id - 1]) timers[id - 1].cleared = true; },
    Btn$1: 'button',
  };
  const code = taskControls(assistantPanel(source)).split('function SilverAssistant')[0];
  const panel = Function(...Object.keys(app), `${code}\nreturn SilverTaskControls$ember({disabled:${options.disabled ? 'true' : 'false'}})`)(...Object.values(app));
  return { panel, calls, timers, effects, prompt, nodes: flatten(panel) };
}

test('task-controls transform composes after assistantPanel exactly once and follows CRLF', () => {
  const out = taskControls(assistantPanel(source.replaceAll('\n', '\r\n')));
  assert.doesNotMatch(out, /(?<!\r)\n/);
  assert.match(out, /function SilverTaskControls\$ember\(\{ disabled \}\)/);
  assert.equal(out.split("channel: 'silver:tasks'").length - 1, 1);
  assert.throws(() => taskControls(source), /anchor drift/);
});

test('status only on mount; start waits for confirmation and sends exact opt-in payload', async () => {
  const taskState = { ok: true, running: false, history: [], availability };
  const { calls, prompt, nodes } = renderControls(taskState);
  const expected = payload => ['ipc', { channel: 'silver:tasks', args: [payload] }];
  await settle();
  await settle();
  assert.deepEqual(calls, [expected({ action: 'status' })]);
  const start = nodes.find(node => node.children === 'Start');
  assert.ok(start);
  assert.equal(start.disabled, false);
  const countInput = nodes.find(node => node.tag === 'input' && node.type === 'number');
  assert.equal(countInput.value, 1);
  assert.equal(countInput.disabled, true);
  const foreground = nodes.find(node => node.tag === 'option' && node.value === 'foreground');
  assert.equal(foreground.disabled, true);
  start.onClick();
  await settle();
  await settle();
  assert.deepEqual(calls, [expected({ action: 'status' })]);
  prompt.answer = 'confirm';
  start.onClick();
  await settle();
  await settle();
  assert.deepEqual(calls, [
    expected({ action: 'status' }),
    expected({ action: 'start', task: 'daily', mode: 'window', count: 1, confirmed: true })
  ]);
});

test('running window tasks keep Stop enabled and polling cleans up', async () => {
  const taskState = {
    ok: true,
    running: true,
    current: { task: 'coffee', mode: 'window' },
    history: [],
    availability
  };
  const { nodes, effects, timers } = renderControls(taskState, { captureEffects: true, disabled: true });
  assert.equal(effects.length, 2);
  const cleanups = effects.map(effect => effect()).filter(Boolean);
  assert.equal(timers.length, 1);
  assert.equal(cleanups.length, 1);
  const stop = nodes.find(node => node.children === 'Stop');
  assert.ok(stop);
  assert.equal(stop.disabled, false);
  cleanups.forEach(cleanup => cleanup());
  assert.equal(timers[0].cleared, true);
  await settle();
});

test('foreground tasks direct users to the client instead of an inactive Stop button', () => {
  const taskState = {
    ok: true,
    running: true,
    current: { task: 'vine', mode: 'foreground' },
    history: [],
    availability
  };
  const { nodes } = renderControls(taskState, { disabled: true });
  assert.equal(nodes.some(node => node.children === 'Stop'), false);
  assert.equal(nodes.some(node => typeof node.children === 'string' && node.children.includes('Stop it from the client')), true);
});

test('assistant retains Full controls alongside Lite and script updates', () => {
  const out = assistantPanel(source);
  assert.match(out, /downloadLite/);
  assert.match(out, /updateScripts/);
  assert.match(out, /channel: 'silver:assistant'/);
  assert.match(out, /key: controlsKey/);
  assert.match(out, /disabled: busy/);
  assert.doesNotMatch(out, /channel: 'silver:tasks'/);
  for (const action of ['downloadFull', 'verify', 'configure']) assert.ok(out.includes(`button('${action}'`));
});
