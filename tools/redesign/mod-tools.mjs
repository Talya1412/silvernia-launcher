import { onceEol } from './anchors.mjs';
// Section 6 — Mods "tools" tab: SPF management + crash-bisect, injected into
// the packed renderer by exact-once anchors. The pure bisect logic lives here
// as a plain exported function; its source is injected verbatim into the
// bundle so tests exercise exactly what ships.

// ---------------- bisect pure logic ----------------
// session: { root, library, original, candidates, active, step, phase }
// - start: candidates = original, active = first ceil half
// - bad round -> the culprit is inside `active`; good round -> the complement
//   within `candidates`
// - one candidate left -> verify with only the suspect enabled: bad => suspect,
//   good => inconclusive (an interaction is possible; never claim innocence)
export function bisectStart(original, root, library) {
  const half = Math.ceil(original.length / 2);
  return {
    root,
    library,
    original: [...original],
    candidates: [...original],
    active: original.slice(0, half),
    step: 1,
    phase: original.length <= 1 ? 'verifying' : 'splitting',
    result: null,
  };
}

export function advance(session, bad) {
  const s = { ...session, candidates: [...session.candidates], active: [...session.active], original: [...session.original] };
  if (s.phase === 'splitting') {
    const complement = s.candidates.filter((c) => !s.active.includes(c));
    const next = bad ? [...s.active] : complement;
    if (next.length === 0) {
      // the culprit is nowhere in the candidate set — inconsistent answers
      s.phase = 'done';
      s.result = 'inconclusive';
      return s;
    }
    if (next.length === 1) {
      s.candidates = next;
      s.active = [...next];
      s.phase = 'verifying';
      s.step += 1;
      return s;
    }
    s.candidates = next;
    s.active = next.slice(0, Math.ceil(next.length / 2));
    s.step += 1;
    return s;
  }
  if (s.phase === 'verifying') {
    s.phase = 'done';
    s.result = bad ? 'suspect' : 'inconclusive';
    return s;
  }
  return s;
}

// the enabled-set a round needs: exactly `active` out of `original` — every
// other original candidate off; mods outside the original set are untouched
// by the preset target list semantics (the preset action treats `pak` as the
// full enabled set of managed mods, so non-original managed mods go off too —
// the original snapshot is restored before finishing, so nothing is lost).
export function roundTarget(session) {
  if (session.phase === 'done') return null;
  return [...session.active];
}

export function sameNames(a, b) {
  return Array.isArray(a) && Array.isArray(b) && a.length === b.length && new Set(a).size === a.length && a.every((n) => b.includes(n));
}

// idle: no session. foreign: another library/root, or the snapshot names no
// longer exist — never mutate against a foreign library. ready: the live
// enabled set matches what the current phase expects (answering allowed;
// this also covers a reloaded pending round, whose target IS `active`).
// stale: same library but the live set drifted — only an explicitly
// confirmed restore, no answering.
export function sessionState(s, root, mods) {
  if (!s) return 'idle';
  if (!mods?.items || root !== s.root || mods.library !== s.library || !Array.isArray(s.original) || !s.original.length || !s.original.every((n) => mods.items.some((m) => m.name === n))) return 'foreign';
  const live = mods.items.filter((m) => m.enabled).map((m) => m.name);
  return sameNames(live, s.phase === 'done' ? s.original : s.active) ? 'ready' : 'stale';
}

export function validSession(s) {
  if (!s || typeof s !== 'object' || typeof s.root !== 'string' || typeof s.library !== 'string' ||
    !Array.isArray(s.original) || s.original.length === 0 || !s.original.every((n) => typeof n === 'string' && n.length > 0) ||
    !Array.isArray(s.candidates) || !Array.isArray(s.active) ||
    typeof s.step !== 'number' || !['splitting', 'verifying', 'done'].includes(s.phase)) return false;
  // active must be a unique subset of candidates, candidates a unique subset
  // of original — a corrupted session is never acted on.
  const uniq = (arr) => arr.every((n) => typeof n === 'string') && new Set(arr).size === arr.length;
  if (!uniq(s.original) || !uniq(s.candidates) || !uniq(s.active)) return false;
  if (!s.candidates.every((n) => s.original.includes(n))) return false;
  if (!s.active.every((n) => s.candidates.includes(n))) return false;
  return true;
}

// ---------------- bundle text fragments ----------------
// functions injected verbatim — keep them free of closure references.
const BISECT_PURE = [bisectStart, advance, roundTarget, sameNames, sessionState, validSession].map((f) => f.toString()).join('\n');

const IPC_HELPER = `
async function spfInvoke$ember(action, payload) {
  const v = await window.__TAURI__.core.invoke("ipc", { channel: "silver:spf-" + action, args: [payload ?? {}] });
  const val = v && typeof v === "object" && "value" in v ? v.value : v;
  const err = v && v.ok === false ? v.error : val && val.error ? val.error : null;
  if (err) {
    const msg = err.message && typeof err.message === "object" ? err.message.vi || err.message.en || err.message.zh : err.message;
    throw new Error(typeof msg === "string" ? msg : JSON.stringify(err));
  }
  return val;
}
`;

// the injected tools-tab component. Written against module-scope bindings that
// exist in the packed bundle: jsxRuntimeExports, reactExports, Panel$1, Btn$1,
// Row$1, useT, useStore. Labels are localized through t2(zh, vi); en resolves
// through the translation overlay with the vi string as fallback.
const COMPONENT = `
function SpModTools$ember({ mods, change, root, disabled, running, session, persistSession }) {
  const t2 = useT();
  const ask = useStore((s) => s.ask);
  const jx = jsxRuntimeExports;
  const R = reactExports;

  // ---------- SPF ----------
  const [spf, setSpf] = R.useState(null);
  const [spfBusy, setSpfBusy] = R.useState(false);
  const [spfErr, setSpfErr] = R.useState("");
  const [spfStatusErr, setSpfStatusErr] = R.useState("");
  const refreshSpf = R.useCallback(async () => {
    try {
      const v = await spfInvoke$ember("status", {});
      setSpf(v);
      setSpfStatusErr("");
    } catch (e) {
      // refresh errors are reported separately — an operation error must
      // survive a refresh, never be wiped by it.
      setSpfStatusErr(String((e && e.message) || e));
    }
  }, []);
  R.useEffect(() => { void refreshSpf(); }, [refreshSpf]);

  // ---------- bisect state (session lifted to Workspace) ----------
  const corrupt = !!(session && session.corrupt);
  const validSess = session && !session.corrupt ? session : null;
  const state = sessionState(validSess, root, mods);
  const queued = !!(mods?.queue?.length);
  const inRound = !!validSess && validSess.phase !== "done";
  // writes are closed while the game runs, the launcher is busy, a bisect
  // round owns the enable list, the status has not loaded, or the install is
  // external (unmanaged read-only).
  const spfWriteClosed = spfBusy || running || disabled || inRound || !spf || !!(spf && spf.installed && !spf.registered);

  async function spfDo(action, payload) {
    if (spfWriteClosed && action !== "status") return;
    setSpfBusy(true);
    setSpfErr("");
    try {
      const v = await spfInvoke$ember(action, payload ?? {});
      setSpf(v);
    } catch (e) {
      setSpfErr(String((e && e.message) || e));
    } finally {
      setSpfBusy(false);
      void refreshSpf();
    }
  }
  async function spfPickInstall() {
    if (spfWriteClosed) return;
    setSpfBusy(true);
    setSpfErr("");
    try {
      const v = await spfInvoke$ember("pick", { title: "SPF.asi / ZIP" });
      const path = v && v.path;
      if (path) {
        const r = await spfInvoke$ember("install", { path });
        setSpf(r);
      }
    } catch (e) {
      setSpfErr(String((e && e.message) || e));
    } finally {
      setSpfBusy(false);
      void refreshSpf();
    }
  }

  // ---------- bisect ----------
  const [bisectBusy, setBisectBusy] = R.useState(false);
  const [bisectErr, setBisectErr] = R.useState("");
  function enabledManaged() {
    // mods.items is the managed-mod list (unmanaged mods live in mods.unmanaged);
    // mods.library is the staleness fingerprint string the preset seam expects.
    return (mods?.items ?? []).filter((m) => m.enabled).map((m) => m.name);
  }
  async function applyEnabled(target, label) {
    if (running || disabled || queued || state === "foreign") {
      throw new Error(t2("当前状态不允许变更。", "Trạng thái hiện tại không cho phép thay đổi."));
    }
    const current = enabledManaged();
    const result = await change({ action: "preset", pak: target, expected: current, library: mods.library });
    if (!result?.items || result.queued || !sameNames(target, result.items.filter((m) => m.enabled).map((m) => m.name))) {
      throw new Error(label);
    }
    return result;
  }
  async function bisectBegin() {
    if (bisectBusy || disabled || running || queued) return;
    const original = enabledManaged();
    if (original.length < 2) {
      setBisectErr(t2("至少需要启用两个受管 Mod 才能二分。", "Cần ít nhất 2 mod đang bật để phân tách."));
      return;
    }
    const libKey = String(mods?.library ?? "");
    const next = bisectStart(original, root, libKey);
    setBisectBusy(true);
    setBisectErr("");
    try {
      // persist the pending target BEFORE mutating — a reload mid-round must
      // find both the snapshot and what was about to be applied. On ANY
      // failure the snapshot is preserved, never dropped.
      const pending = { ...next, pendingTarget: roundTarget(next), priorActive: original };
      persistSession(pending);
      await applyEnabled(roundTarget(next), "preset");
      persistSession({ ...pending, pendingTarget: null });
    } catch (e) {
      setBisectErr(String((e && e.message) || e));
    } finally {
      setBisectBusy(false);
    }
  }
  async function bisectAnswer(bad) {
    if (bisectBusy || !validSess || validSess.phase === "done" || running || queued || state !== "ready") return;
    setBisectBusy(true);
    setBisectErr("");
    try {
      const next = advance(validSess, bad);
      if (next.phase === "done") {
        // restore the original set before presenting the result
        await applyEnabled([...validSess.original], "restore");
        persistSession({ ...next, pendingTarget: null });
      } else {
        persistSession({ ...next, pendingTarget: roundTarget(next) });
        await applyEnabled(roundTarget(next), "round");
        persistSession({ ...next, pendingTarget: null });
      }
    } catch (e) {
      setBisectErr(String((e && e.message) || e));
    } finally {
      setBisectBusy(false);
    }
  }
  async function bisectStop() {
    if (bisectBusy || !validSess || running || queued || state === "foreign") return;
    if (await ask({
      tone: "warn",
      title: t2("停止二分排查？", "Dừng phân tách?"),
      body: t2("将恢复开始前的启用清单。", "Danh sách mod bật ban đầu sẽ được khôi phục."),
      confirm: t2("停止并恢复", "Dừng và khôi phục"),
      cancel: t2("取消", "Hủy")
    }) !== "confirm") return;
    setBisectBusy(true);
    setBisectErr("");
    try {
      await applyEnabled([...validSess.original], "restore");
      persistSession(null);
    } catch (e) {
      setBisectErr(String((e && e.message) || e));
    } finally {
      setBisectBusy(false);
    }
  }
  async function bisectRestoreStale() {
    if (bisectBusy || !validSess || state !== "stale" || running || queued) return;
    if (await ask({
      tone: "warn",
      title: t2("启用清单与排查不一致", "Danh sách bật không khớp phiên"),
      body: t2("只恢复开始前的快照；不会应用任何新清单。", "Chỉ khôi phục snapshot ban đầu; không áp dụng danh sách mới."),
      confirm: t2("恢复快照", "Khôi phục snapshot"),
      cancel: t2("取消", "Hủy")
    }) !== "confirm") return;
    setBisectBusy(true);
    setBisectErr("");
    try {
      await applyEnabled([...validSess.original], "restore-stale");
      persistSession(null);
    } catch (e) {
      setBisectErr(String((e && e.message) || e));
    } finally {
      setBisectBusy(false);
    }
  }
  async function bisectDisableSuspect() {
    if (bisectBusy || !validSess || validSess.result !== "suspect" || !validSess.candidates[0] || running || queued || disabled || state !== "ready") return;
    setBisectBusy(true);
    try {
      const target = validSess.candidates[0];
      const result = await change({ action: "toggle", name: target, enabled: false });
      // verify the toggle actually landed before clearing the session —
      // a queued or partial result keeps the snapshot intact.
      const item = result && result.items && result.items.find((m) => m.name === target);
      if (!result || result.queued || !item || item.enabled !== false) throw new Error("toggle");
      persistSession(null);
    } catch (e) {
      setBisectErr(String((e && e.message) || e));
    } finally {
      setBisectBusy(false);
    }
  }

  const errLive = (msg) => jx.jsx("p", { className: "ember-err", "aria-live": "polite", children: msg });

  return jx.jsxs(jsxRuntimeExports.Fragment, { children: [
    // ---------------- SPF panel ----------------
    jx.jsxs(Panel$1, {
      title: t2("SPF 管理", "Quản lý SPF"),
      en: "SPF",
      aside: jx.jsx(Btn$1, { size: "sm", onClick: () => void refreshSpf(), disabled: spfBusy, children: t2("刷新", "Làm mới") }),
      children: [
        jx.jsxs("div", { className: "ember-spf-status", children: [
          jx.jsx("span", { className: "tag", children: spf ? (spf.installed ? t2("已安装", "Đã cài") : t2("未安装", "Chưa cài")) : "…" }),
          spf && spf.installed ? jx.jsx("span", { className: "tag" + (spf.enabled ? " on" : ""), children: spf.enabled ? t2("已启用", "Đang bật") : t2("已关闭", "Đang tắt") }) : null,
          spf && spf.version && spf.version !== "unknown" ? jx.jsx("span", { className: "tag", children: "v" + spf.version }) : null,
          spf && !spf.registered && spf.installed ? jx.jsx("span", { className: "tag", children: t2("外部安装（只读）", "Cài ngoài (chỉ xem)") }) : null
        ] }),
        spfErr ? errLive(spfErr) : spfStatusErr ? errLive(spfStatusErr) : null,
        jx.jsxs("div", { className: "button-row", children: [
          spf && !spf.registered ? jx.jsx(Btn$1, { size: "sm", variant: "gold", disabled: spfWriteClosed, onClick: () => void spfPickInstall(), children: t2("安装 SPF（.asi / .zip）", "Cài SPF (.asi / .zip)") }) : null,
          spf && spf.registered ? jx.jsx(Btn$1, {
            size: "sm",
            disabled: spfWriteClosed,
            onClick: () => void spfDo("toggle", { enabled: !spf.enabled }),
            children: spf.enabled ? t2("关闭 SPF", "Tắt SPF") : t2("启用 SPF", "Bật SPF")
          }) : null,
          spf && spf.registered ? jx.jsx(Btn$1, {
            size: "sm",
            variant: "crimson",
            disabled: spfWriteClosed,
            onClick: () => {
              void ask({
                tone: "warn",
                title: t2("移除 SPF？", "Gỡ SPF?"),
                body: t2("将卸载 SPF.asi 并清理数据文件，你的 spf.ini 配置会保留。", "SPF.asi và dữ liệu sẽ bị gỡ; spf.ini của bạn được giữ lại."),
                confirm: t2("移除", "Gỡ"),
                cancel: t2("取消", "Hủy")
              }).then((r) => { if (r === "confirm") void spfDo("remove", {}); });
            },
            children: t2("移除 SPF", "Gỡ SPF")
          }) : null
        ] }),
        running ? jx.jsx("p", { className: "dim", children: t2("游戏运行中，变更暂不可用。", "Game đang chạy — chưa thể thay đổi.") }) : null
      ]
    }, "spf"),

    // ---------------- bisect panel ----------------
    jx.jsxs(Panel$1, {
      title: t2("崩溃二分排查", "Tìm mod gây lỗi"),
      en: "BISECT",
      children: [
        !validSess && !corrupt ? jx.jsx("p", { className: "dim", children: t2(
          "通过逐半开关已启用的 Mod，定位导致崩溃的那一个。每轮结束后请在游戏里复现，然后回来回答。",
          "Bật/tắt một nửa số mod theo từng vòng để tìm mod gây lỗi. Sau mỗi vòng hãy vào game kiểm tra rồi quay lại trả lời."
        ) }) : null,
        bisectErr ? errLive(bisectErr) : null,

        // unreadable stored session — never silently overwritten; explicit clear only
        corrupt ? jx.jsxs("div", { className: "ember-bisect-banner", children: [
          t2("存档的排查会话无法读取，已保留原样。确认放弃后才能重新开始。", "Phiên phân tách đã lưu không đọc được — giữ nguyên trạng. Xác nhận bỏ đi mới bắt đầu lại được."),
          " ",
          jx.jsx(Btn$1, { size: "sm", variant: "crimson", onClick: () => { try { persistSession(null); } catch {} }, children: t2("放弃存档会话", "Bỏ phiên đã lưu") })
        ] }) : null,

        // foreign — different library/root or snapshot names gone: no mutations at all
        validSess && state === "foreign" ? jx.jsx("div", { className: "ember-bisect-banner", children: t2(
          "会话属于另一个 Mod 库或游戏目录。请切回原来的库后再继续；此处不会做任何更改。",
          "Phiên thuộc kho mod hoặc thư mục game khác. Hãy quay lại đúng kho ban đầu để tiếp tục — sẽ không thay đổi gì ở đây."
        ) }) : null,

        // stale — same library, live set drifted: confirmed restore only, no answering
        validSess && state === "stale" && validSess.phase !== "done" ? jx.jsxs("div", { className: "ember-bisect-banner", children: [
          t2("当前启用清单与排查轮不一致。只能确认恢复快照，不能继续作答。", "Danh sách bật hiện tại lệch vòng phân tách. Chỉ có thể xác nhận khôi phục snapshot, không trả lời tiếp."),
          " ",
          jx.jsx(Btn$1, { size: "sm", disabled: bisectBusy || running || queued, onClick: () => void bisectRestoreStale(), children: t2("恢复并清除", "Khôi phục & xóa") })
        ] }) : null,

        // active round
        validSess && state === "ready" && validSess.phase !== "done" ? jx.jsxs("div", { className: "ember-bisect-active", children: [
          jx.jsxs("p", { children: [
            t2("第 ", "Vòng ") + validSess.step + t2(" 轮：已启用 ", " — đang bật ") + validSess.active.length + " / " + validSess.candidates.length + t2(" 个候选 Mod。", " mod ứng viên."),
            validSess.phase === "verifying" ? " " + t2("验证轮：仅剩一个嫌疑。", " Vòng xác minh: chỉ còn một nghi phạm.") : ""
          ] }),
          jx.jsx("p", { className: "dim", children: t2("本轮启用：", "Đang bật vòng này: ") + validSess.active.join(", ") }),
          jx.jsx("p", { className: "dim", children: t2("请启动游戏尝试复现崩溃，然后回答：", "Hãy chạy game thử rồi trả lời:") }),
          jx.jsxs("div", { className: "button-row", children: [
            jx.jsx(Btn$1, { size: "sm", variant: "crimson", disabled: bisectBusy || running || queued, onClick: () => void bisectAnswer(true), children: t2("仍然崩溃", "Game bị lỗi") }),
            jx.jsx(Btn$1, { size: "sm", disabled: bisectBusy || running || queued, onClick: () => void bisectAnswer(false), children: t2("不再崩溃", "Game chạy ổn") }),
            jx.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: bisectBusy || running || queued, onClick: () => void bisectStop(), children: t2("停止并恢复", "Dừng và khôi phục") })
          ] })
        ] }) : null,

        // done
        validSess && validSess.phase === "done" && state !== "foreign" ? jx.jsxs("div", { className: "ember-bisect-done", children: [
          validSess.result === "suspect"
            ? jx.jsxs("p", { children: [t2("嫌疑 Mod：", "Mod có thể gây lỗi: "), jx.jsx("strong", { children: validSess.candidates[0] })] })
            : jx.jsx("p", { children: t2("无法确定单一 Mod —— 可能存在组合冲突，也不一定与 Mod 无关。", "Không xác định được một mod duy nhất — có thể xung đột tổ hợp, cũng không hẳn là do mod.") }),
          jx.jsx("p", { className: "dim", children: t2("原始启用清单已恢复。", "Danh sách bật ban đầu đã được khôi phục.") }),
          jx.jsxs("div", { className: "button-row", children: [
            validSess.result === "suspect" ? jx.jsx(Btn$1, { size: "sm", variant: "crimson", disabled: bisectBusy || running || queued || disabled || state !== "ready", onClick: () => void bisectDisableSuspect(), children: t2("关闭嫌疑 Mod", "Tắt mod nghi phạm") }) : null,
            jx.jsx(Btn$1, { size: "sm", variant: "ghost", disabled: bisectBusy, onClick: () => { try { persistSession(null); } catch {} }, children: t2("清除结果", "Xóa kết quả") })
          ] })
        ] }) : null,

        // start
        !validSess && !corrupt ? jx.jsx(Btn$1, {
          size: "sm",
          variant: "gold",
          disabled: bisectBusy || disabled || running || queued || enabledManaged().length < 2,
          onClick: () => void bisectBegin(),
          children: t2("开始二分排查", "Bắt đầu")
        }) : null,
        !validSess && !corrupt && !(disabled || running) && enabledManaged().length < 2 ? jx.jsx("p", { className: "dim", children: t2("至少需要启用两个受管 Mod 才能二分。", "Cần ít nhất 2 mod đang bật để phân tách.") }) : null,
        !validSess && !corrupt && (disabled || running) ? jx.jsx("p", { className: "dim", children: t2("需要已选择游戏目录且游戏未运行。", "Cần chọn thư mục game và game không chạy.") }) : null
      ]
    }, "bisect")
  ] });
}
`;


const TABS_ANCHOR = `    { id: "2", label: t2("Mod 启动与设置", "Trình nạp mod"), icon: /* @__PURE__ */ jsxRuntimeExports.jsx(SlidersHorizontal, { size: 14 }) }
  ];`;
const TABS_REPLACEMENT = `    { id: "2", label: t2("Mod 启动与设置", "Trình nạp mod"), icon: /* @__PURE__ */ jsxRuntimeExports.jsx(SlidersHorizontal, { size: 14 }) },
    { id: "3", label: t2("工具", "Công cụ"), icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Wrench, { size: 14 }) }
  ];`;

const BRANCH_ANCHOR = ` : tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [`;
const BRANCH_REPLACEMENT = ` : tab === 3 ? /* @__PURE__ */ jsxRuntimeExports.jsx(SpModTools$ember, { mods, change, root, disabled: toolDisabled, running: running2, session: bisectSession, persistSession: persistBisectSession }) : tab === 2 ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [`;

const DISABLED_ANCHOR = 'const disabled = !!useStore((s) => s.busy) || !root;';
const SESSION_LIFT = `const bisectKey = storageKey + ":bisect:v1";
  const [bisectSession, setBisectSession] = reactExports.useState(() => {
    try {
      const raw = localStorage.getItem(bisectKey);
      if (!raw) return null;
      const parsed = JSON.parse(raw);
      // shape-checked before anything renders; unreadable or invalid sessions
      // surface as a corrupt marker and are never silently overwritten.
      return validSession(parsed) ? parsed : { corrupt: true };
    } catch {
      return { corrupt: true };
    }
  });
  function persistBisectSession(next) {
    if (next) {
      localStorage.setItem(bisectKey, JSON.stringify(next));
    } else {
      localStorage.removeItem(bisectKey);
    }
    setBisectSession(next);
  }
  const toolDisabled = !!useStore((s) => s.busy) || !root;
  const inRound = !!(bisectSession && !bisectSession.corrupt && bisectSession.phase !== "done");
  const disabled = toolDisabled || inRound;`;

const PLAY_ANCHOR = 'variant: "gold", disabled: disabled || running2, onClick: () => void launchWithMods2()';
const PLAY_REPLACEMENT = 'variant: "gold", disabled: toolDisabled || running2, onClick: () => void launchWithMods2()';

const QUEUE_BANNER_ANCHOR = '/* @__PURE__ */ jsxRuntimeExports.jsx(ModQueueBanner, { onApplied: () => void change({ action: "list" }) }),';
const QUEUE_BANNER_REPLACEMENT = `inRound && tab !== 3 ? /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", onClick: () => switchTab(3), children: t2("二分排查进行中 — 打开工具页", "Đang phân tách — mở tab Công cụ") }) : null,
        /* @__PURE__ */ jsxRuntimeExports.jsx(ModQueueBanner, { onApplied: () => void change({ action: "list" }) }),`;


export function modTools(source) {
  // component definitions land immediately before Workspace, where every
  // binding they use is already initialized at module scope.
  let out = onceEol(
    source,
    'function Workspace({ storageKey }) {',
    BISECT_PURE + '\n' + IPC_HELPER + '\n' + COMPONENT + '\nfunction Workspace({ storageKey }) {'
  );
  out = onceEol(out, TABS_ANCHOR, TABS_REPLACEMENT);
  out = onceEol(out, BRANCH_ANCHOR, BRANCH_REPLACEMENT);
  // lift the session state into Workspace so the in-round lock covers every
  // other mutation surface; Play keeps using the pre-lock gate.
  out = onceEol(out, DISABLED_ANCHOR, SESSION_LIFT);
  out = onceEol(out, PLAY_ANCHOR, PLAY_REPLACEMENT);
  out = onceEol(out, QUEUE_BANNER_ANCHOR, QUEUE_BANNER_REPLACEMENT);
  return out;
}
