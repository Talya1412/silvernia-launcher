// tools/contract/shots.cjs — capture each main page of the app in vi/en/zh
// against the fixture profile. Usage: node tools/contract/shots.cjs <exePath> <outDir>
// The exe MUST be a testing-feature build so AZUR_USERDATA etc. redirect.
//
// Language is switched through the REAL UI dropdown (.sp-lang-btn -> .sp-lang-opt),
// never through the ipc channel: the renderer keeps its own localStorage copy and
// store, so only the menu reproduces what a user sees. After switching we assert
// the document language and sample nav text before shooting. Wrong-language
// strings are scanned per locale (audit_i18n style) and reported.
const { spawn, execSync } = require('node:child_process');
const { launchHarnessApp } = require('./safelaunch.cjs');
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

// wrong-language heuristics per target locale: scripts that must not dominate
// visible UI text. vi uses latin+ext (ăâđêôơư plus tone marks); zh is han-only;
// en is ascii latin — han or vietnamese-specific letters are wrong-language.
function wrongLanguageScan(lang, text) {
  const han = /[一-鿿]/;
  const viet = /[ăâđêôơưĂÂĐÊÔƠƯáàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ]/;
  const out = [];
  const lines = text.split('\n').map((l) => l.trim()).filter((l) => l.length > 1);
  for (const l of lines) {
    if (lang === 'en' && (han.test(l) || viet.test(l))) out.push(l);
    if (lang === 'zh' && viet.test(l)) out.push(l);
    if (lang === 'vi' && han.test(l)) out.push(l);
  }
  return out;
}

(async () => {
  fs.rmSync(WORK, { recursive: true, force: true });
  fs.mkdirSync(COPY, { recursive: true });
  cpdir(LOCAL.fixtureGame, path.join(COPY, 'game'));
  cpdir(LOCAL.fixtureProfile, path.join(COPY, 'profile'));

    // rewrite every json file under profile that references the fixture game
    // path, so both apps operate on the copy only (config.json, silver/config.json, ...)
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
        try {
          txt = fs.readFileSync(fp, 'utf8');
        } catch {
          continue;
        }
        // variants: raw backslashes, json-escaped backslashes, forward slashes;
        // case-insensitive because config stores the original casing. the json
        // form doubles every backslash, so a plain substring gate cannot see it.
        const rxEsc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
        const escBs = (s) => s.replace(/\\/g, '\\\\');
        let out = txt.replace(new RegExp(rxEsc(escBs(oldGameParent)), 'gi'), escBs(newGameParent));
        out = out.replace(new RegExp(rxEsc(oldGameParent), 'gi'), newGameParent);
        const fwOld = oldGameParent.replace(/\\/g, '/');
        const fwNew = newGameParent.replace(/\\/g, '/');
        out = out.replace(new RegExp(rxEsc(fwOld), 'gi'), fwNew);
        if (out !== txt) fs.writeFileSync(fp, out);
      }
    };
    rewriteJsonPaths(path.join(COPY, 'profile'));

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
  const child = launchHarnessApp(path.resolve(EXE), [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' , workRoot: WORK, label: 'probe'});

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

    const LANGS = [
      { code: 'vi', short: 'VI' },
      { code: 'en', short: 'EN' },
      { code: 'zh', short: '中文' },
    ];

    // switch language through the real dropdown menu, exactly like a user
    const switchLang = async (short) => {
      await page.click('button.sp-lang-btn', { timeout: 4000 });
      await page.waitForTimeout(400);
      const clicked = await page.evaluate((want) => {
        for (const el of document.querySelectorAll('button.sp-lang-opt')) {
          const code = (el.querySelector('.sp-lang-code') || el).textContent.trim();
          if (code === want) { el.click(); return true; }
        }
        return false;
      }, short);
      if (!clicked) throw new Error('lang option not found: ' + short);
      await page.waitForTimeout(1500);
    };

    const audit = {};
    const navInfo = await page.evaluate(() => {
      const out = [];
      let i = 0;
      for (const el of document.querySelectorAll('button.nav-item')) {
        el.setAttribute('data-shot-nav', String(i));
        out.push({ sel: `[data-shot-nav="${i}"]`, id: 'nav' + String(i).padStart(2, '0') });
        i++;
      }
      return out;
    });
    console.log('nav targets:', navInfo.length);

    for (const L of LANGS) {
      await switchLang(L.short);
      // assert document language actually switched before shooting anything
      const assertRes = await page.evaluate(() => {
        return {
          htmlLang: document.documentElement.lang || '',
          navText: Array.from(document.querySelectorAll('button.nav-item')).slice(0, 3).map((el) => (el.textContent || '').trim()).join('|'),
        };
      });
      console.log(`lang ${L.code}: htmlLang=${assertRes.htmlLang} nav=${assertRes.navText.slice(0, 60)}`);
      const expectHan = L.code === 'zh';
      const navHasHan = /[一-鿿]/.test(assertRes.navText);
      if (expectHan !== navHasHan && navInfo.length > 0) {
        console.log(`LANG-ASSERT-FAIL ${L.code}: nav script mismatch`);
        audit[L.code + '-assert'] = ['nav script mismatch: ' + assertRes.navText.slice(0, 80)];
      }

      // hide the promo toast / update banners via injected css — removing dom
      // nodes does not help, react re-renders them; the sheet persists across
      // spa navigations
      await page.evaluate(() => {
        if (!document.getElementById('shots-hide-promo')) {
          const st = document.createElement('style');
          st.id = 'shots-hide-promo';
          st.textContent = '.home-notices,.home-notice-deck,.home-notice,.sp-toast,.update-banner,.wsx-toast-dock,.new-mods-banner{display:none!important}';
          document.head.appendChild(st);
        }
      });
      // the current page carries over across languages — return to the first
      // nav page before the home shot
      try {
        await page.click(navInfo[0].sel, { timeout: 2000 });
        await page.waitForTimeout(1200);
      } catch {}
      await page.screenshot({ path: path.join(OUTDIR, `${L.code}-home.png`) });

      for (const t of navInfo) {
        try {
          await page.click(t.sel, { timeout: 2000 });
          await page.waitForTimeout(1200);
          await page.screenshot({ path: path.join(OUTDIR, `${L.code}-${t.id}.png`) });
        } catch (e) {
          console.log('nav skip', t.id, String(e).slice(0, 60));
        }
      }

      // audit_i18n-style scan of the last-rendered pages: revisit each page and
      // collect visible text, flag wrong-language strings for this locale
      const wrong = [];
      for (const t of navInfo) {
        try {
          await page.click(t.sel, { timeout: 2000 });
          await page.waitForTimeout(600);
          const text = await page.evaluate(() => document.body.innerText || '');
          for (const line of wrongLanguageScan(L.code, text)) {
            if (wrong.length < 30) wrong.push(t.id + ': ' + line.slice(0, 90));
          }
        } catch {}
      }
      audit[L.code] = wrong;
    }

    fs.writeFileSync(path.join(OUTDIR, 'i18n-audit.json'), JSON.stringify(audit, null, 1));
    const totalWrong = Object.values(audit).reduce((n, a) => n + (a ? a.length : 0), 0);
    console.log('i18n audit wrong-language lines:', totalWrong);
    console.log('SHOTS-DONE', OUTDIR);
    await browser.close().catch(() => {});
  } catch (e) {
    console.error('SHOTS-ERROR', String(e && e.message || e).slice(0, 300));
    process.exitCode = 2;
  } finally {
    try { child.kill(); } catch {}
    killByPath(path.resolve(EXE));
  }
})();
