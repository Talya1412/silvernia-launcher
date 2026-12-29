import { onceEol } from './anchors.mjs';
// Section C — managed-mod notebook (third tools panel), PakPanel editor reuse,
// external MODULUS coexistence warning. Injected after modTools has run, so
// anchors target the post-modTools bundle text. Exact-once guarded.
//
// Storage: localStorage[storageKey + ":notes:v1"] — a JSON array of
// {name, tags, note} records, keyed by mod.name through a Map (never plain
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
  return JSON.stringify([...map.entries()].map(([name, r]) => ({ name, tags: r.tags, note: r.note })));
}

export function parseNotes(raw) {
  const arr = JSON.parse(raw);
  if (!Array.isArray(arr)) throw new Error('bad shape');
  const map = new Map();
  for (const rec of arr) {
    if (rec && typeof rec.name === 'string' && rec.name) {
      map.set(rec.name, {
        tags: Array.isArray(rec.tags) ? rec.tags.filter((t) => typeof t === 'string').slice(0, 8) : [],
        note: typeof rec.note === 'string' ? rec.note.slice(0, 160) : ''
      });
    }
  }
  return map;
}

const HELPERS = [notesKeyFor, parseTags, serializeNotes, parseNotes].map((f) => f.toString()).join('\n');

// ---------------- injected components ----------------
const COMPONENTS = `
function loadNotesState$ember(storageKey) {
  try {
    const raw = localStorage.getItem(notesKeyFor(storageKey));
    if (!raw) return { map: new Map(), error: null };
    return { map: parseNotes(raw), error: null };
  } catch (e) {
    return { map: new Map(), error: String((e && e.message) || e) };
  }
}

// shared per-mod editor — used by the notebook panel and by PakPanel.
function ModNoteEditor$ember({ storageKey, name, notes, setNotes, compact }) {
  const t2 = useT();
  const rec = notes.map.get(name) || { tags: [], note: "" };
  // merge a single field into the freshest stored record — rapid successive
  // saves (or simultaneous editors) must never clobber each other's fields.
  const saveField = (field, value) => {
    // never overwrite notes we could not read — surface the error instead
    const fresh = loadNotesState$ember(storageKey);
    if (fresh.error) { setNotes(fresh); return; }
    const map = fresh.map;
    const cur = map.get(name) || { tags: [], note: "" };
    const next = { ...cur, [field]: value };
    if (!next.tags.length && !next.note) map.delete(name); else map.set(name, next);
    try {
      localStorage.setItem(notesKeyFor(storageKey), serializeNotes(map));
      setNotes({ map, error: null });
    } catch (e) {
      setNotes({ map: notes.map, error: String((e && e.message) || e) });
    }
  };
  return jsxRuntimeExports.jsxs("div", { className: "ember-note-editor" + (compact ? " compact" : ""), children: [
    compact && notes.error ? jsxRuntimeExports.jsx("p", { className: "ember-err", role: "alert", children: t2("笔记存储不可用：", "Lưu trữ ghi chú không khả dụng: ") + notes.error }) : null,
    jsxRuntimeExports.jsx("input", {
      className: "ember-note-tags",
      type: "text",
      defaultValue: rec.tags.join(", "),
      maxLength: 8 * 25,
      placeholder: t2("标签（逗号分隔，最多 8 个）", "Tags (phân cách bởi dấu phẩy, tối đa 8)"),
      "aria-label": t2("Mod 标签", "Tags của mod"),
      onBlur: (e) => {
        const tags = parseTags(e.target.value);
        if (tags.join("|") !== rec.tags.join("|")) saveField("tags", tags);
      },
      onKeyDown: (e) => { if (e.key === "Enter") e.target.blur(); }
    }),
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
    })
  ] });
}

function useNotesState$ember(storageKey) {
  const [notes, setNotes] = reactExports.useState(() => loadNotesState$ember(storageKey));
  reactExports.useEffect(() => {
    setNotes(loadNotesState$ember(storageKey));
  }, [storageKey]);
  return [notes, setNotes];
}

function ModNotebook$ember({ mods, storageKey }) {
  const t2 = useT();
  const jx = jsxRuntimeExports;
  const [notes, setNotes] = useNotesState$ember(storageKey);
  const [query, setQuery] = reactExports.useState("");
  const [statusFilter, setStatusFilter] = reactExports.useState("all");
  const [tagFilter, setTagFilter] = reactExports.useState(null);
  const [limit, setLimit] = reactExports.useState(20);
  const items = reactExports.useMemo(() => (mods?.items ?? []).slice(), [mods]);
  const allTags = reactExports.useMemo(() => {
    const set = new Map();
    for (const [, r] of notes.map) for (const t of r.tags) if (!set.has(t.toLowerCase())) set.set(t.toLowerCase(), t);
    return [...set.values()].sort();
  }, [notes]);
  // reset the tag filter when the last mod carrying that tag loses it —
  // otherwise the list silently empties behind a dead chip
  reactExports.useEffect(() => {
    if (tagFilter && !allTags.some((t) => t.toLowerCase() === tagFilter.toLowerCase())) setTagFilter(null);
  }, [allTags, tagFilter]);
  const filtered = items.filter((m) => {
    if (statusFilter === "enabled" && !m.enabled) return false;
    if (statusFilter === "off" && m.enabled) return false;
    const rec = notes.map.get(m.name);
    if (tagFilter && !(rec && rec.tags.some((t) => t.toLowerCase() === tagFilter.toLowerCase()))) return false;
    if (query) {
      const q = query.toLowerCase();
      const hay = (m.name + " " + (rec ? rec.tags.join(" ") + " " + rec.note : "")).toLowerCase();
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
      allTags.length ? jx.jsx("div", { className: "ember-notebook-chips", children: allTags.map((t) =>
        jx.jsx("button", {
          type: "button",
          className: "ember-chip" + (tagFilter === t ? " on" : ""),
          "aria-pressed": tagFilter === t,
          onClick: () => { setTagFilter(tagFilter === t ? null : t); setLimit(20); },
          children: t
        }, t)
      ) }) : null,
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

export function notebook(source) {
  let out = onceEol(source, WS_ANCHOR, HELPERS + '\n' + COMPONENTS + '\n' + WS_ANCHOR);
  out = onceEol(out, TOOLS_SIG_ANCHOR, TOOLS_SIG_REPL);
  out = onceEol(out, TOOLS_RENDER_ANCHOR, TOOLS_RENDER_REPL);
  out = onceEol(out, BISECT_END_ANCHOR, BISECT_END_REPL);
  out = onceEol(out, PAK_FN_ANCHOR, PAK_FN_REPL);
  out = onceEol(out, PAK_ROW_ANCHOR, PAK_ROW_REPL);
  return out;
}
