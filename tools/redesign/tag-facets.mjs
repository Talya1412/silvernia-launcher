import { onceEol } from './anchors.mjs';

// The upstream tag catalogue uses name as identity, not its localized label.
// Workshop titles can differ from (or collide with) the installed PAK name.
export function noteFacets$ember(items, map, installed, lang) {
  const tags = new Map();
  const byMod = new Map();
  for (const item of items) {
    const mod = installed ? item.mod : item;
    const name = installed ? installed[String(mod.id)]?.modName : mod.name;
    const row = new Set();
    const add = (text, label) => {
      if (typeof text !== 'string' || !text.trim()) return;
      const key = text.trim().toLowerCase();
      row.add(key);
      if (!tags.has(key)) tags.set(key, label || text.trim());
    };
    if (installed) {
      for (const t of mod.tags ?? []) {
        if (typeof t === 'string') add(t);
        else if (t) add(t.name || t.nameEn, lang === 'vi' ? t.nameVi || t.nameEn : lang === 'en' ? t.nameEn : null);
      }
    }
    if (name) for (const tag of map.get(name)?.tags ?? []) add(tag);
    byMod.set(mod, row);
  }
  return { tags, byMod };
}

const RUNTIME = `${noteFacets$ember}
function useModFacets$ember(items, initial, installed, enabled = true) {
  const root = useStore((s) => s.status?.game?.dir);
  const lang = useStore((s) => s.lang);
  const storageKey = enabled ? modPrefsKey(root || "") : null;
  const [notes, setNotes] = useNotesState$ember(storageKey);
  const { tags, byMod } = reactExports.useMemo(() =>
    noteFacets$ember(enabled ? items : [], notes.map, installed, lang),
    [items, notes.map, installed, lang, enabled]);
  const filter = useNoteFilter$ember(tags, initial);
  const matches = reactExports.useCallback((mod) => !enabled || filter.selected.every((key) => byMod.get(mod)?.has(key)),
    [enabled, byMod, filter.selected]);
  return { ...filter, matches, notes, setNotes, storageKey };
}
`;

// preview.3 after notebook(). Keep the existing search, sort and status
// semantics; in particular, don't filter the backing array of useModList:
// it tracks activation/selection by name across renders.
export function tagFacets(source) {
  let out = source;
  function replace(anchor, text) { out = onceEol(out, anchor, text); }
  function before(anchor, text) { replace(anchor, text + '\n  ' + anchor); }
  function bar(anchor) { before(anchor, 'modTags$ember.bar,'); }

  before('function Workspace({ storageKey }) {', RUNTIME);
  before('const list = all.map((card) => {', 'const modTags$ember = useModFacets$ember(items);');
  replace('visible: matches(card, query) || featureMatch || group.some((i) => [i.name, i.stem, i.label, i.note].join(" ").toLowerCase().includes(search))',
    `visible: !modTags$ember.selected.length && (matches(card, query) || featureMatch) ||
        group.some((i) => modTags$ember.matches(i) && (matches(card, query) || featureMatch ||
          [i.name, i.stem, i.label, i.note].join(" ").toLowerCase().includes(search)))`);
  bar('            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-filter-row", children: [');
  for (const component of ['SilverCharacterMods', 'SilverUtilityMods']) {
    const anchor = `${component},\n          {\n            initialName: localFocus?.name,`;
    replace(anchor, anchor + '\n            initialNoteTags: localFocus ? [] : modTags$ember.selected,');
  }

  replace('function useModList(items, { azurDir, scope, view,', 'function useModList(items, { matchesNoteTags, azurDir, scope, view,');
  replace('const visible = items.filter((m) => (status === "all" || status === "enabled" === m.enabled)',
    'const visible = items.filter((m) => matchesNoteTags(m) && (status === "all" || status === "enabled" === m.enabled)');
  for (const [seam, args] of [
    ['const { visible, selected, inspect, cancelFollow, toggle, working, actions: actions2, body, compare } = useModList(mods, {', 'mods, props.initialNoteTags'],
    ['const { visible, selected: pak, inspect, setChoice, cancelFollow, toggle, working, actions: actions2, body } = useModList(items, {', 'items, props.initialNoteTags'],
    ['const { selected, inspect, toggle, working, visible, actions: actions2, body, compare } = useModList(subset, {', 'items, [], null, game2 === "silver"']
  ]) {
    replace(seam, `const modTags$ember = useModFacets$ember(${args});\n  ${seam}\n    matchesNoteTags: modTags$ember.matches,`);
  }
  bar('              /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sw-toolbar", children: [');
  replace('const filtered = query.trim().length > 0 || status !== "all";',
    'const filtered = modTags$ember.selected.length > 0 || query.trim().length > 0 || status !== "all";');
  before('setQuery("");\n                setStatus("all");', 'modTags$ember.clear();');
  before('/* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sw-inspector-actions", children: [',
    `jsxRuntimeExports.jsx(ModNoteEditor$ember, {
      name: selected.name, compact: true, storageKey: modTags$ember.storageKey,
      notes: modTags$ember.notes, setNotes: modTags$ember.setNotes
    }, selected.name),`);
  bar('!!items.length && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sw-filters spl-order", children: actions2 })');
  bar('/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "so-list sw-canvas-body", ref: body,');
  before('shortcuts2(detail),', `game2 === "silver" && modTags$ember.notes.map.get(detail.name)?.shortcuts?.map(({ chord, label }, i) =>
          jsxRuntimeExports.jsx("small", { children: label ? label + " · " + chord : chord }, i)),`);

  // Feed the tagged source slice into the original list memo. This leaves
  // both weekly sorting's dependency list and its comparator independent.
  replace('const entries = reactExports.useMemo(() => allEntries.filter(({ mod }) => sourceFilter',
    'const sourceEntries$ember = reactExports.useMemo(() => allEntries.filter(({ mod }) => sourceFilter');
  replace('[allEntries, sourceFilter]);', `[allEntries, sourceFilter]);
  const modTags$ember = useModFacets$ember(sourceEntries$ember, [], installed);
  const entries = reactExports.useMemo(() => sourceEntries$ember.filter(({ mod }) => modTags$ember.matches(mod)),
    [sourceEntries$ember, modTags$ember.matches]);
  reactExports.useEffect(() => { setVisibleCount(24); }, [modTags$ember.selected]);`);
  replace('const filtered = onlyUpdates || sourceFilter', 'const filtered = modTags$ember.selected.length > 0 || onlyUpdates || sourceFilter');
  before('setSourceFilter("all");', 'modTags$ember.clear();');
  bar('/* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-char-box", children: [');
  return out;
}
