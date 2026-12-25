# -*- coding: utf-8 -*-
"""1.7.6.11 locale corrections: character/category fallbacks resolve through the Silver character
table and the i18n dictionaries, variant & collection labels follow the UI language, installed-mod
file names are marked user content, the live-reload hint uses its Vietnamese slot, and workshop
dates follow the UI locale."""


def _rep(src: str, old: str, new: str, label: str) -> str:
    assert src.count(old) == 1, f"locale_fixes anchor {label}: {src.count(old)}"
    return src.replace(old, new, 1)


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'spCatName(mod.characterName' in js:
        return js

    js = _rep(js,
        'matchedChar ? lang === "en" ? matchedChar.name.en : matchedChar.name.zh : mod.characterName',
        'matchedChar ? (lang === "zh" ? matchedChar.name.zh : matchedChar.name.en) : spCatName(mod.characterName, lang)',
        "ws-card-char")

    js = _rep(js,
        'card?.name[loc] || (lang === "en" && mod.characterName === "功能" ? "Chức năng" : mod.characterName)',
        'card?.name[loc] || spCatName(mod.characterName, lang)',
        "shelf characterName")

    assert js.count('mod.author && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [') == 2, "locale_fixes anchor card author ugc"
    js = js.replace(
        'mod.author && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [',
        'mod.author && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { "data-ugc": true, children: [')

    js = _rep(js,
        '/* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: character || mod.characterName || t2("创意工坊", "Kho mod") }),',
        '/* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: spCatName(character || mod.characterName, globalThis.__SP_LANG) || t2("创意工坊", "Kho mod") }),',
        "detail base head")

    js = _rep(js,
        '    const text = (wsAutoTr() && m.variantVi) || m.variantName || (wsAutoTr() && m.nameVi) || m.name;',
        '    const text = spVariantLabel(m, mod, members, globalThis.__SP_LANG);',
        "variant label")

    js = _rep(js,
        'name: splitVersion((wsAutoTr() && mod.collectionVi) || mod.collectionName || (wsAutoTr() && mod.nameVi) || mod.name).base || t2("合集", "Bộ sưu tập"),',
        'name: splitVersion(spCollectionLabel(mod, members, globalThis.__SP_LANG)).base || t2("合集", "Bộ sưu tập"),',
        "collection name")

    hint_old = 't2(hint.zh, hint.en)'
    assert js.count(hint_old) == 2, f"locale_fixes anchor reload hint: {js.count(hint_old)}"
    js = js.replace(hint_old, 't2(hint.zh, hint.vi)')

    js = _rep(js,
        'children: it.name }),',
        '"data-ugc": true, children: it.name }),',
        "installed name ugc")

    js = _rep(js,
        '(it.folder || mj?.author || um.note) && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { fontSize: "11px", color: "rgba(229,213,183,0.68)", paddingLeft: "22px" }, children: [',
        '(it.folder || mj?.author || um.note) && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { "data-ugc": true, style: { fontSize: "11px", color: "rgba(229,213,183,0.68)", paddingLeft: "22px" }, children: [',
        "installed folder ugc")

    js = _rep(js,
        'mod.updatedAt && /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: mod.updatedAt.slice(0, 10) })',
        'mod.updatedAt && /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: new Date(mod.updatedAt.replace(" ", "T")).toLocaleDateString(globalThis.__SP_LOC(globalThis.__SP_LANG)) })',
        "detail base date")

    js = _rep(js,
        '/* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: mod.updatedAt?.slice(0, 10) })',
        '/* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: mod.updatedAt ? new Date(mod.updatedAt.replace(" ", "T")).toLocaleDateString(globalThis.__SP_LOC(globalThis.__SP_LANG)) : "" })',
        "card date")

    tog_sig = None
    for eol in ("\n", "\r\n"):
        cand = 'function Toggle$1({' + eol + '  checked,' + eol + '  onChange,' + eol + '  disabled,' + eol + '  busy: busy2,' + eol + '  label' + eol + '})'
        if cand in js:
            tog_sig = (cand, eol)
            break
    if 'ugc' not in js.split('function Toggle$1({')[1][:200]:
        assert tog_sig, "locale_fixes anchor toggle sig"
        cand, eol = tog_sig
        js = js.replace(cand, cand.replace('  label' + eol, '  label,' + eol + '  ugc' + eol), 1)
        aria = '"aria-label": label,' + eol + '      disabled,'
        assert js.count(aria) == 1, f"locale_fixes anchor toggle aria: {js.count(aria)}"
        js = js.replace(aria, '"aria-label": label,' + eol + '      "data-ugc": ugc || void 0,' + eol + '      disabled,', 1)

    js = js.replace('label: titleOf$1(mod)', 'label: titleOf$1(mod), ugc: true')
    js = js.replace('label: it.name', 'label: it.name, ugc: true')

    js = js.replace(
        'jsxRuntimeExports.jsx("strong", { children: sets.title(mod) || titleOf$1(mod) })',
        'jsxRuntimeExports.jsx("strong", { "data-ugc": true, children: sets.title(mod) || titleOf$1(mod) })')

    js = _rep(js,
        'jsxRuntimeExports.jsxs("button", { type: "button", title: mod.note ? titleOf$1(mod) + "\\n" + mod.note : titleOf$1(mod), onClick: () => inspect(mod), children: [',
        'jsxRuntimeExports.jsxs("button", { type: "button", "data-ugc": true, title: mod.note ? titleOf$1(mod) + "\\n" + mod.note : titleOf$1(mod), onClick: () => inspect(mod), children: [',
        "grid title button ugc")

    js = _rep(js,
        'jsxRuntimeExports.jsxs("button", { type: "button", className: "sw-card-cover", "aria-label": t2("查看", "Kiểm tra") + " " + titleOf$1(mod), onClick: () => inspect(mod), children: [',
        'jsxRuntimeExports.jsxs("button", { type: "button", "data-ugc": true, className: "sw-card-cover", "aria-label": t2("查看", "Kiểm tra") + " " + titleOf$1(mod), onClick: () => inspect(mod), children: [',
        "cover button ugc")

    js = _rep(js,
        'sets.picker(mod) ?? /* @__PURE__ */ jsxRuntimeExports.jsxs("small", { children: [',
        'sets.picker(mod) ?? /* @__PURE__ */ jsxRuntimeExports.jsxs("small", { "data-ugc": true, children: [',
        "list stem small ugc")

    js = _rep(js,
        'jsxRuntimeExports.jsx("button", { className: "spw-title", title, onClick: () => select(mod.id), children: title })',
        'jsxRuntimeExports.jsx("button", { className: "spw-title", "data-ugc": (mod.catalogSource || "modulus") !== "modulus" ? true : void 0, title, onClick: () => select(mod.id), children: title })',
        "origin title ugc")

    js = _rep(js,
        'jsxRuntimeExports.jsxs("button", { className: "spw-open", onClick: () => select(mod.id), "aria-label": title, children: [',
        'jsxRuntimeExports.jsxs("button", { className: "spw-open", "data-ugc": (mod.catalogSource || "modulus") !== "modulus" ? true : void 0, onClick: () => select(mod.id), "aria-label": title, children: [',
        "origin cover ugc")

    return js
