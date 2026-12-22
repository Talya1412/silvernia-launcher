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
import json
import pathlib
import re

_HERE = pathlib.Path(__file__).resolve().parent

# English translations for Silvernia-custom UI panels (wrapped in t2(zh, vi) below).
CUSTOM_EN = {
    # TitleBar / Sidebar / About / Lang switch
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
}


def _load_en_map() -> dict[str, str]:
    base = json.loads((_HERE / "i18n_en.json").read_text("utf-8"))
    merged = dict(base)
    merged.update(CUSTOM_EN)
    return merged


def _js_en_bootstrap() -> str:
    data = json.dumps(_load_en_map(), ensure_ascii=False, separators=(",", ":"))
    return (
        f"globalThis.__SP_EN={data};\n"
        'globalThis.__SP_SYS_LANG=function(){try{const l=(navigator.language||"").toLowerCase();'
        'return l.startsWith("zh")?"zh":l.startsWith("vi")?"vi":"en";}catch{return"en";}};\n'
        'globalThis.__SP_TR=function(lang,zh,vi){'
        'if(lang==="zh")return zh;'
        'if(lang==="vi")return vi;'
        'const m=globalThis.__SP_EN;'
        'if(m&&Object.prototype.hasOwnProperty.call(m,zh))return m[zh];'
        'const tr=String(zh||"").trim();'
        'if(tr&&m&&Object.prototype.hasOwnProperty.call(m,tr))return String(zh).replace(tr,m[tr]);'
        'return vi;'
        '};\n'
        'globalThis.__SP_PICK=function(o,lang){'
        'if(!o)return"";'
        'if(lang==="zh")return o.zh??o.en??"";'
        'if(lang==="vi")return o.vi??o.en??o.zh??"";'
        'const m=globalThis.__SP_EN;'
        'const zh=o.zh??"";'
        'return(m&&Object.prototype.hasOwnProperty.call(m,zh))?m[zh]:(o.en??zh);'
        '};\n'
        'globalThis.__SP_APPLY_HTML_LANG=function(lang){'
        'try{document.documentElement.lang=lang==="zh"?"zh-CN":lang==="vi"?"vi-VN":"en-US";}catch{}'
        '};\n'
    )


def _cjs_en_bootstrap() -> str:
    data = json.dumps(_load_en_map(), ensure_ascii=False, separators=(",", ":"))
    return (
        f"globalThis.__SP_EN={data};"
        'globalThis.__SP_TR=function(lang,zh,vi){'
        'if(lang==="zh")return zh;'
        'if(lang==="vi")return vi;'
        'const m=globalThis.__SP_EN;'
        'return(m&&Object.prototype.hasOwnProperty.call(m,zh))?m[zh]:vi;'
        '};'
        'globalThis.__SP_PICK=function(o,lang){'
        'if(!o)return"";'
        'if(lang==="zh")return o.zh??o.en??"";'
        'if(lang==="vi")return o.vi??o.en??o.zh??"";'
        'const m=globalThis.__SP_EN;'
        'const zh=o.zh??"";'
        'return(m&&Object.prototype.hasOwnProperty.call(m,zh))?m[zh]:(o.en??zh);'
        '};'
    )


LANG_SWITCHER_COMPONENT = r'''
function SpLangSwitcher() {
  const lang = useStore$1((s) => s.lang);
  const pick = (code) => {
    try { localStorage.setItem("silvernia.ui.language", code); } catch {}
    globalThis.__SP_APPLY_HTML_LANG?.(code);
    useStore$1.getState().setLang(code);
    useStore.getState().setLang(code);
    void window.silver?.setLang?.(code);
    void window.toolbox?.setLang?.(code);
  };
  const opts = [
    { code: "en", label: "EN", title: "English" },
    { code: "vi", label: "VI", title: "Tiếng Việt" },
    { code: "zh", label: "中文", title: "简体中文" }
  ];
  return /* @__PURE__ */ jsxRuntimeExports.jsx("div", {
    className: "sp-lang-pill",
    role: "group",
    "aria-label": globalThis.__SP_TR(lang, "切换界面语言", "Ngôn ngữ giao diện"),
    children: opts.map((o) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", {
      type: "button",
      className: lang === o.code ? "on" : "",
      "aria-pressed": lang === o.code,
      title: o.title,
      onClick: () => pick(o.code),
      children: o.label
    }, o.code))
  });
}
'''


def apply_main(cjs: str) -> str:
    # 1. Inject __SP_EN lookup right after "use strict";
    if 'globalThis.__SP_EN=' not in cjs:
        if cjs.startswith('"use strict";'):
            cjs = '"use strict";' + _cjs_en_bootstrap() + cjs[len('"use strict";'):]
        else:
            cjs = _cjs_en_bootstrap() + cjs

    # 2. Expand Zod language enums from ["zh","en"] -> ["zh","en","vi"]
    cjs = cjs.replace('const FI=g.z.enum(["zh","en"])', 'const FI=g.z.enum(["zh","en","vi"])')
    cjs = cjs.replace('const Kg=g.z.enum(["zh","en"])', 'const Kg=g.z.enum(["zh","en","vi"])')

    # 3. Default & 3-way resolution in main process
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
        ('hotkey: status.fastBoot ? "Bật" : "Tắt",', 'hotkey: status.fastBoot ? t2("开", "Bật") : t2("关", "Tắt"),'),
        ('hotkeyTitle: "Tăng tốc nạp game qua Engine.ini (AsyncLoadingThread & PSO)",',
         'hotkeyTitle: t2("通过 Engine.ini 加速加载（AsyncLoadingThread 与 PSO）", "Tăng tốc nạp game qua Engine.ini (AsyncLoadingThread & PSO)"),'),
        # Workshop character picker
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
        if old_n in js and new_n not in js:
            # Replace ALL occurrences only for generic "Lưu"/"Xóa" carefully — do once for scoped anchors
            if old in ('children: "Lưu"', 'children: "Xóa"', 'emptyLabel: "Chưa gán",', 'children: "DANH MỤC"', 'children: "HỆ THỐNG"'):
                js = js.replace(old_n, new_n)
            else:
                js = js.replace(old_n, new_n, 1)
    return js


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    # 1. Inject __SP_EN lookup & helpers once at top of module
    if 'globalThis.__SP_EN=' not in js:
        js = _js_en_bootstrap().replace("\n", nl) + js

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
        'setLang: (lang) => { globalThis.__SP_APPLY_HTML_LANG?.(lang); set({ lang }); }',
    )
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
    if 'function SpLangSwitcher(' not in js:
        anc = 'function TitleBar() {'
        assert anc in js, "i18n_multi TitleBar anchor not found"
        js = js.replace(anc, LANG_SWITCHER_COMPONENT.replace("\n", nl) + anc, 1)
    if 'SpLangSwitcher, {}' not in js:
        dl_anc = '/* @__PURE__ */ jsxRuntimeExports.jsx(TitleDownloads,'
        tb_idx = js.find('function TitleBar() {')
        di = js.find(dl_anc, tb_idx)
        assert di > tb_idx, "i18n_multi TitleDownloads anchor not found"
        js = js[:di] + '/* @__PURE__ */ jsxRuntimeExports.jsx(SpLangSwitcher, {}),' + nl + '      ' + js[di:]

    # 7. Wrap our custom Silvernia panels with t2(zh, vi) so all 3 languages switch live
    js = _wrap_custom_panels_with_t2(js)

    return js
