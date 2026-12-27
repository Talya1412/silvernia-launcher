// Contract comparer: replays golden calls against the Tauri app over CDP.
// usage: node compare.cjs [port] [channelFilter]
const fs = require('fs');
const path = require('path');
const { chromium } = require(path.join(process.env.APPDATA, 'npm/node_modules/@playwright/cli/node_modules/playwright-core'));

const GOLDEN = process.env.SILVERNIA_GOLDEN || path.join(__dirname, 'golden');
const BSLASH = String.fromCharCode(92);
if (!process.env.SILVERNIA_FIXTURE) {
  console.error('SILVERNIA_FIXTURE env var required (path to the fixture root)');
  process.exit(2);
}
const FIXTURE = process.env.SILVERNIA_FIXTURE;
const HOME_DIR = require('os').homedir();

let CUR_CH = '';
const norm = (v, key) => {
  if (typeof v === 'string') {
    let s = v;
    const variants = [FIXTURE, FIXTURE.toLowerCase(), FIXTURE.split(BSLASH).join('/')];
    for (const f of variants) s = s.split(f).join('<FIX>');
    s = s.split('<FIX>' + BSLASH + 'profile-v2').join('<FIX>' + BSLASH + 'profile');
    if (HOME_DIR) {
      s = s.split(HOME_DIR).join('<U>');
      s = s.split(HOME_DIR.split('\\').join('/')).join('<U>');
    }
    s = s.replace(/<U>(\\|\/)\.gemini\1antigravity\1scratch\1silvernia-build/gi, '<FIX>');
    s = s.replace(/^.*silvernia-cli\.exe$/i, '<CLIPATH>');
    s = s.replace(/\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2})?(\.\d+)?(Z|[+-]\d{2}:?\d{2})?/g, '<TS>');
    s = s.replace(/[\d.]+ GB(?=\s|$|[)）(·,.])/g, '<N> GB');
    s = s.replace(/（\d+ 个文件）/g, '（<N> 个文件）');
    // intentional build differences: app version 1.7.6.11 (electron) vs 2.0.0 (tauri),
    // packaged flag (packaged test build vs unpackaged dev exe), install-dependent toolbox path
    s = s.replace(/^started [\d.]+ toolbox=\S+ packaged=(true|false)$/gm, 'started <APPV> toolbox=<T> packaged=<B>');
    s = s.replace(/\(\d+ file\(s\)\)/g, '(<N> file(s))');
    s = s.replace(/\(\d+ tệp\)/g, '(<N> tệp)');
    return s;
  }
  if (Array.isArray(v)) return v.map((x) => norm(x));
  if (v && typeof v === 'object') {
    const out = {};
    for (const [k, x] of Object.entries(v)) {
      if (/^(time|timestamp|checkedAt|updatedAt|createdAt|scannedAt|ts|mtime|lastScan|lastCheck)$/i.test(k) && (typeof x === 'number' || typeof x === 'string')) { out[k] = '<TS>'; continue; }
      if (/mtimeMs/i.test(k) && typeof x === 'number') { out[k] = Math.round(x); continue; }
      if (/elapsedMs/i.test(k) && typeof x === 'number') { out[k] = 0; continue; }
      if (/^(downloadCount|likes|views|endorsements)$/i.test(k) && typeof x === 'number') { out[k] = 0; continue; }
      if (k === 'port' && typeof x === 'number') { out[k] = 0; continue; }
      if ((k === 'version' || k === 'currentVersion') && (x === '1.7.6.11' || x === '2.0.0' || x === '2.0.0-preview.1')) { out[k] = '<APPV>'; continue; }
      if (k === 'viVersion' && typeof x === 'string') { out[k] = '<VIV>'; continue; }
      if (CUR_CH === 'silver:workshop-detail') {
        if (k === 'stats' || k === 'comments') { out[k] = '<LIVE>'; continue; }
        if ((k === 'commentsTotal' || k === 'downloads') && typeof x === 'number') { out[k] = 0; continue; }
      }
      out[k] = norm(x, k);
    }
    return out;
  }
  return v;
};
const canon = (v) => JSON.stringify(norm(v));

const diff = (a0, b0, path, out) => {
  const a = norm(a0), b = norm(b0);
  if (canon(a) === canon(b)) return;
  if (typeof a !== typeof b || Array.isArray(a) !== Array.isArray(b) || (a === null) !== (b === null) || (typeof a === 'object') !== (typeof b === 'object')) {
    out.push(`${path}: type mismatch golden=${JSON.stringify(a)?.slice(0, 80)} actual=${JSON.stringify(b)?.slice(0, 80)}`);
    return;
  }
  if (a && typeof a === 'object' && !Array.isArray(a)) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      if (!(k in a)) { out.push(`${path}.${k}: missing in golden (actual=${JSON.stringify(b[k])?.slice(0, 60)})`); continue; }
      if (!(k in b)) { out.push(`${path}.${k}: missing in actual (golden=${JSON.stringify(a[k])?.slice(0, 60)})`); continue; }
      diff(a[k], b[k], `${path}.${k}`, out);
    }
    return;
  }
  if (Array.isArray(a)) {
    if (a.length !== b.length) { out.push(`${path}: array len golden=${a.length} actual=${b.length}`); return; }
    for (let i = 0; i < a.length; i++) diff(a[i], b[i], `${path}[${i}]`, out);
    return;
  }
  out.push(`${path}: golden=${JSON.stringify(norm(a))?.slice(0, 110)} actual=${JSON.stringify(norm(b))?.slice(0, 110)}`);
};

(async () => {
  const port = process.argv[2] || '9444';
  const filter = process.argv[3];
  const browser = await chromium.connectOverCDP('http://127.0.0.1:' + port);
  const page = browser.contexts()[0].pages()[0];
  // the electron recording walks pages for minutes before draining, so its catalog
  // sync had completed; the comparer replays immediately after connect. poll the
  // merged workshop items count until stable so both sides compare post-sync state.
  if (!filter) {
    let lastLen = -1, stable = 0;
    for (let i = 0; i < 40; i++) {
      const len = await page.evaluate(async () => {
        try {
          const v = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:workshop', args: ['cached'] });
          return v && v.value && Array.isArray(v.value.items) ? v.value.items.length : -1;
        } catch (e) { return -1; }
      });
      if (len === lastLen && len > 0) { stable++; if (stable >= 2) break; } else stable = 0;
      lastLen = len;
      await new Promise((r) => setTimeout(r, 3000));
    }
    console.log('sync stabilized at', lastLen, 'items');
  }
  const files = fs.readdirSync(GOLDEN).filter((f) => f.endsWith('.json') && f !== 'index.json');
  let pass = 0, diffCount = 0, pending = 0, errorCount = 0;
  const lines = [];
  for (const f of files.sort()) {
    const { channel, calls } = JSON.parse(fs.readFileSync(path.join(GOLDEN, f), 'utf8'));
    if (filter && !channel.includes(filter)) continue;
    CUR_CH = channel;
    let chDiffs = [], chPending = false, chErr = null;
    for (let ci = 0; ci < calls.length; ci++) {
      const call = calls[ci];
      let actual;
      try {
        actual = await page.evaluate(async ([channel, args]) => {
          try { return await window.__TAURI__.core.invoke('ipc', { channel, args }); }
          catch (e) { return { __invokeError: String(e && e.message || e) }; }
        }, [channel, call.args || []]);
      } catch (e) { chErr = String(e).slice(0, 100); break; }
      if (actual && actual.__invokeError) { chErr = actual.__invokeError.slice(0, 100); break; }
      if (actual && actual.ok === false && actual.error && actual.error.code === 'unsupported') { chPending = true; break; }
      // electron writes the startup log lines fire-and-forget (appendFile without await):
      // entries emitted in the same tick land in nondeterministic file order — proven by the
      // golden itself, where two recorded electron sessions show both orderings. sort adjacent
      // runs of startup lines canonically on both sides; count/content diffs still surface.
      const sortStartupRuns = (res) => {
        const arr = res && res.value;
        if (!Array.isArray(arr)) return res;
        const zhOf = (e) => (e && e.text && String(e.text.zh || '')) || '';
        const isStartup = (e) => {
          const zh = zhOf(e);
          return zh.startsWith('started ') || zh.startsWith('游戏位置（') || zh.startsWith('未找到匹配的官方启动器') || zh.startsWith('官方启动器：') || zh.startsWith('通过 TapTap');
        };
        const out = arr.slice();
        let i = 0;
        while (i < out.length) {
          if (!isStartup(out[i])) { i++; continue; }
          let j = i;
          while (j < out.length && isStartup(out[j])) j++;
          const run = out.slice(i, j).sort((a, b) => zhOf(a).localeCompare(zhOf(b)));
          for (let k = 0; k < run.length; k++) out[i + k] = run[k];
          i = j;
        }
        return Object.assign({}, res, { value: out });
      };
      if (channel === 'silver:event-log') {
        call.result = sortStartupRuns(call.result);
        actual = sortStartupRuns(actual);
      }
      const d = [];
      diff(call.result, actual, '$', d);
      chDiffs = chDiffs.concat(d.map((x) => `  [${ci}]` + x));
    }
    if (chErr) { lines.push(`ERR     ${channel} ${chErr}`); errorCount++; }
    else if (chPending) { lines.push(`PENDING ${channel}`); pending++; }
    else if (chDiffs.length) { lines.push(`DIFF    ${channel} (${chDiffs.length} diffs)`); lines.push(...chDiffs.slice(0, 6)); diffCount++; }
    else { lines.push(`OK      ${channel}`); pass++; }
  }
  console.log(lines.join('\n'));
  console.log(`\nOK=${pass} DIFF=${diffCount} PENDING=${pending} ERR=${errorCount}`);
  await browser.close();
  process.exit(diffCount || errorCount ? 1 : 0);
})();
