import test from 'node:test';
import assert from 'node:assert/strict';
import { cameraPanel } from './camera.mjs';
import { pakFn, pakRowClose } from './fixture-fragments.mjs';

test('Camera+ injection requires exactly one PakPanel and row', () => {
  for (const eol of ['\n', '\r\n']) {
    const fixture = `${pakFn}\n${pakRowClose}`.replaceAll('\n', eol);
    const result = cameraPanel(fixture);
    assert.equal(result.split('silver:camera').length, 2);
    assert.ok(result.includes('busy2 || running2'));
    assert.ok(result.includes('prevRow'));
    assert.ok(result.includes('scope: "all"'));
    if (eol === '\r\n') assert.doesNotMatch(result, /(?<!\r)\n/);
    assert.throws(() => cameraPanel(fixture + fixture), /drift/);
    assert.throws(() => cameraPanel(pakFn), /drift/);
  }
});

test('Camera+ reads by library identity and includes snapshot on mutation', async () => {
  const source = cameraPanel(`${pakFn}\n${pakRowClose}`).split(pakFn)[0];
  const calls = [];
  const state = {
    ok: true,
    expected: 'revision',
    keys: ['Home','None','None'],
    navigation: { prevRow:'Up', nextRow:'Down', decrease:'Left', increase:'Right', prevTab:'PageUp', nextTab:'PageDown' },
    options: [['Home','K'],['None'],['None']],
    navigationOptions: ['Up','Down','K']
  };
  const window = { __TAURI__: { core: { invoke: async (...args) => { calls.push(args); return {value: state}; } } } };
  let i = 0;
  const react = {
    createElement: (type, props, ...children) => ({ type, props, children }),
    useState: () => [i++ === 0 ? state : null, () => {}],
    useRef: () => ({current: 0}),
    useEffect: effect => effect()
  };
  const render = Function('window','reactExports','useT','useStore', source + '\nreturn CameraKeys$ember;')(
    window,
    react,
    () => (_, vi) => vi,
    selector => selector({ lang: 'en' })
  );
  const mod = {name: 'Example', folder: 'Tools'};
  const section = render({mod, locked:false});
  const flat = (node) => Array.isArray(node) ? node.flatMap(flat) : [node, ...(node?.children || []).flatMap(flat)];
  const nodes = flat(section).filter(Boolean);
  const selects = nodes.filter(x => x.type === 'select');
  const buttons = nodes.filter(x => x.type === 'button');
  assert.equal(selects.length, 9);
  await selects[0].props.onChange({target:{value:'K'}});
  await selects[3].props.onChange({target:{value:'K'}});
  await buttons.at(-1).props.onClick();
  assert.deepEqual(calls, [
    {action:'read', ...mod},
    {action:'save', ...mod, expected:'revision', field:'menu', key:'K'},
    {action:'save', ...mod, expected:'revision', field:'prevRow', key:'K'},
    {action:'reset', ...mod, expected:'revision', scope:'all'}
  ].map(req => ['ipc',{channel:'silver:camera',args:[req]}]));
});
