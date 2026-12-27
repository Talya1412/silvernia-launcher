# -*- coding: utf-8 -*-
"""Full 3-language i18n (English default, Tiếng Việt, 中文) with Windows locale auto-detection.

Architecture (zero-risk, single source of truth):
- Keeps all existing t2(zh, vi) / N(zh, vi) call sites untouched (slot 1 = zh, slot 2 = vi).
- Injects official upstream Silver Palace Toolbox v1.7.6 English dictionary (`i18n_en.json`)
  plus English entries for all Silvernia custom panels as `globalThis.__SP_EN`.
- Upgrades main & renderer language schemas/selectors to support "en" | "vi" | "zh":
    zh -> zh
    vi -> vi
    en -> __SP_EN[zh] ?? vi
- First-launch default follows Windows locale: zh* -> "zh", vi* -> "vi", everything else -> "en".
- Adds a compact Liquid Glass `EN | VI | 中文` segmented pill in TitleBar synced with
  localStorage("silvernia.ui.language"), both Zustand stores, main config, and <html lang>.
"""
import hashlib
import json
import pathlib
import re

_HERE = pathlib.Path(__file__).resolve().parent

# English translations for Silvernia-custom UI panels (wrapped in t2(zh, vi) below).
CUSTOM_EN = {
    # TitleBar / Sidebar / About / Lang switch
    "软件更新": "Updates",
    "切换界面语言": "Switch language",
    "导航": "MENU",
    "系统": "SYSTEM",
    "开": "On",
    "关": "Off",
    # ReShadeFpsOsdPanel
    "显示游戏内 FPS": "In-Game FPS Overlay",
    "已保存": "Saved",
    "默认": "Reset",
    "启动时显示 FPS": "Show FPS on Launch",
    "直接写入 ReShade.ini [OVERLAY] — 游戏内真实生效（不再使用旧版 [FGStats]）。": "Writes directly to ReShade.ini [OVERLAY] — works live in-game (replaces legacy [FGStats]).",
    "快速样式": "Quick Preset",
    "完整": "Full",
    "简洁": "Compact",
    "极简": "Minimal",
    "显示角落": "Screen Corner",
    "左上": "Top Left",
    "右上": "Top Right",
    "左下": "Bottom Left",
    "右下": "Bottom Right",
    "FPS 字号 (FPSScale)": "FPS Scale (FPSScale)",
    "文字颜色与透明度": "Text Color & Opacity",
    "实时预览": "Live Preview",
    "未绑定": "Unbound",
    "已关闭浮窗 — 在游戏内按快捷键开启": "Overlay off — press your hotkey in-game to show it",
    "已保存截图": "Screenshot saved",
    "已切换滤镜": "Preset switched",
    "帧时间 (ms)": "Frame Time (ms)",
    "时钟": "Clock",
    "时钟 (HH:MM)": "Clock (HH:MM)",
    "时钟 (HH:MM:SS)": "Clock (HH:MM:SS)",
    "切换 HH:MM": "Switch to HH:MM",
    "显示秒数": "Show Seconds",
    "滤镜名称": "Preset Name",
    "切换滤镜提示": "Preset Switch Toast",
    "截图提示": "Screenshot Toast",
    "固定 DPI": "No DPI Scaling",
    "游戏内开关 FPS 热键": "Toggle FPS Hotkey",
    "默认 Ctrl+F10（避开 F1–F7、F8–F12 和 Insert）。": "Default Ctrl+F10 (avoids F1–F7, F8–F12, and Insert).",
    "开关帧时间热键（可选）": "Toggle Frame Time Hotkey (Optional)",
    "不需要可留空，按 Backspace 清除。": "Leave empty if unused. Press Backspace to clear.",
    "银白金": "Silvernia Gold",
    "象牙白": "Ivory White",
    "翡翠绿": "Mint Green",
    "冰川蓝": "Ice Blue",
    "烈焰橙": "Ember Orange",
    "已应用「完整」FPS 样式。": "Applied Full FPS overlay preset.",
    "已应用「简洁」FPS 样式。": "Applied Compact FPS overlay preset.",
    "已应用「极简」FPS 样式。": "Applied Minimal FPS overlay preset.",
    "已恢复默认 FPS 设置（Ctrl+F10）。": "Reset FPS overlay to defaults (Ctrl+F10).",
    "已更新 FPS 开关热键。": "Updated FPS toggle hotkey.",
    "已清除 FPS 开关热键。": "Cleared FPS toggle hotkey.",
    "已更新帧时间开关热键。": "Updated frame time toggle hotkey.",
    "已清除帧时间开关热键。": "Cleared frame time toggle hotkey.",
    "无法保存 FPS 设置。": "Could not save FPS overlay settings.",
    # Workshop character picker & progressive grid
    "全部角色": "All Characters",
    "搜索角色": "Search characters",
    "清除角色搜索": "Clear character search",
    "取消角色筛选": "Clear character filter",
    "收起": "Collapse",
    "未找到匹配角色": "No matching characters",
    # HotkeyAvoidGuide
    "不推荐设置的按键与冲突提示": "Keys to Avoid & Conflict Guide",
    "绝对避免 — Silver Palace 系统按键": "Strictly Avoid — Silver Palace System Keys",
    "游戏直接用于操作与拍照（F6 = 拍照模式）。重复绑定会导致按键失效或误开菜单。": "Used directly for gameplay and Photo Mode (F6). Rebinding them breaks controls or opens game menus.",
    "不推荐 — 与工坊 Mod 冲突或按键冷门": "Avoid — Conflicts with Workshop Mods & Laptop Layouts",
    "11+ 个衣橱 Mod 占用 F7（Bentham-Braless、MuninMenu…）。Insert 易撞 ReShade 默认键且许多笔记本缺失。": "F7 is used by 11+ wardrobe mods (Bentham-Braless, MuninMenu…). Insert conflicts with ReShade defaults and is missing on many laptops.",
    "推荐使用的安全按键": "Recommended Safe Keys",
    "工具箱默认：End（DLSS5 NR）、F12/F10（热重载/强刷）、Alt+O（Mod 浮窗）、F9/F11/F8（FreeCam & Anti-Dither）、Home（ReShade 面板）。": "Safe defaults: End (DLSS5 NR), F12/F10 (Hot Reload), Alt+O (Mod Overlay), F9/F11/F8 (FreeCam & Anti-Dither), Home (ReShade).",
    # GeminiTranslateRow
    "Gemini AI 翻译（已启用）": "Gemini AI Translate (Enabled)",
    "Gemini AI 翻译（可选）": "Gemini AI Translate (Optional)",
    "粘贴 Google AI Studio 免费 API Key（gemini-2.5-flash-lite）以获得更自然的翻译；留空则使用快速内建翻译。": "Paste a free Google AI Studio API key (gemini-2.5-flash-lite) for smoother mod translations; leave empty for fast built-in translation.",
    "已保存 Key（输入以更换）": "Key saved (enter new to replace)",
    "保存": "Save",
    "删除": "Delete",
    "已保存 Gemini API Key！": "Saved Gemini API key!",
    "已清除 Gemini Key。": "Cleared Gemini API key.",
    # AdvancedBootProxyPanel
    "启动参数与备用 Proxy DLL": "Launch Args & Backup Proxy DLL",
    "启动参数 (Launch Args)": "Launch Arguments",
    "适用于 Steam / Epic / FastLaunch（自动过滤危险字符）。留空使用默认。": "Applies to Steam / Epic / FastLaunch (unsafe tokens stripped). Leave empty for defaults.",
    "仅在 dbghelp.dll / winmm.dll / version.dll 间切换。保护 dwmapi.dll (UE4SS)、xinput1_4.dll (越南语汉化) 与 d3d12.dll (ReShade)。": "Switches safely among dbghelp.dll / winmm.dll / version.dll. Protects dwmapi.dll (UE4SS), xinput1_4.dll (ViMod), and d3d12.dll (ReShade).",
    "未检测到": "not found",
    "第三方": "Third-party",
    "空": "Empty",
    "UE4SS（受保护）": "UE4SS (protected)",
    "ViMod（受保护）": "ViMod (protected)",
    "ReShade（受保护）": "ReShade (protected)",
    # Misc
    "功能": "Utility",
    "刚刚": "just now",
    "暂无备注": "No note",
    # Kickers / Panel tags
    "CHẨN ĐOÁN": "DIAGNOSTICS",
    "CẬP NHẬT": "UPDATES",
    "ĐỒ HỌA": "GRAPHICS",
    "诊断": "DIAGNOSTICS",
    "更新": "UPDATES",
    "画质": "GRAPHICS",
    "日志": "LOG",
    "组件": "COMPONENTS",
    "模组库": "MOD LIBRARY",
    "工坊": "WORKSHOP",
    "加载器": "LOADER",
    "筛选": "FILTERS",
    "角色": "CHARACTERS",
    "模组加载器": "MOD LOADER",
    "库": "LIBRARY",
    "实验性": "EXPERIMENTAL",
    "显卡包": "GPU PACK",
    "模式": "MODE",
    "自动应用": "AUTO-APPLY",
    "参数": "PARAMETERS",
    "颜色滤镜": "COLOR FILTERS",
    "调色": "COLOR GRADING",
    "预设库": "PRESETS",
    "配置库": "PRESET LIBRARY",
    "模组控制": "MOD CONTROLS",
    "浮窗": "OVERLAY",
    "快捷键": "HOTKEYS",
    "恢复": "RESTORE",
    "备份": "BACKUP",
    "应用": "APP",
    # ModAuroraManagerPanel
    "批量管理、备注与重命名": "Batch Actions, Notes & Rename",
    "列表": "List",
    "网格": "Grid",
    "刷新列表": "Refresh List",
    "筛选名称、分组、备注、作者…": "Filter name, group, note, author…",
    "全部": "All",
    "已启用": "Enabled",
    "已禁用": "Disabled",
    "需重启": "Needs Restart",
    "隐藏 Mod": "Hidden",
    "没有匹配的 Mod": "No mods match your filter",
    "请尝试清除搜索词或切换回「全部」。": "Clear the search term or switch back to \"All\".",
    "备注": "Note",
    "打开 mod.json 支持页面": "Open support link from mod.json",
    # ScreenshotManagerPanel
    "截图": "Screenshots",
    " 打开 Win64": " Open Win64",
    "查看截图": "View",
    "Everlight 代理 DLL": "Everlight Proxy DLL",
    "请先在首页选择《白银之城》的游戏目录后再下载 Mod。": "Select your Silver Palace game folder on the Play page before downloading mods.",
    "已将截图移至回收站。": "Moved screenshot to Recycle Bin.",
    "请先选择目标 Mod。": "Select a target mod first.",
    "无法设置封面图。": "Could not set cover image.",
    "设置封面时的目标 Mod：": "Target mod for cover image:",
    "Binaries\\Win64 中暂无截图": "No screenshots in Binaries\\Win64 yet",
    "在游戏内按 PrintScreen 截图。": "Press PrintScreen in-game to capture.",
    # ModSnapshotsPanel
    "创建快照失败。": "Failed to create snapshot.",
    "恢复快照失败。": "Failed to restore snapshot.",
    "已删除快照。": "Deleted snapshot.",
    "快速备份配置与 Mod 列表": "Quick Backup of Configs & Mod List",
    "打开备份目录": "Open backup folder",
    " 打开目录": " Open Folder",
    "请先退出游戏再恢复": "Exit the game before restoring",
    "恢复此快照（会自动备份当前状态）": "Restore this snapshot (auto-backs up current state)",
    " 确认?": " Confirm?",
    " 恢复": " Restore",
    "再次点击删除快照": "Click again to delete snapshot",
    "删除此快照": "Delete this snapshot",
    "暂无快速备份": "No quick backups yet",
    "更新游戏或尝试新 Mod 前点「立即备份」，方便随时回滚。": "Click \"Back up now\" before game updates or testing new mods.",
    # HotkeyAvoidGuide extras
    "Silvernia Launcher 当前使用的安全按键": "Safe Defaults Active in Silvernia Launcher",
    "End (开关 NR)": "End (NR Toggle)",
    "Alt+O (Mod 面板)": "Alt+O (Mod Overlay)",
    "F12 / F10 (热重载)": "F12 / F10 (Hot Reload)",
    "Ctrl+F11 (备用菜单)": "Ctrl+F11 (Backup Menu)",
    "Ctrl+[ / ] (滤镜)": "Ctrl+[ / ] (Filters)",
    "已完全避开游戏与衣橱 Mod 热键。改键建议优先使用 Alt / Ctrl + 字母或 F8–F12。": "Fully separated from game & wardrobe mod keys. When rebinding, prefer Alt / Ctrl + letter or F8–F12.",
    # ExtraModsSection
    "已启用 Everlight Lua 脚本（lua_scripting = true）。": "Enabled Everlight Lua scripting (lua_scripting = true).",
    "已禁用 Everlight Lua 脚本。": "Disabled Everlight Lua scripting.",
    "无法更改 Everlight 配置。": "Could not update Everlight config.",
    "已启用扩展 Mod。": "Enabled extra mod.",
    "已禁用扩展 Mod（INI 已还原原文件）。": "Disabled extra mod (original INI restored).",
    "切换 Mod 状态失败。": "Failed to toggle mod.",
    "卸载 Mod 失败。": "Failed to remove mod.",
    "支持 .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini": "Supports .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini",
    "再次点击确认卸载并还原原文件": "Click again to confirm uninstall & restore originals",
    # Workshop drawer
    "未配置 Nexus API Key（Premium 账号可选，用于一键下载）。": "No Nexus API Key (optional for Premium 1-click downloads).",
    "输入 Key": "Enter Key",
    "下载后自动启用": "Auto-enable after download",
    "自动更新 Mod": "Auto-update mods",
    "自动翻译为越南语": "Auto-translate to Vietnamese",
    "自动下载新 Mod": "Auto-download new mods",
    "翻译中…": "Translating…",
    # Silvernia Auto-Updater
    "无法连接 GitHub Releases。": "Could not reach GitHub Releases.",
    "检查更新失败。": "Update check failed.",
    "更新包已下载并校验 SHA-256。": "Update downloaded and SHA-256 verified.",
    "下载更新失败。": "Failed to download update.",
    "无法启动更新包。": "Could not launch update package.",
    "已就绪，重启安装": "Ready to Restart",
    "已是最新": "Up to Date",
    "GitHub 自动更新": "GitHub Auto-Update",
    "检查中…": "Checking…",
    "立即检查": "Check Now",
    "（已匹配发布校验值）": " (verified against release digest)",
    "重启并更新": "Restart & Update",
    "启动时自动检查更新": "Auto-check for updates on launch",
    "仅查询 Talya1412/silvernia-launcher 最新正式版，不下载也不修改原文件。": "Checks Talya1412/silvernia-launcher latest release only (never modifies files silently).",
    "发现新版本时自动后台下载": "Auto-download new releases in background",
    "下载后自动校验 MZ 头与 SHA-256，仍需你点击重启才会安装。": "Verifies PE header & SHA-256 after download; installs only when you click Restart.",
    # Auto-Repair
    "智能诊断、自动修复与安全状态": "Auto-Repair & Security Status",
    "重新扫描": "Re-scan",
    "系统健康": "All Healthy",
    "一切正常，无需修复。": "Everything looks healthy — nothing to repair.",
    "已修复": "Fixed",
    "错误": "Error",
    "提醒": "Warning",
    "Proxy DLL 无法切换。": "Could not switch Proxy DLL.",
}


def _load_en_map() -> dict[str, str]:
    base = json.loads((_HERE / "i18n_en.json").read_text("utf-8"))
    merged = dict(base)
    merged.update(CUSTOM_EN)
    return merged


_UGC = re.compile(r'(jsxRuntimeExports\.jsxs?\("[a-z0-9]+", \{ )(?=(?:[^{}\n]|\{[^{}\n]*\})*?children: (?:workshopTitle\(|titleOf\$1\(|(?:op\.modName|(?:mod|m|item|entry|shot|mod\.mod)\.(?:name|nameEn|author|note|stem|fileName))(?![\w$]))[^\n]*)')


_STR = r'(?:"(?:[^"\\\r\n]|\\.)*"|`(?:[^`\\]|\\.)*`)'
_REF = r'[A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*|\??\.?\[[^\[\]\r\n]*\])*'
_COND = (r'(?<![\w$.])(?P<c>(?:useStore(?:\$1)?\.getState\(\)\.|this\.|t\.|input\.)?lang|[A-Za-z_$][\w$]{0,2}\(\)) ?=== ?"en" ?\? ?')
_HAN = re.compile(r'[\u4e00-\u9fff]')
_THREE_WAY = re.compile(r'[!=]== ?"(?:vi|zh)"')


def _localize_leftovers(src: str) -> str:
    def guarded(build):
        def run(m):
            head = src_now[max(src_now.rfind("\n", 0, m.start()), src_now.rfind(";", 0, m.start()), m.start() - 120) + 1:m.start()]
            end = src_now.find("\n", m.end())
            tail = src_now[m.end():min(len(src_now) if end < 0 else end, m.end() + 160)].split(";")[0]
            if _THREE_WAY.search(head) or _THREE_WAY.search(tail):
                return m.group(0)
            out = build(m)
            return m.group(0) if out is None else out
        return run

    def sub(pattern, build):
        nonlocal src_now
        src_now = re.sub(pattern, guarded(build), src_now)

    def literals(m):
        en, zh = m.group("a"), m.group("b")
        if en == '"en-US"' and zh == '"zh-CN"' or en == '"vi-VN"' and zh == '"zh-CN"':
            return f'globalThis.__SP_LOC({m.group("c")})'
        if _HAN.search(en) or not _HAN.search(zh):
            return None
        return f'globalThis.__SP_TR({m.group("c")}, {zh}, {en})'

    src_now = src.replace('lang === "en" ? "Installed · " : "已安装 · "', 'globalThis.__SP_TR(lang, "已安装 · ", "Installed · ")')
    src_now = src_now.replace('notes: lang === "en" && mod.hotkeysEn', 'notes: lang !== "zh" && mod.hotkeysEn').replace('const zh = lang !== "en";', 'const zh = lang === "zh";')
    for old, new in (
        ('const tagLabel = (name2) => lang === "en" ? tagNames?.[name2] ?? name2 : name2;', 'const tagLabel = (name2) => globalThis.__SP_TR(lang, name2, tagNames?.[name2] ?? name2);'),
        ('lang === "en" ? p.nameEn ?? p.name : p.name', 'globalThis.__SP_TR(lang, p.name, p.nameEn ?? p.name)'),
        ('lang === "en" ? p.noteEn ?? p.note : p.note', 'globalThis.__SP_TR(lang, p.note ?? "", p.noteEn ?? p.note ?? "")'),
        ('lang === "en" ? p.authorEn ?? p.author : p.author', 'globalThis.__SP_TR(lang, p.author ?? "", p.authorEn ?? p.author ?? "")'),
    ):
        src_now = src_now.replace(old, new)
    for name, cond in re.findall(r'\b([A-Za-z_$][\w$]*)=\(\)=>([A-Za-z_$][\w$]*\(\))==="en"', src_now):
        start = src_now.index(f'{name}=()=>{cond}==="en"')
        region = src_now[start:start + 6000]
        fixed = re.sub(rf'(?<![\w$.]){re.escape(name)}\(\)\?(?P<a>{_STR}):(?P<b>{_STR})', lambda m: f'globalThis.__SP_TR({cond},{m.group("b")},{m.group("a")})', region)
        src_now = src_now[:start] + fixed + src_now[start + 6000:]
    start = src_now.find('const i=e==="en";for(;;)')
    if start >= 0:
        region = src_now[start:start + 1500]
        fixed = re.sub(rf'(?<![\w$.])i\?(?P<a>{_STR}):(?P<b>{_STR})', lambda m: f'globalThis.__SP_TR(e,{m.group("b")},{m.group("a")})', region)
        src_now = src_now[:start] + fixed + src_now[start + 1500:]
    sub(_COND + rf'(?P<x>{_REF})\.en ?: ?(?P=x)\.zh(?![\w$])', lambda m: f'globalThis.__SP_PICK({m.group("x")}, {m.group("c")})')
    sub(_COND + rf'(?P<a>{_STR}) ?: ?(?P<b>{_STR})', literals)
    sub(_COND + r'en \|\| zh ?: ?zh \|\| en', lambda m: f'globalThis.__SP_TR({m.group("c")}, zh || en, en || zh)')
    sub(_COND + r'(?P<a>en|e) ?: ?(?P<b>zh|A)(?![\w$.])', lambda m: f'globalThis.__SP_TR({m.group("c")}, {m.group("b")}, {m.group("a")})')
    sub(_COND, lambda m: f'{m.group("c")} !== "zh" ? ')
    return src_now


def _load_extra() -> dict:
    path = _HERE / "i18n_extra.json"
    data = json.loads(path.read_text("utf-8")) if path.exists() else {}
    return {k: data.get(k, {}) for k in ("en", "vi", "src")}


def _bootstrap() -> str:
    dump = lambda v: json.dumps(v, ensure_ascii=False, separators=(",", ":"))
    runtime = (_HERE / "i18n_runtime.js").read_text("utf-8")
    return f"globalThis.__SP_EN={dump(_load_en_map())};\nglobalThis.__SP_X={dump(_load_extra())};\n{runtime}\n"


LEGACY_LANG_SWITCHER_COMPONENT = r'''
function SpLangSwitcher() {
  const lang = useStore$1((s) => s.lang);
  const [open, setOpen] = reactExports.useState(false);
  const wrapRef = reactExports.useRef(null);
  reactExports.useEffect(() => {
    if (!open) return;
    const onDown = (e) => { if (wrapRef.current && !wrapRef.current.contains(e.target)) setOpen(false); };
    const onKey = (e) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => { document.removeEventListener("mousedown", onDown); document.removeEventListener("keydown", onKey); };
  }, [open]);
  const pick = (code) => {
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
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", {
    ref: wrapRef,
    className: "sp-lang-dd",
    children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
        type: "button",
        className: `sp-lang-btn ${open ? "is-open" : ""}`,
        "aria-haspopup": "listbox",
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
        "aria-label": globalThis.__SP_TR(lang, "切换界面语言", "Ngôn ngữ giao diện"),
        children: opts.map((o) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", {
          type: "button",
          role: "option",
          "aria-selected": lang === o.code,
          className: `sp-lang-opt ${lang === o.code ? "on" : ""}`,
          onClick: () => pick(o.code),
          children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-lang-code", children: o.short }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-lang-name", children: o.label }),
            lang === o.code && /* @__PURE__ */ jsxRuntimeExports.jsx(Check, { size: 12 })
          ]
        }, o.code))
      })
    ]
  });
}
'''


LANG_SWITCHER_COMPONENT = "\n" + (_HERE / "lang_switcher_ui.js").read_text("utf-8").strip() + "\n"


def _upgrade_language_switcher(js: str, nl: str) -> str:
    if 'function SpLangSwitcher(' not in js:
        anc = 'function TitleBar() {'
        if js.count(anc) != 1:
            raise ValueError("Missing or duplicate TitleBar anchor")
        return js.replace(anc, LANG_SWITCHER_COMPONENT.replace("\n", nl) + anc, 1)
    old = LEGACY_LANG_SWITCHER_COMPONENT.strip().replace("\n", nl)
    new = LANG_SWITCHER_COMPONENT.strip().replace("\n", nl)
    if js.count("function SpLangSwitcher(") != 1:
        raise ValueError("Duplicate language switcher")
    if old in js:
        js = js.replace(old, new, 1)
    elif new not in js:
        raise ValueError("Unrecognized language switcher; review before upgrading")
    return js


def apply_main(cjs: str) -> str:
    bootstrap = 'globalThis.__SP_EN=' not in cjs

    # 2. Expand Zod language enums from ["zh","en"] -> ["zh","en","vi"]
    cjs = cjs.replace('const FI=g.z.enum(["zh","en"])', 'const FI=g.z.enum(["zh","en","vi"])')
    cjs = cjs.replace('const Kg=g.z.enum(["zh","en"])', 'const Kg=g.z.enum(["zh","en","vi"])')

    # 3. Default & 3-way resolution in main process + harden od.load/save against schema reset!
    cjs = cjs.replace(
        'async load(){if(await R(this.path))try{const A=ad.safeParse(await vA(this.path));A.success&&(this.config=A.data)}catch{}return this.config}get value(){return this.config}async save(){await ZA(this.path,this.config)}',
        'async load(){if(await R(this.path))try{const _r=await vA(this.path);const A=ad.safeParse(_r);if(A.success){this.config=A.data}else if(_r&&typeof _r==="object"){this.config={schemaVersion:1,gameExe:typeof _r.gameExe==="string"?_r.gameExe:"",lang:["en","vi","zh"].includes(_r.lang)?_r.lang:"en",games:_r.games&&typeof _r.games==="object"?_r.games:{},...(_r.gpuPack?{gpuPack:_r.gpuPack}:{})}}}catch{}return this.config}get value(){return this.config}async save(){await ZA(this.path,this.config);if(this.config&&typeof this.config.gameExe==="string"&&this.config.gameExe.trim()){try{await ZA(B.join(B.dirname(this.path),"config.lastgood.json"),this.config)}catch{}}}',
    )
    cjs = cjs.replace(
        'get lang(){return this.deps.config.value.lang||"zh"}text(A){return this.lang==="en"?A.en:A.zh}',
        'get lang(){return this.deps.config.value.lang||"en"}text(A){return globalThis.__SP_PICK(A,this.lang)}',
    )
    cjs = cjs.replace(
        'get lang(){return this.deps.config.value.lang||"zh"}',
        'get lang(){return this.deps.config.value.lang||"en"}',
    )
    cjs = cjs.replace(
        'Q=()=>l.value.lang||"zh",M=P=>Q()==="en"?P.en:P.zh',
        'Q=()=>l.value.lang||"en",M=P=>globalThis.__SP_PICK(P,Q())',
    )

    # 4. Windows locale auto-detection on startup (zh* -> zh, vi* -> vi, else en default)
    old_force = 'await l.load(),l.value.lang!=="en"&&await l.setLang("en");'
    old_orig = 'await l.load(),l.value.lang||await l.setLang(m.app.getLocale().toLowerCase().startsWith("zh")?"zh":"en");'
    new_detect = (
        'await l.load();'
        'if(!l.value.lang||!["en","vi","zh"].includes(l.value.lang)){'
        'const _spLoc=(m.app.getLocale?.()||Intl.DateTimeFormat().resolvedOptions().locale||"").toLowerCase();'
        'await l.setLang(_spLoc.startsWith("zh")?"zh":_spLoc.startsWith("vi")?"vi":"en");'
        '}'
    )
    if old_force in cjs:
        cjs = cjs.replace(old_force, new_detect, 1)
    elif old_orig in cjs:
        cjs = cjs.replace(old_orig, new_detect, 1)

    cjs = _localize_leftovers(cjs)

    # 5. Localize common Workshop auto-download / game-dir error messages cleanly in 3 languages
    cjs = cjs.replace(
        'throw new Error("Hãy chọn thư mục game Silver Palace ở trang chủ trước khi tải mod.");',
        'throw new Error(globalThis.__SP_TR(t.core.lang,"请先在首页选择《白银之城》的游戏目录后再下载 Mod。","Hãy chọn thư mục game Silver Palace ở trang chủ trước khi tải mod."));',
    )
    cjs = cjs.replace(
        't.core.deps?.log?.(N(`自动下载/更新 Mod 失败（${mod.id}）：${em}`,`Tải/cập nhật mod #${mod.id} thất bại: ${em}`))',
        't.core.deps?.log?.({zh:`自动下载/更新 Mod 失败（${mod.id}）：${em}`,vi:`Tải/cập nhật mod #${mod.id} thất bại: ${em}`,en:`Failed to download/update mod #${mod.id}: ${em}`})',
    )

    if bootstrap:
        head = '"use strict";' if cjs.startswith('"use strict";') else ''
        cjs = head + _bootstrap() + cjs[len(head):]
    return cjs


def _wrap_custom_panels_with_t2(js: str) -> str:
    """Wrap known hardcoded Vietnamese labels inside our custom panels with t2(zh, vi)."""
    repls = [
        # ReShadeFpsOsdPanel
        ('function ReShadeFpsOsdPanel({ status, locked, dlssReady }) {\n', 'function ReShadeFpsOsdPanel({ status, locked, dlssReady }) {\n  const t2 = useT();\n'),
        ('title: "Hiển thị FPS trong game",\n    en: "RESHADE 6.8 OSD",', 'title: t2("显示游戏内 FPS", "Hiển thị FPS trong game"),\n    en: "RESHADE 6.8 OSD",'),
        ('" Đã lưu"', 't2(" 已保存", " Đã lưu")'),
        ('" Mặc định"', 't2(" 默认", " Mặc định")'),
        ('title: "Hiện FPS khi khởi chạy",\n            hint: "Ghi thẳng vào ReShade.ini [OVERLAY] — chạy thật trong game (không còn dùng [FGStats] cũ).",',
         'title: t2("启动时显示 FPS", "Hiện FPS khi khởi chạy"),\n            hint: t2("直接写入 ReShade.ini [OVERLAY] — 游戏内真实生效（不再使用旧版 [FGStats]）。", "Ghi thẳng vào ReShade.ini [OVERLAY] — chạy thật trong game (không còn dùng [FGStats] cũ)."),'),
        ('title: "Kiểu hiển thị nhanh",', 'title: t2("快速样式", "Kiểu hiển thị nhanh"),'),
        ('{ value: 0, label: "Đầy đủ" },', '{ value: 0, label: t2("完整", "Đầy đủ") },'),
        ('{ value: 1, label: "Gọn" },', '{ value: 1, label: t2("简洁", "Gọn") },'),
        ('{ value: 2, label: "Tối giản" }', '{ value: 2, label: t2("极简", "Tối giản") }'),
        ('title: "Góc hiển thị",', 'title: t2("显示角落", "Góc hiển thị"),'),
        ('{ value: 0, label: "Trên trái" },', '{ value: 0, label: t2("左上", "Trên trái") },'),
        ('{ value: 1, label: "Trên phải" },', '{ value: 1, label: t2("右上", "Trên phải") },'),
        ('{ value: 2, label: "Dưới trái" },', '{ value: 2, label: t2("左下", "Dưới trái") },'),
        ('{ value: 3, label: "Dưới phải" }', '{ value: 3, label: t2("右下", "Dưới phải") }'),
        ('title: "Cỡ chữ FPS (FPSScale)",', 'title: t2("FPS 字号 (FPSScale)", "Cỡ chữ FPS (FPSScale)"),'),
        ('title: "Màu & độ mờ chữ",', 'title: t2("文字颜色与透明度", "Màu & độ mờ chữ"),'),
        ('children: "Xem trước trực tiếp"', 'children: t2("实时预览", "Xem trước trực tiếp")'),
        ('? keyLabel(parseKeySpec(osd.keyFps)) : "Chưa gán"', '? keyLabel(parseKeySpec(osd.keyFps)) : t2("未绑定", "Chưa gán")'),
        ('children: "Đã tắt lớp phủ — bấm phím tắt để bật trong game"', 'children: t2("已关闭浮窗 — 在游戏内按快捷键开启", "Đã tắt lớp phủ — bấm phím tắt để bật trong game")'),
        ('osd.showScreenshotMsg ? "Đã chụp ảnh màn hình" : "Đã chuyển bộ lọc"', 'osd.showScreenshotMsg ? t2("已保存截图", "Đã chụp ảnh màn hình") : t2("已切换滤镜", "Đã chuyển bộ lọc")'),
        ('children: "Thời gian khung hình (ms)"', 'children: t2("帧时间 (ms)", "Thời gian khung hình (ms)")'),
        ('osd.showClock ? (osd.clockFormat === 1 ? " Đồng hồ (HH:MM:SS)" : " Đồng hồ (HH:MM)") : " Đồng hồ"',
         'osd.showClock ? (osd.clockFormat === 1 ? t2(" 时钟 (HH:MM:SS)", " Đồng hồ (HH:MM:SS)") : t2(" 时钟 (HH:MM)", " Đồng hồ (HH:MM)")) : t2(" 时钟", " Đồng hồ")'),
        ('osd.clockFormat === 1 ? "Đổi sang HH:MM" : "Hiện giây"', 'osd.clockFormat === 1 ? t2("切换 HH:MM", "Đổi sang HH:MM") : t2("显示秒数", "Hiện giây")'),
        ('children: "Tên bộ lọc"', 'children: t2("滤镜名称", "Tên bộ lọc")'),
        ('children: "Báo đổi bộ lọc"', 'children: t2("切换滤镜提示", "Báo đổi bộ lọc")'),
        ('children: "Báo chụp ảnh"', 'children: t2("截图提示", "Báo chụp ảnh")'),
        ('children: "Cố định DPI"', 'children: t2("固定 DPI", "Cố định DPI")'),
        ('title: "Phím bật/tắt FPS trong game",\n          hint: "Mặc định Ctrl+F10 (tránh F1–F7, F8–F12 & Insert).",',
         'title: t2("游戏内开关 FPS 热键", "Phím bật/tắt FPS trong game"),\n          hint: t2("默认 Ctrl+F10（避开 F1–F7、F8–F12 和 Insert）。", "Mặc định Ctrl+F10 (tránh F1–F7, F8–F12 & Insert)."),'),
        ('title: "Phím bật/tắt Frametime (tùy chọn)",\n          hint: "Để trống nếu không cần. Dùng Backspace để xóa phím.",',
         'title: t2("开关帧时间热键（可选）", "Phím bật/tắt Frametime (tùy chọn)"),\n          hint: t2("不需要可留空，按 Backspace 清除。", "Để trống nếu không cần. Dùng Backspace để xóa phím."),'),
        ('emptyLabel: "Chưa gán",', 'emptyLabel: t2("未绑定", "Chưa gán"),'),
        ('children: "DANH MỤC"', 'children: t2("导航", "DANH MỤC")'),
        ('children: "HỆ THỐNG"', 'children: t2("系统", "HỆ THỐNG")'),
        ('kicker: "CẬP NHẬT"', 'kicker: t2("更新", "CẬP NHẬT")'),
        ('kicker: "CHẨN ĐOÁN"', 'kicker: t2("诊断", "CHẨN ĐOÁN")'),
        ('kicker: "ĐỒ HỌA"', 'kicker: t2("画质", "ĐỒ HỌA")'),
        ('en: "CHẨN ĐOÁN",', 'en: t2("诊断", "CHẨN ĐOÁN"),'),
        ('en: "NHẬT KÝ",', 'en: t2("日志", "NHẬT KÝ"),'),
        ('en: "THÀNH PHẦN",', 'en: t2("组件", "THÀNH PHẦN"),'),
        ('kicker: ["THƯ VIỆN MOD", "KHO MOD", "TRÌNH NẠP"][tab],', 'kicker: [t2("模组库", "THƯ VIỆN MOD"), t2("工坊", "KHO MOD"), t2("加载器", "TRÌNH NẠP")][tab],'),
        ('en: "BỘ LỌC",', 'en: t2("筛选", "BỘ LỌC"),'),
        ('en: "NHÂN VẬT",', 'en: t2("角色", "NHÂN VẬT"),'),
        ('en: "TRÌNH NẠP MOD",', 'en: t2("模组加载器", "TRÌNH NẠP MOD"),'),
        ('en: "THƯ VIỆN",', 'en: t2("库", "THƯ VIỆN"),'),
        ('en: "THỬ NGHIỆM",', 'en: t2("实验性", "THỬ NGHIỆM"),'),
        ('en: "GÓI GPU",', 'en: t2("显卡包", "GÓI GPU"),'),
        ('en: "CHẾ ĐỘ",', 'en: t2("模式", "CHẾ ĐỘ"),'),
        ('en: "TỰ ÁP DỤNG",', 'en: t2("自动应用", "TỰ ÁP DỤNG"),'),
        ('en: "THÔNG SỐ",', 'en: t2("参数", "THÔNG SỐ"),'),
        ('kicker: "BỘ LỌC MÀU",', 'kicker: t2("颜色滤镜", "BỘ LỌC MÀU"),'),
        ('en: "CHỈNH MÀU",', 'en: t2("调色", "CHỈNH MÀU"),'),
        ('en: "BỘ SƯU TẬP",', 'en: t2("预设库", "BỘ SƯU TẬP"),'),
        ('kicker: "KHO CẤU HÌNH",', 'kicker: t2("配置库", "KHO CẤU HÌNH"),'),
        ('en: "ĐIỀU KHIỂN MOD",', 'en: t2("模组控制", "ĐIỀU KHIỂN MOD"),'),
        ('en: "BẢNG PHỦ",', 'en: t2("浮窗", "BẢNG PHỦ"),'),
        ('kicker: "PHÍM TẮT",', 'kicker: t2("快捷键", "PHÍM TẮT"),'),
        ('en: "PHÍM TẮT",', 'en: t2("快捷键", "PHÍM TẮT"),'),
        ('kicker: "KHÔI PHỤC",', 'kicker: t2("恢复", "KHÔI PHỤC"),'),
        ('en: "SAO LƯU",', 'en: t2("备份", "SAO LƯU"),'),
        ('en: "KHÔI PHỤC",', 'en: t2("恢复", "KHÔI PHỤC"),'),
        ('en: "ỨNG DỤNG",', 'en: t2("应用", "ỨNG DỤNG"),'),
        ('t2(`当前本地版本：v${filterStatus.pack.version}`, `Đang cài: v${filterStatus.pack.version}`)',
         '(lang === "zh" ? `当前本地版本：v${filterStatus.pack.version}` : lang === "vi" ? `Đang cài: v${filterStatus.pack.version}` : `Installed: v${filterStatus.pack.version}`)'),
        ('const catalog2 = useStore((s) => s.moduleCatalog);', 'const lang = useStore((s) => s.lang);\n  const catalog2 = useStore((s) => s.moduleCatalog);'),
        ('hotkey: status.fastBoot ? "Bật" : "Tắt",', 'hotkey: status.fastBoot ? t2("开", "Bật") : t2("关", "Tắt"),'),
        ('hotkeyTitle: "Tăng tốc nạp game qua Engine.ini (AsyncLoadingThread & PSO)",',
         'hotkeyTitle: t2("通过 Engine.ini 加速加载（AsyncLoadingThread 与 PSO）", "Tăng tốc nạp game qua Engine.ini (AsyncLoadingThread & PSO)"),'),
        # ModAuroraManagerPanel
        ('function ModAuroraManagerPanel({ disabled, onRefreshMods }) {\n', 'function ModAuroraManagerPanel({ disabled, onRefreshMods }) {\n  const t2 = useT();\n'),
        ('title: "Quản lý hàng loạt, Ghi chú & Đổi tên",', 'title: t2("批量管理、备注与重命名", "Quản lý hàng loạt, Ghi chú & Đổi tên"),'),
        ('children: "Danh sách"', 'children: t2("列表", "Danh sách")'),
        ('children: "Lưới"', 'children: t2("网格", "Lưới")'),
        ('title: "Làm mới danh sách"', 'title: t2("刷新列表", "Làm mới danh sách")'),
        ('placeholder: "Lọc tên, nhóm, ghi chú, tác giả…"', 'placeholder: t2("筛选名称、分组、备注、作者…", "Lọc tên, nhóm, ghi chú, tác giả…")'),
        ('label: "Tất cả"', 'label: t2("全部", "Tất cả")'),
        ('label: "Đang bật"', 'label: t2("已启用", "Đang bật")'),
        ('label: "Đang tắt"', 'label: t2("已禁用", "Đang tắt")'),
        ('label: "Cần restart"', 'label: t2("需重启", "Cần restart")'),
        ('label: "Mod ẩn"', 'label: t2("隐藏 Mod", "Mod ẩn")'),
        ('[["all", "Tất cả"], ["on", "Đang bật"], ["off", "Đang tắt"], ["restart", "Cần restart"], ["hidden", "Mod ẩn"]]',
         '[["all", t2("全部", "Tất cả")], ["on", t2("已启用", "Đang bật")], ["off", t2("已禁用", "Đang tắt")], ["restart", t2("需重启", "Cần restart")], ["hidden", t2("隐藏 Mod", "Mod ẩn")]]'),
        ('title: "Không có mod khớp bộ lọc", hint: "Thử xóa từ khóa hoặc chuyển sang tab «Tất cả»."',
         'title: t2("没有匹配的 Mod", "Không có mod khớp bộ lọc"), hint: t2("请尝试清除搜索词或切换回「全部」。", "Thử xóa từ khóa hoặc chuyển sang tab «Tất cả».")'),
        ('title: `Ảnh chụp màn hình (${items.length})`,',
         'title: `${t2("截图", "Ảnh chụp màn hình")} (${items.length})`,'),
        ('" Mở Win64"', 't2(" 打开 Win64", " Mở Win64")'),
        ('open ? "Thu gọn" : "Xem ảnh"', 'open ? t2("收起", "Thu gọn") : t2("查看截图", "Xem ảnh")'),
        ('title: `Proxy DLL của Everlight (${', 'title: `${t2("Everlight 代理 DLL", "Proxy DLL của Everlight")} (${'),
        ('en: `Trước khi mở game, hãy bật ít nhất 1 Mod ngoại trang rồi vào game cùng nó. Nếu nhân vật trong suốt hoặc lỗi sau khi đổi, bấm ${reload} để ép nạp lại.`',
         'vi: `Trước khi mở game, hãy bật ít nhất 1 Mod ngoại trang rồi vào game cùng nó. Nếu nhân vật trong suốt hoặc lỗi sau khi đổi, bấm ${reload} để ép nạp lại.`,\n    en: `Before launching the game, enable at least one appearance mod and enter with it. If a character turns invisible or glitched after switching, press ${reload} to force reload.`'),
        ('children: "Ghi chú"', 'children: t2("备注", "Ghi chú")'),
        ('title: "Mở trang hỗ trợ từ mod.json"', 'title: t2("打开 mod.json 支持页面", "Mở trang hỗ trợ từ mod.json")'),
        # ScreenshotManagerPanel
        ('function ScreenshotManagerPanel({ modsList }) {\n', 'function ScreenshotManagerPanel({ modsList }) {\n  const t2 = useT();\n'),
        ('"Đã chuyển ảnh chụp vào Thùng rác."', 't2("已将截图移至回收站。", "Đã chuyển ảnh chụp vào Thùng rác.")'),
        ('"Hãy chọn 1 mod đích trước."', 't2("请先选择目标 Mod。", "Hãy chọn 1 mod đích trước.")'),
        ('"Không đặt được ảnh bìa."', 't2("无法设置封面图。", "Không đặt được ảnh bìa.")'),
        ('"Mod đích khi đặt ảnh bìa:"', 't2("设置封面时的目标 Mod：", "Mod đích khi đặt ảnh bìa:")'),
        ('"Chưa có ảnh chụp trong Binaries\\\\Win64"', 't2("Binaries\\\\Win64 中暂无截图", "Chưa có ảnh chụp trong Binaries\\\\Win64")'),
        ('"Nhấn PrintScreen trong game để chụp ảnh."', 't2("在游戏内按 PrintScreen 截图。", "Nhấn PrintScreen trong game để chụp ảnh.")'),
        # ModSnapshotsPanel
        ('function ModSnapshotsPanel({ running, hasGame }) {\n', 'function ModSnapshotsPanel({ running, hasGame }) {\n  const t2 = useT();\n'),
        ('"Tạo bản sao lưu thất bại."', 't2("创建快照失败。", "Tạo bản sao lưu thất bại.")'),
        ('"Khôi phục thất bại."', 't2("恢复快照失败。", "Khôi phục thất bại.")'),
        ('"Đã xóa bản sao lưu."', 't2("已删除快照。", "Đã xóa bản sao lưu.")'),
        ('title: "Sao lưu nhanh cấu hình & danh sách mod",', 'title: t2("快速备份配置与 Mod 列表", "Sao lưu nhanh cấu hình & danh sách mod"),'),
        ('title: "Mở thư mục bản sao lưu"', 'title: t2("打开备份目录", "Mở thư mục bản sao lưu")'),
        ('" Mở thư mục"', 't2(" 打开目录", " Mở thư mục")'),
        ('"Hãy thoát game trước khi khôi phục"', 't2("请先退出游戏再恢复", "Hãy thoát game trước khi khôi phục")'),
        ('"Khôi phục bản sao lưu này (tự lưu bản hiện tại trước)"', 't2("恢复此快照（会自动备份当前状态）", "Khôi phục bản sao lưu này (tự lưu bản hiện tại trước)")'),
        ('" Xác nhận?"', 't2(" 确认?", " Xác nhận?")'),
        ('" Khôi phục"', 't2(" 恢复", " Khôi phục")'),
        ('"Bấm lần nữa để xóa bản sao lưu"', 't2("再次点击删除快照", "Bấm lần nữa để xóa bản sao lưu")'),
        ('"Xóa bản sao lưu này"', 't2("删除此快照", "Xóa bản sao lưu này")'),
        ('title: "Chưa có bản sao lưu nhanh nào",', 'title: t2("暂无快速备份", "Chưa có bản sao lưu nhanh nào"),'),
        ('hint: "Nhấn «Sao lưu ngay» trước khi cập nhật game hoặc thử mod mới để dễ quay lại."', 'hint: t2("更新游戏或尝试新 Mod 前点「立即备份」，方便随时回滚。", "Nhấn «Sao lưu ngay» trước khi cập nhật game hoặc thử mod mới để dễ quay lại.")'),
        # HotkeyAvoidGuide extra row
        ('"Phím an toàn đang dùng trên Silvernia Launcher"', 't2("Silvernia Launcher 当前使用的安全按键", "Phím an toàn đang dùng trên Silvernia Launcher")'),
        ('"End (Bật/tắt NR)"', 't2("End (开关 NR)", "End (Bật/tắt NR)")'),
        ('"Alt+O (Bảng Mod)"', 't2("Alt+O (Mod 面板)", "Alt+O (Bảng Mod)")'),
        ('"F12 / F10 (Nạp nóng)"', 't2("F12 / F10 (热重载)", "F12 / F10 (Nạp nóng)")'),
        ('"Ctrl+F11 (Dự phòng)"', 't2("Ctrl+F11 (备用菜单)", "Ctrl+F11 (Dự phòng)")'),
        ('"Ctrl+[ / ] (Bộ lọc)"', 't2("Ctrl+[ / ] (滤镜)", "Ctrl+[ / ] (Bộ lọc)")'),
        ('"Đã tách hoàn toàn khỏi phím game & mod tủ đồ. Nếu muốn đổi, ưu tiên tổ hợp Alt / Ctrl + phím chữ hoặc F8–F12."',
         't2("已完全避开游戏与衣橱 Mod 热键。改键建议优先使用 Alt / Ctrl + 字母或 F8–F12。", "Đã tách hoàn toàn khỏi phím game & mod tủ đồ. Nếu muốn đổi, ưu tiên tổ hợp Alt / Ctrl + phím chữ hoặc F8–F12.")'),
        # AdvancedBootProxyPanel status labels
        ('everlight: "Everlight", ue4ss: "UE4SS (bảo vệ)", vimod: "Việt hóa (bảo vệ)", reshade: "ReShade (bảo vệ)", unknown: "Bên thứ 3", empty: "Trống"',
         'everlight: "Everlight", ue4ss: t2("UE4SS（受保护）", "UE4SS (bảo vệ)"), vimod: t2("ViMod（受保护）", "Việt hóa (bảo vệ)"), reshade: t2("ReShade（受保护）", "ReShade (bảo vệ)"), unknown: t2("第三方", "Bên thứ 3"), empty: t2("空", "Trống")'),
        ('"Không đổi được Proxy DLL."', 't2("Proxy DLL 无法切换。", "Không đổi được Proxy DLL.")'),
        ('"chưa thấy"', 't2("未检测到", "chưa thấy")'),
        # ReShadeFpsOsdPanel toast messages
        ('"Không lưu được cấu hình FPS."', 't2("无法保存 FPS 设置。", "Không lưu được cấu hình FPS.")'),
        ('"Đã áp dụng kiểu FPS Đầy đủ."', 't2("已应用「完整」FPS 样式。", "Đã áp dụng kiểu FPS Đầy đủ.")'),
        ('"Đã áp dụng kiểu FPS Gọn."', 't2("已应用「简洁」FPS 样式。", "Đã áp dụng kiểu FPS Gọn.")'),
        ('"Đã áp dụng kiểu FPS Tối giản."', 't2("已应用「极简」FPS 样式。", "Đã áp dụng kiểu FPS Tối giản.")'),
        ('"Đã đặt lại hiển thị FPS mặc định (Ctrl+F10)."', 't2("已恢复默认 FPS 设置（Ctrl+F10）。", "Đã đặt lại hiển thị FPS mặc định (Ctrl+F10).")'),
        # ExtraModsSection
        ('"Đã bật Everlight Lua Scripting (lua_scripting = true)."', 't2("已启用 Everlight Lua 脚本（lua_scripting = true）。", "Đã bật Everlight Lua Scripting (lua_scripting = true).")'),
        ('"Đã tắt Everlight Lua Scripting."', 't2("已禁用 Everlight Lua 脚本。", "Đã tắt Everlight Lua Scripting.")'),
        ('"Không đổi được cấu hình Everlight."', 't2("无法更改 Everlight 配置。", "Không đổi được cấu hình Everlight.")'),
        ('"Đã bật mod nâng cao."', 't2("已启用扩展 Mod。", "Đã bật mod nâng cao.")'),
        ('"Đã tắt mod nâng cao (khôi phục tệp gốc nếu là INI)."', 't2("已禁用扩展 Mod（INI 已还原原文件）。", "Đã tắt mod nâng cao (khôi phục tệp gốc nếu là INI).")'),
        ('"Đổi trạng thái mod thất bại."', 't2("切换 Mod 状态失败。", "Đổi trạng thái mod thất bại.")'),
        ('"Gỡ mod thất bại."', 't2("卸载 Mod 失败。", "Gỡ mod thất bại.")'),
        ('"Hỗ trợ .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini"', 't2("支持 .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini", "Hỗ trợ .zip / .7z / .rar / .asi / .lua / .dll / .exe / .ini")'),
        ('"Bấm lần nữa để xác nhận gỡ & khôi phục file gốc"', 't2("再次点击确认卸载并还原原文件", "Bấm lần nữa để xác nhận gỡ & khôi phục file gốc")'),
        # Workshop drawer
        ('"Chưa có Nexus API Key (tùy chọn cho tài khoản Premium để tải 1 chạm)."', 't2("未配置 Nexus API Key（Premium 账号可选，用于一键下载）。", "Chưa có Nexus API Key (tùy chọn cho tài khoản Premium để tải 1 chạm).")'),
        ('children: "Nhập Key"', 'children: t2("输入 Key", "Nhập Key")'),
        ('"Tự bật sau khi tải"', 't2("下载后自动启用", "Tự bật sau khi tải")'),
        ('"Tự cập nhật mod"', 't2("自动更新 Mod", "Tự cập nhật mod")'),
        ('"Tự dịch tiếng Việt"', 't2("自动翻译为越南语", "Tự dịch tiếng Việt")'),
        ('"Tự tải mod mới"', 't2("自动下载新 Mod", "Tự tải mod mới")'),
        ('"Đang dịch…"', 't2("翻译中…", "Đang dịch…")'),
        # Workshop character picker
        ('title: "Bỏ lọc nhân vật",', 'title: t2("取消角色筛选", "Bỏ lọc nhân vật"),'),
        ('c.epithet?.[loc] || c.name[alt]', 'c.epithet?.[loc] || c.role?.[loc] || (loc === "zh-CN" ? c.name[alt] : "")'),
        ('card.epithet?.[loc] || card.name[alt]', 'card.epithet?.[loc] || card.role?.[loc] || (loc === "zh-CN" ? card.name[alt] : "")'),
        ('"Mọi nhân vật",', 't2("全部角色", "Mọi nhân vật"),'),
        ('placeholder: `Tìm nhân vật (${characters2.length})…`,', 'placeholder: `${t2("搜索角色", "Tìm nhân vật")} (${characters2.length})…`,'),
        ('charExpanded ? "Thu gọn" : `Tất cả (${characters2.length})`', 'charExpanded ? t2("收起", "Thu gọn") : `${t2("全部", "Tất cả")} (${characters2.length})`'),
        ('children: "Không tìm thấy nhân vật phù hợp"', 'children: t2("未找到匹配角色", "Không tìm thấy nhân vật phù hợp")'),
        # HotkeyAvoidGuide
        ('function HotkeyAvoidGuide() {\n', 'function HotkeyAvoidGuide() {\n  const t2 = useT();\n'),
        ('title: "Phím không nên đặt & tránh xung đột",', 'title: t2("不推荐设置的按键与冲突提示", "Phím không nên đặt & tránh xung đột"),'),
        ('"Tránh tuyệt đối — Phím hệ thống Silver Palace"', 't2("绝对避免 — Silver Palace 系统按键", "Tránh tuyệt đối — Phím hệ thống Silver Palace")'),
        ('"Game dùng trực tiếp khi chơi & chụp ảnh (F6 = Photo Mode). Gán trùng sẽ làm liệt thao tác hoặc mở nhầm menu game."',
         't2("游戏直接用于操作与拍照（F6 = 拍照模式）。重复绑定会导致按键失效或误开菜单。", "Game dùng trực tiếp khi chơi & chụp ảnh (F6 = Photo Mode). Gán trùng sẽ làm liệt thao tác hoặc mở nhầm menu game.")'),
        ('"Không nên đặt — Trùng mod Workshop & phím lạ"', 't2("不推荐 — 与工坊 Mod 冲突或按键冷门", "Không nên đặt — Trùng mod Workshop & phím lạ")'),
        ('"F7 đang bị 11+ mod tủ đồ chiếm dụng (Bentham-Braless, MuninMenu…). Phím Insert dễ trùng mặc định ReShade và thiếu trên nhiều bàn phím laptop."',
         't2("11+ 个衣橱 Mod 占用 F7（Bentham-Braless、MuninMenu…）。Insert 易撞 ReShade 默认键且许多笔记本缺失。", "F7 đang bị 11+ mod tủ đồ chiếm dụng (Bentham-Braless, MuninMenu…). Phím Insert dễ trùng mặc định ReShade và thiếu trên nhiều bàn phím laptop.")'),
        ('"Phím an toàn nên dùng"', 't2("推荐使用的安全按键", "Phím an toàn nên dùng")'),
        ('"Mặc định của launcher: End (DLSS5 NR), F12/F10 (Nạp nóng/Ép nạp), Alt+O (Bảng phủ Mod), F9/F11/F8 (FreeCam & Anti-Dither), Home (ReShade)."',
         't2("工具箱默认：End（DLSS5 NR）、F12/F10（热重载/强刷）、Alt+O（Mod 浮窗）、F9/F11/F8（FreeCam & Anti-Dither）、Home（ReShade 面板）。", "Mặc định của launcher: End (DLSS5 NR), F12/F10 (Nạp nóng/Ép nạp), Alt+O (Bảng phủ Mod), F9/F11/F8 (FreeCam & Anti-Dither), Home (ReShade).")'),
        # GeminiTranslateRow
        ('function GeminiTranslateRow() {\n', 'function GeminiTranslateRow() {\n  const t2 = useT();\n'),
        ('title: hasKey ? "Dịch AI bằng Gemini (đang bật)" : "Dịch AI bằng Gemini (tùy chọn)",',
         'title: hasKey ? t2("Gemini AI 翻译（已启用）", "Dịch AI bằng Gemini (đang bật)") : t2("Gemini AI 翻译（可选）", "Dịch AI bằng Gemini (tùy chọn)"),'),
        ('hint: "Dán API key miễn phí từ Google AI Studio (gemini-2.5-flash-lite) để dịch mod mượt như người thật; để trống sẽ tự bỏ qua tên riêng & dùng bộ dịch nhanh.",',
         'hint: t2("粘贴 Google AI Studio 免费 API Key（gemini-2.5-flash-lite）以获得更自然的翻译；留空则使用快速内建翻译。", "Dán API key miễn phí từ Google AI Studio (gemini-2.5-flash-lite) để dịch mod mượt như người thật; để trống sẽ tự bỏ qua tên riêng & dùng bộ dịch nhanh."),'),
        ('placeholder: hasKey ? "Đã lưu key (nhập để đổi)" : "AIza…"', 'placeholder: hasKey ? t2("已保存 Key（输入以更换）", "Đã lưu key (nhập để đổi)") : "AIza…"'),
        # AdvancedBootProxyPanel
        ('function AdvancedBootProxyPanel({ disabled, running }) {\n', 'function AdvancedBootProxyPanel({ disabled, running }) {\n  const t2 = useT();\n'),
        ('title: "Tham số khởi chạy & Proxy DLL dự phòng",', 'title: t2("启动参数与备用 Proxy DLL", "Tham số khởi chạy & Proxy DLL dự phòng"),'),
        ('title: "Tham số khởi chạy (Launch Args)",', 'title: t2("启动参数 (Launch Args)", "Tham số khởi chạy (Launch Args)"),'),
        ('hint: "Áp dụng cho Steam / Epic / FastLaunch (tự lọc ký tự không an toàn). Giữ trống để chạy mặc định.",',
         'hint: t2("适用于 Steam / Epic / FastLaunch（自动过滤危险字符）。留空使用默认。", "Áp dụng cho Steam / Epic / FastLaunch (tự lọc ký tự không an toàn). Giữ trống để chạy mặc định."),'),
        ('hint: "Chỉ chuyển giữa dbghelp.dll / winmm.dll / version.dll. Giữ nguyên dwmapi.dll (UE4SS), xinput1_4.dll (Việt hóa) & d3d12.dll (ReShade).",',
         'hint: t2("仅在 dbghelp.dll / winmm.dll / version.dll 间切换。保护 dwmapi.dll (UE4SS)、xinput1_4.dll (越南语汉化) 与 d3d12.dll (ReShade)。", "Chỉ chuyển giữa dbghelp.dll / winmm.dll / version.dll. Giữ nguyên dwmapi.dll (UE4SS), xinput1_4.dll (Việt hóa) & d3d12.dll (ReShade)."),'),
        ('children: "Lưu"', 'children: t2("保存", "Lưu")'),
        ('children: "Xóa"', 'children: t2("删除", "Xóa")'),
        # Mod character utility badge
        ('lang === "en" && mod.characterName === "功能" ? "Chức năng" : mod.characterName',
         'mod.characterName === "功能" ? t2("功能", "Chức năng") : mod.characterName'),
    ]
    nl = "\r\n" if "\r\n" in js else "\n"
    for old, new in repls:
        old_n = old.replace("\n", nl)
        new_n = new.replace("\n", nl)
        multi = old in ('children: "Lưu"', 'children: "Xóa"', 'emptyLabel: "Chưa gán",', 'children: "DANH MỤC"', 'children: "HỆ THỐNG"', 'kicker: "CẬP NHẬT"', 'kicker: "CHẨN ĐOÁN"', 'kicker: "ĐỒ HỌA"', '"Không lưu được cấu hình FPS."')
        if old_n in js and (multi or new_n not in js):
            if multi:
                js = js.replace(old_n, new_n)
            else:
                js = js.replace(old_n, new_n, 1)
    return js


def _upgrade_account_date_locale(js: str) -> str:
    """Change only the verified profile, expiry and rewards display formatter."""
    signature = "function accountDate(value, lang) {"
    start = js.find(signature)
    if start < 0:
        return js
    end = js.find("\n}", start)
    if end < 0 or js.find(signature, start + len(signature)) >= 0:
        raise ValueError("Unrecognized account date formatter layout")
    body = js[start:end + 2]
    old = 'return new Date(local).toLocaleDateString(lang === "zh" ? "zh-CN" : "vi-VN");'
    prior = "return new Date(local).toLocaleDateString(globalThis.__SP_LOC(lang));"
    new = 'return new Date(local).toLocaleDateString(typeof globalThis.__SP_LOC === "function" ? globalThis.__SP_LOC(lang) : lang === "zh" ? "zh-CN" : "vi-VN");'
    legacy = body.replace(new, old, 1).replace(prior, old, 1).replace("\r\n", "\n")
    if hashlib.sha256(legacy.encode("utf-8")).hexdigest() != "4542419901c208da4b3b886ebc9b4f962104bcd5470d09e0fc27883d03313dcc":
        raise ValueError("Unrecognized account date formatter; review before upgrading")
    return js[:start] + body.replace(prior if prior in body else old, new, 1) + js[end + 2:]

def apply_renderer(js: str, nl: str = "\r\n") -> str:
    bootstrap = 'globalThis.__SP_EN=' not in js

    js = _upgrade_account_date_locale(js)

    # 2. Upgrade useT, useT$1, pick$1, pick$2 and inline t2/zh/en pickers to 3-way resolution
    js = js.replace(
        'return (zh, en) => lang === "en" ? en : zh;',
        'return (zh, vi) => globalThis.__SP_TR(lang, zh, vi);',
    )
    js = js.replace(
        'function pick$2(text, lang) {' + nl + '  return lang === "en" ? text.en : text.zh;',
        'function pick$2(text, lang) {' + nl + '  return globalThis.__SP_PICK(text, lang);',
    )
    js = js.replace(
        'const pick$1 = (text, lang) => lang === "en" ? text.en : text.zh;',
        'const pick$1 = (text, lang) => globalThis.__SP_PICK(text, lang);',
    )
    js = js.replace(
        'const t2 = (zh, en) => lang === "en" ? en : zh;',
        'const t2 = (zh, vi) => globalThis.__SP_TR(lang, zh, vi);',
    )
    js = js.replace(
        '(zh, en) => useStore.getState().lang === "en" ? en : zh;',
        '(zh, vi) => globalThis.__SP_TR(useStore.getState().lang, zh, vi);',
    )

    # 3. Make non-zh languages (both "en" and "vi") use Latin names, formats & CSS class `is-en`
    js = js.replace('const loc = lang === "en" ? "en-US" : "zh-CN";', 'const loc = lang === "zh" ? "zh-CN" : "en-US";')
    js = js.replace('const name2 = NAMES$2[game2][lang === "en" ? "en" : "zh"];', 'const name2 = NAMES$2[game2][lang === "zh" ? "zh" : "en"];')
    js = js.replace('const en = lang === "en";', 'const en = lang !== "zh";')
    js = js.replace('if (lang === "en") return value >= 1e3', 'if (lang !== "zh") return value >= 1e3')
    js = js.replace('lang === "en" ? matched.name.en : matched.name.zh', 'lang === "zh" ? matched.name.zh : matched.name.en')
    js = js.replace('lang === "en" ? activeCharacter.name.en : activeCharacter.name.zh', 'lang === "zh" ? activeCharacter.name.zh : activeCharacter.name.en')
    js = js.replace('lang === "en" ? char.name.en : char.name.zh', 'lang === "zh" ? char.name.zh : char.name.en')
    js = js.replace('lang === "en" ? matchedChar.name.en : matchedChar.name.zh', 'lang === "zh" ? matchedChar.name.zh : matchedChar.name.en')
    js = js.replace('lang === "en" ? selectedCharacter.name.en : selectedCharacter.name.zh', 'lang === "zh" ? selectedCharacter.name.zh : selectedCharacter.name.en')
    js = js.replace('english: lang === "en"', 'english: lang !== "zh"')
    js = js.replace('lang === "en" && mod.nameEn', 'lang !== "zh" && mod.nameEn')
    js = js.replace('lang === "en" && pending.nameEn', 'lang !== "zh" && pending.nameEn')
    js = js.replace('lang === "en" && selected.hotkeysEn', 'lang !== "zh" && selected.hotkeysEn')
    js = js.replace('`h-title ${lang === "en" ? "is-en" : ""}`', '`h-title ${lang !== "zh" ? "is-en" : ""}`')
    js = js.replace('`sp-launch-text ${lang === "en" ? "is-en" : ""}`', '`sp-launch-text ${lang !== "zh" ? "is-en" : ""}`')
    js = js.replace(
        'workshopTitle = (mod, lang) => lang === "en" ? (wsAutoTr() && mod.nameVi ? mod.nameVi : (mod.nameEn ? (typeof viModName === "function" ? viModName(mod.nameEn) : mod.nameEn) : mod.name)) : mod.name;',
        'workshopTitle = (mod, lang) => lang === "vi" ? (wsAutoTr() && mod.nameVi ? mod.nameVi : (mod.nameEn ? (typeof viModName === "function" ? viModName(mod.nameEn) : mod.nameEn) : mod.name)) : lang === "en" ? (mod.nameEn || mod.name) : mod.name;',
    )
    js = js.replace(
        'workshopCharacter(mod)?.name[lang === "en" ? "en-US" : "zh-CN"]',
        'workshopCharacter(mod)?.name[lang === "zh" ? "zh-CN" : "en-US"] || (mod.characterName === "功能" ? globalThis.__SP_TR(lang, "功能", "Chức năng") : mod.characterName)',
    )
    js = js.replace(
        '  const en = lang !== "zh";' + nl
        + '  if (minutes < 2) return en ? "vừa xong" : "刚刚";' + nl
        + '  if (minutes < 60) return en ? `${minutes} phút trước` : `${minutes} 分钟前`;' + nl
        + '  const hours = Math.round(minutes / 60);' + nl
        + '  if (hours < 24) return en ? `${hours} giờ trước` : `${hours} 小时前`;' + nl
        + '  const days = Math.round(hours / 24);' + nl
        + '  if (days <= 30) return en ? `${days} ngày trước` : `${days} 天前`;' + nl
        + '  return new Date(at).toLocaleDateString(en ? "vi-VN" : "zh-CN");',
        '  if (minutes < 2) return lang === "vi" ? "vừa xong" : lang === "en" ? "just now" : "刚刚";' + nl
        + '  if (minutes < 60) return lang === "vi" ? `${minutes} phút trước` : lang === "en" ? `${minutes} min ago` : `${minutes} 分钟前`;' + nl
        + '  const hours = Math.round(minutes / 60);' + nl
        + '  if (hours < 24) return lang === "vi" ? `${hours} giờ trước` : lang === "en" ? `${hours} hr ago` : `${hours} 小时前`;' + nl
        + '  const days = Math.round(hours / 24);' + nl
        + '  if (days <= 30) return lang === "vi" ? `${days} ngày trước` : lang === "en" ? `${days}d ago` : `${days} 天前`;' + nl
        + '  return new Date(at).toLocaleDateString(lang === "vi" ? "vi-VN" : lang === "en" ? "en-US" : "zh-CN");',
    )
    js = js.replace('const isVi = lang === "en";', 'const isVi = lang === "vi";')
    js = js.replace(
        'reactExports.useEffect(() => { setShown(lang === "en" ? "vi" : lang); }, [lang, notes]);',
        'reactExports.useEffect(() => { setShown(lang === "vi" ? "vi" : lang === "zh" ? "zh" : "en"); }, [lang, notes]);',
    )
    js = js.replace(
        'setLang: (lang) => set({ lang })',
        'setLang: (lang) => { globalThis.__SP_APPLY_HTML_LANG?.(lang); set((s) => s.lang === lang ? { lang } : { lang, footer: void 0, toast: s.toast?.tone === "loading" ? s.toast : void 0 }); }',
    )
    guard_anchor = 'var jsxRuntimeExports = requireJsxRuntime();'
    if 'globalThis.__SP_GUARD(jsxRuntimeExports)' not in js:
        assert js.count(guard_anchor) == 1, "i18n_multi jsx runtime anchor not found"
        js = js.replace(guard_anchor, guard_anchor + nl + 'jsxRuntimeExports = globalThis.__SP_GUARD(jsxRuntimeExports);', 1)
    js = _localize_leftovers(js)
    # 3b. Replace "children: \"Mọi nhân vật\"" and other raw VI bits in custom panels (preserve generic keys carefully)
    if 'const t2 = useT();' in js:
        pass
    # Fix startup HTML lang sync + ensure localStorage fallback matches Windows locale
    if 'globalThis.__SP_APPLY_HTML_LANG?.(_spBootL);' not in js:
        old_start_alt = 'useStore$1.getState().setLang("en");'
        if old_start_alt in js:
            pass
    # 4. Also translate common English/Vietnamese inline offerAdmin & dialog strings safely
    js = js.replace('confirm: lang === "en" ? "OK" : "知道了"', 'confirm: globalThis.__SP_TR(lang, "知道了", "Đã hiểu")')
    js = js.replace('title: lang === "en" ? "Administrator rights needed" : "需要管理员权限"', 'title: globalThis.__SP_TR(lang, "需要管理员权限", "Cần quyền Quản trị viên")')
    js = js.replace('confirm: lang === "en" ? "Restart as administrator" : "以管理员身份重新启动"', 'confirm: globalThis.__SP_TR(lang, "以管理员身份重新启动", "Khởi động lại với quyền Admin")')
    js = js.replace('cancel: lang === "en" ? "Later" : "稍后"', 'cancel: globalThis.__SP_TR(lang, "稍后", "Để sau")')
    js = js.replace('title: lang === "en" ? "Operation failed" : "操作未完成"', 'title: globalThis.__SP_TR(lang, "操作未完成", "Thao tác chưa hoàn tất")')

    # 5. Replace forced startup "en" (=VI) with Windows locale auto-detect (en default!)
    old_start = 'useStore$1.getState().setLang("en");' + nl + '        void window.silver?.setLang?.("en");'
    new_start = (
        'const _spSavedL = (() => { try { return localStorage.getItem("silvernia.ui.language"); } catch { return null; } })();' + nl
        + '        const _spBootL = (_spSavedL === "en" || _spSavedL === "vi" || _spSavedL === "zh") ? _spSavedL : (lang === "en" || lang === "vi" || lang === "zh" ? lang : globalThis.__SP_SYS_LANG());' + nl
        + '        globalThis.__SP_APPLY_HTML_LANG?.(_spBootL);' + nl
        + '        useStore$1.getState().setLang(_spBootL);' + nl
        + '        useStore.getState().setLang(_spBootL);' + nl
        + '        void window.silver?.setLang?.(_spBootL);'
    )
    if old_start in js:
        js = js.replace(old_start, new_start, 1)

    # 6. Inject SpLangSwitcher & mount inside TitleBar (before TitleDownloads)
    js = _upgrade_language_switcher(js, nl)
    if 'SpLangSwitcher, {}' not in js:
        dl_anc = '/* @__PURE__ */ jsxRuntimeExports.jsx(TitleDownloads,'
        tb_idx = js.find('function TitleBar() {')
        di = js.find(dl_anc, tb_idx)
        assert di > tb_idx, "i18n_multi TitleDownloads anchor not found"
        js = js[:di] + '/* @__PURE__ */ jsxRuntimeExports.jsx(SpLangSwitcher, {}),' + nl + '      ' + js[di:]

    # 7. Wrap our custom Silvernia panels with t2(zh, vi) so all 3 languages switch live
    if bootstrap:
        js = _wrap_custom_panels_with_t2(js)
    js = _UGC.sub(lambda m: m.group(1) if '"data-ugc"' in js[m.end():m.end() + 40] else m.group(1) + '"data-ugc": true, ', js)

    return _bootstrap().replace("\n", nl) + js if bootstrap else js
