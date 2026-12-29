// tools/contract/multiwebview-test.cjs — regression test for the multi-webview
// ipc bug: once webtabs add_child() creates the Wiki/SP-Tools child webviews,
// every ipc call used to fail with "current webview is not a WebviewWindow".
// Opens both webtabs, then with the child webview alive exercises:
//   list mods, minimize/maximize, picker owner, language switch, deep link.
// usage: node multiwebview-test.cjs <exePath>
const fs = require('node:fs');
const { launchHarnessApp } = require('./safelaunch.cjs');
const path = require('node:path');
const { spawn, execSync } = require('node:child_process');

const EXE = process.argv[2];
if (!EXE) { console.error('usage: node multiwebview-test.cjs <exe>'); process.exit(2); }
const ROOT = path.resolve(__dirname, '..', '..');
const BUILD = path.resolve(ROOT, '..', '..', 'silvernia-build');
const LOCAL = JSON.parse(fs.readFileSync(path.join(__dirname, 'harness.local.json'), 'utf8'));
const WORK = path.join(BUILD, 'mwtest');
const COPY = path.join(WORK, 'copy');

function cpdir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, e.name), d = path.join(dst, e.name);
    if (e.isDirectory()) cpdir(s, d); else fs.copyFileSync(s, d);
  }
}
function rimraf(p) { try { fs.rmSync(p, { recursive: true, force: true }); } catch {} }

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok: !!ok, detail: String(detail || '').slice(0, 200) });
  console.log((ok ? 'PASS ' : 'FAIL ') + name + (detail ? ' — ' + String(detail).slice(0, 120) : ''));
}

(async () => {
  rimraf(WORK);
  fs.mkdirSync(COPY, { recursive: true });
  cpdir(LOCAL.fixtureGame, path.join(COPY, 'game'));
  cpdir(LOCAL.fixtureProfile, path.join(COPY, 'profile'));

  const port = 19700 + (process.pid % 90);
  const killByPath = (exePath) => {
    try {
      execSync(
        'powershell -NoProfile -Command "$p = $env:SLN_KILL_PATH; Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $p } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"',
        { stdio: 'ignore', shell: true, env: { ...process.env, SLN_KILL_PATH: path.resolve(exePath) } }
      );
    } catch {}
  };
  killByPath(EXE);
  await new Promise((r) => setTimeout(r, 1000));

  const env = { ...process.env };
  delete env.ELECTRON_RUN_AS_NODE;
  env.AZUR_USERDATA = path.join(COPY, 'profile');
  env.SP_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.SILVERNIA_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.LOCALAPPDATA = path.join(COPY, 'localappdata');
  env.SLN_HELPER_RECORD = path.join(COPY, 'hostlog.jsonl');
  env.SLN_HOST_LOG = path.join(COPY, 'hostlog.jsonl');
  env.TEMP = env.TMP = path.join(WORK, 'tmp');
  env.SILVERNIA_RESOURCES = path.join(path.dirname(path.resolve(EXE)), 'resources');
  env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}`;
  env.WEBVIEW2_USER_DATA_FOLDER = path.join(COPY, 'webview2');
  for (const d of [env.LOCALAPPDATA, env.TEMP]) fs.mkdirSync(d, { recursive: true });
  const exeResolved = path.resolve(EXE);
  const child = launchHarnessApp(exeResolved, [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' , workRoot: WORK, label: 'probe'});

  const playwrightPath = require('path').join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core');
  const { chromium } = require(playwrightPath);
  try {
    let browser = null;
    for (let i = 0; i < 60 && !browser; i++) {
      try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await new Promise((r) => setTimeout(r, 500)); }
    }
    if (!browser) throw new Error('cdp connect failed');
    const ctx = browser.contexts()[0];
    let page = ctx.pages()[0];
    for (let i = 0; i < 30 && !page; i++) {
      await new Promise((r) => setTimeout(r, 400));
      page = ctx.pages()[0];
    }
    await page.setViewportSize({ width: 1280, height: 800 }).catch(() => {});
    await page.waitForTimeout(4000);

    const ipc = async (channel, args) => {
      return await page.evaluate(async ([ch, a]) => {
        try { return await window.__TAURI__.core.invoke('ipc', { channel: ch, args: a }); }
        catch (e) { return { __err: String(e && e.message || e) }; }
      }, [channel, args]);
    };

    // baseline: ipc works before any webtab exists
    const pre = await ipc('sp:toolbox:mods', []);
    check('baseline ipc before webtabs', pre && !pre.__err && !(pre.error && /WebviewWindow/.test(JSON.stringify(pre))), JSON.stringify(pre).slice(0, 80));

    // open Wiki VN + SP Tools through the real nav — creates child webviews
    const navClick = async (text) => {
      const found = await page.evaluate((t) => {
        for (const el of document.querySelectorAll('button.nav-item')) {
          const label = ((el.querySelector('.nav-label') || el).textContent || '').trim();
          if (label === t || label.includes(t)) { el.click(); return label; }
        }
        return null;
      }, text);
      await page.waitForTimeout(2500);
      return found;
    };
    const wikiNav = await navClick('Wiki');
    check('wiki nav clicked', !!wikiNav, wikiNav);
    const spNav = await navClick('SP Tools');
    check('sp-tools nav clicked', !!spNav, spNav);

    // verify child webview alive: webtabs create additional CDP pages/targets
    const pagesNow = ctx.pages().length;
    check('child webview exists (cdp pages > 1)', pagesNow > 1, 'pages=' + pagesNow);

    // 1. list mods with the child alive
    const mods = await ipc('sp:toolbox:mods', []);
    const modsErr = JSON.stringify(mods);
    check('list mods with child webview alive', mods && !mods.__err && !/WebviewWindow/.test(modsErr), modsErr.slice(0, 100));

    // 2. minimize/maximize/restore through the window channel
    const min = await ipc('sp:toolbox:window', ['minimize']);
    await page.waitForTimeout(700);
    const max = await ipc('sp:toolbox:window', ['maximize']);
    await page.waitForTimeout(700);
    check('minimize+maximize with child alive', !/WebviewWindow/.test(JSON.stringify(min) + JSON.stringify(max)), '');

    // 3. picker owner — the pick itself is recorded in testing builds; what
    // matters is the ipc plumbing does not die (unsupported/invalid answers ok)
    const picker = await ipc('sp:toolbox:browse-game', []);
    check('picker channel reaches dispatch with child alive', picker && !/WebviewWindow/.test(JSON.stringify(picker)), JSON.stringify(picker).slice(0, 90));

    // 4. language switch through the real channel, then read it back
    await ipc('sp:toolbox:set-lang', ['en']);
    await page.waitForTimeout(400);
    const lang = await ipc('sp:toolbox:get-lang', []);
    check('language switch with child alive', lang === 'en' || (lang && lang.value === 'en'), JSON.stringify(lang).slice(0, 60));
    await ipc('sp:toolbox:set-lang', ['vi']);

    // 5. second-instance deep link: spawn the exe again with a silvernia:// arg;
    // the single-instance plugin must focus the first window and forward the link
    const eventsP = page.evaluate(() => {
      window.__mwEvents = [];
      return window.__TAURI__.event.listen('ipc-event', (ev) => {
        try { window.__mwEvents.push(ev.payload); } catch (_) {}
      }).then(() => 'listening');
    });
    await eventsP;
    const child2 = launchHarnessApp(exeResolved, ['silvernia://open?tab=mods'], { env, stdio: 'ignore' , workRoot: WORK, label: 'probe'});
    await page.waitForTimeout(3500);
    child2.kill();
    const evs = await page.evaluate(() => (window.__mwEvents || []).map((e) => e && e.channel));
    check('second-instance deep link forwarded as silver:oneclick', evs.includes('silver:oneclick'), JSON.stringify(evs).slice(0, 120));

    // 6. window-state events still flowing (maximize toggle emits on-window-state)
    await ipc('sp:toolbox:window', ['maximize']);
    await page.waitForTimeout(800);
    const evs2 = await page.evaluate(() => (window.__mwEvents || []).map((e) => e && e.channel));
    check('window-state events flowing with child alive', evs2.some((c) => /on-window-state/.test(c || '')), JSON.stringify(evs2).slice(0, 140));

    const fails = results.filter((r) => !r.ok).length;
    console.log(`MWTEST-RESULT passes=${results.length - fails} fails=${fails}`);
    fs.writeFileSync(path.join(BUILD, 'mwtest-report.json'), JSON.stringify(results, null, 1));
    await browser.close().catch(() => {});
    process.exitCode = fails ? 1 : 0;
  } catch (e) {
    console.error('MWTEST-ERROR', String(e && e.message || e).slice(0, 300));
    process.exitCode = 2;
  } finally {
    try { child.kill(); } catch {}
    killByPath(exeResolved);
  }
})();
