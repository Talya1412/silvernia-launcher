// UI-reachability click-through (lead item C): drives the Tauri app over CDP on
// the fixture, visits every page, clicks every clickable control, and records
// every invoke channel plus every error/unsupported response. Output: JSON +
// console list of controls that fail.
// usage: node clickthrough.cjs [outJson]
const fs = require('fs');
const { launchHarnessApp } = require('./safelaunch.cjs');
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
  const child = launchHarnessApp(EXE, [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' , workRoot: WORK, label: 'probe'});

  const report = { pages: {}, failures: [], channels: {}, errors: [] };
  try {
    const { browser, page } = await cdpConnect(port);
    // failure detection (lead item 3): console errors, page errors, error
    // toasts, status-bar error text and event-log error lines all count.
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        const t = msg.text() || '';
        // webview2 noise that carries no app meaning
        if (/favicon|net::ERR_INTERNET_DISCONNECTED|net::ERR_NAME_NOT_RESOLVED|net::ERR_CONNECTION|ERR_ABORTED|Autofill|swiftshader|GroupMarkerNotSet/i.test(t)) return;
        report.errors.push({ kind: 'console', text: t.slice(0, 400) });
      }
    });
    page.on('pageerror', (err) => {
      report.errors.push({ kind: 'pageerror', text: String(err && err.message || err).slice(0, 400) });
    });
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
    // scan the live dom for visible error signals: error toasts, status-bar
    // error text, event-log error lines. returns a list of findings.
    const scanDomErrors = async (where, control) => {
      const found = await page.evaluate(() => {
        const out = [];
        const vis = (el) => {
          const r = el.getBoundingClientRect();
          if (r.width < 2 || r.height < 2) return false;
          const st = getComputedStyle(el);
          return st.visibility !== 'hidden' && st.display !== 'none';
        };
        for (const el of document.querySelectorAll('.sp-toast.tone-error')) {
          if (vis(el)) out.push({ kind: 'error-toast', text: el.textContent.trim().slice(0, 200) });
        }
        const ERRRE = /(失败|错误|无法|未能|error|failed|failure|lỗi|thất bại|không thể)/i;
        const OKRE = /(không có|暂无|no events|chưa có)/i;
        for (const el of document.querySelectorAll('.log-line')) {
          if (!vis(el)) continue;
          const t = el.textContent.trim();
          if (ERRRE.test(t) && !OKRE.test(t)) out.push({ kind: 'event-log-error', text: t.slice(0, 200) });
        }
        const footer = document.querySelector('.footer.status-bar');
        if (footer && vis(footer)) {
          const t = footer.textContent.trim();
          if (ERRRE.test(t)) out.push({ kind: 'statusbar-error', text: t.slice(0, 200) });
        }
        return out;
      }).catch(() => []);
      for (const f of found) {
        report.errors.push({ ...f, page: where, control: control || null });
      }
      return found;
    };

    const visitPage = async (sel, label) => {
      const before = await drainInvokes();
      void before;
      const pageRep = { clicks: [], navErrors: [] };
      try {
        await page.click(sel, { timeout: 2500 }).catch(() => {});
        await settle(1400);
      } catch {}
      await scanDomErrors(label, '(nav)');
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
          for (const el of document.querySelectorAll('button,[role="button"],[role="tab"],input[type="checkbox"],input[type="radio"],select')) {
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
          for (const el of document.querySelectorAll('button,[role="button"],[role="tab"],input[type="checkbox"],input[type="radio"],select')) {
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
        await scanDomErrors(label, next.label);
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

    // explicit workshop detail coverage (lead item 3): open the detail view
    // of one gamebanana, one nexus and one modulus workshop card. cards are
    // matched by source hints in their text/markup; falls back to distinct
    // cards when a source cannot be identified.
    try {
      const modsNav = navTargets.find((t) => /mod/i.test(t.label) && !/dlss|filter|preset/i.test(t.label));
      if (modsNav) {
        await page.click(modsNav.sel, { timeout: 2500 }).catch(() => {});
        await settle(1500);
        // activate the warehouse tab — the workshop cards render there, not on
        // the default mods tab. match by the channels the tab is known to
        // invoke, fallback to text hints in any of the three locales.
        await page.evaluate(() => {
          const HINTS = /kho mod|仓库|workshop|warehouse/i;
          for (const el of document.querySelectorAll('button,[role="tab"],[role="button"]')) {
            const t = (el.textContent || '').trim();
            if (HINTS.test(t) && t.length < 40) { el.click(); return; }
          }
        }).catch(() => {});
        await settle(1800);
        const cards = await page.evaluate(() => {
          const out = [];
          let i = 0;
          for (const el of document.querySelectorAll('.ws-card')) {
            el.setAttribute('data-ct-ws', String(i));
            const txt = (el.textContent || '').slice(0, 240);
            const html = el.outerHTML.slice(0, 1200).toLowerCase();
            let source = null;
            if (/gamebanana|gb/.test(html)) source = 'gamebanana';
            else if (/nexus/.test(html)) source = 'nexus';
            else if (/modulus/.test(html)) source = 'modulus';
            out.push({ sel: `[data-ct-ws="${i}"]`, source, text: txt.slice(0, 60) });
            i++;
          }
          return out;
        }).catch(() => []);
        report.workshopCards = cards.length;
        const picked = [];
        for (const want of ['gamebanana', 'nexus', 'modulus']) {
          const hit = cards.find((c) => c.source === want && !picked.includes(c));
          if (hit) picked.push(hit);
        }
        for (const c of cards) {
          if (picked.length >= 3) break;
          if (!picked.includes(c)) picked.push(c);
        }
        for (const c of picked.slice(0, 3)) {
          if (dead) break;
          await drainInvokes();
          await page.click(c.sel, { timeout: 2500 }).catch(() => {});
          await settle(1600);
          if (dead) break;
          const invs = await drainInvokes();
          for (const iv of invs) {
            report.channels[iv.channel] = (report.channels[iv.channel] || 0) + 1;
            if (!iv.ok) {
              report.failures.push({ page: 'workshop-detail', control: (c.source || '?') + ':' + c.text, channel: iv.channel, error: iv.error, message: iv.message });
            }
          }
          await scanDomErrors('workshop-detail', (c.source || '?') + ':' + c.text);
          // scan the detail view's own controls shallowly: toggle each visible
          // tab once so detail sub-panels render at least once
          const detailTabs = await page.evaluate(() => {
            const out = [];
            let i = 0;
            for (const el of document.querySelectorAll('[role="tab"]')) {
              el.setAttribute('data-ct-dtab', String(i));
              out.push({ sel: `[data-ct-dtab="${i}"]`, label: (el.textContent || '').trim().slice(0, 40) });
              i++;
            }
            return out;
          }).catch(() => []);
          for (const dt of detailTabs.slice(0, 6)) {
            if (dead) break;
            await drainInvokes();
            await page.click(dt.sel, { timeout: 1500 }).catch(() => {});
            await settle(700);
            const tinvs = await drainInvokes();
            for (const iv of tinvs) {
              report.channels[iv.channel] = (report.channels[iv.channel] || 0) + 1;
              if (!iv.ok) {
                report.failures.push({ page: 'workshop-detail-tab', control: dt.label, channel: iv.channel, error: iv.error, message: iv.message });
              }
            }
            await scanDomErrors('workshop-detail-tab', dt.label);
          }
          await page.keyboard.press('Escape').catch(() => {});
          await settle(400);
          // some details are panels, not modals — click a close control if any
          await page.evaluate(() => {
            const b = document.querySelector('.ws-detail-close,.mod-detail-close,[class*="detail"] button[class*="close"],button[aria-label*="lose" i]');
            if (b) b.click();
          }).catch(() => {});
          await settle(400);
        }
      }
    } catch (e) {
      report.errors.push({ kind: 'workshop-detail-probe', text: String(e && e.message || e).slice(0, 200) });
    }

    fs.writeFileSync(OUT, JSON.stringify(report, null, 1));
    log('report written to', OUT);
    console.log('CLICK-THROUGH pages=' + Object.keys(report.pages).length + ' failures=' + report.failures.length + ' errors=' + report.errors.length + ' channels=' + Object.keys(report.channels).length);
    for (const e of report.errors.slice(0, 60)) {
      console.log('  ERR', e.kind, '|', e.page || '', '|', (e.control || ''), '|', (e.text || '').slice(0, 120));
    }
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
