const fs = require('fs');
const assert = require('assert');
const ac = require('acorn');

// 1. Parse both bundles with acorn
const cjs = fs.readFileSync('localized-index.cjs', 'utf8');
const js = fs.readFileSync('localized-index-DVYq6viX.js', 'utf8');
const cjsAst = ac.parse(cjs, { ecmaVersion: 'latest', sourceType: 'script' });
ac.parse(js, { ecmaVersion: 'latest', sourceType: 'module' });
console.log('AST parse OK for both bundles');

// 2. Extract and test __viModErr from cjs on ALL 61 CJK new Error() sites
const helperStart = cjs.indexOf('const __viModErrMap=');
const helperEnd = cjs.indexOf('async function cy(a){', helperStart);
const helperCode = cjs.slice(helperStart, helperEnd);
const viModErr = new Function(helperCode + '; return __viModErr;')();

const cjk = /[\u4e00-\u9fff]/;
const samples = [];
function walk(n) {
  if (!n || typeof n !== 'object') return;
  if (n.type === 'NewExpression' && n.callee?.name === 'Error') {
    const arg = n.arguments[0];
    const src = cjs.slice(n.start, n.end);
    if (!cjk.test(src)) return;
    if (arg.type === 'Literal') {
      samples.push({ zh: arg.value, isList: false });
    } else if (arg.type === 'BinaryExpression' && arg.operator === '+' && arg.left.type === 'Literal') {
      const isList = src.includes('.join("、")');
      samples.push({ zh: arg.left.value + (isList ? 'ModA、ModB' : 'ModA'), isList });
    } else if (arg.type === 'TemplateLiteral') {
      samples.push({ zh: arg.quasis.map((q, idx) => q.value.cooked + (idx < arg.expressions.length ? 'FolderX' : '')).join(''), isList: false });
    } else if (arg.type === 'ConditionalExpression') {
      samples.push({ zh: arg.consequent.value, isList: false });
      samples.push({ zh: arg.alternate.value, isList: false });
    } else {
      throw new Error('Unhandled Error arg AST: ' + src);
    }
  }
  for (const k of Object.keys(n)) {
    const v = n[k];
    if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v.type === 'string') walk(v);
  }
}
walk(cjsAst);
assert(samples.length >= 61, 'expected >= 61 samples, got ' + samples.length);
for (const { zh, isList } of samples) {
  const vi = viModErr(zh);
  assert(typeof vi === 'string' && vi.length > 0, 'empty translation for ' + zh);
  assert(!cjk.test(vi), 'CJK remained in translation: ' + zh + ' -> ' + vi);
  if (isList) assert(!vi.includes('、') && vi.includes('ModA, ModB'), 'list separator not localized: ' + zh + ' -> ' + vi);
}
console.log(`All ${samples.length} CJK new Error() samples verified -> 0 CJK remaining`);

// 3. Test run() retry dialog & error translation in localized-index-DVYq6viX.js
const pickStart = js.indexOf('const __viModErrMap=');
const runEnd = js.indexOf('const EDITION =', pickStart);
const runBlock = js.slice(pickStart, runEnd);
const mkRun = (store) => new Function('useStore', 'window', runBlock + '; return { run, pick$1 };')({ getState: () => store }, { silver: { status: async () => ({ ok: false }), access: async () => ({ ok: false }) } });

async function runTests() {
  for (const [answers, expectedCalls] of [[[], 1], [['confirm'], 2], [['cancel'], 1], [['confirm', 'confirm'], 3]]) {
    let count = 0, prompts = 0, busy, footer;
    const store = {
      lang: 'en',
      setBusy: b => { busy = b; },
      setFooter: f => { footer = f; },
      ask: async q => {
        assert.equal(q.title, 'Cần thoát trình khởi chạy Silver Palace');
        assert.equal(q.confirm, 'Thử lại');
        assert.equal(q.cancel, 'Hủy');
        return answers[prompts++];
      }
    };
    const { run } = mkRun(store);
    const res = await run('Test', async () => ++count <= answers.length
      ? { ok: false, error: { code: 'io', message: { zh: '请先关闭白银之城官方启动器。', en: viModErr('请先关闭白银之城官方启动器。') } } }
      : { ok: true, value: 42 });
    assert.equal(count, expectedCalls);
    assert.equal(prompts, answers.length);
    assert(!busy);
    assert.equal(res, answers.includes('cancel') ? undefined : 42);
    if (answers.includes('cancel')) assert(footer.includes('Đã hủy'));
  }

  {
    let count = 0, asked = null, busy;
    const store = {
      lang: 'zh',
      setBusy: b => { busy = b; },
      setFooter: () => {},
      ask: async q => { asked = q; return 'confirm'; }
    };
    const { run } = mkRun(store);
    const res = await run('Test', async () => ++count === 1
      ? { ok: false, error: { code: 'io', message: { zh: '请先关闭白银之城官方启动器。', en: viModErr('请先关闭白银之城官方启动器。') } } }
      : { ok: true, value: 99 });
    assert.equal(asked.confirm, '重试');
    assert.equal(res, 99);
    assert(!busy);
  }

  {
    let asked = null, footer;
    const store = {
      lang: 'en',
      setBusy: () => {},
      setFooter: f => { footer = f; },
      ask: async q => { asked = q; return 'confirm'; }
    };
    const { run, pick$1 } = mkRun(store);
    await run('Test', async () => ({ ok: false, error: { code: 'io', message: { zh: '缺少 Mod：A、B', en: viModErr('缺少 Mod：A、B') } } }));
    assert.equal(asked.title, 'Thao tác thất bại');
    assert.equal(asked.body, 'Thiếu mod: A, B');
    assert.equal(footer, 'Thiếu mod: A, B');
    assert.equal(pick$1({ zh: '该链接已失效，请刷新创意工坊。', en: '该链接已失效，请刷新创意工坊。' }, 'en'), 'Liên kết này đã hết hạn. Hãy làm mới Kho mod.');
    assert.equal(pick$1({ zh: '请先关闭白银之城官方启动器。', en: viModErr('请先关闭白银之城官方启动器。') }, 'zh'), '请先关闭白银之城官方启动器。');
  }

  console.log('All run() retry & localization unit tests passed');
}
runTests().catch(err => { console.error(err); process.exit(1); });

