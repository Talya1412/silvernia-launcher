import { onceEol } from './anchors.mjs';

const declarationAnchor = 'function SilverAssistant({ disabled }) {';
const mountAnchor = "      typeof SilverTaskControls$ember === 'function' && jsx(SilverTaskControls$ember, { key: controlsKey, disabled: busy }),";
const mountInsertion = `${mountAnchor}\n      typeof SilverChildSession$ember === 'function' && jsx(SilverChildSession$ember, { disabled: busy }),`;

export const childSessionInsertion = Object.freeze({
  order: 'assistantPanel -> taskControls -> childSessionPanel',
  declarationAnchor,
  mountAnchor,
  mountInsertion
});

// Extends the taskControls transform output. The backend owns all state and paths;
// this panel sends only an action and a same-click consent token after ask() confirms.
export function childSessionPanel(source) {
  const out = onceEol(source, declarationAnchor, `${SilverChildSession$ember.toString()}\n${declarationAnchor}`);
  return onceEol(out, mountAnchor, mountInsertion);
}

function SilverChildSession$ember({ disabled }) {
  const { jsx, jsxs } = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const ask = useStore(s => s.ask);
  const t = (vi, en, zh) => lang === 'zh' ? zh : lang === 'en' ? en : vi;
  const [state, setState] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState('');
  const [error, setError] = reactExports.useState('');
  const lock = reactExports.useRef(false);
  const title = t('Phiên con', 'Child session', '子会话');
  const cancel = t('Hủy', 'Cancel', '取消');
  const refreshLabel = t('Làm mới', 'Refresh', '刷新');
  const startLabel = t('Bắt đầu', 'Start', '开始');
  const stopLabel = t('Dừng', 'Stop', '停止');
  const enableLabel = t('Bật một lần', 'Enable once', '启用一次');
  const prompts = {
    enableOnce: {
      confirm: enableLabel,
      body: t(
        'Windows có thể hiện một lời nhắc quản trị để bật Child Sessions. Chỉ tiếp tục nếu bạn mong đợi lời nhắc đó. Thao tác không cài runtime, không sửa dữ liệu game và không tự khởi động phiên.',
        'Windows may show one administrator prompt to enable Child Sessions. Continue only if you expect that prompt. This does not install a runtime, change game data, or start a session.',
        'Windows 可能会显示一次管理员提示以启用子会话。只有在预期该提示时才继续。此操作不会安装运行时、修改游戏数据或启动会话。'
      )
    },
    start: {
      confirm: startLabel,
      body: t(
        'Rủi ro: phiên con mở một phiên Windows riêng, chạy agent đã xác minh và có thể điều khiển game. Có thể thao tác sai, mất tiến trình, xung đột đăng nhập hoặc vi phạm quy định. Chỉ bắt đầu nếu bạn có thể giám sát và dừng lại.',
        'Risk: a child session opens a separate Windows session, runs the verified agent, and can control the game. Misclicks, lost progress, sign-in conflicts, or rule violations are possible. Start only if you can supervise and stop it.',
        '风险：子会话会打开独立的 Windows 会话，运行已验证的代理，并可能控制游戏。可能误操作、丢失进度、登录冲突或违反规则。仅在能监督并随时停止时开始。'
      )
    },
    stop: {
      confirm: stopLabel,
      body: t(
        'Rủi ro: dừng phiên con có thể đăng xuất phiên đó và đóng agent hoặc game đang chạy trong đó; tiến trình chưa lưu có thể mất. Phiên Windows hiện tại không bị đăng xuất. Chỉ tiếp tục nếu bạn chấp nhận điều này.',
        'Risk: stopping the child session may sign it out and close the agent or game inside it; unsaved progress there can be lost. Your current Windows session is not signed out. Continue only if you accept this.',
        '风险：停止子会话可能会注销该会话并关闭其中运行的代理或游戏；其中未保存的进度可能丢失。当前 Windows 会话不会被注销。仅在接受此风险后继续。'
      )
    }
  };
  async function perform(action, prompt) {
    if (lock.current) return;
    lock.current = true;
    setBusy(action);
    setError('');
    try {
      const request = { action };
      if (prompt) {
        const answer = await ask({ tone: 'warn', title, body: prompt.body, confirm: prompt.confirm, cancel });
        if (answer !== 'confirm') return;
        // The backend issues opaque consent tickets inside status responses,
        // bound to the exact verified state (feature switch, runtime, file
        // fingerprints) and short-lived. Only a fresh backend-issued ticket is
        // echoed back; a missing or stale ticket fails closed in the backend.
        if (action === 'enable' || action === 'start') {
          const ticket = state?.consent?.[action];
          if (!ticket || typeof ticket !== 'object') { setError('stale-consent'); return; }
          request.consent = ticket;
        }
        if (action === 'start') {
          const launcher = state?.paths?.launcher;
          const game = state?.paths?.game;
          if (typeof launcher !== 'string' || !launcher || typeof game !== 'string' || !game) { setError('stale-consent'); return; }
          request.launcher = launcher;
          request.game = game;
        }
      }
      const reply = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:childsession', args: [request] });
      const next = reply?.value ?? reply;
      if (!next?.ok) { setError(next?.code || next?.error?.code || 'unknown'); return; }
      setState(next);
    } catch { setError('unknown'); }
    finally { lock.current = false; setBusy(''); }
  }
  reactExports.useEffect(() => {
    let visible = true;
    const poll = () => {
      const hidden = typeof document === 'object' && document.hidden;
      if (visible && !hidden) void perform('status');
    };
    poll();
    const timer = setInterval(poll, 3000);
    return () => { visible = false; clearInterval(timer); };
  }, []);
  const boolValue = (...values) => {
    for (const value of values) {
      if (value === true) return true;
      if (value === false) return false;
    }
    return null;
  };
  const code = error || state?.code || state?.status || '';
  const enabled = boolValue(state?.enabled, state?.childSessionsEnabled, state?.feature?.enabled);
  const runtimeVerified = boolValue(state?.runtimeVerified, state?.verifiedRuntime, state?.runtime?.verified);
  let active = boolValue(state?.active, state?.running, state?.session?.active);
  if (active === null && code === 'running') active = true;
  const canEnable = state?.ok === true && state?.consent?.enable != null && enabled === false && active === false;
  const canStart = state?.ok === true && state?.consent?.start != null && enabled === true && runtimeVerified === true && active === false;
  const canStop = state?.ok === true && active === true;
  const yes = t('Có', 'Yes', '是');
  const no = t('Không', 'No', '否');
  const unknownText = t('Không rõ', 'Unknown', '未知');
  const tri = value => value === true ? yes : value === false ? no : unknownText;
  const explanations = {
    disabled: t('Child Sessions đang tắt; chỉ Bật một lần có thể khả dụng sau xác nhận.', 'Child Sessions are disabled; only Enable once may be available after confirmation.', '子会话已禁用；只有“启用一次”可能在确认后可用。'),
    unknown: t('Chưa xác minh được trạng thái; mọi hành động thay đổi đều bị khóa.', 'The state could not be verified; every changing action is locked.', '无法验证状态；所有会改变状态的操作均已禁用。'),
    noRuntime: t('Không có runtime portable đã xác minh; không thể bắt đầu.', 'No verified portable runtime is present; Start is impossible.', '没有已验证的便携运行时，无法开始。'),
    notSupported: t('Backend, Windows hoặc bản cài này không hỗ trợ phiên con.', 'This backend, Windows installation, or setup does not support child sessions.', '此后端、Windows 安装或当前配置不支持子会话。'),
    running: t('Phiên con đang chạy; bảng này không tự thực hiện thêm hành động.', 'The child session is running; this panel never takes further automatic action.', '子会话正在运行；此面板不会自动采取进一步操作。'),
    ready: t('Sẵn sàng theo xác minh của backend; vẫn cần xác nhận riêng để bắt đầu.', 'Ready according to backend verification; Start still needs separate confirmation.', '后端验证已就绪；开始仍需单独确认。'),
    stopped: t('Phiên con không hoạt động.', 'The child session is not active.', '子会话未激活。')
  };
  const fallbackCode = t('Mã không nhận diện được; các hành động thay đổi vẫn bị khóa.', 'Unrecognized code; changing actions stay locked.', '无法识别该代码；改变状态的操作保持禁用。');
  const fact = (label, value, key) => jsxs('div', { className: 'silver-child-fact', children: [
    jsx('dt', { children: label }),
    jsx('dd', { children: value })
  ] }, key);
  return jsxs('section', { className: 'silver-child-session', 'aria-busy': !!busy, children: [
    jsxs('div', { className: 'silver-child-head', children: [
      jsx('strong', { children: title }),
      jsx('span', { className: 'silver-child-pill', children: code || unknownText })
    ] }),
    jsxs('dl', { className: 'silver-child-status', children: [
      fact(t('Child Sessions', 'Child Sessions', 'Child Sessions'), enabled === true ? t('Đã bật', 'Enabled', '已启用') : enabled === false ? t('Đã tắt', 'Disabled', '已禁用') : unknownText, 'enabled'),
      fact(t('Runtime đã xác minh', 'Verified runtime', '已验证运行时'), runtimeVerified === true ? t('Đã xác minh', 'Verified', '已验证') : runtimeVerified === false ? t('Chưa xác minh', 'Not verified', '未验证') : unknownText, 'runtime'),
      fact(t('Phiên', 'Session', '会话'), active === true ? t('Đang hoạt động', 'Active', '活动') : active === false ? t('Không hoạt động', 'Inactive', '未激活') : unknownText, 'active')
    ] }),
    code && jsxs('p', { className: 'silver-child-code', children: [jsx('code', { children: code }), ' · ', explanations[code] || fallbackCode] }),
    jsx('p', { className: 'silver-child-note', children: t(
      'Bật một lần có thể yêu cầu quyền quản trị qua lời nhắc Windows. Bảng này không tự khởi động, chỉ hỏi trạng thái khi đang hiển thị, và yêu cầu xác nhận riêng cho Bật, Bắt đầu hoặc Dừng. Khi bắt đầu, đường dẫn launcher và game hiển thị ở đây được gửi lại để backend đối chiếu khớp tuyệt đối với cấu hình đã xác minh.',
      'Enable once may request administrator approval through a Windows prompt. This panel never auto-starts, polls status only while shown, and requires separate confirmation for Enable, Start, or Stop. On start, the launcher and game paths shown here are echoed back so the backend can exact-match them against the verified configuration.',
      '“启用一次”可能通过 Windows 提示请求管理员批准。此面板绝不自动启动，仅在显示时查询状态，并要求分别确认启用、开始或停止。启动时，此处显示的启动器与游戏路径会被回传，以便后端与已验证配置进行精确比对。'
    ) }),
    jsxs('div', { className: 'silver-child-actions', children: [
      jsx(Btn$1, { size: 'sm', variant: 'ghost', disabled: !!busy || disabled, onClick: () => void perform('status'), children: busy === 'status' ? t('Đang kiểm tra…', 'Checking…', '正在检查…') : refreshLabel }),
      jsx(Btn$1, { size: 'sm', variant: 'ghost', disabled: !!busy || disabled || !canEnable, onClick: () => void perform('enable', prompts.enableOnce), children: enableLabel }),
      jsx(Btn$1, { size: 'sm', variant: 'gold', disabled: !!busy || disabled || !canStart, onClick: () => void perform('start', prompts.start), children: startLabel }),
      jsx(Btn$1, { size: 'sm', variant: 'ghost', disabled: !!busy || disabled || !canStop, onClick: () => void perform('stop', prompts.stop), children: stopLabel })
    ] }),
    jsx('div', { role: 'status', children: busy && busy !== 'status' ? t('Đang xử lý…', 'Working…', '正在处理…') : '' })
  ] });
}
