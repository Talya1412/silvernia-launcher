import { onceEol } from './anchors.mjs';
// Section C — managed-mod notebook (third tools panel), PakPanel editor reuse,
// external MODULUS coexistence warning. Injected after modTools has run, so
// anchors target the post-modTools bundle text. Exact-once guarded.
//
// Storage: localStorage[storageKey + ":notes:v1"] — a JSON array of
// {name, tags, note, shortcuts?: [{chord,label}]} records, keyed by mod.name through a Map (never plain
// object user keys). No game writes; this is launcher-local annotation only.


// ---------------- pure helpers (exported for tests, injected verbatim) ----------------
export function notesKeyFor(storageKey) {
  return storageKey + ':notes:v1';
}

export function parseTags(input) {
  const seen = new Set();
  const out = [];
  for (const part of String(input).split(',')) {
    const t = part.trim().slice(0, 24);
    if (t && !seen.has(t.toLowerCase())) {
      seen.add(t.toLowerCase());
      out.push(t);
    }
    if (out.length >= 8) break;
  }
  return out;
}

export function serializeNotes(map) {
  return JSON.stringify([...map.entries()].map(([name, r]) => ({ name, tags: r.tags, note: r.note, shortcuts: r.shortcuts })));
}

export function parseNotes(raw) {
  const arr = JSON.parse(raw);
  if (!Array.isArray(arr)) throw new Error('bad shape');
  const map = new Map();
  for (const rec of arr) {
    if (rec && typeof rec.name === 'string' && rec.name) {
      const shortcuts = Array.isArray(rec.shortcuts) ? rec.shortcuts
        .filter((s) => typeof s?.chord === 'string' && s.chord.trim() && s.chord.length <= 80)
        .slice(0, 16).map((s) => ({ chord: s.chord.trim(), label: typeof s.label === 'string' ? s.label.slice(0, 60) : '' })) : [];
      map.set(rec.name, {
        ...(shortcuts.length ? { shortcuts } : {}),
        tags: Array.isArray(rec.tags) ? rec.tags.filter((t) => typeof t === 'string').slice(0, 8) : [],
        note: typeof rec.note === 'string' ? rec.note.slice(0, 160) : ''
      });
    }
  }
  return map;
}

export function noteChord$ember(e) {
  if (e.repeat || e.isComposing || !e.key || /^(Control|Shift|Alt|Meta|AltGraph|Escape|Tab|Dead|Process|Unidentified)$/.test(e.key)) return '';
  const key = /^(Digit\d|Key[A-Z])$/.test(e.code) ? e.code.slice(-1)
    : e.code?.startsWith('Numpad') ? e.code : e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Meta', key].filter(Boolean).join('+');
}

export function noteBindings$ember(map) {
  const index = new Map();
  for (const [name, rec] of map) {
    rec.shortcuts?.forEach(({ chord, label }, i) => {
      const key = chord.toLowerCase();
      if (!index.has(key)) index.set(key, []);
      index.get(key).push({ name, i, label });
    });
  }
  return index;
}

export function changeNoteTag$ember(map, from, to) {
  const key = from.toLowerCase();
  for (const [name, rec] of map) {
    if (!rec.tags.some((t) => t.toLowerCase() === key)) continue;
    const tags = parseTags(rec.tags.map((t) => t.toLowerCase() === key ? to : t).join(','));
    if (!tags.length && !rec.note && !rec.shortcuts?.length) map.delete(name);
    else map.set(name, { ...rec, tags });
  }
}

export function noteMatches$ember(tags, selected) {
  return selected.every((key) => tags.some((tag) => tag.toLowerCase() === key));
}

const HELPERS = [notesKeyFor, parseTags, serializeNotes, parseNotes, noteChord$ember, noteBindings$ember, changeNoteTag$ember, noteMatches$ember].map((f) => f.toString()).join('\n');

// ---------------- injected components ----------------
const COMPONENTS = `
function loadNotesState$ember(storageKey) {
  if (!storageKey) return { map: new Map(), error: null };
  try {
    const raw = localStorage.getItem(notesKeyFor(storageKey));
    if (!raw) return { map: new Map(), error: null };
    return { map: parseNotes(raw), error: null };
  } catch (e) {
    return { map: new Map(), error: String((e && e.message) || e) };
  }
}

function useNoteText$ember() {
  const lang = useStore((s) => s.lang);
  return (zh, vi, en) => lang === "zh" ? zh : lang === "vi" ? vi : en;
}

function editNotes$ember(storageKey, notes, setNotes, update) {
  const fresh = loadNotesState$ember(storageKey);
  if (fresh.error) { setNotes(fresh); return false; }
  update(fresh.map);
  try {
    localStorage.setItem(notesKeyFor(storageKey), serializeNotes(fresh.map));
  } catch (e) {
    setNotes({ map: notes.map, error: String((e && e.message) || e) });
    return false;
  }
  setNotes(fresh);
  window.dispatchEvent(new CustomEvent("ember:notes", { detail: { storageKey, fresh, sender: setNotes } }));
  return true;
}

function ShortcutCapture$ember({ chord, save }) {
  const tr = useNoteText$ember();
  const [armed, arm] = reactExports.useState(false);
  return jsxRuntimeExports.jsx("button", {
    type: "button", "aria-pressed": armed,
    onClick: () => arm(!armed), onBlur: () => arm(false),
    onKeyDown: (e) => {
      if (!armed || e.key === "Tab") return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") { arm(false); return; }
      const next = noteChord$ember(e);
      if (next) { arm(false); save(next); }
    },
    children: armed ? tr("按键 · Esc 取消", "Nhấn phím · Esc hủy", "Press keys · Esc cancels")
      : chord || tr("+ 记录快捷键", "+ Ghi phím tắt", "+ Record shortcut")
  });
}

function NoteShortcuts$ember({ name, shortcuts = [], bindings, save }) {
  const tr = useNoteText$ember();
  const jx = jsxRuntimeExports;
  const label = tr("操作名称", "Tên thao tác", "Action label");
  return jx.jsxs("div", { className: "ember-bindings", children: [
    shortcuts.map(({ chord, label: action }, i) => {
      const clashes = bindings.get(chord.toLowerCase()).filter((b) => b.name !== name || b.i !== i);
      const patch = (delta) => save((rows) => rows.map((r, n) => n === i ? { ...r, ...delta } : r));
      return jx.jsxs("div", { className: "ember-binding", children: [
        jx.jsx(ShortcutCapture$ember, { chord, save: (value) => patch({ chord: value }) }),
        jx.jsx("input", { defaultValue: action, maxLength: 60, "aria-label": label + " · " + chord, placeholder: label,
          onKeyDown: (e) => { if (e.key === "Enter") e.target.blur(); },
          onBlur: (e) => { const value = e.target.value.trim(); if (value !== action) patch({ label: value }); }
        }, action),
        jx.jsx("button", { type: "button", onClick: () => save((rows) => rows.filter((_, n) => n !== i)),
          children: tr("移除", "Gỡ", "Remove") }),
        clashes.length ? jx.jsx("small", { role: "status", children: tr("快捷键冲突：", "Trùng phím: ", "Shortcut conflict: ") +
          clashes.map((b) => b.name + " · " + (b.label || "#" + (b.i + 1))).join(", ") }) : null
      ] }, i + ":" + chord);
    }),
    shortcuts.length < 16 && jx.jsx(ShortcutCapture$ember, { save: (chord) => save((rows) => [...rows, { chord, label: "" }]) }),
    jx.jsx("small", { children: tr("仅作记录，不更改游戏按键", "Chỉ ghi chú, không đổi phím trong game", "Notes only; game bindings are unchanged") })
  ] });
}

// shared per-mod editor — used by the notebook panel and by PakPanel.
function ModNoteEditor$ember({ storageKey, name, notes, setNotes, compact }) {
  const t2 = useT();
  const rec = notes.map.get(name) || { tags: [], note: "" };
  // merge a single field into the freshest stored record — rapid successive
  // saves (or simultaneous editors) must never clobber each other's fields.
  const saveField = (field, value) => editNotes$ember(storageKey, notes, setNotes, (map) => {
    const cur = map.get(name) || { tags: [], note: "" };
    const next = { ...cur, [field]: typeof value === "function" ? value(cur[field] || []) : value };
    if (!next.tags.length && !next.note && !next.shortcuts?.length) map.delete(name); else map.set(name, next);
  });
  return jsxRuntimeExports.jsxs("div", { className: "ember-note-editor" + (compact ? " compact" : ""), children: [
    compact && notes.error ? jsxRuntimeExports.jsx("p", { className: "ember-err", role: "alert", children: t2("笔记存储不可用：", "Lưu trữ ghi chú không khả dụng: ") + notes.error }) : null,
    jsxRuntimeExports.jsx("input", {
      className: "ember-note-tags",
      type: "text",
      defaultValue: rec.tags.join(", "),
      maxLength: 8 * 26,
      placeholder: t2("标签（逗号分隔，最多 8 个）", "Tags (phân cách bởi dấu phẩy, tối đa 8)"),
      "aria-label": t2("Mod 标签", "Tags của mod"),
      onBlur: (e) => {
        const tags = parseTags(e.target.value);
        e.target.value = tags.join(", ");
        if (JSON.stringify(tags) !== JSON.stringify(rec.tags)) saveField("tags", tags);
      },
      onKeyDown: (e) => { if (e.key === "Enter") e.target.blur(); }
    }, "tags:" + JSON.stringify(rec.tags)),
    jsxRuntimeExports.jsx("input", {
      className: "ember-note-text",
      type: "text",
      defaultValue: rec.note,
      maxLength: 160,
      placeholder: t2("快捷键备注（最多 160 字）", "Ghi chú phím tắt (tối đa 160 ký tự)"),
      "aria-label": t2("Mod 备注", "Ghi chú mod"),
      onBlur: (e) => {
        const note = e.target.value.trim().slice(0, 160);
        if (note !== rec.note) saveField("note", note);
      },
      onKeyDown: (e) => { if (e.key === "Enter") e.target.blur(); }
    }, "note:" + rec.note),
    jsxRuntimeExports.jsx(NoteShortcuts$ember, { name, shortcuts: rec.shortcuts, bindings: notes.bindings, save: (update) => saveField("shortcuts", update) })
  ] });
}

function useNotesState$ember(storageKey) {
  const initial = reactExports.useMemo(() => loadNotesState$ember(storageKey), [storageKey]);
  const [current, setCurrent] = reactExports.useState(null);
  const notes = current?.initial === initial ? current.value : initial;
  const setNotes = reactExports.useCallback((value) => setCurrent({ initial, value }), [initial]);
  reactExports.useEffect(() => {
    if (!storageKey) return;
    const sync = (e) => {
      if (e.type === "storage") {
        if (e.key === null || e.key === notesKeyFor(storageKey)) setNotes(loadNotesState$ember(storageKey));
      } else if (e.detail.storageKey === storageKey && e.detail.sender !== setNotes) setNotes(e.detail.fresh);
    };
    window.addEventListener("ember:notes", sync);
    window.addEventListener("storage", sync);
    return () => {
      window.removeEventListener("ember:notes", sync);
      window.removeEventListener("storage", sync);
    };
  }, [storageKey, setNotes]);
  const indexed = reactExports.useMemo(() => ({ ...notes, bindings: noteBindings$ember(notes.map) }), [notes]);
  return [indexed, setNotes];
}

function useNoteFilter$ember(tags, initial = [], onChange) {
  const tr = useNoteText$ember();
  const jx = jsxRuntimeExports;
  const [selected, select] = reactExports.useState(initial);
  reactExports.useEffect(() => {
    const valid = selected.filter((key) => tags.has(key));
    if (valid.length !== selected.length) select(valid);
  }, [selected, tags]);
  const change = (keys) => { select(keys); onChange?.(); };
  const clear = () => change([]);
  const labels = reactExports.useMemo(() => [...tags].sort((a, b) => a[1].localeCompare(b[1])), [tags]);
  const bar = tags.size ? jx.jsxs("div", { className: "ember-tag-facets", role: "group", children: [
    jx.jsx("strong", { children: tr("标签 · 全部匹配", "Tag · Khớp tất cả", "Tags · Match all") }),
    selected.length > 0 && jx.jsx("button", { type: "button", onClick: clear, children: tr("清除", "Bỏ lọc", "Clear") }),
    labels.map(([key, text]) => {
      const on = selected.includes(key);
      return jx.jsx("button", { type: "button", "aria-pressed": on,
        onClick: () => change(on ? selected.filter((k) => k !== key) : [...selected, key]), children: text }, key);
    })
  ] }) : null;
  return { bar, selected, clear, change };
}

function ManageNoteTags$ember({ notes, storageKey, setNotes, tags, filter }) {
  const tr = useNoteText$ember();
  const jx = jsxRuntimeExports;
  const [from, pick] = reactExports.useState("");
  const [draft, setDraft] = reactExports.useState("");
  const [confirm, ask] = reactExports.useState(false);
  const apply = (to) => {
    if (!tags.has(from)) return;
    if (!editNotes$ember(storageKey, notes, setNotes, (map) => changeNoteTag$ember(map, from, to))) return;
    filter.change([...new Set(filter.selected.map((k) => k === from ? to.toLowerCase() : k).filter(Boolean))]);
    pick(""); setDraft(""); ask(false);
  };
  const manage = tr("管理个人标签", "Quản lý tag cá nhân", "Manage personal tags");
  const rename = tr("重命名", "Đổi tên", "Rename");
  return jx.jsxs("div", { className: "ember-tag-admin", children: [
    jx.jsxs("select", { "aria-label": manage, value: tags.has(from) ? from : "", onChange: (e) => {
      pick(e.target.value); setDraft(tags.get(e.target.value) || ""); ask(false);
    }, children: [
      jx.jsx("option", { value: "", children: manage }),
      [...tags].map(([key, text]) => jx.jsx("option", { value: key, children: text }, key))
    ] }),
    tags.has(from) && jx.jsxs(jsxRuntimeExports.Fragment, { children: [
      jx.jsx("input", { value: draft, maxLength: 24, "aria-label": rename, onChange: (e) => { setDraft(e.target.value); ask(false); } }),
      jx.jsx("button", { type: "button", onClick: () => apply(draft.trim()), disabled: !draft.trim() || draft.includes(",") || draft.trim() === tags.get(from), children: rename }),
      jx.jsx("button", { type: "button", onClick: () => confirm ? apply("") : ask(true),
        children: confirm ? tr("确认从所有 Mod 删除", "Xác nhận xóa khỏi mọi mod", "Confirm removal from all mods") : tr("删除", "Xóa", "Delete") })
    ] })
  ] });
}

function ModNotebook$ember({ mods, storageKey }) {
  const t2 = useT();
  const jx = jsxRuntimeExports;
  const [notes, setNotes] = useNotesState$ember(storageKey);
  const [query, setQuery] = reactExports.useState("");
  const [statusFilter, setStatusFilter] = reactExports.useState("all");
  const [limit, setLimit] = reactExports.useState(20);
  const items = reactExports.useMemo(() => (mods?.items ?? []).slice(), [mods]);
  const allTags = reactExports.useMemo(() => {
    const set = new Map();
    for (const [, r] of notes.map) for (const t of r.tags) if (!set.has(t.toLowerCase())) set.set(t.toLowerCase(), t);
    return set;
  }, [notes]);
  const filter = useNoteFilter$ember(allTags, [], () => setLimit(20));
  const filtered = items.filter((m) => {
    if (statusFilter === "enabled" && !m.enabled) return false;
    if (statusFilter === "off" && m.enabled) return false;
    const rec = notes.map.get(m.name);
    if (!noteMatches$ember(rec?.tags || [], filter.selected)) return false;
    if (query) {
      const q = query.toLowerCase();
      const hay = [m.name, ...(rec?.tags || []), rec?.note, ...(rec?.shortcuts || []).flatMap((s) => [s.label, s.chord])].join(" ").toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
  const shown = filtered.slice(0, limit);
  return jx.jsxs(Panel$1, {
    title: t2("Mod 笔记本", "Sổ tay Mod"),
    en: "NOTES",
    children: [
      notes.error ? jx.jsx("p", { className: "ember-err", role: "alert", children: t2("笔记存储不可用：", "Lưu trữ ghi chú không khả dụng: ") + notes.error }) : null,
      jx.jsxs("div", { className: "ember-notebook-bar", children: [
        jx.jsx("input", {
          type: "search",
          value: query,
          placeholder: t2("搜索名称 / 标签 / 备注", "Tìm tên / tag / ghi chú"),
          "aria-label": t2("搜索笔记", "Tìm ghi chú"),
          onChange: (e) => { setQuery(e.target.value); setLimit(20); }
        }),
        jx.jsx("div", { className: "ember-notebook-status", role: "group", "aria-label": t2("状态过滤", "Lọc trạng thái"), children:
          [["all", t2("全部", "Tất cả")],
          ["enabled", t2("已启用", "Đang bật")],
          ["off", t2("已关闭", "Đang tắt")]
        ].map(([id, label]) => jx.jsx(Btn$1, {
          size: "sm",
          variant: statusFilter === id ? "gold" : "ghost",
          "aria-pressed": statusFilter === id,
          onClick: () => { setStatusFilter(id); setLimit(20); },
          children: label
        }, id))
        })
      ] }),
      filter.bar,
      allTags.size > 0 && jx.jsx(ManageNoteTags$ember, { notes, storageKey, setNotes, tags: allTags, filter }),
      !items.length ? jx.jsx("p", { className: "dim", children: t2("没有受管 Mod。", "Không có mod được quản lý.") }) : null,
      items.length && !filtered.length ? jx.jsx("p", { className: "dim", children: t2("没有匹配的 Mod。", "Không có mod khớp.") }) : null,
      shown.map((m) => jx.jsxs("div", { className: "ember-note-row", children: [
        jx.jsxs("div", { className: "ember-note-head", children: [
          jx.jsx("b", { children: m.title || m.name }),
          jx.jsx("span", { className: "tag" + (m.enabled ? " on" : ""), children: m.enabled ? t2("已启用", "Đang bật") : t2("已关闭", "Đang tắt") })
        ] }),
        jx.jsx(ModNoteEditor$ember, { storageKey, name: m.name, notes, setNotes })
      ] }, m.name)),
      filtered.length > limit ? jx.jsx(Btn$1, {
        size: "sm",
        variant: "ghost",
        onClick: () => setLimit((n) => n + 20),
        children: t2("加载更多（剩余 ", "Tải thêm (còn ") + (filtered.length - limit) + ")"
      }) : null
    ]
  }, "notebook");
}

function ModFoldersWarning$ember() {
  const t2 = useT();
  const jx = jsxRuntimeExports;
  const [folders, setFolders] = reactExports.useState(null);
  reactExports.useEffect(() => {
    let live = true;
    (async () => {
      try {
        const v = await window.__TAURI__.core.invoke("ipc", { channel: "silver:mod-folders", args: [{}] });
        const val = v && typeof v === "object" && "value" in v ? v.value : v;
        if (live) setFolders(val && val.folders ? val.folders : null);
      } catch {
        if (live) setFolders(null);
      }
    })();
    return () => { live = false; };
  }, []);
  if (!folders) return null;
  const order = ["AuroraMods", "SilverPalaceMods", "SilverPalaceToolbox"];
  const rows = order.filter((n) => folders[n]);
  if (!rows.length) return null;
  // AuroraMods is Silvernia's own managed folder — presence alone is never a
  // warning. Warn only when an external SilverPalaceToolbox install coexists
  // with content in one of the other folders.
  const present = (n) => folders[n] && folders[n].present;
  const nonempty = (n) => present(n) && typeof folders[n].count === "number" && folders[n].count > 0;
  const inaccessible = (n) => present(n) && folders[n].error;
  const warn = present("SilverPalaceToolbox") && (nonempty("AuroraMods") || nonempty("SilverPalaceMods"));
  const fmt = (n) => {
    const f = folders[n];
    if (!present(n)) return null;
    if (inaccessible(n)) return n + " (" + t2("无法读取", "không đọc được") + ")";
    return n + " (" + (typeof f.count === "number" ? f.count : 0) + ")";
  };
  const parts = rows.map(fmt).filter(Boolean);
  if (!parts.length) return null;
  return jx.jsxs("div", { className: warn ? "ember-bisect-banner" : "ember-modfolders", role: "note", children: warn ? [
    t2("检测到外部 Mod 文件夹：", "Phát hiện thư mục mod bên ngoài: "),
    parts.join(", "),
    " — ",
    t2("可能与 MODULUS 等外部工具共用，冲突并非必然，但请留意重复加载。", "Có thể đang dùng chung với công cụ ngoài như MODULUS — không hẳn là xung đột, nhưng hãy lưu ý trùng lặp.")
  ] : [
    t2("Mod 文件夹：", "Thư mục mod: "),
    parts.join(", ")
  ] });
}
`;

// ---------------- anchors ----------------
// helpers + components land before Workspace, after modTools' injection
const WS_ANCHOR = 'function Workspace({ storageKey }) {';

// storageKey prop for the tools component (post-modTools branch text) — and
// the component signature must destructure it, otherwise the reference throws.
const TOOLS_RENDER_ANCHOR = 'jsxRuntimeExports.jsx(SpModTools$ember, { mods, change, root, disabled: toolDisabled, running: running2, session: bisectSession, persistSession: persistBisectSession })';
const TOOLS_RENDER_REPL = 'jsxRuntimeExports.jsx(SpModTools$ember, { mods, change, root, disabled: toolDisabled, running: running2, session: bisectSession, persistSession: persistBisectSession, storageKey })';

const TOOLS_SIG_ANCHOR = 'function SpModTools$ember({ mods, change, root, disabled, running, session, persistSession }) {';
const TOOLS_SIG_REPL = 'function SpModTools$ember({ mods, change, root, disabled, running, session, persistSession, storageKey }) {';

// third panel after bisect: the tools component return ends with }, "bisect") then the fragment close
const BISECT_END_ANCHOR = '}, "bisect")\n  ] });\n}\n';
const BISECT_END_REPL = '}, "bisect"),\n    jx.jsx(ModFoldersWarning$ember, {}, "modfolders"),\n    jx.jsx(ModNotebook$ember, { mods, storageKey }, "notebook")\n  ] });\n}\n';

// PakPanel editor reuse — same storage key modPrefsKey(root), so annotations
// written here are searchable in the tools notebook. Hooks are pinned to the
// top of the component (unconditional, stable order).
const PAK_FN_ANCHOR = 'function PakPanel({ mod, cards, label, disabled, busy: busy2, hotReload, onToggle, onOpen, onRemove, onAssign, onRename, onNote, onSetPriority }) {';
const PAK_FN_REPL = PAK_FN_ANCHOR + '\n  const nbRoot$ember = useStore((s) => s.status?.game?.dir);\n  const nbKey$ember = modPrefsKey(nbRoot$ember || "");\n  const [nbNotes$ember, setNbNotes$ember] = useNotesState$ember(nbKey$ember);';

const PAK_ROW_ANCHOR = '        mod.name + ":" + (mod.note ?? "")\n      ) }),';
const PAK_ROW_REPL = '        mod.name + ":" + (mod.note ?? "")\n      ) }),\n      /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, { title: t2("标签与快捷键", "Tags & phím tắt"), children: jsxRuntimeExports.jsx(ModNoteEditor$ember, { storageKey: nbKey$ember, name: mod.name, notes: nbNotes$ember, setNotes: setNbNotes$ember, compact: true }, mod.name) }),';

export const notebookRuntime = HELPERS + '\n' + COMPONENTS + '\n';

export function notebook(source) {
  let out = onceEol(source, WS_ANCHOR, notebookRuntime + WS_ANCHOR);
  out = onceEol(out, TOOLS_SIG_ANCHOR, TOOLS_SIG_REPL);
  out = onceEol(out, TOOLS_RENDER_ANCHOR, TOOLS_RENDER_REPL);
  out = onceEol(out, BISECT_END_ANCHOR, BISECT_END_REPL);
  out = onceEol(out, PAK_FN_ANCHOR, PAK_FN_REPL);
  out = onceEol(out, PAK_ROW_ANCHOR, PAK_ROW_REPL);
  return out;
}
