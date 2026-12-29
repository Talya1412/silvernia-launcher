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
        ['done', 'deferred', 'failed', 'external', 'changed', 'unknown', 'warning', 'conflict'].includes(row.state)).slice(0, 20);
      // Never replay a possibly completed install after a crash.
      if (valid(saved.active)) {
        waiting = waiting.filter(row => row.id !== saved.active.id);
        history.unshift({ ...saved.active, at: Date.now(), state: 'unknown' });
        history.length = Math.min(history.length, 20);
      }
    }
  } catch { storageError = true; }
  let active = null, running = false, blocked = false, draining = false;
  let snapshot;
  function publish(save = false) {
    if (save && key) {
      try {
        io.write(key, JSON.stringify({ waiting, active, history }));
        storageError = false;
      } catch { storageError = true; }
    }
    snapshot = { waiting, history, active, running, blocked, storageError };
    listeners.forEach(fn => fn());
  }
  publish();
  const has = id => active?.id === id || waiting.some(row => row.id === id);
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
        history = [{ ...active, state, at: Date.now() }, ...history].slice(0, 20);
        active = null;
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
    }
  };
  function Scope({ children, disabled }) {
    const key = useStore(s => spDownloadScope(s.status));
    const lang = useStore(s => s.lang);
    if (!queues.has(key)) queues.set(key, spDownloadQueue(key, io));
    const queue = queues.get(key);
    const state = R.useSyncExternalStore(queue.subscribe, queue.read);
    R.useLayoutEffect(() => {
      const check = () => {
        if (!current(key) || useStore.getState().page !== 'mods' || useStore$1.getState().page !== 'mods')
          queue.pause();
      };
      const off = [useStore, useStore$1, useFusion].map(store => store.subscribe(check));
      return () => { off.forEach(fn => fn()); queue.pause(); };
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
    const button = (label, onClick, locked) => h('button', { type: 'button', onClick, disabled: locked }, label);
    const messages = {
      done: t('Đã cài', 'Installed', '已安装'),
      warning: t('Đã cài · Kiểm tra xung đột và trạng thái bật', 'Installed · Check conflicts and enablement', '已安装 · 请检查冲突及启用状态'),
      deferred: t('Chờ thoát game · Kiểm tra tab Mod', 'Pending game exit · Check Mods', '等待游戏退出 · 请查看模组页'),
      changed: t('Làm mới kho, kiểm tra nguồn và thêm lại', 'Refresh, check source and add again', '请刷新并核对来源后重新添加'),
      conflict: t('Xung đột định danh · Kiểm tra thư mục mod', 'Identity conflict · Check mod folders', '身份冲突 · 请检查模组目录'),
      unknown: t('Bị gián đoạn · Kiểm tra Mod trước khi thử lại', 'Interrupted · Check Mods before retrying', '已中断 · 重试前检查模组'),
      external: t('Cần tải thủ công · Xem trang mod', 'Manual download required · Open mod page', '需手动下载 · 请查看模组页'),
      failed: t('Lỗi · Kiểm tra mạng, dung lượng và quyền ghi', 'Failed · Check network, disk space and permissions', '失败 · 请检查网络、磁盘空间及写入权限')
    };
    const count = waiting.length + Number(!!active);
    function row(item, label, action, key) {
      return h('div', { className: 'sp-dc-row', key },
        h('div', null, h('strong', null, item.name), ' · ', item.source, item.version && ' · ' + item.version,
          item.enable && t(' · Tự bật', ' · Auto-enable', ' · 自动启用'),
          h('small', null, label)), action);
    }
    return h('details', { className: 'sp-dc' },
      h('summary', null, t('Trung tâm tải', 'Download center', '下载中心'), ' · ', count,
        ' · ', running ? t('Đang xử lý', 'Processing', '处理中') : count ? t('Tạm dừng', 'Paused', '已暂停') :
          t('Gần đây', 'Recent', '最近记录') + ' ' + history.length,
        storageError && t(' · Không thể lưu', ' · Storage unavailable', ' · 存储不可用')),
      h('div', { className: 'sp-dc-tools' },
        t('Tải và cài lần lượt. Tạm dừng sau tệp hiện tại, kể cả khi rời kho.',
          'Downloads and installs in order. Pauses after the current file, including when leaving Workshop.',
          '按顺序下载安装。暂停或离开工坊时会先完成当前文件。'),
        running ? button(t('Tạm dừng', 'Pause', '暂停'), queue.pause) :
          button(t('Bắt đầu / Tiếp tục', 'Start / Resume', '开始 / 继续'), queue.start, disabled || !waiting.length)),
      (blocked || disabled) && h('p', { role: 'status' }, t('Kiểm tra thư mục game, đóng game và đợi kho sẵn sàng rồi tiếp tục.',
        'Check game folder, close the game and wait for Workshop to be ready, then resume.',
        '请核对游戏目录，关闭游戏并等待工坊就绪后继续。')),
      !count && h('p', null, t('Nhấn + Xếp hàng trên mod hỗ trợ tải trực tiếp.', 'Use + Queue on direct downloads.', '在支持直下的模组上点击 + 加入队列。')),
      active && row(active, t('Đang tải và cài…', 'Downloading and installing…', '正在下载安装…'), null, 'active'),
      waiting.map(item => row(item, t('Đang chờ', 'Waiting', '等待中'),
        button(t('Hủy', 'Cancel', '取消'), () => queue.cancel(item.id)), item.id)),
      !!history.length && h('h4', null, t('Gần đây', 'Recent', '最近记录')),
      history.map((item, i) => row(item, new Date(item.at).toLocaleString() + ' · ' + messages[item.state] +
        (item.source === 'Nexus' && ['failed', 'external', 'changed'].includes(item.state) ?
          t(' · Kiểm tra khóa Nexus', ' · Check Nexus key', ' · 请检查 Nexus 密钥') : ''),
        ['failed', 'external', 'unknown'].includes(item.state) &&
          button(t('Xếp lại', 'Retry in queue', '重新排队'), () => queue.add(item),
            disabled || queue.has(item.id) || waiting.length >= 50), 'recent-' + i))
    );
  }
  return { Scope, Add };
}

export function downloadCenter(source) {
  const signature = 'async function installWorkshopMod(mod, autoEnable = useWorkshop.getState().autoEnable) {';
  const runtime = [spDownloadScope, spDownloadQueue, spCreateDownloads].join('\n');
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
