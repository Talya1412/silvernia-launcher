// UI-reachability click-through (lead item C): drives the Tauri app over CDP on
// the fixture, visits every page, clicks every clickable control, and records
// every invoke channel plus every error/unsupported response. Output: JSON +
// console list of controls that fail.
// usage: node clickthrough.cjs [outJson]
const fs = require('fs');
const path = require('path');
const http = require('http');
const { spawn, execSync } = require('child_process');

const LOCAL = JSON.parse(fs.readFileSync(path.join(__dirname, 'harness.local.json'), 'utf8'));
const playwrightPath = path.join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core');
const { chromium } = require(playwrightPath);

const EXE_OVERRIDE = process.argv[2] && process.argv[2].endsWith('.exe') ? process.argv[2] : null;
const OUT = process.argv[3] || (!EXE_OVERRIDE && process.argv[2]) || path.join(process.env.TEMP || '.', 'clickthrough-report.json');
const EXE = EXE_OVERRIDE || LOCAL.tauriExe;
const WORK = path.join(LOCAL.workRoot, 'clickthrough');
const COPY = path.join(WORK, 'copy');
const log = (...a) => console.log('[ct]', ...a);

function rimraf(p) {
  try { fs.rmSync(p, { recursive: true, force: true }); } catch {}
}
function cpdir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, e.name);
    const d = path.join(dst, e.name);
    if (e.isDirectory()) cpdir(s, d);
    else if (e.isFile()) fs.copyFileSync(s, d);
  }
}

async function cdpConnect(port) {
  const deadline = Date.now() + 60000;
  for (;;) {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
      const ctx = browser.contexts()[0];
      const pages = ctx ? ctx.pages() : [];
      if (pages.length) return { browser, page: pages[0] };
    } catch {}
    if (Date.now() > deadline) throw new Error('cdp connect failed');
    await new Promise((r) => setTimeout(r, 500));
  }
}

(async () => {
  rimraf(WORK);
  fs.mkdirSync(COPY, { recursive: true });
  cpdir(LOCAL.fixtureGame, path.join(COPY, 'game'));
  cpdir(LOCAL.fixtureProfile, path.join(COPY, 'profile'));

  const port = 19700 + (process.pid % 150);
  const killByPath = (exePath) => {
    try {
      execSync(
        'powershell -NoProfile -Command "$p = $env:SLN_KILL_PATH; Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $p } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"',
        { stdio: 'ignore', shell: true, env: { ...process.env, SLN_KILL_PATH: exePath } }
      );
    } catch {}
  };
  killByPath(EXE);
  await new Promise((r) => setTimeout(r, 1200));

  const env = { ...process.env };
  env.AZUR_USERDATA = path.join(COPY, 'profile');
  env.SP_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.SILVERNIA_DOCUMENTS_DIR = path.join(COPY, 'documents');
  env.LOCALAPPDATA = path.join(COPY, 'localappdata');
  env.SLN_HELPER_RECORD = path.join(COPY, 'hostlog.jsonl');
  env.SLN_HOST_LOG = path.join(COPY, 'hostlog.jsonl');
  env.TEMP = env.TMP = path.join(WORK, 'tmp');
  env.SILVERNIA_RESOURCES = EXE_OVERRIDE ? path.join(path.dirname(EXE), 'resources') : (LOCAL.resourcesDir || '');
  env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}`;
  env.WEBVIEW2_USER_DATA_FOLDER = path.join(COPY, 'webview2');
  for (const d of [env.LOCALAPPDATA, env.TEMP]) fs.mkdirSync(d, { recursive: true });
  const child = spawn(EXE, [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' });

  const report = { pages: {}, failures: [], channels: {}, errors: [] };
  try {
    const { browser, page } = await cdpConnect(port);
    // instrument invoke: bridge.js records every ipcRenderer.invoke into
    // window.__ctInvokes when the array pre-exists (dormant in production).
    await page.evaluate(() => { window.__ctInvokes = []; });

    const settle = async (ms) => new Promise((r) => setTimeout(r, ms));
    await settle(3500);

    // discover the page navigation: collect nav/tab elements once.
    // React SPA: sidebar entries are button.nav-item carrying .nav-label text.
    // Tag each with a stable data-ct-nav attribute and index into it.
    const navTargets = await page.evaluate(() => {
      const out = [];
      let i = 0;
      for (const el of document.querySelectorAll('button.nav-item')) {
        el.setAttribute('data-ct-nav', String(i));
        const label = (el.querySelector('.nav-label') || el).textContent.trim().replace(/\s+/g, ' ').slice(0, 40);
        out.push({ sel: `[data-ct-nav="${i}"]`, label });
        i++;
      }
      return out;
    });
    log('nav targets:', JSON.stringify(navTargets));

    const drainInvokes = async () => {
      return await page.evaluate(() => {
        const out = window.__ctInvokes || [];
        window.__ctInvokes = [];
        return out;
      }).catch(() => []);
    };

    const flush = () => { try { fs.writeFileSync(OUT, JSON.stringify(report, null, 1)); } catch {} };
    let dead = false;
    page.on('close', () => { dead = true; });
    const restartNote = async () => {
      // the clicked control killed the app or the page (relaunch/quit-style
      // controls) — record it; the batch-level restart is out of scope here,
      // subsequent clicks are skipped by the caller.
      report.errors.push('target-closed-mid-run');
      flush();
    };
    const visitPage = async (sel, label) => {
      const before = await drainInvokes();
      void before;
      const pageRep = { clicks: [], navErrors: [] };
      try {
        await page.click(sel, { timeout: 2500 }).catch(() => {});
        await settle(1400);
      } catch {}
      // React re-renders detach elements after every click — re-enumerate the
      // live DOM on each iteration and track clicked controls by a stable key.
      const seen = new Set();
      const NAV = new Set(['Mở rộng thanh bên', 'Thu gọn thanh bên']);
      for (let iter = 0; iter < 160; iter++) {
        if (dead) { await restartNote(); return; }
        const controls = await page.evaluate(() => {
          const vis = (el) => {
            const r = el.getBoundingClientRect();
            if (r.width < 2 || r.height < 2) return false;
            const st = getComputedStyle(el);
            return st.visibility !== 'hidden' && st.display !== 'none' && !el.disabled;
          };
          const out = [];
          for (const el of document.querySelectorAll('button,[role="button"],input[type="checkbox"],input[type="radio"],select')) {
            if (!vis(el)) continue;
            if (el.closest('.titlebar-actions')) continue;
            if (el.closest('nav') || el.classList.contains('nav-item') || el.classList.contains('sidebar-toggle')) continue;
            const label = (el.getAttribute('aria-label') || el.title || el.textContent || el.tagName).trim().replace(/\s+/g, ' ').slice(0, 60);
            out.push({ label, tag: el.tagName.toLowerCase(), type: el.getAttribute('type') || '' });
          }
          return out;
        }).catch(() => []);
        const next = controls.find((c) => !seen.has(c.tag + '|' + c.type + '|' + c.label) && !NAV.has(c.label));
        if (!next) break;
        const key = next.tag + '|' + next.type + '|' + next.label;
        seen.add(key);
        await drainInvokes();
        // click the first visible control with this exact key in the live DOM
        const clicked = await page.evaluate((want) => {
          const vis = (el) => {
            const r = el.getBoundingClientRect();
            if (r.width < 2 || r.height < 2) return false;
            const st = getComputedStyle(el);
            return st.visibility !== 'hidden' && st.display !== 'none' && !el.disabled;
          };
          for (const el of document.querySelectorAll('button,[role="button"],input[type="checkbox"],input[type="radio"],select')) {
            if (!vis(el)) continue;
            if (el.closest('.titlebar-actions')) continue;
            if (el.closest('nav') || el.classList.contains('nav-item') || el.classList.contains('sidebar-toggle')) continue;
            const label = (el.getAttribute('aria-label') || el.title || el.textContent || el.tagName).trim().replace(/\s+/g, ' ').slice(0, 60);
            const type = el.getAttribute('type') || '';
            if (el.tagName.toLowerCase() === want.tag && type === want.type && label === want.label) {
              el.click();
              return true;
            }
          }
          return false;
        }, next).catch(() => false);
        if (!clicked) continue;
        await settle(650);
        if (dead) { await restartNote(); return; }
        // modal handling: click the modal's primary/confirm button if one
        // appeared, else press Escape to dismiss.
        const modalAction = await page.evaluate(() => {
          const modal = document.querySelector('.modal,.dialog,[role="dialog"],[class*=modal],[class*=Modal],[class*=overlay][class*=open]');
          if (!modal) return 'none';
          const primary = modal.querySelector('button.primary,button[class*=primary],button[class*=confirm],button[class*=danger],[role="dialog"] button:not([class*=cancel])');
          if (primary && !primary.disabled) { primary.click(); return 'primary'; }
          return 'dismiss';
        }).catch(() => 'none');
        if (modalAction === 'primary') await settle(650);
        if (dead) { await restartNote(); return; }
        await page.keyboard.press('Escape').catch(() => {});
        await settle(250);
        if (dead) { await restartNote(); return; }
        const invs = await drainInvokes();
        for (const iv of invs) {
          report.channels[iv.channel] = (report.channels[iv.channel] || 0) + 1;
          if (!iv.ok) {
            report.failures.push({ page: label, control: next.label, channel: iv.channel, error: iv.error, message: iv.message });
          }
        }
        pageRep.clicks.push({ control: next.label, modal: modalAction, invokes: invs.map((x) => x.channel + (x.ok ? '' : ' ERR:' + x.error)) });
      }
      const navInvs = await drainInvokes();
      for (const iv of navInvs) {
        report.channels[iv.channel] = (report.channels[iv.channel] || 0) + 1;
      }
      report.pages[label] = pageRep;
      flush();
    };

    if (!navTargets.length) {
      log('no nav targets found — single-page probe only');
      await visitPage('body', 'home');
    } else {
      for (const t of navTargets) {
        await visitPage(t.sel, t.label || t.sel);
      }
    }

    fs.writeFileSync(OUT, JSON.stringify(report, null, 1));
    log('report written to', OUT);
    console.log('CLICK-THROUGH pages=' + Object.keys(report.pages).length + ' failures=' + report.failures.length + ' channels=' + Object.keys(report.channels).length);
    for (const f of report.failures.slice(0, 60)) {
      console.log('  FAIL', f.page, '|', f.control, '|', f.channel, '|', f.error);
    }
    await browser.close().catch(() => {});
  } finally {
    try { child.kill(); } catch {}
    killByPath(EXE);
  }
  process.exit(0);
})().catch((e) => {
  console.error('CLICK-THROUGH-ERROR', e && e.message ? e.message : e);
  process.exit(1);
});
