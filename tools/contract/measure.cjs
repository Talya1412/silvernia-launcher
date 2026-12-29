// Perf measurements (item E): start time to first content, private memory of
// the process tree (incl. WebView2 children), exe size. 5 runs per binary.
// usage: node measure.cjs <label> <exePath> [resourcesDir]
const fs = require('fs');
const { launchHarnessApp } = require('./safelaunch.cjs');
const path = require('path');
const { spawn, execSync } = require('child_process');

const LOCAL = JSON.parse(fs.readFileSync(path.join(__dirname, 'harness.local.json'), 'utf8'));
const playwrightPath = path.join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core');
const { chromium } = require(playwrightPath);

const LABEL = process.argv[2];
const EXE = process.argv[3];
const RES = process.argv[4] || LOCAL.resourcesDir || '';
if (!LABEL || !EXE) { console.error('usage: node measure.cjs <label> <exe> [res]'); process.exit(2); }
const WORK = path.join(LOCAL.workRoot, 'measure-' + LABEL);
const log = (...a) => console.log('[measure]', ...a);

function rimraf(p) { try { fs.rmSync(p, { recursive: true, force: true }); } catch {} }
function cpdir(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, e.name), d = path.join(dst, e.name);
    if (e.isDirectory()) cpdir(s, d); else if (e.isFile()) fs.copyFileSync(s, d);
  }
}

function killExe(exe) {
  try {
    execSync(
      'powershell -NoProfile -Command "$p = $env:SLN_KILL_PATH; Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $p } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"',
      { stdio: 'ignore', shell: true, env: { ...process.env, SLN_KILL_PATH: path.resolve(exe) } }
    );
  } catch {}
}

// private memory of the process whose exe path matches, plus every child
// process (WebView2 children share the msedgewebview2.exe path — sum those
// whose command line carries our user-data folder).
function measureMemory(exeResolved, udf) {
  const script = `
    $exe = $env:MM_EXE; $udf = $env:MM_UDF;
    $procs = Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $exe -or ($_.Name -like 'msedgewebview2*' -and $_.CommandLine -like ('*' + $udf.Replace('\\','\\') + '*')) };
    $total = 0; $count = 0; $byType = @{};
    foreach ($p in $procs) {
      $pm = (Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue);
      if ($pm) {
        $total += $pm.PrivateMemorySize64; $count++;
        $t = 'app';
        if ($p.CommandLine -match '--type=([a-z-]+)') { $t = $Matches[1] }
        elseif ($p.Name -like 'msedgewebview2*') { $t = 'browser' }
        if (-not $byType.ContainsKey($t)) { $byType[$t] = 0 }
        $byType[$t] += $pm.PrivateMemorySize64
      }
    }
    $parts = @(); foreach ($k in $byType.Keys) { $parts += ($k + '=' + $byType[$k]) }
    Write-Output "$total $count $($parts -join ' ')"
  `;
  try {
    const out = execSync(`powershell -NoProfile -Command "${script.replace(/\n/g, ' ')}"`, {
      env: { ...process.env, MM_EXE: exeResolved, MM_UDF: udf },
      timeout: 20000,
    }).toString().trim();
    const [bytes, count, ...rest] = out.split(/\s+/);
    const breakdown = {};
    for (const kv of rest) {
      const m = kv.match(/^([a-z-]+)=(\d+)$/);
      if (m) breakdown[m[1]] = Math.round(parseInt(m[2], 10) / 1048576);
    }
    return { bytes: parseInt(bytes, 10) || 0, processes: parseInt(count, 10) || 0, breakdown };
  } catch {
    return { bytes: 0, processes: 0, breakdown: {} };
  }
}

(async () => {
  const runs = [];
  for (let i = 0; i < 5; i++) {
    rimraf(WORK);
    fs.mkdirSync(WORK, { recursive: true });
    cpdir(LOCAL.fixtureGame, path.join(WORK, 'game'));
    cpdir(LOCAL.fixtureProfile, path.join(WORK, 'profile'));
    const port = 19500 + ((process.pid + i * 7) % 150);
    killExe(EXE);
    await new Promise((r) => setTimeout(r, 800));

    const env = { ...process.env };
    delete env.ELECTRON_RUN_AS_NODE;
    env.AZUR_USERDATA = path.join(WORK, 'profile');
    env.SP_DOCUMENTS_DIR = path.join(WORK, 'documents');
    env.SILVERNIA_DOCUMENTS_DIR = path.join(WORK, 'documents');
    env.LOCALAPPDATA = path.join(WORK, 'localappdata');
    env.SLN_HELPER_RECORD = path.join(WORK, 'hostlog.jsonl');
    env.SLN_HOST_LOG = path.join(WORK, 'hostlog.jsonl');
    env.TEMP = env.TMP = path.join(WORK, 'tmp');
    env.SILVERNIA_RESOURCES = RES;
    env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}` + (process.env.SLN_EXTRA_BROWSER_ARGS ? ' ' + process.env.SLN_EXTRA_BROWSER_ARGS : '');
    env.WEBVIEW2_USER_DATA_FOLDER = path.join(WORK, 'webview2');
    for (const d of [env.LOCALAPPDATA, env.TEMP]) fs.mkdirSync(d, { recursive: true });

    const t0 = Date.now();
    const child = launchHarnessApp(path.resolve(EXE), [`--remote-debugging-port=${port}`], { env, stdio: 'ignore' , workRoot: WORK, label: 'probe'});
    let firstContentMs = -1;
    try {
      const deadline = Date.now() + 25000;
      let browser = null, page = null;
      while (Date.now() < deadline) {
        try {
          browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
          const ctx = browser.contexts()[0];
          const pages = ctx ? ctx.pages() : [];
          if (pages.length) { page = pages[0]; break; }
        } catch {}
        await new Promise((r) => setTimeout(r, 120));
      }
      if (page) {
        // first content: body has non-trivial children and visible text
        for (;;) {
          const ready = await page.evaluate(() => {
            const b = document.body;
            return !!(b && b.children.length && (b.innerText || '').trim().length > 2);
          }).catch(() => false);
          if (ready) { firstContentMs = Date.now() - t0; break; }
          if (Date.now() > deadline) break;
          await new Promise((r) => setTimeout(r, 100));
        }
        // settle, then memory
        await new Promise((r) => setTimeout(r, 6000));
      }
      const mem = measureMemory(path.resolve(EXE), path.join(WORK, 'webview2'));
      runs.push({ run: i + 1, firstContentMs, memBytes: mem.bytes, memMB: Math.round(mem.bytes / 1048576), processes: mem.processes, breakdown: mem.breakdown });
      log(`run ${i + 1}: firstContent=${firstContentMs}ms mem=${Math.round(mem.bytes / 1048576)}MB procs=${mem.processes} byType=${JSON.stringify(mem.breakdown)}`);
      if (browser) await browser.close().catch(() => {});
    } catch (e) {
      runs.push({ run: i + 1, error: String(e).slice(0, 120) });
    } finally {
      try { child.kill(); } catch {}
      killExe(EXE);
      // webview2 children can outlive the parent — sweep them by udf
      try {
        execSync('powershell -NoProfile -Command "$u=$env:MM_UDF; Get-CimInstance Win32_Process | Where-Object { $_.Name -like \'msedgewebview2*\' -and $_.CommandLine -like (\'*\'+$u+\'*\') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"', { stdio: 'ignore', shell: true, env: { ...process.env, MM_UDF: path.join(WORK, 'webview2') } });
      } catch {}
      await new Promise((r) => setTimeout(r, 900));
    }
  }
  let exeSize = 0;
  try { exeSize = fs.statSync(path.resolve(EXE)).size; } catch {}
  const ok = runs.filter((r) => r.firstContentMs > 0);
  const avg = (arr) => arr.length ? Math.round(arr.reduce((a, b) => a + b, 0) / arr.length) : -1;
  const summary = {
    label: LABEL,
    exe: path.resolve(EXE),
    exeSizeBytes: exeSize,
    exeSizeMB: Math.round(exeSize / 1048576 * 10) / 10,
    firstContentMsAvg: avg(ok.map((r) => r.firstContentMs)),
    firstContentMsRuns: runs.map((r) => r.firstContentMs),
    memMBAvg: avg(ok.map((r) => r.memMB)),
    memMBRuns: runs.map((r) => r.memMB),
    processesAvg: avg(ok.map((r) => r.processes)),
  };
  console.log('MEASURE-RESULT ' + JSON.stringify(summary));
  rimraf(WORK);
  process.exit(0);
})().catch((e) => { console.error('MEASURE-ERROR', e && e.message ? e.message : e); process.exit(1); });
