# -*- coding: utf-8 -*-
"""Workshop UX & performance upgrades:
1. Eliminate tab-open hitch: memoized filtering/sorting + progressive 24-card
   rendering with IntersectionObserver + async image decoding (pairs with CSS
   removal of per-card GPU backdrop-filter in pack.py).
2. Scalable character picker designed for 20-150+ characters: wrapped top-10
   quick chips sorted by mod count, inline search input, active chip clear,
   and expandable scrollable grid.
"""


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'const [charQuery, setCharQuery]' in js:
        return js

    # 1. Remove wheel-scroll hijack on removed horizontal strip & add scalable states
    old_states = '  const [popular, sort] = reactExports.useState(false);\n  const [selected, select] = reactExports.useState(initialMod);\n  const strip = reactExports.useRef(null);\n  reactExports.useEffect(() => {\n    void syncWorkshop();\n    const row = strip.current;\n    const scroll = (e) => {\n      if (e.deltaX || !e.deltaY) return;\n      const before = row.scrollLeft;\n      row.scrollLeft += e.deltaY;\n      if (row.scrollLeft !== before) e.preventDefault();\n    };\n    row.addEventListener("wheel", scroll, { passive: false });\n    return () => row.removeEventListener("wheel", scroll);\n  }, []);'
    new_states = '''  const [popular, sort] = reactExports.useState(false);
  const [selected, select] = reactExports.useState(initialMod);
  const [charQuery, setCharQuery] = reactExports.useState("");
  const [charOpen, setCharOpen] = reactExports.useState(false);
  const [visibleCount, setVisibleCount] = reactExports.useState(24);
  const moreRef = reactExports.useRef(null);
  reactExports.useEffect(() => { void syncWorkshop(); }, []);'''
    old_states_nl = old_states.replace("\n", nl)
    assert old_states_nl in js, "workshop_ux states anchor not found"
    js = js.replace(old_states_nl, new_states.replace("\n", nl), 1)

    # 2. Memoize list, charCounts, characters2 & progressive slice
    old_list = '  const entries = reactExports.useMemo(() => allEntries.filter(({ mod }) => sourceFilter === "all" ? !mod.dupOfModulus : (mod.catalogSource || "modulus") === sourceFilter), [allEntries, sourceFilter]);\n  const list = entries.filter(({ mod, card }) => (!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all")).sort(({ mod: a }, { mod: b }) => (popular ? b.downloadCount - a.downloadCount : (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "")) || b.id - a.id);\n  const sets = useWorkshopSets(list.map((e) => e.mod));'
    new_list = '''  const entries = reactExports.useMemo(() => allEntries.filter(({ mod }) => sourceFilter === "all" ? !mod.dupOfModulus : (mod.catalogSource || "modulus") === sourceFilter), [allEntries, sourceFilter]);
  const list = reactExports.useMemo(() => entries.filter(({ mod, card }) => (!onlyUpdates || noticeBadge(badges, mod.id)) && (target === "all" || target === card?.id) && matchesWorkshopMod(mod, query, "all")).sort(({ mod: a }, { mod: b }) => (popular ? b.downloadCount - a.downloadCount : (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "")) || b.id - a.id), [entries, onlyUpdates, badges, target, query, popular]);
  const listMods = reactExports.useMemo(() => list.map((e) => e.mod), [list]);
  const sets = useWorkshopSets(listMods);
  reactExports.useEffect(() => { setVisibleCount(24); }, [sourceFilter, target, query, onlyUpdates, popular]);
  const totalCards = sets.cards.length;
  const shownCards = reactExports.useMemo(() => sets.cards.slice(0, visibleCount), [sets.cards, visibleCount]);
  reactExports.useEffect(() => {
    const el = moreRef.current;
    if (!el || visibleCount >= totalCards || typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver((ents) => {
      if (ents.some((en) => en.isIntersecting)) setVisibleCount((c) => Math.min(totalCards, c + 24));
    }, { rootMargin: "320px" });
    io.observe(el);
    return () => io.disconnect();
  }, [visibleCount, totalCards]);'''
    old_list_nl = old_list.replace("\n", nl)
    assert old_list_nl in js, "workshop_ux list anchor not found"
    js = js.replace(old_list_nl, new_list.replace("\n", nl), 1)

    old_chars = '  const characters2 = catalog$1.filter((c) => entries.some((e) => e.card === c) || c.id === target);'
    new_chars = '''  const charCounts = reactExports.useMemo(() => {
    const m = new Map();
    for (const e of entries) {
      if (!e.card) continue;
      m.set(e.card.id, (m.get(e.card.id) || 0) + 1);
    }
    return m;
  }, [entries]);
  const characters2 = reactExports.useMemo(() => {
    return catalog$1
      .filter((c) => (charCounts.get(c.id) || 0) > 0 || c.id === target)
      .sort((a, b) => (charCounts.get(b.id) || 0) - (charCounts.get(a.id) || 0) || String(a.name[loc] || "").localeCompare(String(b.name[loc] || "")));
  }, [charCounts, target, loc]);
  const filteredChars = reactExports.useMemo(() => {
    const q = charQuery.trim().toLowerCase();
    if (!q) return characters2;
    return characters2.filter((c) => String(c.name[loc] || "").toLowerCase().includes(q) || String(c.name.en || "").toLowerCase().includes(q) || String(c.id || "").toLowerCase().includes(q));
  }, [characters2, charQuery, loc]);
  const charExpanded = charOpen || !!charQuery.trim();
  const quickChars = reactExports.useMemo(() => {
    const top = characters2.slice(0, 9);
    if (target !== "all" && !top.some((c) => c.id === target)) {
      const sel = characters2.find((c) => c.id === target);
      if (sel) return [sel, ...top.slice(0, 8)];
    }
    return top;
  }, [characters2, target]);
  const activeCharObj = target !== "all" ? characters2.find((c) => c.id === target) : null;'''
    assert old_chars in js, "workshop_ux chars anchor not found"
    js = js.replace(old_chars, new_chars.replace("\n", nl), 1)

    # 3. Replace horizontal .spw-strip with scalable searchable multi-row picker
    old_strip = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-strip", ref: strip, children: [
        (onlyUpdates || badges) && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { "aria-pressed": onlyUpdates, onClick: () => setOnlyUpdates(!onlyUpdates), children: [
          t2("仅看更新", "Chỉ bản cập nhật"),
          onlyUpdates && /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 12 })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("button", { "aria-pressed": target === "all", onClick: () => filter("all"), children: t2("全部角色", "Mọi nhân vật") }),
        characters2.map((card) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { "aria-pressed": target === card.id, onClick: () => filter(card.id), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Art, { card }),
          card.name[loc]
        ] }, card.id))
      ] })'''
    new_strip = '''      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-char-box", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-char-bar", children: [
          (onlyUpdates || badges) && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `spw-char-pill ${onlyUpdates ? "on" : ""}`, "aria-pressed": onlyUpdates, onClick: () => setOnlyUpdates(!onlyUpdates), children: [
            t2("仅看更新", "Chỉ bản cập nhật"),
            onlyUpdates && /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 12 })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `spw-char-pill ${target === "all" ? "on" : ""}`, "aria-pressed": target === "all", onClick: () => filter("all"), children: [
            "Mọi nhân vật",
            /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: entries.length })
          ] }),
          activeCharObj && !charExpanded && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spw-char-pill on", onClick: () => filter("all"), title: "Bỏ lọc nhân vật", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(Art, { card: activeCharObj }),
            activeCharObj.name[loc],
            /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: charCounts.get(activeCharObj.id) || 0 }),
            /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 11 })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("label", { className: "spw-char-search", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx(Search, { size: 12 }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("input", {
              value: charQuery,
              onChange: (e) => setCharQuery(e.target.value),
              placeholder: `Tìm nhân vật (${characters2.length})…`,
              "aria-label": "Tìm nhân vật"
            }),
            charQuery && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", onClick: () => setCharQuery(""), "aria-label": "Xóa tìm nhân vật", children: /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 11 }) })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `spw-char-toggle ${charExpanded ? "on" : ""}`, "aria-expanded": charExpanded, onClick: () => { if (charQuery) setCharQuery(""); setCharOpen((v) => !v); }, children: [
            charExpanded ? "Thu gọn" : `Tất cả (${characters2.length})`,
            charExpanded ? /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronUp, { size: 13 }) : /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronDown, { size: 13 })
          ] })
        ] }),
        charExpanded ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-char-grid", children: filteredChars.length ? filteredChars.map((card) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `spw-char-tile ${target === card.id ? "on" : ""}`, "aria-pressed": target === card.id, onClick: () => { filter(card.id); setCharOpen(false); }, children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Art, { card }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: card.name[loc] }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: charCounts.get(card.id) || 0 })
        ] }, card.id)) : /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-char-empty", children: "Không tìm thấy nhân vật phù hợp" }) }) : /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-char-quick", children: quickChars.map((card) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: `spw-char-pill ${target === card.id ? "on" : ""}`, "aria-pressed": target === card.id, onClick: () => filter(card.id), children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Art, { card }),
          card.name[loc],
          /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: charCounts.get(card.id) || 0 })
        ] }, card.id)) })
      ] })'''
    old_strip_nl = old_strip.replace("\n", nl)
    assert old_strip_nl in js, "workshop_ux spw-strip anchor not found"
    js = js.replace(old_strip_nl, new_strip.replace("\n", nl), 1)

    # 4. Render progressive shownCards + decoding="async" + IntersectionObserver sentinel
    old_grid_map = 'list.length ? /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-grid", children: sets.cards.map(({ key: key2, mod, members }) => {'
    new_grid_map = 'list.length ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [/* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spw-grid", children: shownCards.map(({ key: key2, mod, members }) => {'
    assert old_grid_map in js, "workshop_ux grid map anchor not found"
    js = js.replace(old_grid_map, new_grid_map, 1)

    old_img = 'src: mod.imageUrl, alt: "", loading: "lazy", referrerPolicy: "no-referrer"'
    new_img = 'src: mod.imageUrl, alt: "", loading: "lazy", decoding: "async", referrerPolicy: "no-referrer"'
    assert old_img in js, "workshop_ux img anchor not found"
    js = js.replace(old_img, new_img, 1)

    old_grid_end = '        /* @__PURE__ */ jsxRuntimeExports.jsx(Downloads, { mod })\n      ] }, key2);\n    }) }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Panel$1, { children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-empty"'
    new_grid_end = '''        /* @__PURE__ */ jsxRuntimeExports.jsx(Downloads, { mod })
      ] }, key2);
    }) }), totalCards > visibleCount && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { ref: moreRef, className: "spw-more-wrap", children: /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spw-more-btn", onClick: () => setVisibleCount((c) => Math.min(totalCards, c + 24)), children: `Hiển thị ${Math.min(visibleCount, totalCards)} / ${totalCards} mod · Xem thêm (+${Math.min(24, totalCards - visibleCount)})` }) })] }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Panel$1, { children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spw-empty"'''
    old_grid_end_nl = old_grid_end.replace("\n", nl)
    assert old_grid_end_nl in js, "workshop_ux grid end anchor not found"
    js = js.replace(old_grid_end_nl, new_grid_end.replace("\n", nl), 1)

    return js
