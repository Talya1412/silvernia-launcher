function SpLangSwitcher() {
  const lang = useStore$1((s) => s.lang);
  const [open, setOpen] = reactExports.useState(false);
  const wrapRef = reactExports.useRef(null);
  const triggerRef = reactExports.useRef(null);
  const optionRefs = reactExports.useRef([]);
  const listId = reactExports.useId();
  reactExports.useEffect(() => {
    if (!open) return;
    const onDown = (e) => { if (wrapRef.current && !wrapRef.current.contains(e.target)) setOpen(false); };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);
  const pick = (code) => {
    triggerRef.current?.focus();
    setOpen(false);
    try { localStorage.setItem("silvernia.ui.language", code); } catch {}
    globalThis.__SP_APPLY_HTML_LANG?.(code);
    useStore$1.getState().setLang(code);
    useStore.getState().setLang(code);
    void window.silver?.setLang?.(code);
    void window.toolbox?.setLang?.(code);
  };
  const opts = [
    { code: "en", short: "EN", label: "English" },
    { code: "vi", short: "VI", label: "Tiếng Việt" },
    { code: "zh", short: "中文", label: "简体中文" }
  ];
  const cur = opts.find((o) => o.code === lang) || opts[0];
  const selected = opts.indexOf(cur);
  reactExports.useLayoutEffect(() => {
    if (open) optionRefs.current[selected]?.focus();
  }, [open, selected]);
  const handleKey = (e) => {
    const key = e.key;
    if (!open) {
      if (key !== "ArrowDown" && key !== "ArrowUp") return;
      e.preventDefault(); e.stopPropagation(); setOpen(true); return;
    }
    if (key === "Escape" || key === "Tab") {
      // Restore the trigger before native Tab traversal; never cancel Tab.
      if (key === "Escape") { e.preventDefault(); e.stopPropagation(); }
      triggerRef.current?.focus(); setOpen(false); return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(key)) return;
    e.preventDefault(); e.stopPropagation();
    const i = optionRefs.current.indexOf(document.activeElement);
    const at = i === -1 ? selected : i;
    const n = opts.length;
    const next = key === "Home" ? 0 : key === "End" ? n - 1 : (at + (key === "ArrowDown" ? 1 : n - 1)) % n;
    optionRefs.current[next]?.focus();
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
    ref: wrapRef,
    className: "sp-lang-dd",
    onKeyDown: handleKey,
    onBlur: (e) => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); },
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
        type: "button",
        className: `sp-lang-btn ${open ? "is-open" : ""}`,
        ref: triggerRef,
        "aria-haspopup": "listbox",
        "aria-controls": open ? listId : undefined,
        "aria-expanded": open,
        "aria-label": globalThis.__SP_TR(lang, "切换界面语言", "Ngôn ngữ giao diện"),
        title: cur.label,
        onClick: () => setOpen((v) => !v),
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Globe, { size: 12 }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: cur.short }),
          /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronDown, { size: 11, className: `sp-lang-chev ${open ? "is-open" : ""}` })
        ]
      }),
      open && /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
        className: "sp-lang-menu",
        role: "listbox",
        id: listId,
        "aria-label": globalThis.__SP_TR(lang, "切换界面语言", "Ngôn ngữ giao diện"),
        children: opts.map((o, i) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
          type: "button",
          role: "option",
          tabIndex: -1,
          ref: (node) => { optionRefs.current[i] = node; },
          "aria-selected": cur.code === o.code,
          className: `sp-lang-opt ${cur.code === o.code ? "on" : ""}`,
          onClick: () => pick(o.code),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-lang-code", children: o.short }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-lang-name", children: o.label }),
            cur.code === o.code && /* @__PURE__ */ jsxRuntimeExports.jsx(Check, { size: 12 })
          ]
        }, o.code))
      })
    ]
  });
}
