const fs = require('fs');
const fsp = require('fs/promises');
const path = require('path');
const os = require('os');
const vm = require('vm');
const assert = require('assert');

const between = (src, from, to) => {
  const a = src.indexOf(from), b = src.indexOf(to, a + from.length);
  assert(a >= 0 && b > a, `Could not locate block ${from} .. ${to}`);
  return src.slice(a, b);
};
const N = (zh, en) => ({ zh, en });

module.exports = async ({ preload, cjs, js }) => {
  const tmp = await fsp.mkdtemp(path.join(os.tmpdir(), 'sp-17611-'));
  try {
    for (const api of ['clipboardWrite:', 'eventLog:', 'workshopDetail:', 'workshopComments:', 'openExternalUrl:']) assert(preload.includes(api), `Missing preload API ${api}`);
    assert(cjs.includes('silver:clipboard-write') && cjs.includes('setPermissionRequestHandler((h,S,u)=>u(!1))'), 'Clipboard must go through IPC with deny-all permissions kept');
    assert(js.includes('cmdRow("status --json"') && js.includes('function SpPathCopy('), 'Copy CLI / MCP / path buttons missing');

    const runtime = js.slice(js.indexOf('globalThis.__SP_EN='), js.indexOf('})();', js.indexOf('globalThis.__SP_GUARD = function')) + 5);
    const ctx = { navigator: { language: 'vi' }, document: { documentElement: {} } };
    vm.createContext(ctx);
    vm.runInContext(runtime, ctx);
    ctx.__SP_EN = { '你好世界': 'Hello world' };
    ctx.__SP_X = {
      en: { '已启用 {0} 个模组': '{0} mods enabled', '删除「{0}」分组': 'Delete group "{0}"', '功能类': 'Function', '{0} 项': '{0} items' },
      vi: { '已启用 {0} 个模组': 'Đã bật {0} mod', '功能类': 'Chức năng' },
      src: { 'Xin chào': ['Hello', '你好'], 'Đã gỡ mod «{0}»!': ['Removed "{0}"!', '已移除「{0}」！'] }
    };
    assert.strictEqual(ctx.__SP_TR('en', '你好世界', 'x'), 'Hello world');
    assert.strictEqual(ctx.__SP_TR('en', '  你好世界 ', 'x'), '  Hello world ');
    assert.strictEqual(ctx.__SP_TR('en', '已启用 3 个模组', 'Đã bật 3 mod'), '3 mods enabled');
    assert.strictEqual(ctx.__SP_TR('vi', '已启用 3 个模组', 'x'), 'Đã bật 3 mod');
    assert.strictEqual(ctx.__SP_TR('zh', '已启用 3 个模组', 'x'), '已启用 3 个模组');
    assert.strictEqual(ctx.__SP_TR('en', '删除「功能类」分组', 'x'), 'Delete group "Function"');
    assert.strictEqual(ctx.__SP_TR('en', '已启用 功能类 · 功能类 个模组', 'x'), 'Function · Function mods enabled');
    assert.strictEqual(ctx.__SP_TR('en', 'Đã gỡ mod «A»!', 'Đã gỡ mod «A»!'), 'Removed "A"!');
    assert.strictEqual(ctx.__SP_TR('zh', 'Xin chào', 'Xin chào'), '你好');
    assert.strictEqual(ctx.__SP_TR('en', '无此条目', 'Không có'), 'Không có');
    assert.strictEqual(ctx.__SP_PICK({ zh: '功能类', en: 'Chức năng cũ' }, 'vi'), 'Chức năng');
    assert.strictEqual(ctx.__SP_PICK({ zh: '无此条目', en: 'Không có' }, 'vi'), 'Không có');
    assert.strictEqual(ctx.__SP_PICK('你好世界', 'en'), 'Hello world');
    assert.strictEqual(ctx.__SP_PICK(undefined, 'en'), '');
    assert.deepStrictEqual(['zh', 'vi', 'en'].map(ctx.__SP_LOC), ['zh-CN', 'vi-VN', 'en-US']);
    ctx.__SP_APPLY_HTML_LANG('en');
    const guarded = ctx.__SP_GUARD_PROPS({ children: ['Xin chào', ['你好世界', 4]], title: 'Xin chào' });
    assert.strictEqual(JSON.stringify(guarded), JSON.stringify({ children: ['Hello', ['Hello world', 4]], title: 'Hello' }));
    const ugc = { 'data-ugc': true, children: '你好世界', title: 'Xin chào' };
    assert.strictEqual(ctx.__SP_GUARD_PROPS(ugc), ugc, 'data-ugc content must never be translated');
    console.log('i18n runtime (exact, template, capture, guard) tests PASSED!');

    const helpers = between(cjs, 'const _spSessionStart=', 'async function cg(t){');
    const lib = new Function('B', 'w', 'N', `${helpers}\nreturn {_spSessionStart,_spParseMountLog,_spReadMounts,_spMountState,_spMountText,_spNormText,_spParseEventLog,_spMergeEvents};`)(path, fsp, N);
    const bin = path.join(tmp, 'Win64');
    await fsp.mkdir(bin, { recursive: true });
    const stamp = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')} ${d.toTimeString().slice(0, 8)}.000000000`;
    const started = new Date(Math.floor(Date.now() / 1000) * 1000 - 60000);
    const loaderLog = path.join(bin, 'ModLoader.log');
    await fsp.writeFile(loaderLog, [
      `${stamp(started)} [INFO] <Everlight:48>: Everlight 4.0.0 loaded. host="SilverPalaceClient-Win64-Shipping.exe" pid=42`,
      `${stamp(started)} [INFO] <Loader:114>: Loaded HotReloadEngineLib-x64.asi (base 0x1).`,
      `${stamp(started)} [INFO] <Everlight:90>: Everlight finished.`, ''
    ].join('\r\n'), 'utf8');
    const cg = new Function('B', 'w', 'N', 'R', 'XI', 'Bg', `${helpers}\n${between(cjs, 'async function cg(t){', 'async function Eg(t){')}\nreturn cg;`)(
      path, fsp, N, async (p) => fs.existsSync(p),
      async (p) => ({ lines: (await fsp.readFile(p, 'utf8')).split(/\r?\n/), time: (await fsp.stat(p)).mtime.toISOString() }),
      async () => loaderLog
    );
    let info = await cg(bin);
    assert.strictEqual(info.scanStatus, 'not-recorded');
    assert.strictEqual(info.sessionStart, started.getTime());
    assert.strictEqual(info.engineLoad, 'loaded');
    const mountLog = path.join(bin, 'sp_pak_mount.log');
    await fsp.writeFile(mountLog, [
      '=== sp_pak_mount.asi v1.2 started ===',
      '[+ 1750ms] [boot] OK already mounted: a_99_p.pak order=10703 ucas=OPEN',
      '[+ 1751ms] [boot] Mount(auto) D:/Silver Palace/mods/Alf Meo_100_P.pak base=500051 -> OK (ucas=OPEN)',
      '[+ 1752ms] [boot] Mount(../../../) D:/Silver Palace/mods/bad_1_P.pak base=500051 -> FAILED (ucas=UNMOUNTED)',
      '[+ 1753ms] [boot] summary: total_paks=25 max_official=2601 found_mods=3 already_mounted=1 newly_mounted=1', ''
    ].join('\r\n'), 'utf8');
    info = await cg(bin);
    assert.strictEqual(info.scanStatus, 'recorded', 'mount log next to the binaries must be read');
    assert.deepStrictEqual(info.mounts.mounted, ['a_99_p.pak', 'Alf Meo_100_P.pak']);
    assert.deepStrictEqual(info.mounts.failed, ['bad_1_P.pak']);
    assert.strictEqual(info.mounts.found, 3);
    assert.strictEqual(lib._spMountState({ ...info, paks: 2 }), 'some', 'failed PAKs must never report all');
    assert.strictEqual(lib._spMountState({ ...info, paks: 2, mounts: { ...info.mounts, failed: [] } }), 'all');
    assert.strictEqual(lib._spMountState({ ...info, paks: 3 }), 'some');
    assert(lib._spMountText({ ...info, paks: 2, mounts: { ...info.mounts, failed: [] } }, info.sessionStart).en.includes('2/2 PAK'));
    const partial = lib._spMountText({ ...info, paks: 3 }, info.sessionStart).en;
    assert(partial.includes('chỉ gắn 2/3'));
    assert(partial.includes('bad_1_P.pak'), 'partial mount text must name the failed PAKs');
    assert(partial.trimEnd().endsWith('.'), 'PAK list sentence must end with a period');
    const stale = new Date(started.getTime() - 3600000);
    await fsp.utimes(mountLog, stale, stale);
    info = await cg(bin);
    assert.strictEqual(info.mounts, null, 'mount log from an older session must be ignored');
    assert.strictEqual(info.scanStatus, 'not-recorded');
    console.log('sp_pak_mount log parsing (fresh, stale, partial) tests PASSED!');

    const engineLog = path.join(bin, 'EverlightEngineLib-x64.log');
    let engineMtime = started.getTime() - 3600000;
    let engineLines = ['=== mod manager ===', 'scan: 2 pak(s) on disk', 'game-mounted mod: x/y.pak'];
    const gg = new Function('B', 'Eg', 'XI', `${between(cjs, 'async function gg(t,since){', 'async function eM(')}\nreturn gg;`)(
      path, async () => [{ path: engineLog, mtime: engineMtime }], async () => ({ lines: engineLines, time: new Date(engineMtime).toISOString() })
    );
    assert.strictEqual(await gg(bin, started.getTime()), undefined, 'stale engine log must be ignored');
    engineMtime = started.getTime() + 1000;
    assert.strictEqual((await gg(bin, started.getTime())).reloadScans, 1);
    engineLines = ['#EVERLIGHT-LOG-2', '^!9074^1559/^#1569'];
    assert.strictEqual(await gg(bin, started.getTime()), undefined, 'unreadable engine log must be ignored');
    console.log('Engine log freshness & readability tests PASSED!');

    const gh = new Function('q', 'En', 'HA', `${between(cjs, 'const _spGameFg=', 'async function vh(')}\nreturn Gh;`)(N, N('a', 'b'), () => undefined);
    const run = (mode, plugin) => gh({ graphicsQuality: JSON.stringify({ FGMode: mode }), pluginFg: plugin });
    assert.strictEqual(run(2, '0')[0].level, 'ok');
    assert.strictEqual(run(2, '0')[0].detail.en, 'FGMode=2, NRFrameGen=0');
    assert.strictEqual(run(2, '1')[0].level, 'warn');
    assert.strictEqual(run(2, undefined)[0].level, 'info');
    assert.strictEqual(run(0, '0').length, 0);
    assert.strictEqual(run(0, '2').length, 0);
    assert(cjs.includes('hasFgStats&&e("info",'), 'FPS stats advice only when fg-stats.addon64 is installed');
    console.log('NRFrameGen / FGMode matrix tests PASSED!');

    const events = lib._spParseEventLog('2026-12-24T01:00:00.000Z Đã bật mod | 已启用 Mod\r\n2026-12-24T01:00:01.000Z undefined\r\n2026-12-24T01:00:02.000Z undefined | undefined\r\n2026-12-24T01:00:03.000Z dòng 1\r\ndòng 2 | 第一行\r\n');
    assert.deepStrictEqual(events.map((e) => e.text), [{ zh: '已启用 Mod', en: 'Đã bật mod' }, { zh: '第一行', en: 'dòng 1\ndòng 2' }]);
    assert.strictEqual(lib._spMergeEvents(events, [events[0], { time: '2026-12-24T02:00:00.000Z', text: { zh: 'z', en: 'e' } }]).length, 3);
    assert.deepStrictEqual(lib._spNormText('abc'), { zh: 'abc', en: 'abc' });
    assert.deepStrictEqual(lib._spNormText({ en: 'x' }), { zh: 'x', en: 'x' });
    console.log('Event log parsing & string normalisation tests PASSED!');

    const ui = new Function(`${between(js, 'function spBbcodeToHtml', 'async function spTranslateText')}\n${between(js, 'async function spTranslateLines', 'const SP_BLOCK_TAGS')}\nconst spTranslateText = null;\nreturn { spBbcodeToHtml, spPlainHtml, spDetectLang, spTranslateLines };`)();
    assert.strictEqual(ui.spBbcodeToHtml('[b]A[/b]\r\n<br />[list]\r\n<br />[*][color=#fff]one[/color][/*]\r\n<br />[*]two\r\n<br />[/list]'), '<strong>A</strong><ul><li>one</li><li>two</li></ul>');
    assert.strictEqual(ui.spBbcodeToHtml('[url=https://a.example/?x=1&y=2]link[/url] <script>'), '<a href="https://a.example/?x=1&amp;y=2">link</a> &lt;script&gt;');
    assert.strictEqual(ui.spBbcodeToHtml('[img]https://a.example/i.png[/img]\n[youtube]dQw4w9WgXcQ[/youtube]'), '<img src="https://a.example/i.png"><br><iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ"></iframe>');
    assert.strictEqual(ui.spPlainHtml('a <b> https://x.example/p\nq'), 'a &lt;b&gt; <a href="https://x.example/p">https://x.example/p</a><br>q');
    assert.deepStrictEqual(await ui.spTranslateLines(['one', '', 'two', 'đã là tiếng Việt rồi'], 'vi', async (t) => t.split('\n').map((l) => l.toUpperCase()).join('\n')), ['ONE', '', 'TWO', 'đã là tiếng Việt rồi']);
    assert.deepStrictEqual(await ui.spTranslateLines(['one', 'two'], 'vi', async (t) => (t.includes('\n') ? 'joined' : t === 'one' ? 'một' : '')), ['một', 'two']);
    console.log('BBCode converter & line translation tests PASSED!');

    const fixtures = require('./testmfg_fixtures.json');
    const main = between(cjs, 'const _wdCache = new Map();', 'n("silver:workshop-detail"');
    let calls = 0, offline = false;
    const fakeFetch = async (url, init) => {
      calls++;
      if (offline) throw new Error('offline');
      const f = fixtures;
      const data = url.includes('/Updates') ? f.gamebanana.updates : url.includes('/Posts') ? f.gamebanana.posts : url.includes('ProfilePage') ? f.gamebanana.profile : url.includes('nexusmods') ? f.nexus : url.includes('/comments') ? f.modulus.comments : { success: true, mod: f.modulus.detail.mod };
      return { ok: true, status: 200, body: [Buffer.from(JSON.stringify(data))] };
    };
    const wd = new Function('fetch', '_wsGbId', 'n', 'g', `${main}\nreturn { _wdGamebanana, _wdNexus, _wdModulus, _wdSources, _wdCache };`)(fakeFetch, (m) => Number(m.gbModId || 0));
    const gb = await wd._wdGamebanana(756749);
    assert.deepStrictEqual(gb.partial, []);
    assert.strictEqual(gb.title, 'Censorship Remover');
    assert(gb.images[0].url.startsWith('https://images.gamebanana.com/img/ss/mods/') && !/\/220-90_/.test(gb.images[0].url));
    assert.strictEqual(gb.files.length, 2);
    assert.strictEqual(gb.files[1].archived, true);
    assert.strictEqual(gb.files[0].md5.length, 32);
    assert(gb.updates[0].changes.length && gb.comments.length === 2 && gb.commentsTotal > 2);
    assert(gb.license.includes('Creative Commons') && !gb.license.includes('<'));
    const before = calls;
    await wd._wdGamebanana(756749);
    assert.strictEqual(calls, before, 'details must be cached');
    offline = true;
    assert.deepStrictEqual((await wd._wdGamebanana(756749, true)).partial, [], 'stale cache is used on failure');
    wd._wdCache.clear();
    assert.deepStrictEqual((await wd._wdGamebanana(756749, true)).partial.sort(), ['comments', 'profile', 'updates']);
    offline = false;
    const nx = await wd._wdNexus(48);
    assert.strictEqual(nx.body.format, 'bbcode');
    assert(nx.title && nx.files.length === 1 && nx.files[0].url.includes('file_id=') && nx.author.avatar.startsWith('https://'));
    const mo = await wd._wdModulus(11231);
    assert(mo.title && mo.comments.length === 2);
    assert.strictEqual(mo.comments[0].html, 'nice &lt;b&gt;mod&lt;/b&gt;<br>thanks');
    assert.deepStrictEqual(wd._wdSources({ id: 5, description: 'x https://gamebanana.com/mods/761715' }), { main: ['modulus', 5], origin: ['gamebanana', 761715] });
    assert.deepStrictEqual(wd._wdSources({ id: 6, catalogSource: 'nexus', nexusModId: 48 }), { main: ['nexus', 48] });
    console.log('GameBanana / Nexus / Modulus normaliser tests PASSED!');

    const handlers = {};
    const opened = [];
    const chain = { url: () => chain, max: () => chain, parse: (v) => { new URL(v); return v; } };
    new Function('n', 'g', 'm', between(cjs, 'n("silver:open-external",', 'n("silver:workshop-has-nexus-key"'))(
      (name, fn) => { handlers[name] = fn; }, { z: { string: () => chain } }, { shell: { openExternal: async (u) => opened.push(u) } }
    );
    for (const bad of ['javascript:alert(1)', 'file:///C:/Windows/System32/calc.exe']) await assert.rejects(handlers['silver:open-external'](bad), /Blocked/);
    await handlers['silver:open-external']('https://gamebanana.com/mods/1');
    assert.deepStrictEqual(opened, ['https://gamebanana.com/mods/1']);
    console.log('open-external protocol allowlist tests PASSED!');
  } finally {
    await fsp.rm(tmp, { recursive: true, force: true });
  }
};
