// preview.6 verification probe — isolated webview on a fresh fixture copy.
// Covers: child-session panel renders with honest fail-closed state in a fixture
// (no verified runtime), pack-import panel present, tools page has no JS errors
// and no horizontal overflow at 1024x648. NEVER touches the real profile/game.
const fs = require('fs');
const path = require('path');
const os = require('os');
const { launchHarnessApp } = require('./safelaunch.cjs');

const EXE = process.argv[2];
const WORK = fs.mkdtempSync(path.join(os.tmpdir(), 'sln-probe6-'));
const COPY = path.join(WORK, 'copy');
fs.mkdirSync(COPY, { recursive: true });

function cpdir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    const s2 = path.join(src, e.name), d2 = path.join(dst, e.name);
    if (e.isDirectory()) cpdir(s2, d2); else fs.copyFileSync(s2, d2);
  }
}

(async () => {
  const port = 9366;
  const LOCAL = JSON.parse(fs.readFileSync(path.join(__dirname, 'harness.local.json'), 'utf8'));
  cpdir(LOCAL.fixtureGame, path.join(COPY, 'game'));
  cpdir(LOCAL.fixtureProfile, path.join(COPY, 'profile'));
  const oldGameParent = LOCAL.fixtureGame.replace(/\//g, '\\').toLowerCase();
  const newGameParent = path.join(COPY, 'game').toLowerCase();
  const rewriteJsonPaths = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const fp = path.join(dir, e.name);
      if (e.isDirectory()) {
        if (!/webview|cache|storage|partitions|network|blob/i.test(e.name)) rewriteJsonPaths(fp);
        continue;
      }
      if (!/\.json$/i.test(e.name)) continue;
      let txt;
      try { txt = fs.readFileSync(fp, 'utf8'); } catch { continue; }
      const rxEsc = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const escBs = (x) => x.replace(/\\/g, '\\\\');
      let out = txt.replace(new RegExp(rxEsc(escBs(oldGameParent)), 'gi'), escBs(newGameParent));
      out = out.replace(new RegExp(rxEsc(oldGameParent), 'gi'), newGameParent);
      const fwOld = oldGameParent.replace(/\\/g, '/');
      const fwNew = newGameParent.replace(/\\/g, '/');
      out = out.replace(new RegExp(rxEsc(fwOld), 'gi'), fwNew);
      if (out !== txt) fs.writeFileSync(fp, out);
    }
  };
  rewriteJsonPaths(path.join(COPY, 'profile'));

  const env = { ...process.env };
  delete env.ELECTRON_RUN_AS_NODE;
  env.AZUR_USERDATA = path.join(COPY, 'profile');
  env.SP_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.SILVERNIA_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.LOCALAPPDATA = path.join(COPY, 'localappdata');
  env.SLN_HELPER_RECORD = path.join(COPY, 'hostlog.jsonl');
  env.SLN_HOST_LOG = path.join(COPY, 'hostlog.jsonl');
  env.TEMP = env.TMP = path.join(WORK, 'tmp');
  env.SILVERNIA_RESOURCES = path.resolve(__dirname, '../../app/resources');
  env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}`;
  env.WEBVIEW2_USER_DATA_FOLDER = path.join(COPY, 'webview2');
  for (const d of [env.TEMP]) fs.mkdirSync(d, { recursive: true });
  const child = launchHarnessApp(path.resolve(EXE), [`--remote-debugging-port=${port}`], { env, stdio: 'ignore', workRoot: WORK, label: 'probe6' });
  const fails = [];
  const ok = (name, cond, extra) => { console.log((cond ? 'ok   ' : 'FAIL ') + name + (extra ? ' — ' + extra : '')); if (!cond) fails.push(name); };
  try {
    const playwrightPath = require('path').join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core');
    const { chromium } = require(playwrightPath);
    let browser = null;
    for (let i = 0; i < 60 && !browser; i++) {
      try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await new Promise((r) => setTimeout(r, 500)); }
    }
    const ctx = browser.contexts()[0];
    const page = ctx.pages()[0] || await ctx.newPage();
    const pageErrors = [];
    page.on('pageerror', (err) => pageErrors.push(String(err)));
    await page.setViewportSize({ width: 1024, height: 648 });
    await page.waitForTimeout(3000);

    // navigate: main nav Mod -> sub-tab Cong cu (tools)
    await page.evaluate(() => {
      const items = [...document.querySelectorAll('.nav-item, nav a, nav [role="button"]')];
      const mods = items.find((n) => /^\s*Mod\s*$/i.test((n.textContent || '').trim())) || items[1];
      mods && mods.click();
    });
    await page.waitForTimeout(1400);
    await page.evaluate(() => {
      const tabs = [...document.querySelectorAll('.tabs button, [role="tab"]')].filter((b) => b.offsetParent !== null);
      const tools = tabs.find((b) => /Công c/i.test(b.textContent || ''));
      tools && tools.click();
    });
    await page.waitForTimeout(1600);

    const pre = await page.evaluate(() => ({
      navButtons: [...document.querySelectorAll("nav button, nav [role=button], aside button, .nav button, [class*=sidebar] button")].map((b) => (b.textContent || "").trim().slice(0, 20)),
      bodyText: document.body.textContent.slice(0, 200),
      hasAssistant: !!document.querySelector(".silver-assistant, [class*=assistant]"),
      panels: [...document.querySelectorAll("[class*=silver], [class*=sp-]")].slice(0, 12).map((e) => String(e.className||"").split(" ")[0]),
    }));
    console.log("DIAG " + JSON.stringify(pre));
    const surface = await page.evaluate(() => {
      const child = document.querySelector('.silver-child-session');
      const pack = document.querySelector('.sp-pack-import');
      const childText = child ? child.textContent : '';
      const buttons = child ? [...child.querySelectorAll('button')].map((b) => ({ text: (b.textContent || '').trim(), disabled: b.disabled })) : [];
      return {
        childPresent: !!child,
        packPresent: !!pack,
        childText: childText.slice(0, 400),
        buttons,
        scrollW: document.documentElement.scrollWidth,
        innerW: window.innerWidth,
      };
    });
    ok('child-session panel renders on tools page', surface.childPresent);
    ok('pack-import panel renders on tools page', surface.packPresent);
    ok('no horizontal overflow at 1024', surface.scrollW <= surface.innerW, `scrollW=${surface.scrollW} innerW=${surface.innerW}`);
    const enableBtn = surface.buttons.find((b) => /Enable once|Bật một lần|启用一次/.test(b.text));
    const startBtn = surface.buttons.find((b) => /^(Start|Bắt đầu|开始)$/.test(b.text));
    ok('enable-once button present', !!enableBtn, JSON.stringify(surface.buttons.map((b) => b.text)));
    ok('start button locked in fixture (no verified runtime)', startBtn ? startBtn.disabled === true : false, JSON.stringify(startBtn));
    await page.waitForTimeout(3500);
    ok('no page errors after render + polls', pageErrors.length === 0, pageErrors.join(' | ').slice(0, 300));

    console.log(fails.length ? `PROBE6 FAIL (${fails.length}): ${fails.join(', ')}` : 'PROBE6 ALL OK');
  } catch (error) {
    console.log('PROBE6 ERROR: ' + (error && error.message));
    fails.push('exception');
  } finally {
    try { child.kill(); } catch {}
    setTimeout(() => process.exit(fails.length ? 1 : 0), 800);
  }
})();
