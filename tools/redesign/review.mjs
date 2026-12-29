import { onceEol } from './anchors.mjs';

// Serialized verbatim into the renderer. Never pass paths to a shell API.
function SpReview$ember({ root, disabled, running, change }) {
  const R = reactExports, h = R.createElement;
  const lang = useStore(s => s.lang);
  const t = (vi, en, zh) => lang === 'vi' ? vi : lang === 'zh' ? zh : en;
  const [rows, setRows] = R.useState(null);
  const [busy, setBusy] = R.useState(false);
  const [error, setError] = R.useState(false);
  const [backup, setBackup] = R.useState('');
  const sequence = R.useRef(0);
  const current = () => root && root === useStore.getState().status?.game?.dir;
  const title = t('Mod cần kiểm tra', 'Mods to review', '需要检查的 Mod');
  const accept = t('Chấp nhận', 'Accept', '接受');
  const sync = t('Đồng bộ lại', 'Resync', '重新同步');
  const label = issue => [issue.folder, issue.name].filter(Boolean).join(' / ');
  async function request(action, issue) {
    if (!current()) return;
    const id = ++sequence.current;
    setBusy(true);
    setError(false);
    try {
      if (action === 'accept' || action === 'resync') {
        const repair = action === 'resync';
        const answer = await useStore.getState().ask({
          title: label(issue), tone: 'warn', confirm: repair ? sync : accept,
          cancel: t('Hủy', 'Cancel', '取消'),
          body: repair ? t('Sao lưu rồi bổ sung tệp thiếu. Không ghi đè: ',
            'Back up deployed files and add the missing file without overwriting: ',
            '备份游戏中的文件并补齐缺失文件，不覆盖已有文件：') + issue.missing.join(', ')
            : t('Chỉ ghi nhận cảnh báo này. Không sửa tệp hoặc bật mod.',
              'Acknowledge this warning only. No files or toggle states change.',
              '仅确认此提示，不改变文件或开关状态。')
        });
        if (answer !== 'confirm' || !current() || sequence.current !== id) return;
      }
      const payload = issue ? { action, token: issue.token, confirmed: action === 'resync' } : { action };
      const result = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:mod-review', args: [payload] });
      if (!current() || sequence.current !== id) return;
      if (!result?.ok || !Array.isArray(result.issues)) throw Error();
      setRows(result.issues);
      if (result.backup) setBackup(result.backup);
      if (action === 'resync') await change({ action: 'list' });
    } catch {
      if (sequence.current === id) setError(true);
    } finally {
      if (sequence.current === id) setBusy(false);
    }
  }
  R.useEffect(() => {
    void request('list');
    return () => { ++sequence.current; };
  }, [root]);
  const explain = {
    orphan: t('Thiếu PAK gốc', 'No library PAK', '原件缺少 PAK'),
    conflict: t('Tên tệp xung đột', 'Conflicting file names', '文件名冲突'),
    incomplete: t('Bộ tệp chưa đủ', 'Incomplete library set', '原件不完整'),
    missing: t('Đang bật nhưng thiếu bản trong game', 'Enabled copy missing', '缺少已启用的副本'),
    mismatch: t('Bản trong game khác bản gốc', 'Deployed files differ', '游戏副本与原件不同'),
    unmanaged: t('Không tìm thấy bản gốc', 'No matching library entry', '找不到对应原件')
  };
  const button = (text, onClick, block = false) =>
    h(Btn$1, { size: 'sm', disabled: !root || disabled || busy || block, onClick }, text);
  const row = issue => {
    const group = ['orphan', 'conflict'].includes(issue.kind);
    const deployed = ['missing', 'mismatch', 'unmanaged'].includes(issue.kind);
    const state = issue.choice === 'accept' ? t('Đã chấp nhận', 'Accepted', '已接受')
      : issue.choice ? t('Đã bỏ qua', 'Ignored', '已忽略') : '';
    return h('div', { key: issue.token, className: 'sp-review-item' },
      h('div', null, h('strong', null, [state, label(issue)].filter(Boolean).join(' · ')),
        h('p', null, explain[issue.kind], issue.missing?.length ? ' · ' + t('Thiếu: ', 'Missing: ', '缺少：') + issue.missing.join(', ') : ''),
        h('small', null, issue.files.join(', '))),
      h('div', { className: 'sp-review-actions' },
        button(deployed ? t('Thư mục game', 'Game Mods folder', '游戏 Mod 目录')
          : group ? t('Mở nhóm', 'Open group', '打开分组') : t('Mở thư mục', 'Open folder', '打开目录'),
          () => current() && change(deployed ? { action: 'openGameMods' }
            : group ? { action: 'openGroup', folder: issue.folder } : { action: 'open', name: issue.name })),
        issue.canResync && button(sync, () => request('resync', issue), running),
        issue.choice !== 'accept' && button(accept, () => request('accept', issue)),
        issue.choice ? button(t('Khôi phục', 'Reset', '恢复提示'), () => request('reset', issue))
          : button(t('Bỏ qua', 'Ignore', '忽略'), () => request('ignore', issue))));
  };
  const pending = rows?.filter(r => !r.choice) ?? [];
  const handled = rows?.filter(r => r.choice) ?? [];
  return h(Panel$1, { className: 'sp-reviews', title,
    aside: button(t('Làm mới', 'Refresh', '刷新'), () => request('list')) },
    error && h('p', { role: 'alert' }, t('Không thể kiểm tra hoặc tệp đã đổi. Hãy làm mới.',
      'Review failed or files changed. Refresh and check the files.', '检查失败或文件已更改，请刷新。')),
    busy && h('p', { role: 'status' }, t('Đang kiểm tra…', 'Checking…', '检查中…')),
    backup && h('p', { role: 'status' }, t('Sao lưu: ', 'Backup: ', '备份：'), backup),
    !error && rows && !pending.length && h('p', null, t('Không có cảnh báo mới', 'No pending warnings', '没有待处理提示')),
    pending.map(row),
    !!handled.length && h('details', null,
      h('summary', null, t('Đã kiểm tra', 'Reviewed warnings', '已处理的提示'), ` (${handled.length})`),
      handled.map(row)));
}

export function reviewMods(source) {
  if (source.includes('function SpReview$ember(')) throw Error('Duplicate mod review transform');
  const fn = 'function SpModTools$ember(';
  const panel = '    // ---------------- SPF panel ----------------';
  const withComponent = onceEol(source, fn, `${SpReview$ember.toString()}\n${fn}`);
  return onceEol(withComponent, panel, `    jx.jsx(SpReview$ember, { root, disabled, running, change }, root),\n${panel}`);
}
