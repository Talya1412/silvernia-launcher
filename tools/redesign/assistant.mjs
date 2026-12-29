import { onceEol } from './anchors.mjs';

// Insert after modTools(). No bridge aliases, background polls, or task commands.
export function assistantPanel(source) {
  const declaration = 'function SpModTools$ember(';
  const position = '    // ---------------- SPF panel ----------------';
  const out = onceEol(source, declaration, `${SilverAssistant.toString()}\n${declaration}`);
  return onceEol(out, position, `    jx.jsx(SilverAssistant, { disabled }),\n${position}`);
}

function SilverAssistant({ disabled }) {
  const { jsx, jsxs } = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const ask = useStore(s => s.ask);
  const t = (zh, vi, en) => lang === 'zh' ? zh : lang === 'vi' ? vi : en;
  const [state, setState] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState(false);
  const [notice, setNotice] = reactExports.useState('');
  const lock = reactExports.useRef(false);
  const title = t('任务助手', 'Trợ lý nhiệm vụ', 'Task Assistant');
  const warning = t(
    '第三方自动化可能误操作或导致封号。请遵守游戏规则。建议简体中文、1080p（16:9）、默认按键。工具箱后台任务长按 F10 停止；独立版请先确认停止键。',
    'Tự động hóa bên thứ ba có thể thao tác sai hoặc gây khóa tài khoản. Tuân thủ quy định game. Khuyến nghị tiếng Trung giản thể, 1080p (16:9), phím mặc định. Giữ F10 để dừng tác vụ nền Toolbox; kiểm tra phím dừng riêng trong ok-sp.',
    'Third-party automation can misclick or risk an account ban. Follow game rules. Use Simplified Chinese, 1080p (16:9) and default keys. Hold F10 to stop Toolbox background tasks; check the standalone stop key separately.'
  );
  const download = t('获取完整版', 'Tải bản Full', 'Get Full');
  const open = t('打开独立版', 'Mở ứng dụng', 'Open standalone');
  const restricted = t('仅限普通权限的 Windows。', 'Chỉ dùng trên Windows không chạy quyền quản trị.', 'Requires Windows without administrator privileges.');
  const labels = {
    missing: t('未安装', 'Chưa cài', 'Not installed'),
    present: t('已检测到', 'Đã phát hiện', 'Detected'),
    outdated: t('版本过旧', 'Phiên bản cũ', 'Outdated'),
    unmanaged: t('非托管安装', 'Không được quản lý', 'Unmanaged'),
    changed: t('文件缺失或校验失败。请备份并检查安装目录和 ZIP。', 'Thiếu tệp hoặc sai mã kiểm tra. Hãy sao lưu và kiểm tra thư mục cùng ZIP.', 'Missing or unverified files. Back up and inspect the folder and ZIP.'),
    compatible: t('签名有效，兼容', 'Chữ ký hợp lệ, tương thích', 'Signed, compatible'),
    unsupported: t('API 不兼容', 'API không tương thích', 'Unsupported API'),
    verify: t('文件校验通过', 'Đã xác minh tệp', 'Files verified'),
    configure: t('已请求打开独立版', 'Đã yêu cầu mở ứng dụng', 'Standalone launch requested'),
    downloadFull: t('已获取并校验', 'Đã nhận và xác minh', 'Package verified'),
    admin: restricted,
    network: t('官方下载失败', 'Không tải được từ máy chủ chính thức', 'Official download failed'),
    launch: t('无法启动，未请求提权。', 'Không mở được; không yêu cầu nâng quyền.', 'Cannot launch. No elevation requested.'),
    busy: t('正在处理，请稍后重试', 'Đang bận, hãy thử lại', 'Busy, try again shortly'),
    io: t('操作失败。请检查磁盘空间和文件。', 'Thao tác thất bại. Kiểm tra dung lượng và tệp.', 'Operation failed. Check free space and files.')
  };
  async function perform(action) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setNotice('');
    try {
      if (action === 'downloadFull' || action === 'configure') {
        const acquire = action === 'downloadFull';
        const body = acquire ? t(
          '从 dl.modulus.top 下载并保留 211.5 MB 的 SHA-256 固定包。仅在空目录安装；不启动。',
          'Tải và giữ gói 211,5 MB từ dl.modulus.top, kiểm tra SHA-256 cố định. Chỉ cài khi chưa có thư mục; không chạy.',
          'Download and retain a SHA-256 pinned ZIP (211.5 MB) from dl.modulus.top. Only install if the folder is absent. No launch.'
        ) : warning;
        if (await ask({ tone: 'warn', title, body, confirm: acquire ? download : open, cancel: t('取消', 'Hủy', 'Cancel') }) !== 'confirm') return;
      }
      const reply = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:assistant', args: [{ action }] });
      const next = reply?.value ?? reply;
      if (!next?.ok) { setNotice(next?.error?.code || 'io'); return; }
      setState(next);
      if (action !== 'status') setNotice(action);
    } catch { setNotice('io'); }
    finally { lock.current = false; setBusy(false); }
  }
  reactExports.useEffect(() => { void perform('status'); }, []);
  const button = (action, children) => jsx(Btn$1, {
    size: 'sm', variant: action === 'configure' ? 'gold' : 'ghost',
    onClick: () => void perform(action), disabled: busy || (action !== 'status' && disabled), children
  });
  const full = state?.edition === 'full' && state.install === 'present';
  const pack = state?.scripts;
  const rows = state?.history || [];
  return jsx(Panel$1, { title, en: 'ok-sp · 0.0.35', aside: button('status', t('刷新', 'Làm mới', 'Refresh')),
    children: jsxs('section', { className: 'silver-assistant', 'aria-busy': busy, children: [
      state && jsxs('div', { className: 'silver-assistant-status', children: [
        jsx('strong', { children: labels[state.install] }),
        state.edition && jsx('span', { children: (state.edition === 'full' ? 'Full' : 'Lite') + ' · v' + state.version }),
        pack && jsx('span', { children: t('后台脚本', 'Kịch bản nền', 'Background scripts') + (pack.version ? ` v${pack.version} · API ${pack.api}` : '') + ' · ' + labels[pack.state] })
      ] }),
      jsx('p', { children: t(
        '仅 Full 0.0.35 可校验后打开。Lite 及 API 1 脚本仅检测。任务、停止及设置由独立版管理；此处不运行脚本或修改游戏。',
        'Chỉ mở Full 0.0.35 sau khi xác minh. Lite và kịch bản API 1 chỉ để kiểm tra. Quản lý tác vụ, dừng và cài đặt trong ứng dụng riêng; tại đây không chạy kịch bản hay sửa game.',
        'Only Full 0.0.35 opens after verification. Lite and API 1 scripts are detection-only. Manage tasks, stop and settings in the client. This panel runs no scripts and makes no game changes.'
      ) }),
      jsx('p', { className: 'silver-assistant-risk', children: warning }),
      state?.restricted ? jsx('p', { children: restricted }) : state && jsxs('div', { className: 'button-row', children: [
        (state.install === 'missing' || (full && !state.reference)) && button('downloadFull', (state.reference ? t('从 ZIP 安装', 'Cài từ ZIP', 'Install from ZIP') : download) + ' · 211.5 MB'),
        full && state.reference && button('verify', t('校验文件', 'Xác minh tệp', 'Verify files')),
        full && state.reference && button('configure', open)
      ] }),
      jsx('div', { role: 'status', children: busy ? t('正在处理…', 'Đang xử lý…', 'Working…') : notice ? labels[notice] || labels.io : '' }),
      state && jsxs('details', { children: [
        jsx('summary', { children: t('目录与工具箱记录', 'Thư mục và lịch sử Toolbox', 'Directory and Toolbox history') + ` (${rows.length})` }),
        jsx('code', { children: state.directory }),
        rows.map((row, i) => jsx('div', { children: `${new Date(row.finishedAt).toLocaleString()} · ${row.task} · ${row.reason}` }, i))
      ] })
    ] })
  });
}
