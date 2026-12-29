import { onceEol } from './anchors.mjs';

// The packed preload currently drops *all* fast-launch decisions, including
// mod repairs. Preserve zero-argument calls when there is no decision.
export function launchPreload(source) {
  return onceEol(source, 'fastLaunch:()=>s(a.fastLaunch)',
    'fastLaunch:e=>e===void 0?s(a.fastLaunch):s(a.fastLaunch,e)');
}

// Inject as source; dependencies are the packed Silver store, run and bridge.
function guardedLaunch(root, fast) {
  const state = () => useStore.getState();
  const current = () => root && state().status?.game?.dir === root && !state().busy && !state().dialog;
  const text = (vi, en, zh) => state().lang === 'zh' ? zh : state().lang === 'vi' ? vi : en;
  const stages = {
    files: text('Kiểm tra tệp game', 'Checking game files', '正在检查游戏资源'),
    mods: text('Kiểm tra Mod', 'Checking Mods', '正在检查 Mod'),
    settings: text('Áp dụng thiết lập', 'Applying settings', '正在应用设置'),
    fast: text('Khởi chạy nhanh', 'Starting fast launch', '正在快速启动'),
    launcher: text('Đang khởi chạy', 'Launching', '正在启动'),
    repair: text('Mở trình khởi chạy để sửa tệp', 'Opening launcher for repair', '正在打开官方启动器以修复游戏')
  };
  let gameToken;
  async function request(decision) {
    if (!current()) return;
    return run(stages.files, async () => {
      const start = Date.now();
      let timer, last = stages.files;
      const tick = () => {
        last = stages[state().progress?.launchStage] || last;
        state().setBusy(last + ' · ' + Math.floor((Date.now() - start) / 1000) + ' s');
      };
      const interval = setInterval(tick, 500);
      try {
        const deadline = new Promise((_, reject) => { timer = setTimeout(reject, 305000); });
        const args = decision ? [decision] : [];
        return await Promise.race([fast ? window.silver.fastLaunch(...args) : window.silver.launch(...args), deadline]);
      } catch {
        const message = last + ': ' + text(
          'Không nhận được phản hồi. Kiểm tra thanh tác vụ và nhật ký trước khi thử lại.',
          'No launch reply. Check the taskbar and logs before retrying.',
          '启动请求未收到回复。请先查看任务栏和日志，避免重复启动。'
        );
        state().setFooter(message);
        await state().ask({ tone: 'warn', title: last, body: message, confirm: text('Đóng', 'Close', '关闭') });
        return { ok: true, value: undefined };
      } finally {
        clearInterval(interval);
        clearTimeout(timer);
      }
    }, { skipRefresh: true });
  }
  return async (modDecision) => {
    const result = await request(modDecision && gameToken ? { ...modDecision, gameToken } : modDecision);
    if (!result?.gameWarning) return result;
    const { token, official, title, detail } = result.gameWarning;
    if (!current() || !/^[a-f0-9]{64}$/.test(token)) return;
    const proceed = text('Vẫn khởi chạy', 'Continue with current settings', '仍按原设置启动');
    const answer = await state().ask({
      tone: 'warn', title: title[state().lang] || title.en, body: detail[state().lang] || detail.en,
      confirm: official ? text('Chỉ mở trình khởi chạy chính thức', 'Open launcher only', '只打开官方启动器') : proceed,
      extra: official ? proceed : undefined,
      cancel: text('Quay lại', 'Go back', '返回检查')
    });
    if (answer !== 'confirm' && !(official && answer === 'extra')) return;
    const only = official && answer === 'confirm';
    const next = await request({ token, action: only ? 'launcherOnly' : 'continueGame' });
    if (next?.launcherOnly) {
      state().setFooter(text('Hãy sửa tệp game trong trình khởi chạy trước khi mở lại.',
        'Launcher opened. Repair game files before launching again.', '已打开官方启动器。请先修复游戏文件，再重新启动。'));
      return;
    }
    if (only || next?.gameWarning) return;
    gameToken = token;
    return next;
  };
}

export function launchGuard(source) {
  let s = onceEol(source, '  action: _enum(["repair", "skip"])', `  action: _enum(["repair", "skip", "launcherOnly", "continueGame"]),
  gameToken: string().regex(/^[a-f0-9]{64}$/).optional()`);
  s = onceEol(s, 'async function launchGame(onRepair) {', guardedLaunch.toString() + '\nasync function launchGame(onRepair) {');
  s = onceEol(s, `  let res = await run(
    useFast
      ? t("正在快速直进《白银之城》…", "Đang kiểm tra Mod và vào game siêu nhanh…")
      : t("正在检查 Mod 并启动《白银之城》…", "Đang kiểm tra Mod và khởi chạy Silver Palace…"),
    () => (useFast ? window.silver.fastLaunch() : window.silver.launch())
  );`, `  const request = guardedLaunch(root, useFast);
  let res = await request();`);
  s = onceEol(s, `    res = await run(
      answer === "extra" ? t("正在启动游戏…", "Đang mở game…") : t("正在补齐 Mod 文件…", "Đang bổ sung tệp mod…"),
      () => (useFast ? window.silver.fastLaunch({ token, action: answer === "extra" ? "skip" : "repair" }) : window.silver.launch({ token, action: answer === "extra" ? "skip" : "repair" }))
    );
  }
  if (res) {`, `    res = await request({ token, action: answer === "extra" ? "skip" : "repair" });
  }
  if (res && !res.gameWarning && !res.launcherOnly) {
    void refresh();`);
  s = onceEol(s, `    if (!await confirmModsBeforeLaunch(modState.mods, () => modState.change({ action: "loader", enabled: true }))) return;`,
    `    if (status.game?.dir !== useStore.getState().status?.game?.dir) return;
    if (!await confirmModsBeforeLaunch(modState.mods, () => modState.change({ action: "loader", enabled: true }))) return;
    if (status.game?.dir !== useStore.getState().status?.game?.dir) return;`);
  s = onceEol(s, '}, [disabled, status.dlss5, status.frameSource, ask, setPage, t2, modState]);',
    '}, [disabled, status.game?.dir, status.dlss5, status.frameSource, ask, setPage, t2, modState]);');
  return onceEol(s, `  async function launchWithMods2() {
    if (running2) return;
    if (await confirmModsBeforeLaunch(mods, () => change({ action: "loader", enabled: true }))) {`,
    `  async function launchWithMods2() {
    if (running2) return;
    const before = useStore.getState().status?.game?.dir;
    if (before && await confirmModsBeforeLaunch(mods, () => change({ action: "loader", enabled: true })) && before === useStore.getState().status?.game?.dir) {`);
}
