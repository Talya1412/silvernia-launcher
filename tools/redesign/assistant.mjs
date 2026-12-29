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
  const downloadLiteLabel = t('获取精简版', 'Tải bản Lite', 'Get Lite');
  const download = t('获取完整版', 'Tải bản Full', 'Get Full');
  const open = t('打开独立版', 'Mở ứng dụng', 'Open standalone');
  const updateScriptsLabel = t('下载后台脚本', 'Tải kịch bản nền', 'Download scripts');
  const restricted = t('仅限普通权限的 Windows。', 'Chỉ dùng trên Windows không chạy quyền quản trị.', 'Requires Windows without administrator privileges.');
  const labels = {
    missing: t('未安装', 'Chưa cài', 'Not installed'),
    present: t('已检测到', 'Đã phát hiện', 'Detected'),
    ready: t('已检测到', 'Đã phát hiện', 'Detected'),
    verify: t('文件校验通过', 'Đã xác minh tệp', 'Files verified'),
    configure: t('已请求打开独立版', 'Đã yêu cầu mở ứng dụng', 'Standalone launch requested'),
    downloadFull: t('已获取并校验', 'Đã nhận và xác minh', 'Package verified'),
    outdated: t('版本过旧', 'Phiên bản cũ', 'Outdated'),
    unmanaged: t('非托管安装', 'Không được quản lý', 'Unmanaged'),
    changed: t('已修改', 'Đã thay đổi', 'Changed'),
    unsupported: t('API 不兼容', 'API không tương thích', 'Unsupported API'),
    old: t('脚本过旧', 'Kịch bản cũ', 'Scripts outdated'),
    new: t('脚本需要新版工具箱', 'Kịch bản cần bản toolbox mới', 'Scripts need a newer toolbox'),
    downloadLite: t('已获取并校验精简版', 'Đã nhận và xác minh bản Lite', 'Lite package verified'),
    updateScripts: t('后台脚本已更新并校验', 'Đã cập nhật và xác minh kịch bản nền', 'Background scripts updated and verified'),
    admin: restricted,
    network: t('官方下载失败', 'Không tải được từ máy chủ chính thức', 'Official download failed'),
    launch: t('无法启动，未请求提权。', 'Không mở được; không yêu cầu nâng quyền.', 'Cannot launch. No elevation requested.'),
    busy: t('正在处理，请稍后重试', 'Đang bận, hãy thử lại', 'Busy, try again shortly'),
    locked: t('另一个操作正在进行。', 'Một thao tác khác đang chạy.', 'Another operation is in progress.'),
    conflict: t('已保留现有安装和用户修改。', 'Đã giữ cài đặt hiện có và thay đổi của người dùng.', 'Existing installation and user edits were preserved.'),
    integrity: t('签名校验失败。', 'Xác minh chữ ký thất bại.', 'Signature verification failed.'),
    io: t('操作失败。请检查磁盘空间和文件。', 'Thao tác thất bại. Kiểm tra dung lượng và tệp.', 'Operation failed. Check free space and files.')
  };
  async function perform(action) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setNotice('');
    try {
      const prompts = {
        configure: { body: warning, confirm: open },
        downloadFull: { body: t('下载并验证完整版，不启动。', 'Tải và xác minh bản Full (211,5 MB), không khởi chạy.', 'Download and verify Full (211.5 MB) without launching.'), confirm: download },
        downloadLite: {
          body: t(
            '下载 SHA-256 固定的精简版并仅在可保留用户修改的情况下安装；不启动，也不执行自动 Windows 配置。',
            'Tải bản Lite có SHA-256 cố định và chỉ cài khi có thể giữ thay đổi của người dùng; không khởi động và không tự động cấu hình Windows.',
            'Download a SHA-256 pinned Lite package and install only when user edits can be preserved. It does not launch or perform automatic Windows configuration.'
          ),
          confirm: downloadLiteLabel
        },
        updateScripts: {
          body: t(
            '下载约 0.1 MB 的已签名后台脚本，校验 API 后安装；不会覆盖助手设置或用户修改。',
            'Tải kịch bản nền đã ký khoảng 0,1 MB, xác minh API rồi cài; không ghi đè cài đặt trợ lý hoặc thay đổi của người dùng.',
            'Download signed background scripts (about 0.1 MB), verify their API, and install without overwriting assistant settings or user edits.'
          ),
          confirm: updateScriptsLabel
        }
      };
      const prompt = prompts[action];
      if (prompt && await ask({ tone: 'warn', title, body: prompt.body, confirm: prompt.confirm, cancel: t('取消', 'Hủy', 'Cancel') }) !== 'confirm') return;
      const reply = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:assistant', args: [{ action }] });
      const next = reply?.value ?? reply;
      if (!next?.ok) { setNotice(next?.code || next?.error?.code || 'io'); return; }
      setState(next);
      if (action !== 'status') setNotice(action);
    } catch { setNotice('io'); }
    finally { lock.current = false; setBusy(false); }
  }
  reactExports.useEffect(() => { void perform('status'); }, []);
  const button = (action, children) => jsx(Btn$1, {
    size: 'sm', variant: 'ghost',
    onClick: () => void perform(action), disabled: busy || (action !== 'status' && disabled), children
  });
  const installed = state?.install === 'present' || state?.install === 'ready';
  const lite = installed && state?.edition === 'lite';
  const pack = state?.scripts;
  const scriptState = pack?.state;
  const canUpdateScripts = installed && ['missing', 'old', 'ready'].includes(scriptState);
  const controlsKey = [
    state?.install || 'unchecked',
    state?.edition || '-',
    state?.version || '-',
    scriptState || '-',
    pack?.version || '-',
    pack?.api || '-'
  ].join(':');
  const rows = state?.history || [];
  return jsx(Panel$1, { title, en: 'ok-sp · 0.0.35', aside: button('status', t('刷新', 'Làm mới', 'Refresh')),
    children: jsxs('section', { className: 'silver-assistant', 'aria-busy': busy, children: [
      state && jsxs('div', { className: 'silver-assistant-status', children: [
        jsx('strong', { children: labels[state.install] || state.install }),
        state.edition && jsx('span', { children: (state.edition === 'full' ? 'Full' : 'Lite') + (state.version ? ' · v' + state.version : '') }),
        pack && jsx('span', { children: t('后台脚本', 'Kịch bản nền', 'Background scripts') + (pack.version ? ` v${pack.version} · API ${pack.api}` : '') + ' · ' + (labels[scriptState] || scriptState) })
      ] }),
      jsx('p', { children: t(
        '子会话可用性只以上游助手声明为准。首次使用前，请自行在上游 Full 客户端完成设置；本面板不会自动执行 Windows 配置、启动客户端或游戏。',
        'Khả dụng phiên con chỉ do trợ lý thượng nguồn khai báo. Trước lần dùng đầu tiên, hãy tự hoàn tất thiết lập trong client Full thượng nguồn; bảng này không tự động cấu hình Windows, mở client hoặc game.',
        'Child-session availability is only what the upstream assistant declares. Before first use, complete setup yourself in the upstream Full client; this panel never performs automatic Windows configuration or starts the client or game.'
      ) }),
      jsx('p', { className: 'silver-assistant-risk', children: warning }),
      typeof SilverTaskControls$ember === 'function' && jsx(SilverTaskControls$ember, { key: controlsKey, disabled: busy }),
      state?.restricted ? jsx('p', { children: restricted }) : state && jsxs('div', { className: 'button-row', children: [
        (state.install === 'missing' || (lite && !state.reference)) && button('downloadLite', downloadLiteLabel),
        (state.install === 'missing' || (installed && !lite && !state.reference)) && button('downloadFull', download),
        installed && state.reference && button('verify', t('验证', 'Xác minh', 'Verify')),
        installed && state.edition === 'full' && state.reference && button('configure', open),
        canUpdateScripts && button('updateScripts', updateScriptsLabel + ' · 0.1 MB')
      ] }),
      jsx('div', { role: 'status', children: busy ? t('正在处理…', 'Đang xử lý…', 'Working…') : notice ? labels[notice] || labels.io : '' }),
      state && jsxs('details', { children: [
        jsx('summary', { children: t('工具箱记录', 'Lịch sử Toolbox', 'Toolbox history') + ` (${rows.length})` }),
        rows.map((row, i) => jsx('div', { children: `${row.finishedAt ? new Date(row.finishedAt).toLocaleString() + ' · ' : ''}${row.task || ''} · ${row.reason || ''}` }, i))
      ] })
    ] })
  });
}
