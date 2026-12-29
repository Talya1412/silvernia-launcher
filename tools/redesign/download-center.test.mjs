import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import {
  downloadCenter, spDownloadQueue, spDownloadScope, spFormatBytes, spTransferPollNext, spTransferSnapshot
} from './download-center.mjs';

const bundle = new URL('../../target/redesign-fixture/index-BKBZt0e8.js', import.meta.url);
const source = existsSync(bundle) && readFileSync(bundle, 'utf8');
const integration = { skip: !source && 'requires generated preview.3 fixture' };
const status = { game: { dir: 'C:\\Example\\Game', version: '2' }, running: false };
const key = spDownloadScope(status);
const item = id => ({ id, name: `Mod ${id}`, stamp: 'abc', source: 'GameBanana', version: 'v2', enable: false });
const success = { ok: true, value: { ok: true } };
const tick = () => new Promise(resolve => setImmediate(resolve));
function fixture() {
  const memory = new Map(), calls = [];
  const io = {
    read: k => memory.get(k), write: (k, v) => memory.set(k, v),
    ready: () => true, verify: async () => true, conflict: () => false,
    lookup: item, stamp: m => m.stamp,
    install: async mod => { calls.push(mod.id); return success; }
  };
  return { io, memory, calls, q: spDownloadQueue(key, io) };
}

test('preview.4 hooks are exact-once across LF/CRLF; existing download controls remain', integration, () => {
  for (const eol of ['\n', '\r\n']) {
    const input = source.replace(/\r?\n/g, eol);
    const out = downloadCenter(input);
    assert.ok(out.includes('jsxRuntimeExports.jsx(spDownloads.Scope,'));
    assert.ok(out.includes('jsxRuntimeExports.jsx(spDownloads.Add,'));
    assert.ok(out.includes('onClick: () => void installWorkshopMod(mod, autoEnable)'));
    assert.ok(out.includes('function DownloadManager({ game: game2, root, close })'));
    assert.ok(out.includes("channel: 'silver:transfer', args: [args]"));
    assert.ok(out.includes('void queue.resumeTransfer();'));
    assert.ok(out.includes('spTransferPollNext(ticks, seen, missing)'));
    assert.throws(() => downloadCenter(out), /anchor drift/);
  }
  assert.throws(() => downloadCenter(source + '\nasync function installWorkshopMod(mod, autoEnable = useWorkshop.getState().autoEnable) {'), /anchor drift/);
});

test('transfer snapshot is closed to the numeric IPC contract; byte formatting and polling stay bounded', () => {
  const raw = {
    ok: true, active: true, modId: 7, bytes: 512, total: 2048, speedBps: 128,
    paused: true, limitKib: 512, secret: 'token', url: 'https://invalid.example'
  };
  assert.deepEqual(spTransferSnapshot(raw, 7), {
    active: true, modId: 7, bytes: 512, total: 2048, speedBps: 128, paused: true, limitKib: 512
  });
  assert.equal(spTransferSnapshot(raw, 8), null);
  assert.equal(spTransferSnapshot({ ...raw, bytes: -1, speedBps: Number.NaN }, 7).bytes, null);
  assert.equal(spFormatBytes(0), '0 B');
  assert.equal(spFormatBytes(1536), '1.5 KiB');
  assert.equal(spFormatBytes(512 * 1024), '512 KiB');
  assert.equal(spFormatBytes(-1), '');
  assert.equal(spTransferPollNext(1, false, 0), 750);
  assert.equal(spTransferPollNext(480, true, 0), 750);
  assert.equal(spTransferPollNext(4, true, 3), 0);
  assert.equal(spTransferPollNext(90, false, 90), 0);
});

test('scoped startup is read only; interrupted active item requires explicit retry', async () => {
  const { q, memory, io, calls } = fixture();
  assert.equal(memory.size, 0);
  assert.equal(key, spDownloadScope({ game: { dir: 'c:/example/game/', version: '2' } }));
  assert.equal(spDownloadScope({}), '');
  q.add(item(1)); q.add(item(1)); q.add(item(2));
  const first = JSON.parse(memory.get(key));
  assert.equal(first.waiting.length, 2);
  first.active = first.waiting.shift();
  memory.set(key, JSON.stringify(first));
  io.write = () => assert.fail('startup write');
  const restored = spDownloadQueue(key, io);
  assert.equal(restored.read().history[0].state, 'unknown');
  assert.deepEqual(restored.read().waiting.map(m => m.id), [2]);
  for (const game of [{ dir: 'D:/other', version: '2' }, { ...status.game, version: '3' }]) {
    const other = spDownloadQueue(spDownloadScope({ game }), io);
    assert.deepEqual(other.read().waiting, []);
    assert.deepEqual(other.read().history, []);
  }
  await tick();
  assert.deepEqual(calls, []);
  assert.equal(restored.read().storageError, false);
});

test('serial worker, dedup, pause after file, cancel waiting only, resume', async () => {
  const { q, io, calls } = fixture();
  let finish;
  io.install = async m => {
    calls.push(m.id);
    if (m.id === 1) await new Promise(resolve => { finish = resolve; });
    return success;
  };
  [1, 2, 3].forEach(id => q.add(item(id)));
  const run = q.start();
  await q.start();
  await tick();
  q.add(item(1)); q.cancel(1); q.cancel(2);
  assert.equal(q.read().active.id, 1);
  q.pause();
  finish();
  await run;
  assert.deepEqual(calls, [1]);
  assert.deepEqual(q.read().waiting.map(m => m.id), [3]);
  await q.start();
  assert.deepEqual(calls, [1, 3]);
});

test('fail closed on target mismatch during status preflight or between files', async () => {
  const { q, io, calls } = fixture();
  q.add(item(1)); q.add(item(2));
  io.verify = async () => false;
  await q.start();
  assert.equal(q.read().blocked, true);
  io.verify = async () => { io.ready = () => false; return true; };
  await q.start();
  assert.deepEqual(calls, []);
  io.verify = async () => true;
  io.ready = () => !calls.length;
  await q.start();
  assert.deepEqual(calls, [1]);
  assert.equal(q.read().waiting.length, 1);
});

test('leaving Workshop during preflight stops dispatch; unavailable storage is visible', async () => {
  const { q, io, calls } = fixture();
  io.write = () => { throw Error('denied'); };
  q.add(item(1));
  assert.equal(q.read().storageError, true);
  let finish;
  io.verify = () => new Promise(resolve => { finish = resolve; });
  const run = q.start();
  q.pause();
  finish(true);
  await run;
  assert.deepEqual(calls, []);
  assert.equal(q.read().waiting.length, 1);
  assert.equal(q.read().running, false);
});

test('changed catalog, failed IPC, external, queued and warning results; retry and bounded history', async () => {
  const { q, io, calls, memory } = fixture();
  q.add({ ...item(1), stamp: 'old' });
  [2, 3, 4, 5, 6].forEach(id => q.add(item(id)));
  io.conflict = id => id === 6;
  const install = io.install;
  io.install = m => {
    calls.push(m.id);
    if (m.id === 2) throw Error('secret-url');
    if (m.id === 3) return { ok: true, value: { fallbackExternal: true } };
    return { ok: true, value: { ok: true, queued: m.id === 4, autoEnableErr: m.id === 5 } };
  };
  await q.start();
  assert.deepEqual(calls, [2, 3, 4, 5]);
  assert.deepEqual(q.read().history.map(r => r.state), ['conflict', 'warning', 'deferred', 'external', 'failed', 'changed']);
  assert.ok(!memory.get(key).includes('secret-url'));
  io.install = install;
  q.add(q.read().history[4]);
  await q.start();
  assert.equal(q.read().history[0].state, 'done');
  for (let i = 1; i <= 55; ++i) q.add(item(i));
  assert.equal(q.read().waiting.length, 50);
  await q.start();
  assert.equal(spDownloadQueue(key, io).read().history.length, 20);
});

test('byte transfer controls use the direct contract; cancel stops the queue without leaking raw IPC', async () => {
  const { q, io, calls } = fixture();
  const sent = [];
  let finish;
  io.install = async m => {
    calls.push(m.id);
    await new Promise(resolve => { finish = resolve; });
    throw Error('canceled-secret-path');
  };
  io.transfer = async args => {
    sent.push(args);
    return {
      ok: true, active: args.action !== 'cancel', modId: args.modId,
      bytes: 128, total: 1024, speedBps: 64,
      paused: args.action === 'pause', limitKib: args.limitKib || 0,
      error: 'secret-path'
    };
  };
  q.add(item(1)); q.add(item(2));
  const run = q.start();
  for (let i = 0; !finish && i < 5; ++i) await tick();
  assert.equal(typeof finish, 'function');
  assert.equal(q.read().active.id, 1);
  const paused = await q.pauseTransfer();
  assert.deepEqual(sent[0], { action: 'pause', modId: 1 });
  assert.equal(paused.ok, true);
  assert.equal(paused.error, undefined);
  assert.equal(q.read().transferPaused, true);
  assert.ok(!JSON.stringify(q.read()).includes('secret-path'));
  const limited = await q.setLimit(512);
  assert.deepEqual(sent[1], { action: 'limit', modId: 1, limitKib: 512 });
  assert.equal(limited.limitKib, 512);
  assert.equal((await q.setLimit(123)).ok, false);
  assert.equal(sent.length, 2);
  const cancelPromise = q.cancelActive();
  assert.equal(q.read().running, false);
  const canceled = await cancelPromise;
  assert.deepEqual(sent[2], { action: 'cancel', modId: 1 });
  assert.equal(canceled.error, undefined);
  finish();
  await run;
  assert.deepEqual(calls, [1]);
  assert.equal(q.read().history[0].state, 'canceled');
  assert.deepEqual(q.read().waiting.map(m => m.id), [2]);
  assert.equal(q.read().running, false);
});

test('byte resume is explicit, validated and clears only after backend confirmation', async () => {
  const { q, io } = fixture();
  const sent = [];
  io.install = () => new Promise(() => {});
  io.transfer = async args => {
    sent.push(args);
    return {
      ok: true, active: true, modId: args.modId, bytes: 0, total: 0,
      speedBps: 0, paused: args.action !== 'resume', limitKib: 0
    };
  };
  q.add(item(1));
  void q.start();
  await tick();
  assert.equal((await q.resumeTransfer()).ok, false);
  assert.deepEqual(sent, []);
  await q.pauseTransfer();
  assert.equal(q.read().transferPaused, true);
  const resumed = await q.resumeTransfer();
  assert.deepEqual(sent.map(args => args.action), ['pause', 'resume']);
  assert.equal(resumed.paused, false);
  assert.equal(q.read().transferPaused, false);
});

test('injected action retains busy cleanup and ignores stale game UI updates', integration, async () => {
  const out = downloadCenter(source);
  const code = out.slice(out.indexOf('function spDownloadScope('), out.indexOf('async function toggleWorkshopMod'));
  const ws = { busyIds: {} };
  let refreshes = 0;
  const result = { ok: true, value: { ok: true, installed: { 1: {} } } };
  const expectedRoots = ['C:\\Example\\Game', 'D:/Scoped/Game'];
  const install = new Function('reactExports', 'useWorkshop', 'useStore', 'window', 'workshopTitle', 'refreshModConflicts',
    code + '\nreturn installWorkshopMod;')(
    { createContext: () => ({}) },
    { getState: () => ws, setState: fn => Object.assign(ws, typeof fn === 'function' ? fn(ws) : fn) },
    { getState: () => ({ lang: 'vi', status }) },
    { silver: { workshopInstall: async args => { assert.deepEqual(args, { modId: 1, autoEnable: false, expectedRoot: expectedRoots.shift() }); return result; } } },
    m => m.name, () => refreshes++);
  assert.equal(await install(item(1), false, () => false), result);
  assert.deepEqual(ws, { busyIds: {} });
  assert.equal(await install(item(1), false, () => true, 'D:/Scoped/Game'), result);
  assert.deepEqual(expectedRoots, []);
  assert.deepEqual(ws.busyIds, {});
  assert.equal(ws.installed, result.value.installed);
  assert.equal(refreshes, 1);
});
