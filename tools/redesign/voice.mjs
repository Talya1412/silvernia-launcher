import { onceEol } from './anchors.mjs';

// Inserted into the renderer bundle alongside ViPreferences$ember.
function VoicePanel$ember({ locked, gameDir }) {
  const h = reactExports.createElement;
  const lang = useStore(s => s.lang);
  const t = (vi, en, zh) => lang === 'vi' ? vi : lang === 'zh' ? zh : en;
  const [data, setData] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState('');
  const [error, setError] = reactExports.useState('');
  const [restored, setRestored] = reactExports.useState(false);
  const local = data?.local;
  const remote = data?.remote;
  const title = t('Lồng tiếng Việt', 'Vietnamese voice pack', '越南语配音包');
  const labels = {
    check: t('Kiểm tra', 'Check for updates', '检查更新'),
    install: local ? t('Cập nhật', 'Update', '更新') : t('Cài đặt', 'Install', '安装'),
    restore: t('Khôi phục', 'Restore backup', '恢复备份')
  };
  const progress = {
    check: t('Đang kiểm tra SHA-256…', 'Checking SHA-256…', '正在校验 SHA-256…'),
    install: t('Đang tải, xác minh và cài đặt…', 'Downloading, verifying and installing…', '正在下载、校验并安装…'),
    restore: t('Đang xác minh và khôi phục…', 'Verifying and restoring…', '正在校验并恢复…')
  };
  const status = {
    current: t('Đã xác minh · Mới nhất', 'Verified · Up to date', '已验证 · 最新'),
    stale: t('Khác bản mới nhất', 'Differs from latest', '与最新版不符'),
    missing: t('Chưa cài', 'Not installed', '未安装'),
    unknown: t('Chưa đối chiếu', 'Not compared', '尚未比对')
  };
  const size = bytes => (bytes / 1048576).toFixed(1) + ' MiB';
  const run = async action => {
    if (busy || !gameDir || (locked && action !== 'check')) return;
    if (action !== 'check') {
      const body = action === 'restore'
        ? t('Thay gói hiện tại bằng bản sao lưu? Gói hiện tại sẽ không được giữ lại.',
            'Replace the installed pack with the backup? The current pack will not be kept.',
            '用备份替换当前配音包？当前版本将不会保留。')
        : t('Tải và cài bản mới nhất? Gói hiện tại (nếu có) sẽ thay thế bản sao lưu cũ.',
            'Download and install the latest release? Any installed pack will replace the previous backup.',
            '下载并安装最新版？已安装的配音包将覆盖旧备份。') + ' (' + size(remote.size_bytes) + ')';
      const answer = await useStore.getState().ask({
        tone: 'warn', title, body, confirm: labels[action], cancel: t('Hủy', 'Cancel', '取消')
      });
      if (answer !== 'confirm' || useStore.getState().status?.game?.dir !== gameDir) return;
    }
    setBusy(action);
    setError('');
    setRestored(false);
    setData(null);
    try {
      const result = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:voice', args: [{ action }] });
      if (result?.ok !== true) setError(result?.error || 'io');
      else {
        setData(result);
        setRestored(action === 'restore');
      }
    } catch {
      setError('io');
    } finally {
      setBusy('');
    }
  };
  const failure = {
    running: t('Hãy đóng game trước.', 'Close the game first.', '请先关闭游戏。'),
    locked: t('Thư mục game đang bận.', 'Game folder is busy.', '游戏目录正忙。'),
    unsafe: t('Đường dẫn không an toàn.', 'Unsafe game path.', '游戏路径不安全。'),
    integrity: t('Sai kích thước hoặc SHA-256.', 'Size or SHA-256 mismatch.', '大小或 SHA-256 不符。'),
    network: t('Không tải được dữ liệu.', 'Download failed.', '下载失败。'),
    manifest: t('Thông tin gói không hợp lệ.', 'Invalid release information.', '版本信息无效。'),
    changed: t('Gói đã thay đổi. Hãy kiểm tra lại.', 'Pack changed. Check again.', '配音包已变更，请重新检查。')
  };
  const button = action => h(Btn$1, {
    size: 'sm', variant: action === 'install' ? 'gold' : 'ghost',
    disabled: !!busy || !gameDir || (locked && action !== 'check'),
    onClick: () => void run(action)
  }, labels[action]);
  return h('section', { className: 'vi-prefs-ember voice-ember', 'aria-busy': !!busy },
    h('div', { className: 'vi-prefs-head' }, h('b', null, title),
      data && h('span', { className: 'tag', role: 'status' }, status[data.status])),
    !gameDir && h('p', { className: 'vi-prefs-note' }, t('Hãy chọn thư mục game.', 'Select a game folder.', '请选择游戏目录。')),
    busy && h('div', { role: 'status' }, progress[busy], h('progress', { 'aria-label': progress[busy] })),
    error && h('p', { className: 'vi-prefs-err', role: 'alert' },
      failure[error] || t('Không thể xử lý gói. Hãy kiểm tra lại.', 'Voice operation failed. Check again.', '操作失败，请重新检查。')),
    restored && h('p', { className: 'vi-prefs-ok', role: 'status' },
      t('Đã khôi phục. Kiểm tra để so sánh.', 'Restored. Check to compare versions.', '已恢复，请检查更新以比对版本。')),
    local && h('div', null, t('Đã cài', 'Installed', '已安装'), ' · ', size(local.size_bytes),
      h('code', null, 'SHA-256 ' + local.sha256)),
    remote && h('div', null, t('Mới nhất', 'Latest', '最新版'), ' · ', remote.version, ' · ',
      size(remote.size_bytes), ' · ', t('Game', 'Game', '游戏'), ' ', remote.game_version,
      h('code', null, 'SHA-256 ' + remote.sha256),
      remote.notes && h('p', { className: 'vi-prefs-note', lang: 'vi' }, remote.notes)),
    data && !remote && !restored && h('p', { className: 'vi-prefs-err', role: 'alert' },
      t('Không xác minh được bản mới nhất.', 'Could not verify latest release.', '无法验证最新版本。')),
    h('div', { className: 'vi-prefs-actions' }, button('check'),
      remote && data.status !== 'current' && button('install'), data?.backup && button('restore')));
}

export function voicePanel(source) {
  const declaration = 'function ViPreferences$ember({ viRemote, locked }) {';
  const row = 'jsxRuntimeExports.jsx(ViPreferences$ember, { viRemote, locked: locked || viCfgBusy }),';
  const out = onceEol(source, declaration, `${VoicePanel$ember}\n\n${declaration}`);
  return onceEol(out, row, `${row}
              jsxRuntimeExports.jsx(VoicePanel$ember, { locked: locked || viCfgBusy, gameDir: status.game?.dir }, status.game?.dir),`);
}
