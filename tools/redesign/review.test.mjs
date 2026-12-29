import { test } from 'node:test';
import assert from 'node:assert/strict';
import { reviewMods } from './review.mjs';

const panel = '    // ---------------- SPF panel ----------------';
const fixture = `function SpModTools$ember({root,disabled,running,change}) {
  return [
${panel}
  ];
}`;

test('review transform preserves EOL and refuses missing, ambiguous or repeated anchors', () => {
  for (const nl of ['\n', '\r\n']) {
    const output = reviewMods(fixture.replaceAll('\n', nl));
    if (nl === '\r\n') assert.doesNotMatch(output, /(?<!\r)\n/);
    assert.equal(output.match(/jx\.jsx\(SpReview\$ember/g).length, 1);
    assert.throws(() => reviewMods(output), /Duplicate/);
  }
  assert.throws(() => reviewMods(fixture.replace(panel, '')), /anchor drift/);
  assert.throws(() => reviewMods(fixture + panel), /anchor drift/);
  assert.throws(() => reviewMods(fixture + fixture), /anchor drift/);
});

// Exercise the serialized component with an in-memory hooks/IPC fixture.
function mount(lang = 'en', running = false) {
  const calls = [], changes = [], hooks = [];
  let cursor, effect;
  const state = { lang, status: { game: { dir: 'fixture' } }, ask: async () => 'cancel' };
  const store = Object.assign(f => f(state), { getState: () => state });
  const R = {
    createElement: (tag, props, ...children) => ({ tag, ...props, children: children.flat() }),
    useState(value) {
      const slot = cursor++;
      if (!(slot in hooks)) hooks[slot] = value;
      return [hooks[slot], v => { hooks[slot] = v; }];
    },
    useRef: value => R.useState({ current: value })[0],
    useEffect: fn => { effect = fn; }
  };
  const invoke = async (command, { channel, args }) => {
    calls.push({ command, channel, args });
    return { ok: true, issues: [
      { name: 'x', folder: 'g', files: ['x.pak'], missing: ['x.utoc'], kind: 'mismatch', token: 'fresh', canResync: true },
      { name: 'y', folder: 'g', files: ['y.ucas'], kind: 'orphan', choice: 'ignore', token: 'old' }
    ] };
  };
  const component = Function('reactExports', 'useStore', 'window', 'Btn$1', 'Panel$1',
    reviewMods(fixture) + '\nreturn SpReview$ember;')(R, store, { __TAURI__: { core: { invoke } } }, 'button', 'panel');
  function render() {
    cursor = 0;
    return component({ root: 'fixture', running, change: req => changes.push(req) });
  }
  function button(text) {
    function find(node) {
      if (node?.tag === 'button' && node.children[0] === text) return node;
      return node?.children?.map(find).find(Boolean);
    }
    return find(render());
  }
  const title = render().title;
  effect();
  return { title, button, calls, changes, state };
}

test('VI/EN/ZH panel lists directly, opens with existing actions and submits only issue tokens', async () => {
  assert.equal(mount('vi').title, 'Mod cần kiểm tra');
  assert.equal(mount('zh').title, '需要检查的 Mod');
  const { title, button, calls, changes, state } = mount();
  await Promise.resolve();
  assert.equal(title, 'Mods to review');
  assert.deepEqual(calls, [{ command: 'ipc', channel: 'silver:mod-review', args: [{ action: 'list' }] }]);
  button('Open group').onClick();
  button('Game Mods folder').onClick();
  assert.deepEqual(changes, [{ action: 'openGroup', folder: 'g' }, { action: 'openGameMods' }]);
  await button('Ignore').onClick();
  await button('Reset').onClick();
  await button('Accept').onClick();
  assert.deepEqual(calls.slice(1).map(c => c.args[0]), [
    { action: 'ignore', token: 'fresh', confirmed: false },
    { action: 'reset', token: 'old', confirmed: false }
  ]);
  state.ask = async () => 'confirm';
  await button('Accept').onClick();
  assert.equal(calls.at(-1).args[0].action, 'accept');
});

test('resync needs idle game, explicit confirmation and unchanged selection', async () => {
  const busy = mount('en', true);
  const { button, calls, state, changes } = mount();
  await Promise.resolve();
  assert.equal(busy.button('Resync').disabled, true);
  await button('Resync').onClick();
  assert.equal(calls.length, 1);
  state.ask = async () => { state.status.game.dir = 'other'; return 'confirm'; };
  await button('Resync').onClick();
  assert.equal(calls.length, 1);
  state.status.game.dir = 'fixture';
  state.ask = async () => 'confirm';
  await button('Resync').onClick();
  assert.deepEqual(calls[1].args, [{ action: 'resync', token: 'fresh', confirmed: true }]);
  assert.deepEqual(changes, [{ action: 'list' }]);
});
