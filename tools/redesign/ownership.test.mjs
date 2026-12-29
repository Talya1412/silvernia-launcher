import test from 'node:test';
import assert from 'node:assert/strict';
import { ownershipPanel } from './ownership.mjs';

const empty = 'function ModFoldersWarning$ember() {\n  return null;\n}';
test('warning transform fails closed on drift and handles CRLF', () => {
  assert.throws(() => ownershipPanel(''), /drift/);
  assert.throws(() => ownershipPanel(empty + empty), /drift/);
  assert.doesNotMatch(ownershipPanel(empty.replaceAll('\n', '\r\n')), /(?<!\r)\n/);
});

test('empty folder warning still exposes explicit scan, direct response and localized results', async () => {
  for (const [lang, label] of [['en', 'Unique library match'], ['vi', 'Khớp duy nhất'], ['zh', '唯一匹配']]) {
    const calls = [];
    const response = {ok:true, total:1, counts:{verified:1}, rows:[{root:'AuroraMods', name:'Example', status:'verified'}]};
    const window = { __TAURI__: { core: { invoke: async (...args) => { calls.push(args); return response; } } } };
    let report = null;
    const react = {useState: () => [report, v => { report = v; }]};
    const jsx = (type, props) => typeof type === 'function' ? type() : props;
    const render = Function('window', 'reactExports', 'jsxRuntimeExports', 'useStore', 'Btn$1',
      ownershipPanel(empty) + '\nreturn ModFoldersWarning$ember;')(window, react, {jsx, jsxs:jsx}, fn => fn({lang}), 'button');
    const panel = render().children[1];
    assert.equal(calls.length, 0);
    await panel.children[0].onClick();
    assert.deepEqual(calls, [['ipc', {channel:'silver:ownership', args:[]}]]);
    assert.ok(JSON.stringify(render()).includes(label));
    assert.ok(JSON.stringify(render()).includes('AuroraMods/Example'));
  }
});
