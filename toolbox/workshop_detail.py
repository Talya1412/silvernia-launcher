# -*- coding: utf-8 -*-
"""Full Workshop mod details inside the launcher: GameBanana / Nexus / Modulus fetchers and the detail dialog."""
import pathlib

_HERE = pathlib.Path(__file__).resolve().parent

PRELOAD_SNIPPET = (
    'workshopDetail:e=>s("silver:workshop-detail",e),'
    'workshopComments:e=>s("silver:workshop-comments",e),'
    'openExternalUrl:e=>s("silver:open-external",e),'
)


def _read(name: str) -> str:
    return (_HERE / name).read_text("utf-8").strip()


def apply_preload(pre: str) -> str:
    if 'workshopDetail:' in pre:
        return pre
    anc = 'securityStatus:'
    assert anc in pre, "workshop_detail preload anchor not found"
    return pre.replace(anc, PRELOAD_SNIPPET + anc, 1)


def apply_main(cjs: str) -> str:
    if 'silver:workshop-detail' in cjs:
        return cjs
    anc = 'n("silver:workshop-has-nexus-key",'
    assert cjs.count(anc) == 1, "workshop_detail main anchor not found"
    at = cjs.index(anc)
    assert cjs[at - 1] == ",", "workshop_detail main anchor is not part of the handler chain"
    return cjs[:at - 1] + ";\n" + _read("workshop_detail_main.js") + "\n" + cjs[at:]


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    if 'function SpWorkshopDetail(' in js:
        return js
    head = 'function WorkshopDetail({ mod, list, character, english, t: t2, choose, close, open: open2 }) {'
    assert js.count(head) == 1, "workshop_detail renderer anchor not found"
    wrapper = (
        _read("workshop_detail_ui.js").replace("\r\n", "\n").replace("\n", nl) + nl
        + 'function WorkshopDetail(props) {' + nl
        + '  return /* @__PURE__ */ jsxRuntimeExports.jsx(props.mod.gameId === "silver-palace" ? SpWorkshopDetail : WorkshopDetailBase, { ...props });' + nl
        + '}' + nl
    )
    js = js.replace(head, wrapper + head.replace('function WorkshopDetail(', 'function WorkshopDetailBase('), 1)
    auto = 'const wsAutoTr = () => { try {'
    assert js.count(auto) == 1, "workshop_detail wsAutoTr anchor not found"
    return js.replace(auto, 'const wsAutoTr = () => { if (globalThis.__SP_LANG && globalThis.__SP_LANG !== "vi") return false; try {', 1)
