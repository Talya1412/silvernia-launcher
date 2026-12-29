import { onceEol } from './anchors.mjs';

// Stringified into the packed renderer after modTools().
function LoaderHealth$ember({ disabled, running, ask }) {
  const R = reactExports;
  const j = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const t = (vi, en, zh) => lang === 'vi' ? vi : lang === 'zh' ? zh : en;
  const [data, setData] = R.useState(null);
  const [busy, setBusy] = R.useState(false);
  const generation = R.useRef(0);
  const title = t('Kiểm tra bộ nạp mod', 'Mod loader health', '模组加载器检查');
  const fix = t('Sao lưu và sửa', 'Back up and repair', '备份并修复');
  const hints = {
    absent: t('Chưa cài. Bật bộ nạp trong cài đặt mod.', 'Not installed. Enable the loader in mod settings.', '尚未安装，请在模组设置中启用加载器。'),
    game: t('Chọn lại thư mục game.', 'Select the game folder again.', '请重新选择游戏目录。'),
    marker: t('Kiểm tra dấu cài đặt. Không thể xác nhận chủ sở hữu.', 'Check installation markers. Ownership is unclear.', '无法确认来源，请检查安装标记。'),
    missing: t('Thiếu tệp. Khôi phục từ bản đi kèm.', 'Missing file. Restore from the bundle.', '文件缺失，请从内置资源恢复。'),
    old: t('Bản cũ đã xác minh. Có thể cập nhật.', 'Known older file. Update available.', '已识别旧文件，可更新。'),
    damaged: t('Tệp do launcher cài nhưng đã hỏng. Có thể khôi phục sau sao lưu.', 'Launcher-owned file is damaged. It can be restored after backup.', '启动器安装的文件已损坏，可在备份后恢复。'),
    'wrong-folder': t('Sai thư mục game hoặc thư mục mod. Chọn lại đúng thư mục Silver Palace.', 'Wrong game or mod folder. Select the correct Silver Palace folder.', '游戏或模组目录错误，请重新选择正确的 Silver Palace 目录。'),
    starting: t('Game đang khởi động. Chờ bộ nạp hoàn tất rồi kiểm tra lại.', 'The game is still starting. Wait for the loader to finish, then refresh.', '游戏仍在启动，请等待加载器完成后刷新。'),
    'missing-engine': t('Thiếu hoặc chưa nạp được engine nạp nóng. Thoát game rồi sửa.', 'The hot-reload engine is missing or did not load. Exit the game before repair.', '热重载引擎缺失或未加载，请先退出游戏再修复。'),
    'stale-log': t('Nhật ký bộ nạp cũ hoặc không khớp phiên hiện tại. Kiểm tra lại sau khi game khởi động xong.', 'The loader log is stale or does not match this session. Refresh after startup finishes.', '加载器日志已过期或与当前会话不符，请在启动完成后刷新。'),
    foreign: t('Tệp lạ hoặc đã sửa. Kiểm tra bản cài ngoài.', 'Unknown or modified. Review external installations.', '未知或修改过的文件，请检查外部安装。'),
    payload: t('Kiểm tra hoặc cài lại launcher.', 'Verify or reinstall the launcher payload.', '请验证或重装启动器资源。'),
    hot: t('Kiểm tra HotReload trong cài đặt mod.', 'Review HotReload in mod settings.', '请在模组设置中检查热重载。'),
    auto: t('Kiểm tra AutoReload và UE4SS.', 'Check AutoReload and UE4SS.', '请检查 AutoReload 和 UE4SS。'),
    running: t('Thoát game rồi kiểm tra lại.', 'Exit the game and refresh.', '请退出游戏后刷新。'),
    stale: t('Trạng thái đã đổi. Kiểm tra lại.', 'State changed or preview expired. Refresh first.', '状态已变或已超时，请先刷新。'),
    unsafe: t('Kiểm tra liên kết và đường dẫn.', 'Check for links, junctions or invalid paths.', '请检查符号链接、目录联接或无效路径。'),
    backup: t('Sao lưu thất bại. Kiểm tra dung lượng và quyền ghi.', 'Backup failed. Check free space and write access.', '备份失败，请检查空间和写入权限。'),
    pending: t('Khởi động lại launcher để phục hồi giao dịch.', 'Restart the launcher for transaction recovery.', '请重启启动器以恢复事务。'),
    io: t('Kiểm tra quyền truy cập và tệp bị khóa.', 'Check permissions and file locks, then refresh.', '请检查权限和文件占用后刷新。'),
    ipc: t('Không nhận được kết quả. Thử lại.', 'No report received. Retry the check.', '未收到结果，请重试。'),
  };
  const closed = disabled || running || busy || !data?.repairable;
  async function check(repair) {
    if (repair && closed) return;
    const request = ++generation.current;
    setBusy(true);
    try {
      if (repair && await ask({
        tone: 'warn', title: fix, confirm: fix, cancel: t('Hủy', 'Cancel', '取消'),
        body: t('Sao lưu rồi chỉ sửa tệp thiếu, bản cũ đã xác minh hoặc tệp hỏng do launcher cài:', 'Back up, then restore only missing, verified old, or launcher-owned damaged files:', '先备份，再仅恢复缺失、确认过的旧文件或启动器安装的损坏文件：') + '\n' + data.root,
      }) !== 'confirm') return;
      if (request !== generation.current) return;
      const result = await window.__TAURI__.core.invoke('ipc', {
        channel: repair ? 'silver:loader-repair' : 'silver:loader-health', args: [],
      });
      const report = result?.value ?? result;
      if (!Array.isArray(report?.issues)) throw Error('loader report');
      if (request === generation.current) setData(report);
    } catch {
      if (request === generation.current) setData({ issues: [{ cause: 'ipc' }] });
    } finally {
      if (request === generation.current) setBusy(false);
    }
  }
  R.useEffect(() => {
    void check(false);
    return () => { ++generation.current; };
  }, [running, disabled]);
  const pathStyle = { overflowWrap: 'anywhere', userSelect: 'text' };
  return j.jsxs(Panel$1, {
    title, en: 'LOADER',
    aside: j.jsx(Btn$1, { size: 'sm', disabled: busy, onClick: () => check(false), children: t('Kiểm tra lại', 'Refresh', '刷新') }),
    children: [
      j.jsxs('div', { 'aria-live': 'polite', style: pathStyle, children: [
        busy ? '…' : data?.mode,
        data?.healthy && ' · ' + (data.repaired ? t('Đã sửa', 'Repaired', '已修复') : t('Bình thường', 'Healthy', '正常')),
        (running || data?.running) && j.jsx('p', { children: hints.running }),
        data?.issues.map(({ cause, path }, i) => j.jsxs('p', { children: [hints[cause] || hints.io, ' ', path] }, i)),
        data?.backup && j.jsxs('p', { children: [t('Bản sao lưu', 'Backup', '备份'), ': ', data.backup] }),
      ] }),
      j.jsx(Btn$1, { size: 'sm', variant: 'gold', disabled: closed, onClick: () => check(true), children: fix }),
    ],
  });
}

export function loaderHealth(source) {
  const component = 'function SpModTools$ember(';
  const panel = '    // ---------------- SPF panel ----------------';
  const out = onceEol(source, component, LoaderHealth$ember.toString() + '\n' + component);
  return onceEol(out, panel, `    jx.jsx(LoaderHealth$ember, { ask, running, disabled: disabled || inRound || queued || corrupt || spfBusy || bisectBusy }, root),
${panel}`);
}
