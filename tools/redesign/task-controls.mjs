import { onceEol } from './anchors.mjs';

// Extends the assistantPanel transform output. Run taskControls after assistantPanel.
export function taskControls(source) {
  const declaration = 'function SilverAssistant({ disabled }) {';
  return onceEol(source, declaration, `${SilverTaskControls$ember.toString()}\n${declaration}`);
}

function SilverTaskControls$ember({ disabled }) {
  const { jsx, jsxs } = jsxRuntimeExports;
  const lang = useStore(s => s.lang);
  const ask = useStore(s => s.ask);
  const t = (zh, vi, en) => lang === 'zh' ? zh : lang === 'vi' ? vi : en;
  const [state, setState] = reactExports.useState(null);
  const [busy, setBusy] = reactExports.useState('');
  const [error, setError] = reactExports.useState('');
  const [task, setTask] = reactExports.useState('daily');
  const [mode, setMode] = reactExports.useState('window');
  const [count, setCount] = reactExports.useState(1);
  const lock = reactExports.useRef(false);
  const title = t('后台任务控制', 'Điều khiển tác vụ nền', 'Background task controls');
  const startLabel = t('开始', 'Bắt đầu', 'Start');
  const cancelLabel = t('取消', 'Hủy', 'Cancel');
  const tasks = [
    ['daily', t('每日事务', 'Việc hằng ngày', 'Daily')],
    ['coffee', t('咖啡行程', 'Hành trình cà phê', 'Coffee')],
    ['vine', t('藤蔓小游戏', 'Minigame dây leo', 'Vine')]
  ];
  const modes = [
    ['window', t('窗口后台', 'Nền cửa sổ', 'Window')],
    ['foreground', t('前台', 'Nền trước', 'Foreground')]
  ];
  const errors = {
    unsupported: t('当前后端或安装不支持任务控制。', 'Backend hoặc bản cài hiện tại không hỗ trợ điều khiển tác vụ.', 'This backend or installation does not support task control.'),
    unavailable: t('任务控制不可用。请先完成助手和脚本设置。', 'Điều khiển tác vụ chưa khả dụng. Hãy hoàn tất thiết lập trợ lý và kịch bản.', 'Task control is unavailable. Finish assistant and script setup first.'),
    running: t('已有任务在运行。', 'Đã có tác vụ đang chạy.', 'A task is already running.'),
    locked: t('另一个操作正在进行。', 'Một thao tác khác đang chạy.', 'Another operation is in progress.'),
    stale: t('状态已变化，请刷新。', 'Trạng thái đã đổi, hãy làm mới.', 'State changed. Refresh first.'),
    unsafe: t('路径或目标不安全。', 'Đường dẫn hoặc mục tiêu không an toàn.', 'Unsafe path or target.'),
    junction: t('检测到目录联接，已停止。', 'Phát hiện junction thư mục; đã dừng.', 'A directory junction was detected and blocked.'),
    integrity: t('脚本或助手校验失败。', 'Xác minh kịch bản hoặc trợ lý thất bại.', 'Script or assistant verification failed.'),
    busy: t('正在处理，请稍后。', 'Đang xử lý, hãy đợi.', 'Busy. Try again shortly.'),
    'game-not-running': t('游戏未运行。请先启动游戏，再开始任务。', 'Game chưa chạy. Hãy khởi động game trước khi bắt đầu tác vụ.', 'The game is not running. Start the game before starting a task.'),
    admin: t('检测到管理员权限冲突。请以普通权限运行工具箱和游戏。', 'Phát hiện xung đột quyền quản trị. Hãy chạy toolbox và game bằng quyền thường.', 'An administrator-permission conflict was detected. Run the toolbox and game without elevation.'),
    changed: t('安装或脚本已变化。已停止；请刷新并重新校验。', 'Bản cài hoặc kịch bản đã thay đổi. Đã dừng; hãy làm mới và xác minh lại.', 'The installation or scripts changed. Stopped; refresh and verify again.'),
    io: t('任务操作失败。', 'Thao tác tác vụ thất bại.', 'Task operation failed.')
  };
  async function send(action, payload) {
    if (lock.current) return;
    lock.current = true;
    setBusy(action);
    setError('');
    try {
      const args = [action === 'start' ? { action, ...payload, confirmed: true } : { action }];
      const reply = await window.__TAURI__.core.invoke('ipc', { channel: 'silver:tasks', args });
      const next = reply?.value ?? reply;
      if (!next?.ok) { setError(next?.code || next?.error?.code || 'io'); return; }
      setState(next);
    } catch { setError('io'); }
    finally { lock.current = false; setBusy(''); }
  }
  const availability = state?.availability;
  function availableMode(name, wanted) {
    return !!state && availability?.[name]?.[wanted] === true;
  }
  const rawRunning = state?.running;
  const runningData = rawRunning && typeof rawRunning === 'object' ? rawRunning : null;
  const running = rawRunning === true || !!runningData || rawRunning === 'window' || rawRunning === 'foreground';
  const current = running ? (runningData || state?.current || state?.active || {}) : {};
  const runningMode = typeof rawRunning === 'string' ? rawRunning : (current.mode ?? state?.mode ?? state?.runningMode);
  const runningTask = current.task ?? state?.task ?? state?.runningTask;
  const windowRunning = running && runningMode === 'window';
  reactExports.useEffect(() => { void send('status'); }, []);
  reactExports.useEffect(() => {
    if (!running) return undefined;
    const timer = setInterval(() => { void send('status'); }, 2000);
    return () => clearInterval(timer);
  }, [running]);
  const taskLabel = name => (tasks.find(row => row[0] === name) || [, name])[1];
  const modeLabel = name => (modes.find(row => row[0] === name) || [, name])[1];
  const countFixed = task === 'daily' || mode === 'foreground';
  const effectiveCount = countFixed ? 1 : count;
  const countValid = countFixed || (Number.isInteger(count) && count >= 1 && count <= 99);
  const controlsAvailable = tasks.some(([name]) => availableMode(name, 'window') || availableMode(name, 'foreground'));
  const inputsDisabled = !!busy || disabled || running;
  const canStart = !!state && !running && controlsAvailable && availableMode(task, mode) && countValid;
  function chooseTask(value) {
    setTask(value);
    if (value === 'daily' || mode === 'foreground') setCount(1);
  }
  function chooseMode(value) {
    setMode(value);
    if (value === 'foreground' || task === 'daily') setCount(1);
  }
  async function begin() {
    if (!canStart || lock.current) return;
    const body = `${taskLabel(task)} · ${modeLabel(mode)} · ${effectiveCount}\n` + t(
      '自动化会读取画面并点击游戏，可能误操作或违反游戏规则。仅在游戏画面符合要求且你可以随时停止时运行。',
      'Tự động hóa sẽ đọc màn hình và nhấp vào game, có thể thao tác sai hoặc vi phạm quy định. Chỉ chạy khi màn hình game đúng yêu cầu và bạn có thể dừng bất cứ lúc nào.',
      'Automation reads the game screen and clicks it. Misclicks or rule violations are possible. Run it only when the game screen matches the requirements and you can stop it at any time.'
    );
    if (await ask({ tone: 'warn', title, body, confirm: startLabel, cancel: cancelLabel }) !== 'confirm') return;
    await send('start', { task, mode, count: effectiveCount });
  }
  const rows = Array.isArray(state?.history) ? state.history.slice(0, 5) : [];
  const field = (label, control) => jsxs('label', { className: 'silver-task-field', children: [jsx('span', { children: label }), control] });
  return jsxs('section', { className: 'silver-task-controls', 'aria-busy': !!busy, children: [
    jsxs('div', { className: 'silver-task-head', children: [
      jsx('strong', { children: title }),
      running && jsx('span', { className: 'silver-task-running', children: t('正在运行', 'Đang chạy', 'Running') + (runningTask ? ` · ${taskLabel(runningTask)}` : '') })
    ] }),
    error && jsx('p', { className: 'silver-task-error', role: 'alert', children: errors[error] || errors.io }),
    !state && !error && jsx('p', { children: busy === 'status' ? t('正在检查状态…', 'Đang kiểm tra trạng thái…', 'Checking status…') : t('尚未检查状态。', 'Chưa kiểm tra trạng thái.', 'Status has not been checked.') }),
    state && !controlsAvailable && jsx('p', { children: errors.unavailable }),
    state && controlsAvailable && jsxs('div', { className: 'silver-task-grid', children: [
      field(t('任务', 'Tác vụ', 'Task'), jsxs('select', {
        value: task, disabled: inputsDisabled, onChange: e => chooseTask(e.target.value),
        children: tasks.map(([name, label]) => jsx('option', { value: name, children: label }, name))
      })),
      field(t('模式', 'Chế độ', 'Mode'), jsxs('select', {
        value: mode, disabled: inputsDisabled, onChange: e => chooseMode(e.target.value),
        children: modes.map(([name, label]) => jsx('option', { value: name, disabled: !availableMode(task, name), children: label }, name))
      })),
      field(t('次数', 'Số lần', 'Count'), jsx('input', {
        type: 'number', min: 1, max: 99, step: 1, value: effectiveCount, disabled: inputsDisabled || countFixed,
        onChange: e => setCount(Math.floor(Number(e.target.value)))
      })),
      jsxs('div', { className: 'silver-task-actions', children: [
        jsx(Btn$1, { size: 'sm', variant: 'gold', disabled: !!busy || disabled || !canStart, onClick: () => void begin(), children: startLabel }),
        windowRunning && jsx(Btn$1, { size: 'sm', variant: 'ghost', disabled: !!busy, onClick: () => void send('stop'), children: t('停止', 'Dừng', 'Stop') }),
        jsx(Btn$1, { size: 'sm', variant: 'ghost', disabled: !!busy, onClick: () => void send('status'), children: t('刷新', 'Làm mới', 'Refresh') })
      ] })
    ] }),
    running && !windowRunning && jsx('p', { className: 'silver-task-note', children: t(
      '前台任务正在运行。请在客户端中使用其停止方式；此面板不提供停止按钮。',
      'Tác vụ nền trước đang chạy. Hãy dừng bằng cách của client; bảng này không có nút dừng.',
      'A foreground task is running. Stop it from the client; this panel does not provide a Stop button.'
    ) }),
    state && controlsAvailable && !availableMode(task, mode) && jsx('p', { className: 'silver-task-note', children: t('当前任务和模式组合不可用。', 'Tổ hợp tác vụ và chế độ này không khả dụng.', 'This task and mode combination is unavailable.') }),
    state && controlsAvailable && !countValid && jsx('p', { className: 'silver-task-note', children: t('次数必须为 1 到 99。', 'Số lần phải từ 1 đến 99.', 'Count must be between 1 and 99.') }),
    countFixed && jsx('p', { className: 'silver-task-note', children: t('每日任务和前台模式每次只能运行 1 次。', 'Việc hằng ngày và chế độ nền trước chỉ chạy 1 lần mỗi lượt.', 'Daily tasks and foreground mode are limited to 1 run at a time.') }),
    jsx('p', { className: 'silver-task-note', children: t(
      '可用性完全由上游后端逐项声明；此面板不会自动执行 Windows 操作。开始必须逐项确认，停止不会启动新任务。',
      'Khả dụng hoàn toàn do backend thượng nguồn khai báo theo từng mục; bảng này không tự động thực hiện thao tác Windows. Mỗi lần bắt đầu phải xác nhận riêng và dừng không khởi động tác vụ mới.',
      'Availability is declared item by item only by the upstream backend; this panel never performs automatic Windows actions. Every start requires explicit confirmation, and Stop never starts a task.'
    ) }),
    rows.length > 0 && jsxs('div', { className: 'silver-task-history', children: [
      jsx('strong', { children: t('最近记录', 'Gần đây', 'Recent history') }),
      rows.map((row, i) => {
        const when = Number.isFinite(row?.finishedAt) ? new Date(row.finishedAt).toLocaleString() : '';
        const line = [when, row?.task, row?.mode, row?.reason].filter(value => typeof value === 'string' && value).join(' · ');
        return jsx('div', { children: line }, i);
      })
    ] }),
    jsx('div', { role: 'status', children: busy && busy !== 'status' ? t('正在处理…', 'Đang xử lý…', 'Working…') : '' })
  ] });
}
