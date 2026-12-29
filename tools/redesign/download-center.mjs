import { onceEol } from './anchors.mjs';

// Injected verbatim. Keep browser dependencies outside the queue so the exact
// worker used in the renderer can be exercised without IPC or a filesystem.
export function spDownloadScope(status) {
  const root = status?.game?.dir;
  if (typeof root !== 'string' || !root.trim()) return '';
  const version = status.game.version || status.gameVersion || status.version || '';
  return 'silver.workshop.downloads.v1:' + JSON.stringify([
    root.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase(), String(version)
  ]);
}

export function spTransferSnapshot(value, modId) {
  if (!value || value.ok !== true || !Number.isSafeInteger(modId)) return null;
  if (value.active === true && value.modId !== modId) return null;
  const number = input => Number.isFinite(input) && input >= 0 ? input : null;
  return {
    active: value.active === true,
    modId,
    bytes: number(value.bytes),
    total: number(value.total),
    speedBps: number(value.speedBps),
    paused: value.paused === true,
    limitKib: number(value.limitKib)
  };
}

export function spFormatBytes(value) {
  if (!Number.isFinite(value) || value < 0) return '';
  const units = ['B', 'KiB', 'MiB', 'GiB'];
  let size = value, unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  const text = unit === 0 || size >= 100 ? String(Math.round(size)) :
    size >= 10 ? size.toFixed(1) : size.toFixed(2);
  return text.replace(/\.0+$/, '').replace(/(\.\d)0$/, '$1') + ' ' + units[unit];
}

export function spTransferPollNext(ticks, seen, missing) {
  if ((seen && missing >= 3) || (!seen && missing >= 90)) return 0;
  return 750;
}

export function spDownloadQueue(key, io) {
  const listeners = new Set();
  const valid = row => Number.isSafeInteger(row?.id) && row.id > 0 &&
    ['GameBanana', 'Nexus'].includes(row.source) &&
    ['name', 'stamp', 'version'].every(k => typeof row[k] === 'string') &&
    typeof row.enable === 'boolean';
  let waiting = [], history = [], storageError = false;
  try {
    const raw = key && io.read(key);
    if (raw) {
      const saved = JSON.parse(raw);
      if (!Array.isArray(saved.waiting) || !Array.isArray(saved.history)) throw Error();
      const ids = new Set();
      waiting = saved.waiting.filter(row => valid(row) && !ids.has(row.id) && ids.add(row.id)).slice(0, 50);
      history = saved.history.filter(row => valid(row) && Number.isFinite(row.at) &&
        ['done', 'deferred', 'failed', 'external', 'changed', 'unknown', 'warning', 'conflict', 'canceled'].includes(row.state)).slice(0, 20);
      // Never replay a possibly completed install after a crash.
      if (valid(saved.active)) {
        waiting = waiting.filter(row => row.id !== saved.active.id);
        history.unshift({ ...saved.active, at: Date.now(), state: 'unknown' });
        history.length = Math.min(history.length, 20);
      }
    }
  } catch { storageError = true; }
  let active = null, running = false, blocked = false, draining = false;
  let transferInfo = null, transferPaused = false, canceling = 0, transferEpoch = 0;
  let snapshot;
  function publish(save = false) {
    if (save && key) {
      try {
        io.write(key, JSON.stringify({ waiting, active, history }));
        storageError = false;
      } catch { storageError = true; }
    }
    snapshot = { waiting, history, active, running, blocked, storageError, transfer: transferInfo, transferPaused, canceling };
    listeners.forEach(fn => fn());
  }
  publish();
  const has = id => active?.id === id || waiting.some(row => row.id === id);
  const failedTransfer = item => ({
    ok: false, active: false, modId: item?.id || 0,
    bytes: null, total: null, speedBps: null, paused: false, limitKib: null
  });
  async function controlTransfer(action, limitKib) {
    const item = active, epoch = transferEpoch;
    if (!item || typeof io.transfer !== 'function') return failedTransfer(item);
    if (action === 'limit' && ![0, 512, 1024, 4096, 10240].includes(limitKib)) return failedTransfer(item);
    const args = { action, modId: item.id };
    if (action === 'limit') args.limitKib = limitKib;
    if (action === 'pause') {
      transferPaused = true;
      publish();
    } else if (action === 'cancel') {
      canceling = item.id;
      running = false;
      publish();
    }
    let clean = null;
    try { clean = spTransferSnapshot(await io.transfer(args), item.id); } catch {}
    if (active?.id === item.id && epoch === transferEpoch) {
      if (clean) {
        transferInfo = clean;
        if (clean.paused) transferPaused = true;
        else if (action === 'resume') transferPaused = false;
      }
      if (clean || action !== 'status') publish();
    }
    return clean ? { ok: true, ...clean } : failedTransfer(item);
  }
  function add(row) {
    if (!key || !valid(row) || has(row.id) || waiting.length >= 50) return;
    const { id, source, stamp, version, name, enable } = row;
    waiting = [...waiting, { id, source, stamp, version, name, enable }];
    publish(true);
  }
  function pause() {
    if (!running) return;
    running = false;
    publish();
  }
  async function start() {
    if (!key || running || !waiting.length) return;
    running = true;
    blocked = false;
    publish();
    if (draining) return; // resumed while the current IPC is outstanding
    draining = true;
    try {
      while (running && waiting.length) {
        if (!io.ready(key)) { blocked = true; break; }
        let verified = false;
        try { verified = await io.verify(key); } catch {}
        if (!running || !waiting.length) break;
        if (!verified || !io.ready(key)) { blocked = true; break; }
        active = waiting[0];
        waiting = waiting.slice(1);
        transferEpoch += 1;
        transferInfo = null;
        transferPaused = false;
        canceling = 0;
        publish(true);
        let state = 'failed';
        try {
          const mod = io.lookup(active.id);
          if (io.conflict(active.id)) state = 'conflict';
          else if (!mod || io.stamp(mod) !== active.stamp) state = 'changed';
          else {
            const result = await io.install(mod, active.enable, key);
            const value = result?.ok && result.value;
            if (value?.ok) state = value.queued ? 'deferred' :
              value.autoEnableErr || value.conflicts?.length ? 'warning' : 'done';
            else if (value?.fallbackExternal) state = 'external';
          }
        } catch { /* Keep raw IPC errors (paths, URLs and credentials) out of history. */ }
        if (canceling === active.id && state === 'failed') state = 'canceled';
        history = [{ ...active, state, at: Date.now() }, ...history].slice(0, 20);
        active = null;
        transferInfo = null;
        transferPaused = false;
        canceling = 0;
        publish(true);
      }
    } finally {
      draining = running = false;
      publish();
    }
  }
  return {
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
    read: () => snapshot, has, add, pause, start,
    transferStatus: () => controlTransfer('status'),
    pauseTransfer: () => controlTransfer('pause'),
    resumeTransfer() {
      return active && transferPaused ? controlTransfer('resume') : Promise.resolve(failedTransfer(active));
    },
    cancelActive: () => controlTransfer('cancel'),
    setLimit: limitKib => controlTransfer('limit', limitKib),
    cancel(id) {
      if (!waiting.some(row => row.id === id)) return;
      waiting = waiting.filter(row => row.id !== id);
      publish(true);
    }
  };
}

function spCreateDownloads() {
  const R = reactExports, h = R.createElement;
  const Context = R.createContext(null);
  const queues = new Map();
  const source = mod => mod.gbModUrl ? 'GameBanana' : 'Nexus';
  const stamp = mod => JSON.stringify([source(mod), mod.gbModId || mod.gbModUrl?.split(/[?#]/)[0] || mod.nexusModId,
    mod.version || '', mod.updatedAt || '']);
  const language = lang => (vi, en, zh) => lang === 'zh' ? zh : lang === 'en' ? en : vi;
  const current = key => useFusion.getState().silver && !useFusion.getState().switching &&
    spDownloadScope(useStore.getState().status) === key;
  const scopedRoot = key => {
    try {
      const prefix = 'silver.workshop.downloads.v1:';
      if (!key.startsWith(prefix)) return void 0;
      const saved = JSON.parse(key.slice(prefix.length));
      return Array.isArray(saved) && typeof saved[0] === 'string' ? saved[0] : void 0;
    } catch { return void 0; }
  };
  function ready(key) {
    const s = useStore.getState(), ws = useWorkshop.getState();
    return current(key) && s.page === 'mods' && useStore$1.getState().page === 'mods' &&
      !s.busy && !s.dialog && !s.status.running && !ws.refreshing && !!ws.catalog?.items &&
      !ws.batchDownloading && !ws.updatingInstalled && !ws.flushingQueue && !Object.keys(ws.busyIds).length;
  }
  const io = {
    read: key => localStorage.getItem(key),
    write: (key, value) => localStorage.setItem(key, value),
    ready, stamp,
    conflict: id => !!useWorkshop.getState().installed[id]?.identityConflict,
    async verify(key) {
      const r = await window.silver.status();
      return r?.ok && !r.value?.running && spDownloadScope(r.value) === key;
    },
    lookup(id) {
      const ws = useWorkshop.getState();
      const mod = ws.catalog.items.find(m => m.id === id);
      return mod && (mod.gbModUrl || mod.nexusModId && ws.hasNexusKey) ? mod : null;
    },
    install(mod, enable, key) {
      return installWorkshopMod(mod, enable, () => current(key), scopedRoot(key));
    },
    transfer(args) {
      return window.__TAURI__.core.invoke('ipc', { channel: 'silver:transfer', args: [args] });
    }
  };
  function Scope({ children, disabled }) {
    const key = useStore(s => spDownloadScope(s.status));
    const lang = useStore(s => s.lang);
    if (!queues.has(key)) queues.set(key, spDownloadQueue(key, io));
    const queue = queues.get(key);
    const state = R.useSyncExternalStore(queue.subscribe, queue.read);
    R.useLayoutEffect(() => {
      const leave = () => {
        queue.pause();
        void queue.resumeTransfer();
      };
      const check = () => {
        if (!current(key) || useStore.getState().page !== 'mods' || useStore$1.getState().page !== 'mods')
          leave();
      };
      const off = [useStore, useStore$1, useFusion].map(store => store.subscribe(check));
      return () => { off.forEach(fn => fn()); leave(); };
    }, [queue, key]);
    R.useLayoutEffect(() => { if (disabled) queue.pause(); }, [disabled, queue]);
    const value = { queue, state, t: language(lang), lang, disabled: disabled || !key };
    return h(Context.Provider, { value }, h(Center, { ...value, key }), children);
  }
  function Add({ mod, enable, busy }) {
    const ctx = R.useContext(Context);
    if (!ctx) return null;
    const { queue, state, t, lang, disabled } = ctx;
    const queued = queue.has(mod.id), full = state.waiting.length >= 50;
    return h('button', {
      type: 'button', className: 'sp-dc-add', disabled: disabled || busy || queued || full,
      onClick: () => queue.add({ id: mod.id, source: source(mod), stamp: stamp(mod),
        name: String(workshopTitle(mod, lang)), version: String(mod.version || ''), enable: !!enable })
    }, queued ? t('Đã xếp hàng', 'Queued', '已加入') : full ? t('Hàng đầy', 'Queue full', '队列已满') :
      t('+ Xếp hàng', '+ Queue', '+ 加入队列'));
  }
  function Center({ queue, state, t, disabled }) {
    const { waiting, active, running, blocked, history, storageError } = state;
    const [limitChoice, setLimitChoice] = R.useState('0');
    const limitDirty = R.useRef(false);
    R.useEffect(() => {
      limitDirty.current = false;
      setLimitChoice('0');
    }, [active?.id]);
    R.useEffect(() => {
      const limit = state.transfer?.limitKib;
      if (Number.isFinite(limit) && !limitDirty.current) setLimitChoice(String(limit));
    }, [state.transfer?.limitKib]);
    R.useEffect(() => {
      if (!active) return void 0;
      let alive = true, timer = 0, ticks = 0, missing = 0, seen = false;
      const poll = () => {
        if (!alive) return;
        ticks += 1;
        void queue.transferStatus().then(() => {
          if (!alive) return;
          const transfer = queue.read().transfer;
          if (transfer?.active && transfer.modId === active.id) {
            seen = true;
            missing = 0;
          } else {
            missing += 1;
          }
          const wait = spTransferPollNext(ticks, seen, missing);
          if (wait && queue.read().active?.id === active.id) timer = setTimeout(poll, wait);
        });
      };
      poll();
      return () => { alive = false; clearTimeout(timer); };
    }, [queue, active?.id]);
    const button = (label, onClick, locked) => h('button', { type: 'button', onClick, disabled: locked }, label);
    const messages = {
      done: t('Đã cài', 'Installed', '已安装'),
      warning: t('Đã cài · Kiểm tra xung đột và trạng thái bật', 'Installed · Check conflicts and enablement', '已安装 · 请检查冲突及启用状态'),
      deferred: t('Chờ thoát game · Kiểm tra tab Mod', 'Pending game exit · Check Mods', '等待游戏退出 · 请查看模组页'),
      changed: t('Làm mới kho, kiểm tra nguồn và thêm lại', 'Refresh, check source and add again', '请刷新并核对来源后重新添加'),
      conflict: t('Xung đột định danh · Kiểm tra thư mục mod', 'Identity conflict · Check mod folders', '身份冲突 · 请检查模组目录'),
      unknown: t('Bị gián đoạn · Kiểm tra Mod trước khi thử lại', 'Interrupted · Check Mods before retrying', '已中断 · 重试前检查模组'),
      external: t('Cần tải thủ công · Xem trang mod', 'Manual download required · Open mod page', '需手动下载 · 请查看模组页'),
      canceled: t('Đã hủy · Không tự thử lại', 'Canceled · Not retried automatically', '已取消 · 不会自动重试'),
      failed: t('Lỗi · Kiểm tra mạng, dung lượng và quyền ghi', 'Failed · Check network, disk space and permissions', '失败 · 请检查网络、磁盘空间及写入权限')
    };
    const count = waiting.length + Number(!!active);
    function row(item, label, action, key) {
      return h('div', { className: 'sp-dc-row', key },
        h('div', null, h('strong', null, item.name), ' · ', item.source, item.version && ' · ' + item.version,
          item.enable && t(' · Tự bật', ' · Auto-enable', ' · 自动启用'),
          h('small', null, label)), action);
    }
    function activeRow(item) {
      const info = state.transfer;
      const bytes = Number.isFinite(info?.bytes) ? info.bytes : null;
      const total = Number.isFinite(info?.total) ? info.total : null;
      const speed = Number.isFinite(info?.speedBps) ? info.speedBps : null;
      const percent = bytes !== null && total !== null && total > 0 ?
        Math.max(0, Math.min(100, bytes * 100 / total)) : null;
      const parts = [];
      if (bytes !== null) parts.push(spFormatBytes(bytes) + (total !== null && total > 0 ? ' / ' + spFormatBytes(total) : ''));
      if (percent !== null) parts.push((percent >= 10 ? String(Math.round(percent)) : (Math.round(percent * 10) / 10).toFixed(1)) + '%');
      if (speed !== null) parts.push(spFormatBytes(speed) + '/s');
      if (info?.paused) parts.push(t('Tệp đã tạm dừng', 'File paused', '文件已暂停'));
      if (Number.isFinite(info?.limitKib) && info.limitKib > 0)
        parts.push(t('Giới hạn', 'Limit', '限速') + ' ' + spFormatBytes(info.limitKib * 1024) + '/s');
      if (!parts.length) parts.push(t('Đang chuẩn bị tải hoặc đang cài…', 'Preparing download or installing…', '正在准备下载或安装…'));
      const paused = state.transferPaused || info?.paused === true;
      return h('div', { className: 'sp-dc-row sp-dc-active', key: 'active' },
        h('div', { className: 'sp-dc-file' },
          h('strong', null, item.name), ' · ', item.source, item.version && ' · ' + item.version,
          item.enable && t(' · Tự bật', ' · Auto-enable', ' · 自动启用'),
          h('small', null, parts.join(' · ')),
          percent !== null && h('progress', { className: 'sp-dc-progress', max: 100, value: Math.round(percent * 10) / 10 })),
        h('div', { className: 'sp-dc-actions' },
          button(paused ? t('Tiếp tục tệp', 'Resume file', '继续文件') : t('Tạm dừng tệp', 'Pause file', '暂停文件'),
            () => void (paused ? queue.resumeTransfer() : queue.pauseTransfer()), !!state.canceling),
          button(state.canceling ? t('Đang hủy…', 'Canceling…', '正在取消…') : t('Hủy tệp', 'Cancel file', '取消文件'),
            () => void queue.cancelActive(), !!state.canceling),
          h('label', { className: 'sp-dc-limit' }, t('Giới hạn', 'Limit', '限速'),
            h('select', {
              value: limitChoice,
              disabled: !!state.canceling,
              onChange: event => {
                limitDirty.current = true;
                setLimitChoice(event.target.value);
                void queue.setLimit(Number(event.target.value));
              }
            },
              h('option', { value: '0' }, t('Không giới hạn', 'Unlimited', '不限速')),
              ['512', '1024', '4096', '10240'].map(value => h('option', { value, key: value }, spFormatBytes(Number(value) * 1024) + '/s'))))));
    }
    return h('details', { className: 'sp-dc' },
      h('summary', null, t('Trung tâm tải', 'Download center', '下载中心'), ' · ', count,
        ' · ', running ? t('Đang xử lý', 'Processing', '处理中') : count ? t('Tạm dừng', 'Paused', '已暂停') :
          t('Gần đây', 'Recent', '最近记录') + ' ' + history.length,
        storageError && t(' · Không thể lưu', ' · Storage unavailable', ' · 存储不可用')),
      h('div', { className: 'sp-dc-tools' },
        t('Tải và cài lần lượt. Tạm dừng hàng đợi sau tệp hiện tại; dùng nút tệp để tạm dừng byte, tiếp tục hoặc hủy ngay.',
          'Downloads and installs in order. Queue pause stops after the current file; use file controls to pause bytes, resume or cancel now.',
          '按顺序下载安装。队列暂停会在当前文件后停止；文件控制可立即按字节暂停、继续或取消。'),
        running ? button(t('Tạm dừng', 'Pause', '暂停'), queue.pause) :
          button(t('Bắt đầu / Tiếp tục', 'Start / Resume', '开始 / 继续'), queue.start, disabled || !waiting.length || !!state.canceling)),
      (blocked || disabled) && h('p', { role: 'status' }, t('Kiểm tra thư mục game, đóng game và đợi kho sẵn sàng rồi tiếp tục.',
        'Check game folder, close the game and wait for Workshop to be ready, then resume.',
        '请核对游戏目录，关闭游戏并等待工坊就绪后继续。')),
      !count && h('p', null, t('Nhấn + Xếp hàng trên mod hỗ trợ tải trực tiếp.', 'Use + Queue on direct downloads.', '在支持直下的模组上点击 + 加入队列。')),
      active && activeRow(active),
      waiting.map(item => row(item, t('Đang chờ', 'Waiting', '等待中'),
        button(t('Hủy', 'Cancel', '取消'), () => queue.cancel(item.id)), item.id)),
      !!history.length && h('h4', null, t('Gần đây', 'Recent', '最近记录')),
      history.map((item, i) => row(item, new Date(item.at).toLocaleString() + ' · ' + messages[item.state] +
        (item.source === 'Nexus' && ['failed', 'external', 'changed'].includes(item.state) ?
          t(' · Kiểm tra khóa Nexus', ' · Check Nexus key', ' · 请检查 Nexus 密钥') : ''),
        ['failed', 'external', 'unknown', 'canceled'].includes(item.state) &&
          button(t('Xếp lại', 'Retry in queue', '重新排队'), () => queue.add(item),
            disabled || queue.has(item.id) || waiting.length >= 50), 'recent-' + i))
    );
  }
  return { Scope, Add };
}

export function downloadCenter(source) {
  const signature = 'async function installWorkshopMod(mod, autoEnable = useWorkshop.getState().autoEnable) {';
  const runtime = [spDownloadScope, spTransferSnapshot, spFormatBytes, spTransferPollNext, spDownloadQueue, spCreateDownloads].join('\n');
  let s = onceEol(source, signature, runtime + '\nconst spDownloads = spCreateDownloads();\n' +
    signature.replace('autoEnable) {', 'autoEnable, centerCurrent, expectedRoot = useStore.getState().status?.game?.dir) {'));
  // Center reports results itself; avoid opening browser tabs for unattended
  // fallbacks. Keep the existing action's busy lock, IPC and state refresh.
  const toast = 'const toastId = useStore.getState().showToast("loading", `Đang tải & cài mod «${label}»…`);';
  s = onceEol(s, toast, toast.replace('= useStore', '= centerCurrent ? null : useStore'));
  const call = 'const r = await window.silver.workshopInstall({ modId: id, autoEnable: !!autoEnable });';
  s = onceEol(s, call, `${call.replace('autoEnable: !!autoEnable });', 'autoEnable: !!autoEnable, expectedRoot });')}
    if (centerCurrent && (!centerCurrent() || !r?.ok || !r.value?.ok)) return r;`);
  const success = 'void refreshModConflicts();\n      if (v.queued && !v.installedInGame) {';
  s = onceEol(s, success, success.replace('if (v.queued', 'if (centerCurrent) return r;\n      if (v.queued'));
  const direct = '(isGb || isNx) && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {';
  s = onceEol(s, direct, `(isGb || isNx) && jsxRuntimeExports.jsx(spDownloads.Add, { mod, enable: autoEnable, busy: busy || !!rec?.identityConflict }),\n      ${direct}`);
  const workshop = 'jsxRuntimeExports.jsx(Workshop, { updates: focus === "updates", initialCharacter: workshopCharacter$12, initialMod: typeof focus === "number" ? focus : void 0 }, visit)';
  return onceEol(s, workshop, `jsxRuntimeExports.jsx(spDownloads.Scope, { disabled: disabled || running2, children: ${workshop} }, visit)`);
}
