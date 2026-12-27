// tools/contract/shots.cjs — capture each main page of the app in vi/en/zh
// against the fixture profile. Usage: node tools/contract/shots.cjs <exePath> <outDir>
// The exe MUST be a testing-feature build so AZUR_USERDATA etc. redirect.
const { spawn, execSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const EXE = process.argv[2];
const OUTDIR = process.argv[3] || 'shots';
if (!EXE) { console.error('usage: node shots.cjs <exe> <outdir>'); process.exit(2); }
fs.mkdirSync(OUTDIR, { recursive: true });

const ROOT = path.resolve(__dirname, '..', '..');
const BUILD = path.resolve(ROOT, '..', '..', 'silvernia-build');
const LOCAL = JSON.parse(fs.readFileSync(path.join(__dirname, 'harness.local.json'), 'utf8'));
const WORK = path.join(BUILD, 'shotrun');
const COPY = path.join(WORK, 'copy');

function cpdir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, e.name), d = path.join(dst, e.name);
    if (e.isDirectory()) cpdir(s, d); else fs.copyFileSync(s, d);
  }
}

(async () => {
  fs.rmSync(WORK, { recursive: true, force: true });
  fs.mkdirSync(COPY, { recursive: true });
  cpdir(LOCAL.fixtureGame, path.join(COPY, 'game'));
  cpdir(LOCAL.fixtureProfile, path.join(COPY, 'profile'));

  const port = 19900 + (process.pid % 90);
  const killByPath = (exePath) => {
    try {
      execSync(
        'powershell -NoProfile -Command "$p = $env:SLN_KILL_PATH; Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $p } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"',
        { stdio: 'ignore', shell: true, env: { ...process.env, SLN_KILL_PATH: exePath } }
      );
    } catch {}
  };
  killByPath(EXE);
  await new Promise((r) => setTimeout(r, 1000));

  const env = { ...process.env };
  env.AZUR_USERDATA = path.join(COPY, 'profile');
  env.SP_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.SILVERNIA_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.LOCALAPPDATA = path.join(COPY, 'localappdata');
  env.SLN_HELPER_RECORD = path.join(COPY, 'hostlog.jsonl');
  env.SLN_HOST_LOG = path.join(COPY, 'hostlog.jsonl');
  env.TEMP = env.TMP = path.join(WORK, 'tmp');
  env.SILVERNIA_RESOURCES = path.join(path.dirname(EXE), 'resources');
  env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}`;
  env.WEBVIEW2_USER_DATA_FOLDER = path.join(COPY, 'webview2');
  for (const d of [env.LOCALAPPDATA, env.TEMP]) fs.mkdirSync(d, { recursive: true });
  const child = spawn(EXE, [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' });

  try {
    const playwrightPath = require('path').join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core');
const { chromium } = require(playwrightPath);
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

    // discover nav selectors once
    await page.evaluate(() => {
      let i = 0;
      for (const el of document.querySelectorAll('button.nav-item')) {
        el.setAttribute('data-shot-nav', String(i));
        i++;
      }
    });
    const navTargets = await page.evaluate(() => {
      const out = [];
      for (const el of document.querySelectorAll('button.nav-item')) {
        const idx = el.getAttribute('data-shot-nav');
        const label = ((el.querySelector('.nav-label') || el).textContent || '').trim().replace(/\s+/g, ' ').slice(0, 30);
        if (idx !== null) out.push({ sel: `[data-shot-nav="${idx}"]`, key: label || idx });
      }
      return out;
    });
    console.log('nav targets:', navTargets.length, JSON.stringify(navTargets.map((t) => t.key)));

    const invoke = async (channel, args) => {
      return await page.evaluate(async ([ch, a]) => {
        try { return await window.__TAURI__.core.invoke(ch, a); } catch (e) { return { err: String(e) }; }
      }, [channel, args]);
    };

    for (const lang of ['vi', 'en', 'zh']) {
      await invoke('sp:toolbox:set-lang', { lang });
      await page.waitForTimeout(300);
      await page.evaluate(() => location.reload());
      await page.waitForTimeout(3500);
      await page.evaluate(() => {
        let i = 0;
        for (const el of document.querySelectorAll('button.nav-item')) {
          el.setAttribute('data-shot-nav', String(i));
          i++;
        }
      });
      // home
      await page.screenshot({ path: path.join(OUTDIR, `${lang}-home.png`) });
      for (const t of navTargets) {
        try {
          await page.click(t.sel, { timeout: 2000 });
          await page.waitForTimeout(1200);
          const safe = String(t.key).replace(/[^\w-]+/g, '_').slice(0, 40);
          await page.screenshot({ path: path.join(OUTDIR, `${lang}-${safe}.png`) });
        } catch (e) {
          console.log('nav click fail', lang, t.key, e.message.slice(0, 80));
        }
      }
    }
    console.log('SHOTS-DONE', OUTDIR);
    await browser.close().catch(() => {});
  } finally {
    try { child.kill(); } catch {}
    killByPath(EXE);
  }
  process.exit(0);
})().catch((e) => { console.error('SHOTS-ERROR', e && e.message); process.exit(1); });
