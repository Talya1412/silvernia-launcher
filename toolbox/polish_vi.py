# -*- coding: utf-8 -*-
"""Final idempotent Vietnamese localization & wording polish pass for Silvernia Launcher v1.7.6.

Runs AFTER mfg6x.py so upstream patch anchors are never disturbed.
Covers:
  - Renderer (localized-index-BKBZt0e8.js): formatAgo, locales (vi-VN), sidebar/PageHead/Panel
    labels, Workshop toast, leftover English t2() calls, and natural Vietnamese rewrites for
    awkward/word-by-word strings.
  - Main (localized-index.cjs): raw Chinese new Error(...) literals, remaining English mi/N/SA/VA
    strings, and English 3-arg new p(code, zh, en) strings.
"""
from __future__ import annotations

import pathlib
import re


def _replace_t2_by_zh(text: str, mapping: dict[str, str]) -> tuple[str, int]:
    """Replace second arg of t2("zh", ...) or t2(`zh`, ...) matched by exact zh literal content."""
    count = 0
    for zh_exact, vi_new in mapping.items():
        # Match literal double-quoted zh followed by any single- or double-quoted or backtick literal second arg
        pat = re.compile(
            r'(t2\(\s*"' + re.escape(zh_exact) + r'"\s*,\s*)"(?:\\.|[^"\\])*"(\s*\))'
        )
        new_text, n = pat.subn(lambda m, v=vi_new: m.group(1) + _js_quote(v) + m.group(2), text)
        if n:
            text = new_text
            count += n
        # Also handle single-quoted or trailing comma (when inside multi-line args)
        pat_any = re.compile(
            r'(t2\(\s*"' + re.escape(zh_exact) + r'"\s*,\s*)(?:"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|`(?:\\.|[^`\\])*`)'
        )
        new_text, n2 = pat_any.subn(lambda m, v=vi_new: m.group(1) + _js_quote(v), text)
        if n2:
            # Avoid double-counting identical replacements
            if n == 0:
                count += n2
            text = new_text
    return text, count


def _js_quote(s: str) -> str:
    """Encode Python str as a safe JS double-quoted string literal."""
    out = (
        s.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\r", "\\r")
        .replace("\n", "\\n")
        .replace("\t", "\\t")
    )
    return f'"{out}"'


def _replace_exact(text: str, pairs: list[tuple[str, str]]) -> tuple[str, int]:
    count = 0
    for old, new in pairs:
        if old in text and old != new:
            n = text.count(old)
            text = text.replace(old, new)
            count += n
    return text, count


# ---------------------------------------------------------------------------
# 1. RENDERER POLISH (localized-index-BKBZt0e8.js)
# ---------------------------------------------------------------------------

RENDERER_EXACT_PAIRS: list[tuple[str, str]] = [
    # Relative time (formatAgo)
    ('if (minutes < 2) return en ? "just now" : "刚刚";',
     'if (minutes < 2) return en ? "vừa xong" : "刚刚";'),
    ('if (minutes < 60) return en ? `${minutes} min ago` : `${minutes} 分钟前`;',
     'if (minutes < 60) return en ? `${minutes} phút trước` : `${minutes} 分钟前`;'),
    ('if (hours < 24) return en ? `${hours} h ago` : `${hours} 小时前`;',
     'if (hours < 24) return en ? `${hours} giờ trước` : `${hours} 小时前`;'),
    ('if (days <= 30) return en ? `${days} d ago` : `${days} 天前`;',
     'if (days <= 30) return en ? `${days} ngày trước` : `${days} 天前`;'),
    ('return new Date(at).toLocaleDateString(en ? "en-US" : "zh-CN");',
     'return new Date(at).toLocaleDateString(en ? "vi-VN" : "zh-CN");'),

    # Locale formatting across UI (leave character data "en-US" keys untouched!)
    ('toLocaleDateString(lang === "zh" ? "zh-CN" : "en-US")',
     'toLocaleDateString(lang === "zh" ? "zh-CN" : "vi-VN")'),
    ('toLocaleString(lang === "en" ? "en-US" : "zh-CN")',
     'toLocaleString(lang === "en" ? "vi-VN" : "zh-CN")'),
    ('toLocaleTimeString(lang === "en" ? "en-US" : "zh-CN")',
     'toLocaleTimeString(lang === "en" ? "vi-VN" : "zh-CN")'),
    ('toLocaleDateString(lang === "en" ? "en-US" : "zh-CN")',
     'toLocaleDateString(lang === "en" ? "vi-VN" : "zh-CN")'),

    # Sidebar headings & PageHead kickers
    ('children: "MENU"', 'children: "DANH MỤC"'),
    ('children: "SYSTEM"', 'children: "HỆ THỐNG"'),
    ('kicker: ["CASE FILES", "WORKSHOP", "LOADER"][tab],',
     'kicker: ["THƯ VIỆN MOD", "KHO MOD", "TRÌNH NẠP"][tab],'),
    ('kicker: "GRAPHICS",', 'kicker: "ĐỒ HỌA",'),
    ('kicker: "FILTER DARKROOM",', 'kicker: "BỘ LỌC MÀU",'),
    ('kicker: "PRESET VAULT",', 'kicker: "KHO CẤU HÌNH",'),
    ('kicker: "HOTKEYS",', 'kicker: "PHÍM TẮT",'),
    ('kicker: "DIAGNOSTICS",', 'kicker: "CHẨN ĐOÁN",'),
    ('kicker: "UPDATES",', 'kicker: "CẬP NHẬT",'),
    ('kicker: "RECOVERY",', 'kicker: "KHÔI PHỤC",'),
    ('kicker: "OTHER GAMES",', 'kicker: "TRÒ CHƠI KHÁC",'),

    # Panel uppercase eyebrow captions (keep brand/technical acronyms)
    ('en: "MOD LOADER",', 'en: "TRÌNH NẠP MOD",'),
    ('en: "AUTO-APPLY",', 'en: "TỰ ÁP DỤNG",'),
    ('en: "LIBRARY",', 'en: "THƯ VIỆN",'),
    ('en: "EXPERIMENTAL",', 'en: "THỬ NGHIỆM",'),
    ('en: "FILTER",', 'en: "BỘ LỌC",'),
    ('en: "CHARACTERS",', 'en: "NHÂN VẬT",'),
    ('en: "GPU PACK",', 'en: "GÓI GPU",'),
    ('en: "MODE",', 'en: "CHẾ ĐỘ",'),
    ('en: "PARAMETERS",', 'en: "THÔNG SỐ",'),
    ('en: "OVERLAY",', 'en: "BẢNG PHỦ",'),
    ('en: "DARKROOM",', 'en: "CHỈNH MÀU",'),
    ('en: "GALLERY",', 'en: "BỘ SƯU TẬP",'),
    ('en: "MOD CONTROLS",', 'en: "ĐIỀU KHIỂN MOD",'),
    ('en: "HOTKEYS",', 'en: "PHÍM TẮT",'),
    ('en: "DIAGNOSTICS",', 'en: "CHẨN ĐOÁN",'),
    ('en: "EVENT LOG",', 'en: "NHẬT KÝ",'),
    ('en: "COMPONENTS",', 'en: "THÀNH PHẦN",'),
    ('en: "APP",', 'en: "ỨNG DỤNG",'),
    ('en: "BACKUP",', 'en: "SAO LƯU",'),
    ('en: "RECOVERY",', 'en: "KHÔI PHỤC",'),

    # Mod list load failure log message
    ('en: "Could not load Mods. " + error.message.en',
     'en: "Không tải được danh sách Mod: " + error.message.en'),

    # WorkshopNoticeToast & Workshop Web phrasing
    ('`Workshop có ${count} cập nhật`', '`${count} cập nhật mới trên kho mod`'),
    ('`Workshop có ${count} Mod mới`', '`${count} mod mới trên kho mod`'),
    ('`${count} Mod trên Workshop có cập nhật`', '`${count} mod có bản cập nhật`'),
    ('`và ${count - 1} mục khác`', '`cùng ${count - 1} mục khác`'),
    ('t2("网页工坊", "Workshop Web")', 't2("网页工坊", "Kho mod trên web")'),
    ('`Tìm "${searchHintTerm}" trên Workshop Web`',
     '`Tìm "${searchHintTerm}" trên kho mod web`'),

    # Hotkey summary (no raw English "Hot reload", zero conflict with Silver Palace F1-F6 & mod F7)
    ('F9/F8/F11 (FreeCam/Chống mờ/Khóa), Alt+W (Bảng phủ Mod), F7/F10 (Hot reload), Ctrl+Shift+F10 (nạp mod PAK mới).',
     'F9/F8/F11 (FreeCam/Chống mờ/Khóa), Alt+O (Bảng phủ Mod), F12/F10 (nạp nóng), Ctrl+Shift+F10 (nạp mod PAK mới).'),

    # Remaining English t2(...) dynamic / concatenated / template-literal calls (all 40+)
    ('`Add “${name2}” to the Start menu?`',
     '`Thêm lối tắt “${name2}” vào menu Start?`'),
    ('" Direct download days added · " + result.trialDays',
     '" Đã cộng thêm " + result.trialDays + " ngày tải trực tiếp."'),
    ("'Delete group \"' + card.name[loc] + '\"?'",
     '"Xóa nhóm “" + card.name[loc] + "”?"'),
    ("'Cannot safely overwrite \"' + clash.name + '\". Check the game Mods folder or refresh and recover a complete set into the library.'",
     '"Không thể ghi đè an toàn “" + clash.name + "”. Hãy kiểm tra thư mục Mod của game hoặc làm mới để khôi phục bản đầy đủ vào thư viện."'),
    ('"New folder: " + target + "\\n\\n" + (count2 ? "Move " + count2 + " Mods and their previews to this empty folder? Switching only leaves the old library and deployed Mods in place. They may still load." : "Switch to this folder? Deployed copies will stay in place.")',
     '"Thư mục mới: " + target + "\\n\\n" + (count2 ? "Chuyển " + count2 + " mod cùng ảnh xem trước sang thư mục trống này? Nếu chỉ đổi đường dẫn, thư viện cũ và các bản mod đã nạp vẫn nằm nguyên chỗ cũ." : "Chuyển sang thư mục này? Các bản mod đã nạp vào game vẫn được giữ nguyên.")'),
    ("'Move the library folder and preview for \"' + (prefs.names[name2] || name2) + '\" to the Recycle Bin and remove the game copy. Refresh the Mod list after restoring the folder.'",
     '"Chuyển thư mục gốc và ảnh xem trước của “" + (prefs.names[name2] || name2) + "” vào Thùng rác, đồng thời gỡ bản sao trong game. Sau khi khôi phục từ Thùng rác, hãy làm mới danh sách mod."'),
    ('`Will reset: ${resolvedCoverTargets.map((item2) => item2.label).join(", ")}`',
     '`Sẽ đặt lại: ${resolvedCoverTargets.map((item2) => item2.label).join(", ")}`'),
    ('`Will save to: ${resolvedCoverTargets.map((item2) => item2.label).join(", ")}`',
     '`Sẽ lưu vào: ${resolvedCoverTargets.map((item2) => item2.label).join(", ")}`'),
    ('"Enable " + plan.on.length + ", disable " + plan.off.length',
     '"Bật " + plan.on.length + ", tắt " + plan.off.length'),
    ('"Imported " + added.length + ". Skipped " + skipped + " duplicates or invalid files."',
     '"Đã nhập " + added.length + " tệp, bỏ qua " + skipped + " tệp trùng hoặc không hợp lệ."'),
    ('\'Click "Save preset" above to snapshot your current filter & DLSS5 settings, or drop .sppreset.json / .ini files here to import.\'',
     '"Nhấn «Lưu cấu hình» ở góc trên để lưu bộ lọc và thông số DLSS5 hiện tại, hoặc kéo thả tệp .sppreset.json / .ini vào đây để nhập."'),
    ("'Replace \"' + replace.name + '\" with the current selection?'",
     '"Ghi đè “" + replace.name + "” bằng lựa chọn hiện tại?"'),
    ('"Enable " + turnOn + " and disable " + turnOff + ". Mods outside the preset will be turned off."',
     '"Sẽ bật " + turnOn + " và tắt " + turnOff + " mod. Các mod không nằm trong cấu hình này sẽ bị tắt."'),
    ('"Imported " + added.length + ". Skipped " + (files.length - added.length) + " duplicate or invalid files."',
     '"Đã nhập " + added.length + " tệp, bỏ qua " + (files.length - added.length) + " tệp trùng hoặc không hợp lệ."'),
    ('"Missing " + plan.missing.length + " Mods. Install them before applying."',
     '"Thiếu " + plan.missing.length + " mod. Hãy cài đủ trước khi áp dụng."'),
    ('"Enable " + turnOn',
     '"Bật " + turnOn + " mod"'),
    ('"Disable " + turnOff',
     '"Tắt " + turnOff + " mod"'),
    ('"Select the matching frame source first (" + sourceLabel2[p.source] + ")."',
     '"Hãy chuyển sang chế độ khung hình tương ứng trước (" + sourceLabel2[p.source] + ")."'),
    ('"Saves frame generation, graphics settings and hotkeys (" + sourceLabel2[status.frameSource] + "). Filters are referenced by file name."',
     '"Lưu thiết lập tạo khung hình, đồ họa và phím tắt (" + sourceLabel2[status.frameSource] + "). Bộ lọc được liên kết theo tên tệp."'),
    ('\'No saved presets yet. Use "Save as preset" or drop .azpreset.json files here.\'',
     '"Chưa có cấu hình nào. Nhấn «Lưu cấu hình» hoặc kéo thả tệp .azpreset.json vào đây."'),
    ('"Switch to " + sourceLabel2[selected.source] + " first (now " + sourceLabel2[status.frameSource] + ")"',
     '"Cần chuyển sang " + sourceLabel2[selected.source] + " trước (hiện tại: " + sourceLabel2[status.frameSource] + ")"'),
    ('\'No NVIDIA RTX card was detected: use OptiScaler frame generation from the "RTX 20/30/40 and other cards" pack. Neural rendering (NR) needs an RTX card.\'',
     '"Không phát hiện card NVIDIA RTX: hãy dùng tạo khung hình OptiScaler trong gói «RTX 20/30/40 & card khác». Tính năng Neural Rendering (NR) yêu cầu card RTX."'),
    ('\'Also turns on DLSS5 neural rendering (NR). Takes effect the next time the game starts. A Mod start turns it off (with appearance Mods it hangs the game) and a normal start turns it back on; for frame generation with appearance Mods, choose "Both".\'',
     '"Sẽ bật kèm Neural Rendering (NR) của DLSS5 và có hiệu lực từ lần mở game sau. Khi khởi chạy cùng mod ngoại hình, tạo khung hình sẽ tạm tắt để tránh treo game; muốn dùng cả hai cùng lúc, hãy chọn «Kết hợp cả hai»."'),
    ('\'"Launch with Mods" is off\'',
     '"Đã tắt «Chơi với Mod»"'),
    ('`Development v${item2.version ?? "?"}`',
     '`Bản phát triển v${item2.version ?? "?"}`'),
    ('`v${item2.version} needs toolbox v${item2.minApp}`',
     '`v${item2.version} yêu cầu launcher từ v${item2.minApp} trở lên`'),
    ('`1.5.5 left about ${mb$1(status.legacyPacks.size)} MB of resource files. ${status.modules.some((item2) => item2.source === "legacy") ? \'Packs marked "Left by 1.5.5" still use them and keep working; \' : ""}once a newer pack is downloaded they can be deleted to free space on C:.`',
     '`Bản 1.5.5 còn để lại khoảng ${mb$1(status.legacyPacks.size)} MB tệp tài nguyên. ${status.modules.some((item2) => item2.source === "legacy") ? "Các gói gắn nhãn «Tệp cũ 1.5.5» vẫn đang dùng bình thường; " : ""}sau khi tải gói mới, bạn có thể xóa để giải phóng ổ C.`'),
    ('railOpen ? "Hide character rail" : "Show character rail"',
     'railOpen ? "Thu gọn danh sách nhân vật" : "Mở danh sách nhân vật"'),
    ('inspectorOpen ? "Hide Mod details" : "Show Mod details"',
     'inspectorOpen ? "Thu gọn chi tiết mod" : "Mở chi tiết mod"'),
    ('`The names of these Mods point to other characters; you dropped them on ${target}:\n\n${other.map((item2) => `${fileName(item2.path)} → ${item2.guess}`).join("\\n")}\n\nMods whose names match no other character still go to ${target}.`',
     '`Tên các mod này có vẻ thuộc nhân vật khác, nhưng bạn lại thả vào ${target}:\n\n${other.map((item2) => `${fileName(item2.path)} → ${item2.guess}`).join("\\n")}\n\nCác mod không khớp nhân vật nào khác vẫn sẽ được xếp vào ${target}.`'),
    ('\'The name cannot contain < > : " / \\\\ | ? * or end with a dot (it is used as a folder name).\'',
     '"Tên không được chứa ký tự < > : \\" / \\\\ | ? * hoặc kết thúc bằng dấu chấm (dùng làm tên thư mục)."'),
    ('\'The current setup is "ReShade DLSS5": a Mod start keeps the filters and the DLSS5 picture (NR) but turns frame generation off (with appearance Mods it hangs the game). For frame generation too, choose "Both" on the DLSS5 & FG page so OptiScaler generates frames.\'',
     '"Đang dùng chế độ «ReShade DLSS5»: khi mở cùng mod, bộ lọc và DLSS5 NR vẫn giữ nguyên nhưng tạo khung hình tạm tắt để tránh treo game. Nếu muốn dùng cả hai, hãy chọn «Kết hợp cả hai» ở mục DLSS5 & FG để OptiScaler tạo khung hình."'),
    ('\'Filters run in ReShade. For OptiScaler frame generation together with filters, choose "Both together" on the DLSS5 page.\'',
     '"Bộ lọc chạy trên ReShade. Để dùng kèm tạo khung hình OptiScaler, hãy chọn «Kết hợp cả hai» ở mục DLSS5 & FG."'),
    ('`The game has ${status.inGame ? `v${status.inGame}` : "old or no"} filters.`',
     '`Trong game đang có bộ lọc ${status.inGame ? `v${status.inGame}` : "bản cũ hoặc chưa cài"}.`'),
    ('`New: ${item2.title.en}, ${item2.note.en}`',
     '`Mới thêm: ${item2.title.en} — ${item2.note.en}`'),
    ('`Updated: ${item2.title.en}, ${item2.note.en}`',
     '`Đã cập nhật: ${item2.title.en} — ${item2.note.en}`'),
    ('added.length === 1 ? "A new built-in function Mod" : `${added.length} new built-in function Mods`',
     'added.length === 1 ? "Có 1 mod chức năng tích hợp mới" : `Có ${added.length} mod chức năng tích hợp mới`'),
    ('("Cài đặt "+String(other[0].guess)+"")',
     '("Xếp vào "+String(other[0].guess))'),
    ('("Xếp vào "+String(target)+"")',
     '("Xếp vào "+String(target))'),
    ('t2("游戏内按键", "Trong game")',
     't2("游戏内按键", "Phím trong game")'),
    ('t2("内置功能 Mod 有更新", "Chức năng được xây dựng mod được cập nhật")',
     't2("内置功能 Mod 有更新", "Mod chức năng tích hợp có bản cập nhật")'),
    ('t2("工具箱现在也支持", "Công cụ cũng hỗ trợ")',
     't2("工具箱现在也支持", "Ứng dụng hiện cũng hỗ trợ")'),
    # Also fix the 1.5.5 / other remaining template literals that might match escaped quotes
    ("`This toolbox now supports ${isSilver ? \"Azur Promilia\" : \"Silver Palace\"} too: click to switch`",
     "`Ứng dụng hiện hỗ trợ thêm ${isSilver ? \"Azur Promilia\" : \"Silver Palace\"} — bấm để chuyển đổi`"),
    ('t2("插件帧生成 ${dlssSettings.fgMultiplier}×",', 't2("插件帧生成 ${dlssSettings.fgMultiplier}×",'),
    ('`FG ${dlssSettings.fgMultiplier}×`', '`Tạo khung hình ${dlssSettings.fgMultiplier}×`'),
    ('t2("更新", "MỚI")', 't2("更新", "Cập nhật")'),
    ('t2("有更新", "MỚI")', 't2("有更新", "Có bản mới")'),
    ('t2("新游戏", "Mới")', 't2("新游戏", "Game mới")'),
    ('t2("我的预设", "Của tôi")', 't2("我的预设", "Cấu hình của tôi")'),
    ('confirm: t2("更新", "MỚI")', 'confirm: t2("更新", "Cập nhật")'),
    ('t2("1.5.5 旧版", "1. 5 tập tin")', 't2("1.5.5 旧版", "Tệp cũ 1.5.5")'),
]

# Natural, idiomatic Vietnamese rewrites keyed by exact zh literal in t2("zh", ...)
RENDERER_T2_VI: dict[str, str] = {
    "%LOCALAPPDATA%\\DLSS5-NR 下的 XeSS 文件；如果其他安装仍依赖此运行库，请保留。":
        "Tệp XeSS trong %LOCALAPPDATA%\\DLSS5-NR. Hãy giữ lại nếu có ứng dụng hoặc game khác còn dùng chung.",
    "1.5.5 旧版": "Tệp cũ 1.5.5",
    "DLSS5 已经是进游戏后才开的。如果开了以后还是卡住或闪退，先关掉 DLSS5 玩；没开 DLSS5 也这样的话，请在「诊断与日志」导出反馈包。":
        "DLSS5 được bật sau khi đã vào game. Nếu bật lên vẫn bị treo hoặc văng game, hãy thử tắt DLSS5; nếu tắt rồi mà vẫn lỗi, hãy xuất gói chẩn đoán để kiểm tra.",
    "Lua 反虚化已开启：用「以 Mod 启动游戏」进游戏后生效。":
        "Đã bật chống mờ (Lua). Sẽ có hiệu lực khi mở game bằng nút Chơi với mod.",
    "Mod 按键状态已重置。": "Đã đặt lại trạng thái phím mod.",
    "Mods 文件夹里没有找到 .dds 贴图文件。": "Không tìm thấy tệp vân bề mặt (.dds) nào trong thư mục mod.",
    "Mods 里的分类文件夹": "Thư mục phân loại trong kho mod",
    "N 卡推荐 DLSS（最稳定）。FidelityFX 在 N 卡上走 FSR4 模拟路径，开 NR 时偶尔会在切换画面时卡死。全部选项都走 DX12 桥接，NR 可用。":
        "Với card NVIDIA, nên chọn DLSS để ổn định nhất. FidelityFX chạy giả lập FSR4 trên NVIDIA và đôi khi có thể treo khi chuyển cảnh lúc bật NR. Mọi tùy chọn đều đi qua cầu DX12 và đều hỗ trợ NR.",
    "OptiScaler 会被移除，它的设置会保存下来供下次使用。":
        "OptiScaler sẽ được gỡ ra khỏi game, nhưng cấu hình vẫn được lưu lại cho lần dùng sau.",
    "OptiScaler 和 ReShade DLSS5 会移出游戏目录（画面滤镜也一起移出），它们的设置会保存下来。换回其他方案时会自动装回，ReShade DLSS5 需要重新安装一次（约一两分钟）。":
        "OptiScaler, ReShade DLSS5 và bộ lọc màu sẽ được tạm gỡ khỏi thư mục game (thiết lập vẫn được lưu lại). Khi chuyển về chế độ khác, ứng dụng sẽ tự nạp lại; riêng ReShade DLSS5 cần khoảng 1–2 phút để cài lại.",
    "RTX 50 系资源包使用 NVIDIA DLSS 多帧生成，可选 2x / 3x / 4x，下次进游戏生效。高倍率需要高刷新率显示器，原生帧率也要够高。":
        "Gói RTX 50 dùng NVIDIA DLSS Multi-Frame Generation (2× / 3× / 4×), có hiệu lực từ lần mở game sau. Nên dùng màn hình tần số quét cao và đảm bảo FPS gốc đủ mượt khi bật bội số cao.",
    "\\n已经装进游戏的文件不受影响。": "\nCác tệp đã cài vào game vẫn giữ nguyên.",
    "\\n所有组件都已换成新下载的版本，旧文件已经不再使用。":
        "\nMọi thành phần đã chuyển sang bản tải mới; các tệp cũ không còn được dùng nữa.",
    "· 完美复原：游戏目录里所有 ReShade、OptiScaler、滤镜的文件、日志和备份（包括 DLSS5 截图文件夹、你在游戏里改过的预设），不管是不是这次安装前就有":
        "· Khôi phục sạch hoàn toàn: chuyển mọi tệp ReShade, OptiScaler, bộ lọc, nhật ký và bản sao lưu trong thư mục game (gồm cả thư mục ảnh chụp DLSS5 và cấu hình chỉnh trong game), bất kể có sẵn từ trước hay không.",
    "· 运行后产生的日志、帧率记录、改过的配置副本移到回收站":
        "· Chuyển nhật ký, lịch sử FPS và các bản sao cấu hình đã chỉnh vào Thùng rác.",
    "· 还原被替换的原文件，移除本工具箱新增的文件（含 OptiScaler、反虚化）":
        "· Khôi phục các tệp gốc đã bị thay và gỡ mọi tệp do launcher thêm vào (gồm OptiScaler và chống mờ).",
    "上次 Mod 启动": "Lần mở cùng mod gần nhất",
    "上次游戏闪退或卡死": "Phiên chơi trước bị treo hoặc văng game",
    "下次「Mod 启动游戏」时生效。": "Có hiệu lực ở lần Chơi với mod tiếp theo.",
    "下载并运行安装程序，适合首次安装或备用更新。":
        "Tải và chạy bộ cài đặt đầy đủ, phù hợp khi cài mới hoặc cập nhật dự phòng.",
    "下载慢时建议从夸克网盘下载安装包": "Nếu tải chậm, hãy tải lại bộ cài đầy đủ ở mục Cập nhật.",
    "下载慢时建议从夸克网盘下载完整安装包": "Nếu tải chậm, hãy thử tải lại bản đầy đủ ở mục Cập nhật.",
    "下载慢时建议从夸克网盘下载完整安装包重新安装": "Nếu tải chậm, hãy cài lại bằng bản cài đặt đầy đủ.",
    "下载慢时建议从夸克网盘下载，再拖进工具箱窗口": "Nếu tải chậm, bạn có thể kéo thả trực tiếp gói đã tải vào cửa sổ launcher.",
    "不需要，已停用：在蓝色星原里它会取到超分后、调色前的画面，配合界面合成时生成的画面会变成真实帧的复制，帧生成实际无效。":
        "Không cần dùng (đã tắt): trong Azur Promilia, tùy chọn này lấy khung hình sau nâng độ phân giải nhưng trước chỉnh màu nên làm khung nội suy chỉ lặp lại khung gốc.",
    "中英双语映射与档案": "Đối chiếu tên song ngữ & hồ sơ",
    "仅保留本次运行的记录。清理记录不会删除本地 Mod。":
        "Chỉ lưu lịch sử của phiên hiện tại. Xóa lịch sử không ảnh hưởng tới các mod trên máy.",
    "以管理员身份启动游戏": "Mở game với quyền Quản trị viên",
    "会先安装 ReShade DLSS5（约一两分钟，原文件会先备份）。":
        "Ứng dụng sẽ cài ReShade DLSS5 trước (mất khoảng 1–2 phút, tệp gốc luôn được sao lưu).",
    "会先还原内置反虚化替换的 6 个资源文件，再开启 Lua 反虚化。\\n\\nLua 反虚化不改游戏文件，作用是镜头贴近时角色不再变透明，和内置的效果不完全一样；它只在「以 Mod 启动」时生效。":
        "Ứng dụng sẽ hoàn nguyên 6 tệp tài nguyên trước rồi mới bật chống mờ bằng Lua.\n\nChống mờ Lua không sửa tệp game, giúp nhân vật không bị mờ trong suốt khi kéo camera lại gần (chỉ hoạt động khi Chơi với mod).",
    "会恢复原来的 ReShade 文件，并移除这次加入当前用户的本机证书。ReShade 组件仍保留。确定继续吗？":
        "Thao tác này sẽ khôi phục tệp ReShade gốc và gỡ chứng chỉ ký cục bộ khỏi tài khoản Windows hiện tại (giữ nguyên thành phần ReShade). Tiếp tục nhé?",
    "会让 OptiScaler 加载不上，请完全退出（含托盘）再进游戏。":
        "Tùy chọn này có thể chặn OptiScaler nạp vào game — hãy thoát hẳn ứng dụng đó (kể cả ở khay hệ thống) trước khi mở game.",
    "作者 horizon8964（AzurLua，MIT），随工具箱更新":
        "Tác giả horizon8964 (AzurLua, MIT), tự động cập nhật kèm launcher.",
    "你在游戏里调整过的预设会保留，新版另存一份。":
        "Cấu hình bạn đã tinh chỉnh trong game vẫn được giữ nguyên; bản mới sẽ lưu riêng bên cạnh.",
    "你在游戏里调整过这个预设；更新滤镜包时会保留你的版本":
        "Bạn đã chỉnh sửa cấu hình này trong game; bản của bạn sẽ được giữ lại khi cập nhật gói bộ lọc.",
    "使用 ReShade 时会自动做签名修复，不需要额外确认。当前还没有。":
        "Launcher tự động sửa chữ ký khi dùng ReShade nên không cần xác nhận thêm. Hiện tính năng này chưa được áp dụng.",
    "保存在工具箱安装目录（不占 C 盘），复制到游戏的 DLSS5-XeFG-ReShade 文件夹":
        "Lưu trong thư mục dữ liệu launcher và sao chép sang thư mục DLSS5-XeFG-ReShade của game.",
    "全部移到回收站，可以从回收站找回。只动游戏目录；游戏自己的文件、你的 Mod 不受影响。":
        "Toàn bộ sẽ được chuyển vào Thùng rác (luôn khôi phục lại được). Chỉ dọn tệp của launcher; dữ liệu gốc của game và mod của bạn không bị ảnh hưởng.",
    "关闭全部 Lua 脚本，保留外观 Mod 的开关状态。":
        "Tắt toàn bộ script Lua, giữ nguyên trạng thái các mod ngoại hình.",
    "关闭全部外观 Mod，保留 Lua 脚本的开关状态。":
        "Tắt toàn bộ mod ngoại hình, giữ nguyên trạng thái các script Lua.",
    "关闭后恢复游戏原本的近镜虚化，便于对比；游戏里也可以按反虚化键切换。":
        "Tắt để trở về hiệu ứng mờ khi kéo camera gần mặc định của game nhằm so sánh. Trong game bạn cũng có thể bấm phím Chống mờ để bật/tắt nhanh.",
    "关闭提示（重开工具箱后会再提醒）": "Ẩn tạm thông báo (sẽ nhắc lại ở lần mở sau)",
    "其他 Lua 脚本：把文件夹或 zip / 7z / rar 拖到这一页即可安装（里面要有 mod.ini），装好后默认关闭。":
        "Kéo thả thư mục hoặc tệp ZIP / 7Z / RAR có chứa mod.ini vào trang này để cài thêm script Lua (mặc định tắt sau khi cài).",
    "内置功能 Mod 有更新": "Mod chức năng tích hợp có bản cập nhật",
    "删除工具箱里的滤镜包": "Gỡ gói bộ lọc khỏi launcher",
    "功能 Mod「角色反虚化」（作者 horizon8964），不改游戏文件，需以 Mod 启动":
        "Mod chống mờ nhân vật (tác giả horizon8964) — không sửa tệp game, cần Chơi với mod.",
    "单个按键，不支持组合键。面板里的其他快捷键可在游戏内「快捷键」页修改，会自动保存。":
        "Chỉ dùng 1 phím đơn (không kết hợp Ctrl/Alt/Shift). Các phím còn lại chỉnh trực tiếp trong tab Phím tắt trong game và tự động lưu.",
    "原版画面：不加载 ReShade 和 OptiScaler":
        "Đồ họa gốc của game (không nạp ReShade hay OptiScaler).",
    "去掉游戏目录里装进去的所有东西：ReShade、OptiScaler、滤镜的全部文件、日志和备份（包括安装前就有的、DLSS5 截图）。都移到回收站；只动游戏目录，游戏文件和 Mod 不动。":
        "Chuyển toàn bộ tệp ReShade, OptiScaler, bộ lọc, nhật ký và bản sao lưu (kể cả ảnh chụp DLSS5) vào Thùng rác. Chỉ dọn phần plugin; tệp gốc của game và mod vẫn an toàn.",
    "反虚化已关闭，原文件已还原。": "Đã tắt chống mờ và khôi phục tệp gốc.",
    "只下载变动的文件。": "Chỉ tải những tệp có thay đổi.",
    "只下载变化的文件，校验后自动替换。": "Chỉ tải tệp thay đổi, kiểm tra toàn vẹn rồi tự áp dụng.",
    "只下载变化的文件，校验后自动替换。下载慢时建议从夸克网盘下载完整安装包。":
        "Chỉ tải tệp thay đổi, kiểm tra toàn vẹn rồi tự áp dụng. Nếu mạng chậm, hãy thử tải lại bản cài đặt đầy đủ.",
    "四种方案任选其一，随时可以切换。点击方案卡片切换或安装；已经装好的会提示已安装。推荐 OptiScaler · DLSS5。":
        "Chọn 1 trong 4 chế độ đồ họa và chuyển đổi bất cứ lúc nào. Nhấn vào thẻ để cài hoặc áp dụng (khuyên dùng OptiScaler · DLSS5).",
    "在 WeGame 里为蓝色星原开启「纯净模式」，并关闭「应用内工具」和「好友」功能，再用 OptiScaler 插帧。否则 WeGame 的游戏内登录框会画不出来，游戏会卡在登录。":
        "Trên WeGame, hãy bật chế độ tinh gọn cho Azur Promilia rồi tắt Công cụ trong ứng dụng và Bạn bè trước khi dùng OptiScaler; nếu không, hộp đăng nhập WeGame sẽ không hiển thị được.",
    "在游戏内 OPT 面板改了选项后进不去游戏时使用：恢复工具箱的初始设置，重新生成 OptiScaler.ini。":
        "Dùng khi chỉnh nhầm tùy chọn trong bảng OPT khiến không vào được game: khôi phục cấu hình mặc định và tạo lại OptiScaler.ini.",
    "在游戏画界面（UI）之前取一张不含界面的画面交给帧生成。需要和「界面合成」一起开，界面才不会拖影。":
        "Lấy khung hình trước khi vẽ giao diện (UI) để đưa vào tạo khung hình. Hãy bật kèm Tách ghép UI để chữ và biểu tượng không bị bóng mờ.",
    "在游戏的 Mod 文件夹里": "Trong thư mục mod của game",
    "在游戏里切换一次（不用切回游戏按键）": "Đổi ngay trong game (không cần tự bấm phím)",
    "外观 Mod（APMI / 3DMigoto）改模型和贴图；Lua 脚本改游戏逻辑，如第一人称、隐藏 HUD。两类可以同时用，也能和 ReShade、OptiScaler 一起进游戏；有启用的 Lua 脚本时才会加载 Lua 运行时。只用某一类时，另一类这次不会进游戏。":
        "Mod ngoại hình (APMI / 3DMigoto) thay đổi mô hình và vân bề mặt; script Lua chỉnh lối chơi như góc nhìn thứ nhất hay ẩn HUD. Cả hai dùng chung tốt với ReShade và OptiScaler — launcher chỉ nạp thành phần thực sự cần dùng.",
    "如其他工具也依赖 %LOCALAPPDATA%\\DLSS5-NR，请保持关闭。":
        "Hãy để tắt nếu có công cụ khác cũng dùng chung %LOCALAPPDATA%\\DLSS5-NR.",
    "它会抢先注入游戏，导致 OptiScaler 无法加载（插帧、NR、OPT 面板都不生效）。请先完全退出 MSI Afterburner（小飞机）和 RTSS（包括托盘图标），再启动游戏；或者在 RTSS 里为 AzurPromilia.exe 关闭「应用程序检测」。":
        "MSI Afterburner / RTSS sẽ chèn trước vào game khiến OptiScaler không nạp được (mất tạo khung hình, NR và bảng OPT). Hãy thoát hẳn cả hai (kể cả ở khay hệ thống) trước khi mở game, hoặc tắt Application Detection cho AzurPromilia.exe trong RTSS.",
    "安装约需一两分钟，原文件会先备份，可以随时恢复。":
        "Quá trình cài mất khoảng 1–2 phút; tệp gốc luôn được sao lưu để khôi phục bất cứ lúc nào.",
    "密码已重置，请用新密码登录。": "Đã đặt lại mật khẩu. Bạn có thể đăng nhập bằng mật khẩu mới.",
    "导入组件文件…": "Nhập gói thành phần…",
    "将把游戏目录恢复到安装前：": "Khôi phục thư mục game về trạng thái trước khi cài:",
    "将替换游戏数据目录（AzurPromilia_Data / AzurPromiliaJP_Data）中的 6 个资源文件，去掉画面的虚化效果。原文件会先备份，关闭开关即可还原。继续吗？":
        "Sẽ thay 6 tệp tài nguyên trong AzurPromilia_Data / AzurPromiliaJP_Data để gỡ hiệu ứng mờ. Tệp gốc được sao lưu và tự hoàn nguyên khi tắt công tắc. Tiếp tục?",
    "将未压缩的 RGBA8 贴图无损级转为 GPU 原生 BC7，节省约 75% 空间与显存":
        "Chuyển vân bề mặt RGBA8 chưa nén sang chuẩn BC7 tối ưu cho GPU, tiết kiệm ~75% dung lượng đĩa và VRAM.",
    "工具箱本体已经能加载全部 Mod（兼容 xymm 类 Mod）、功能 Mod 和 Lua 反虚化，只用 Mod 不需要下载任何东西。要用 DLSS5 画质增强和帧生成，按显卡下载一个画质包：50 系选左边，其他显卡选右边。画质包保存在工具箱安装目录（不占 C 盘），单独检查更新，不跟软件更新一起下载。":
        "Launcher đã nạp sẵn toàn bộ mod (gồm xymm), mod chức năng và chống mờ Lua — chỉ dùng mod thì không cần tải thêm. Muốn bật DLSS5 và tạo khung hình, hãy chọn đúng gói GPU (RTX 50 bên trái, card khác bên phải); gói được lưu riêng và cập nhật độc lập.",
    "已为本机 ReShade 做了签名修复：只签本工具箱自带的 d3d11.dll，临时私钥会删除。这会改当前 Windows 用户的受信任根证书，不是官方签名。":
        "Đã ký cục bộ tệp d3d11.dll đi kèm launcher và xóa khóa riêng tạm thời. Lưu ý: thao tác này thêm chứng chỉ tự ký vào kho tin cậy của tài khoản Windows hiện tại.",
    "已保存，下次 Mod 启动游戏时生效。": "Đã lưu — có hiệu lực từ lần Chơi với mod tiếp theo.",
    "已保存，下次进游戏生效。": "Đã lưu — có hiệu lực từ lần mở game tiếp theo.",
    "已保存，游戏里立即生效。": "Đã lưu — áp dụng ngay trong game.",
    "已取消，游戏文件已恢复。": "Đã hủy và khôi phục tệp game như cũ.",
    "已在游戏中切换。": "Đã chuyển ngay trong game.",
    "已在游戏中即时启用 Mod（无卡顿）。": "Đã bật mod trực tiếp trong game (không khựng hình).",
    "已在游戏中即时隐藏 Mod（无卡顿）。": "Đã ẩn mod trực tiếp trong game (không khựng hình).",
    "已在游戏中应用。": "Đã áp dụng trong game.",
    "已安装的 ReShade DLSS5 / OptiScaler 会换成这个画质包里的版本（原文件都有备份）。":
        "Bản ReShade DLSS5 / OptiScaler hiện có sẽ được cập nhật theo gói này (tệp gốc đã được sao lưu).",
    "已还原签名修复。ReShade 仍保留。": "Đã hoàn nguyên bản vá chữ ký. ReShade vẫn được giữ nguyên.",
    "已通知游戏重新加载 Mod，几帧内生效。": "Đã gửi lệnh nạp lại mod — thay đổi sẽ hiển thị sau vài khung hình.",
    "帧生成前的原生帧率建议保持在 60 fps 以上。开启 NR、使用 2K / 4K 分辨率时帧率容易偏低，可降低游戏分辨率，或在 DLSS5 面板把渲染比例调低、处理次数改为 1 次。「诊断与日志」会显示上次游戏的原生帧率。":
        "Nên giữ FPS gốc trên 60 fps trước khi bật tạo khung hình. Khi bật NR ở độ phân giải 2K/4K, bạn có thể hạ độ phân giải game hoặc chỉnh tỉ lệ render thấp hơn và đặt số pass về 1 trong bảng DLSS5. Mục Chẩn đoán có thống kê FPS gốc của phiên gần nhất.",
    "并关闭应用内工具和好友功能，否则会卡在登录。":
        "Tắt kèm Công cụ trong ứng dụng và Bạn bè để tránh bị treo ở màn đăng nhập.",
    "当前是「OptiScaler · DLSS5」方案，游戏里不加载 ReShade":
        "Đang dùng chế độ OptiScaler · DLSS5 nên game không nạp ReShade.",
    "所有改动都有备份，可以随时切换回来。": "Mọi thay đổi đều được sao lưu — chuyển lại lúc nào cũng được.",
    "打开启动与崩溃记录": "Mở nhật ký khởi chạy & lỗi crash",
    "打开游戏根目录": "Mở thư mục game",
    "把图片拖到这里，或复制图片后点这里按 Ctrl+V，设为预览图（preview_SP）":
        "Kéo thả ảnh vào đây, hoặc sao chép ảnh rồi nhấn vào đây và bấm Ctrl+V để đặt ảnh bìa (preview_SP).",
    "按 Backspace 清除。": "Nhấn Backspace để xóa phím.",
    "按安装记录逐个还原，不会删除你自己的文件；被你改过的受管文件会先另存一份副本。":
        "Hoàn nguyên từng tệp theo đúng nhật ký cài đặt — không xóa tệp riêng của bạn. Tệp đã chỉnh tay sẽ được sao lưu riêng trước khi khôi phục.",
    "排查问题时再打开：OptiScaler 会写 OptiScaler.log（含界面绘制追踪），供「诊断与日志」和反馈包使用。平时保持关闭。":
        "Chỉ bật khi cần gỡ lỗi: OptiScaler sẽ ghi tệp OptiScaler.log kèm thông tin vẽ UI cho mục Chẩn đoán. Bình thường nên để tắt.",
    "改为进大世界后再开": "Đổi sang bật sau khi vào bản đồ",
    "数字代表各部件的状态档位。游戏关闭时修改的值，会作为下次启动游戏的初始外观。":
        "Các con số tương ứng trạng thái từng bộ phận; giá trị chỉnh khi game đang tắt sẽ là trạng thái mặc định ở lần mở sau.",
    "文件不完整。请修复或拖入作者发布的完整压缩包。":
        "Bộ tệp chưa đầy đủ. Hãy nhấn Sửa lỗi hoặc kéo thả bản phát hành đầy đủ từ tác giả vào đây.",
    "文件替换需要另外下载（「软件更新」页）；本机自带的 Lua 反虚化能用就不需要":
        "Cách thay tệp cần tải riêng ở mục Cập nhật; nếu chống mờ Lua hoạt động tốt thì bạn không cần tải thêm.",
    "新环境会自动选在剩余空间最大的本地磁盘；更改路径时可选择是否把已有 Mod 一并移动过去。":
        "Thư viện mới sẽ tự chọn ổ đĩa cục bộ còn trống nhiều nhất; khi đổi đường dẫn, bạn có thể chuyển luôn toàn bộ mod cũ sang thư mục mới.",
    "新角色、NPC 或你自己的分类": "Nhân vật mới, NPC hoặc nhóm tự tạo",
    "无法打开工坊链接，请重试。": "Không mở được liên kết kho mod. Vui lòng thử lại.",
    "日志、帧率 CSV、截图文件夹、改动副本移到回收站（只清理安装后新出现的）。":
        "Chuyển nhật ký, tệp CSV FPS, thư mục ảnh chụp và bản sao cấu hình vào Thùng rác (chỉ dọn phần phát sinh sau khi cài).",
    "暂无邀请码，请刷新重试。": "Chưa có mã mời. Hãy nhấn Làm mới để thử lại.",
    "暂时无法读取每周任务和资格卡，请刷新重试。":
        "Tạm thời chưa tải được nhiệm vụ tuần và thẻ lượt tải. Hãy làm mới sau.",
    "更新": "Cập nhật",
    "更新说明和在线更新文件都经过发布者签名校验。选择在线更新只下载变化的文件，也可使用完整安装包。":
        "Ghi chú và tệp cập nhật đều được xác minh chữ ký. Cập nhật trực tuyến chỉ tải phần thay đổi, hoặc bạn có thể dùng bộ cài đầy đủ.",
    "替换 6 个游戏资源文件；部分区服或游戏版本可能不生效":
        "Thay 6 tệp tài nguyên game; một số máy chủ hoặc phiên bản có thể không có tác dụng.",
    "替换资源文件，可随时还原": "Thay tệp tài nguyên game, hoàn nguyên bất cứ lúc nào.",
    "有更新": "Có bản mới",
    "新游戏": "Game mới",
    "我的预设": "Cấu hình của tôi",
    "最新版本": "Phiên bản mới nhất",
    "最近一次游戏日志：": "Nhật ký game gần nhất: ",
    "最近日志时间：": "Cập nhật log gần nhất: ",
    "本机自带的 Lua 反虚化能用，就不需要下载这个。只有 Lua 反虚化在你的区服或游戏版本上不生效时，再下载它改用文件替换（替换 6 个游戏资源文件，可随时还原）。也可以在创意工坊获取。":
        "Nếu chống mờ Lua đã hoạt động tốt, bạn không cần tải gói này. Chỉ dùng khi bản game của bạn không hỗ trợ Lua (gói sẽ thay 6 tệp tài nguyên và hoàn nguyên được bất cứ lúc nào).",
    "松开即可导入：预设 .ini、带 Shaders 的文件夹或压缩包；滤镜包 .azpack":
        "Thả để nhập: cấu hình .ini, thư mục/tệp nén có Shaders, hoặc gói bộ lọc .azpack.",
    "检查并修复本体文件": "Kiểm tra và sửa tệp launcher",
    "正在恢复原始文件…": "Đang khôi phục tệp gốc…",
    "正在恢复游戏目录…": "Đang khôi phục thư mục game…",
    "正在打开游戏根目录…": "Đang mở thư mục game…",
    "没有导入新的 Mod。": "Chưa nhập thêm mod mới nào.",
    "注册成功，建议验证邮箱以便找回密码。": "Đăng ký thành công. Nên xác minh email để dễ khôi phục mật khẩu.",
    "注册成功，邀请码尚未绑定。请在下方重新绑定。": "Đăng ký thành công, nhưng mã mời chưa được gắn. Bạn có thể nhập lại bên dưới.",
    "清理 1.5.5 旧资源包": "Dọn tệp tài nguyên cũ 1.5.5",
    "游戏内不加载画质插件；外观 Mod 和功能 Mod 照常可用":
        "Không nạp plugin đồ họa; mod ngoại hình và mod chức năng vẫn hoạt động bình thường.",
    "游戏内加载：ReShade（DLSS5 插件、帧率浮窗）":
        "Nạp trong game: ReShade (plugin DLSS5 & bộ đếm FPS).",
    "游戏内加载：ReShade（仅滤镜，DLSS5 插件暂移出）+ OptiScaler；可以和外观 Mod 一起用帧生成":
        "Nạp trong game: ReShade (chỉ giữ bộ lọc) + OptiScaler — dùng được tạo khung hình cùng mod ngoại hình.",
    "游戏在运行，但共享内存没有开放给工具箱，这次请在游戏里按 F10；下次用「Mod 启动游戏」启动即可实时切换。":
        "Game đang chạy nhưng chưa mở bộ nhớ chia sẻ với launcher. Lần này hãy bấm F10 trong game; từ lần mở bằng Chơi với mod sau sẽ đổi trực tiếp được.",
    "游戏按原版画面运行，没有 DLSS5、帧生成和画面滤镜。想再用时点上面任意一个方案。":
        "Game chạy bằng đồ họa gốc (không DLSS5, không tạo khung hình, không bộ lọc). Muốn bật lại, chỉ cần chọn một chế độ phía trên.",
    "游戏提示": "Thông báo game",
    "游戏收到了，但没有变化：角色可能不在画面里，或这个键有条件限制。":
        "Game đã nhận lệnh nhưng chưa có thay đổi — có thể nhân vật không ở trong khung hình hoặc phím này chỉ hoạt động ở điều kiện nhất định.",
    "游戏正在运行，退出游戏后点「同步到游戏」。":
        "Game đang chạy — hãy thoát game rồi nhấn Đồng bộ vào game.",
    "游戏正在运行：在这里点「应用」会直接切换游戏里的滤镜，不用切回游戏。":
        "Game đang chạy: nhấn Áp dụng để đổi bộ lọc ngay lập tức mà không cần thoát.",
    "游戏目录已恢复到安装前的样子。": "Thư mục game đã trở về đúng trạng thái trước khi cài.",
    "游戏运行中点击按键按钮等于在游戏里按一次，修改状态值会立即切到对应档位，无需切窗或按 F10。":
        "Khi game đang chạy, bấm nút phím ở đây tương đương bấm trực tiếp trong game; đổi số trạng thái sẽ áp dụng ngay mà không cần Alt+Tab hay bấm F10.",
    "游戏运行中，点按键或改数值立即生效": "Đổi phím và trạng thái trực tiếp khi đang chơi",
    "游戏运行中，请退出游戏后再应用预设": "Hãy thoát game trước khi áp dụng cấu hình.",
    "游戏运行中，退出游戏后再更新": "Hãy thoát game trước khi cập nhật.",
    "游戏运行时可用": "Dùng được khi đang chơi",
    "游戏里一秒内生效。": "Áp dụng trong game sau khoảng 1 giây.",
    "游戏里没有连上 Mod 加载器（不是用「Mod 启动游戏」启动的？），改动会在下次 Mod 启动时生效。":
        "Chưa kết nối được với trình nạp mod trong game (có thể bạn mở game không qua nút Chơi với mod). Thay đổi sẽ áp dụng ở lần mở sau.",
    "游戏里直接切换「画面滤镜」的预设，按顺序轮换（包括「关闭滤镜」）。":
        "Xoay vòng nhanh các bộ lọc màu ngay trong game (bao gồm cả tắt bộ lọc).",
    "用 azur-xxmi.dll 这个名字注入，避免其他插件按文件名拦截 d3d11.dll。":
        "Nạp qua tên azur-xxmi.dll để tránh plugin khác chặn nhầm d3d11.dll.",
    "用最近一张游戏截图当预览": "Lấy ảnh chụp game mới nhất làm ảnh xem trước",
    "画质包只带 DLSS5 和帧生成。想换画面风格（写实、柔光、动漫、重阴影……），再下载滤镜包。它单独更新：有新预设或着色器修复时这里会提示，只下载变动的文件。":
        "Gói GPU chỉ gồm DLSS5 và tạo khung hình. Muốn đổi tông màu (chân thực, dịu nhẹ, anime, tương phản sâu…), hãy tải thêm gói bộ lọc — gói này tự báo cập nhật riêng và chỉ tải tệp thay đổi.",
    "白银之城的画质包与滤镜单独更新，存放在工具箱安装目录下的 modules\\silver 文件夹。":
        "Gói GPU và bộ lọc Silver Palace được cập nhật độc lập và lưu trong thư mục dữ liệu launcher (modules\\silver).",
    "社区模组，作者 AhKiu69（PolyForm 非商业许可），随工具箱更新":
        "Mod cộng đồng của AhKiu69 (giấy phép PolyForm Noncommercial), cập nhật kèm launcher.",
    "站内下载会自动安装。使用网盘时，将压缩包或自解压包拖入工具箱的 Mod 管理页即可安装。":
        "Tải trực tiếp sẽ tự động cài. Nếu dùng tệp tải ngoài, chỉ cần kéo thả tệp nén vào trang Mod để cài.",
    "第 1 步 · 选择游戏位置": "Bước 1 · Chọn thư mục game",
    "角色的名字，也是它在 Mods 文件夹里的分类文件夹名。添加后，把 Mod 拖到它的卡片上，或在它的页面里导入，就会装进这个分类。":
        "Tên nhân vật đồng thời là tên thư mục phân loại trong kho mod. Sau khi tạo, chỉ cần kéo thả mod vào thẻ nhân vật hoặc nhập trong trang chi tiết.",
    "记录诊断日志": "Ghi nhật ký chẩn đoán",
    "设置密码": "Đặt mật khẩu",
    "该 Mod 目录下没有找到 .dds 贴图文件。": "Không tìm thấy tệp vân bề mặt (.dds) trong thư mục mod này.",
    "该角色还没有 PAK Mod。导入压缩包、模序自解压包（.exe / .sfx / .mp4）、文件夹或 .pak / .ucas / .utoc 文件（可一次选多个），或直接拖到这里，会自动归入这个角色；导入后默认禁用。":
        "Nhân vật này chưa có mod PAK nào. Hãy nhập hoặc kéo thả tệp nén, gói tự giải nén (.exe / .sfx / .mp4), thư mục hoặc tệp .pak / .ucas / .utoc vào đây — mod mới sẽ được xếp đúng nhân vật và mặc định tắt.",
    "请先在「开始游戏」页选择游戏": "Hãy chọn thư mục game ở trang Chơi trước.",
    "请先退出游戏，其他操作结束后自动安装。": "Hãy thoát game; launcher sẽ tự cài sau khi các tác vụ khác hoàn tất.",
    "请填写新邮箱，并输入发送到新邮箱的验证码。": "Nhập email mới và mã xác minh vừa gửi tới hộp thư đó.",
    "请输入已验证的邮箱。重置后，所有设备都需要重新登录。":
        "Nhập email đã xác minh. Sau khi đặt lại mật khẩu, mọi thiết bị sẽ cần đăng nhập lại.",
    "请选择游戏根目录中的 AzurPromilia.exe（日服为 AzurPromiliaJP.exe），再安装插帧组件。右侧的反虚化是可选功能，选好游戏后可按需开启。":
        "Hãy chọn AzurPromilia.exe (hoặc AzurPromiliaJP.exe với bản Nhật) trước khi cài tạo khung hình. Tùy chọn chống mờ bên phải có thể bật sau khi chọn game.",
    "账号信息未能同步，请刷新重试。": "Chưa đồng bộ được thông tin tài khoản. Hãy nhấn Làm mới để thử lại.",
    "资格卡已使用。": "Đã kích hoạt thẻ lượt tải.",
    "资格卡已使用，有效期至 ": "Đã kích hoạt thẻ lượt tải — có hiệu lực đến ",
    "还没有拿到组件列表（离线或服务器暂时不可用）。可以点「检查组件更新」重试，或从夸克网盘下载后导入。":
        "Chưa lấy được danh sách thành phần (có thể đang mất mạng hoặc máy chủ bận). Hãy nhấn Kiểm tra cập nhật để thử lại hoặc nhập tệp .sppack thủ công.",
    "还没有选择游戏位置。请先在「开始游戏」页选择游戏，滤镜才能复制进游戏。":
        "Chưa chọn thư mục game. Hãy chọn game ở trang Chơi trước để đồng bộ bộ lọc.",
    "这个版本没有附带 Lua 脚本运行时。": "Phiên bản này không kèm môi trường chạy script Lua.",
    "这次游戏启动时还没有滤镜切换插件，重启一次游戏后就能在这里直接切换。":
        "Lần mở game này chưa nạp plugin chuyển bộ lọc — hãy khởi động lại game một lần để đổi trực tiếp tại đây.",
    "进游戏时 DLSS5 先关着，进大世界后在游戏内 OPT 面板里打开（DLSS5 开关键已在面板里解除绑定）。":
        "Khi vào game, DLSS5 sẽ tạm tắt; hãy mở bảng OPT sau khi đã vào bản đồ để bật lên (phím tắt bật/tắt DLSS5 đã được bỏ gán để tránh bấm nhầm).",
    "选择一个 Mod 查看详情与切换键。": "Chọn một mod để xem chi tiết và phím bật/tắt.",
    "选择文件": "Chọn tệp",
    "通过官方启动器启动": "Mở qua trình khởi chạy chính thức",
    "邮箱已验证，可用于找回密码。": "Email đã xác minh — có thể dùng để khôi phục mật khẩu.",
    "镜头贴近时角色不变透明 · 以 Mod 启动生效": "Giữ nhân vật không bị mờ khi zoom gần · hoạt động khi Chơi với mod.",
    "需要先装好 ReShade DLSS5；游戏里按 Home 打开面板也能切换预设":
        "Cần cài ReShade DLSS5 trước. Trong game, nhấn Home để mở bảng và đổi cấu hình.",
    "需要在游戏设置里开启任意超分（DLSS / FSR 等），OptiScaler 才能拿到帧生成需要的数据。":
        "Hãy bật một chế độ nâng độ phân giải (DLSS / FSR…) trong cài đặt game để OptiScaler có dữ liệu tạo khung hình.",
    "面板键被游戏占用时使用。": "Dùng khi phím mở bảng bị game chiếm.",
    "预设 .ini、带 Shaders 的文件夹或压缩包可以直接拖进这页；你导入的预设更新时不会被覆盖。":
        "Kéo thả tệp cấu hình .ini, thư mục hoặc tệp nén chứa Shaders vào trang này — các cấu hình bạn tự thêm sẽ không bao giờ bị ghi đè khi cập nhật.",
    "高倍率需要高刷新率显示器。": "Bội số khung hình cao cần màn hình tần số quét cao.",
    "默认 FidelityFX；也可选 XeSS、FSR 2.2。全部选项都走 DX12 桥接，NR 可用。":
        "Mặc định là FidelityFX; bạn cũng có thể chọn XeSS hoặc FSR 2.2. Mọi tùy chọn đều chạy qua cầu DX12 và hỗ trợ NR.",
    "默认 winmm.dll；如果游戏没有加载 OptiScaler，再试 dxgi.dll。":
        "Mặc định dùng winmm.dll; nếu game chưa nạp OptiScaler, hãy thử chuyển sang dxgi.dll.",
    "默认关闭。只在直接启动黑屏时打开；游戏的反作弊常会拦住这种方式的注入":
        "Mặc định tắt. Chỉ bật khi mở trực tiếp bị màn hình đen — lưu ý hệ thống chống gian lận của game thường chặn cách nạp này.",
    "默认关闭：工具箱直接启动游戏并加载 Mod。只有直接启动黑屏时才打开：打开后先启动官方启动器，在里面点「开始游戏」后注入。游戏的反作弊常会拦住这种方式（刚退出游戏几分钟内最常见），注入失败时请关掉这项。":
        "Mặc định tắt để launcher mở thẳng game kèm mod. Chỉ bật khi vào trực tiếp bị đen màn hình (launcher sẽ mở trình khởi chạy chính thức rồi mới nạp mod — nhưng hệ thống chống gian lận dễ chặn cách này, nhất là ngay sau khi vừa thoát game).",
    "默认开启（会弹 UAC）。关掉后不弹 UAC，但游戏可能会自己重开一份，Mod 就加载不上。":
        "Mặc định bật (có hiện hộp UAC). Nếu tắt sẽ không hiện UAC nhưng game có thể tự mở lại tiến trình mới khiến mod không nạp được.",
    "夸克备用下载": "Tải bản dự phòng",
}

# ---------------------------------------------------------------------------
# 2. MAIN PROCESS POLISH (localized-index.cjs)
# ---------------------------------------------------------------------------

MAIN_RAW_ERRORS: list[tuple[str, str]] = [
    ('new Error("Mod 中不能包含链接。")', 'new Error("Mod không được chứa liên kết tượng trưng (symlink).")'),
    ('new Error("Mod 存储路径配置无效。")', 'new Error("Cấu hình đường dẫn lưu trữ mod không hợp lệ.")'),
    ('new Error("Mod 库或启用清单已变化，请重新核对预设。")', 'new Error("Kho mod hoặc danh sách đang bật đã thay đổi. Hãy kiểm tra lại cấu hình.")'),
    ('new Error("Mod 文件不完整，请刷新。")', 'new Error("Tệp mod chưa đầy đủ. Hãy làm mới danh sách.")'),
    ('new Error("Mod 文件已变化，请刷新。")', 'new Error("Tệp mod đã thay đổi. Hãy làm mới danh sách.")'),
    ('new Error("Mod 热重载设置无效。")', 'new Error("Thiết lập nạp nóng mod không hợp lệ.")'),
    ('new Error("Mod 窗口或游戏目录已变化，请重新打开。")', 'new Error("Cửa sổ mod hoặc thư mục game đã thay đổi. Hãy mở lại.")'),
    ('new Error("Mod 路径已变化，请刷新。")', 'new Error("Đường dẫn mod đã thay đổi. Hãy làm mới danh sách.")'),
    ('new Error("Mod 路径设置不可用。")', 'new Error("Không truy cập được thiết lập đường dẫn mod.")'),
    ('new Error("加载模式已变化，请刷新。")', 'new Error("Chế độ nạp mod đã thay đổi. Hãy làm mới danh sách.")'),
    ('new Error("单选分类已变化或包含启动脚本，请刷新后重试。")', 'new Error("Nhóm chọn đơn đã thay đổi hoặc có chứa script khởi động. Hãy làm mới rồi thử lại.")'),
    ('new Error("原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。")', 'new Error("Đã chuyển bản gốc vào Thùng rác nhưng chưa dọn được bản sao trong game. Hãy làm mới và kiểm tra thư mục Mod.")'),
    ('new Error("同名 Pak 已启用，请先禁用冲突的 Mod。")', 'new Error("Đã có một tệp PAK trùng tên đang bật. Hãy tắt mod xung đột trước.")'),
    ('new Error("同名停用文件已存在，已停止操作。")', 'new Error("Đã có tệp tạm tắt trùng tên nên thao tác đã dừng lại.")'),
    ('new Error("启动脚本或部署状态已变化，请退出游戏再操作。")', 'new Error("Script khởi động hoặc trạng thái triển khai đã thay đổi. Hãy thoát game rồi thử lại.")'),
    ('new Error("图片超过 8 MB，请换一张小一点的。")', 'new Error("Ảnh vượt quá 8 MB. Hãy chọn ảnh nhỏ hơn.")'),
    ('new Error("已有其他 Everlight 安装标记，请先检查。")', 'new Error("Phát hiện dấu vết cài đặt Everlight khác. Hãy kiểm tra trước.")'),
    ('new Error("库中有其他文件，请先手动整理。")', 'new Error("Thư mục mod trong kho đang chứa tệp lạ. Hãy dọn dẹp thủ công trước.")'),
    ('new Error("应用后清单不一致。")', 'new Error("Danh sách mod sau khi áp dụng không khớp.")'),
    ('new Error("当前已使用这个 Mod 路径。")', 'new Error("Bạn đang dùng sẵn đường dẫn mod này rồi.")'),
    ('new Error("找不到 Mod 原件。")', 'new Error("Không tìm thấy tệp mod gốc.")'),
    ('new Error("找不到 Mod 文件夹。")', 'new Error("Không tìm thấy thư mục mod.")'),
    ('new Error("找不到预览图。")', 'new Error("Không tìm thấy ảnh xem trước.")'),
    ('new Error("无效的 Mod 名称。")', 'new Error("Tên mod không hợp lệ.")'),
    ('new Error("无效的 Mod 来源。")', 'new Error("Nguồn mod không hợp lệ.")'),
    ('new Error("无效的 Mod 路径。")', 'new Error("Đường dẫn mod không hợp lệ.")'),
    ('new Error("无效的分类文件夹名。")', 'new Error("Tên thư mục nhóm không hợp lệ.")'),
    ('new Error("无效的预览图。")', 'new Error("Ảnh xem trước không hợp lệ.")'),
    ('new Error("无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。")', 'new Error("Không chuyển được mod vào Thùng rác. Hãy kiểm tra tệp có đang bị khóa hay không.")'),
    ('new Error("无法打开 Mod 文件夹。")', 'new Error("Không mở được thư mục mod.")'),
    ('new Error("游戏副本已变化或库中有同名文件，请刷新后检查。")', 'new Error("Bản sao trong game đã đổi hoặc kho đã có tệp trùng tên. Hãy làm mới để kiểm tra.")'),
    ('new Error("游戏副本已变化，取消移除。")', 'new Error("Bản sao trong game đã thay đổi nên đã hủy thao tác gỡ.")'),
    ('new Error("游戏副本有变化，请先检查。")', 'new Error("Bản sao trong game đã thay đổi. Hãy kiểm tra trước.")'),
    ('new Error("游戏目录已有同名文件夹或副本已变化，请先检查。")', 'new Error("Thư mục game đã có thư mục trùng tên hoặc bản sao đã đổi. Hãy kiểm tra trước.")'),
    ('new Error("系统回收站不可用，已取消删除。")', 'new Error("Thùng rác hệ thống không khả dụng nên đã hủy xóa.")'),
    ('new Error("该链接已失效，请刷新创意工坊。")', 'new Error("Liên kết tải đã hết hạn. Hãy làm mới kho mod.")'),
    ('new Error("请先在首页选择游戏路径。")', 'new Error("Hãy chọn thư mục game ở trang Chơi trước.")'),
    ('new Error("请先选择游戏目录。")', 'new Error("Hãy chọn thư mục game trước.")'),
    ('new Error("请先选择游戏路径。")', 'new Error("Hãy chọn đường dẫn game trước.")'),
    ('new Error("请拖入或粘贴一张图片。")', 'new Error("Hãy kéo thả hoặc dán một hình ảnh.")'),
    ('new Error("请选择 Mod 文件夹、ZIP / 7Z / RAR 压缩包、模序自解压包（.exe / .sfx / .mp4），或 .pak / .ucas / .utoc 文件。")', 'new Error("Hãy chọn thư mục mod, tệp nén ZIP / 7Z / RAR, gói tự giải nén (.exe / .sfx / .mp4) hoặc tệp .pak / .ucas / .utoc.")'),
    ('new Error("请选择本地 Mod 文件夹。")', 'new Error("Hãy chọn thư mục mod trên ổ đĩa cục bộ.")'),
    ('new Error("请选择游戏目录和当前 Mod 库之外的独立文件夹。")', 'new Error("Hãy chọn một thư mục riêng nằm ngoài thư mục game và kho mod hiện tại.")'),
    ('new Error("请选择空文件夹或已有的白银之城 Mod 库。")', 'new Error("Hãy chọn thư mục trống hoặc kho mod Silver Palace có sẵn.")'),
    ('new Error("请重新选择 Mod 存储路径。")', 'new Error("Hãy chọn lại đường dẫn lưu trữ mod.")'),
    ('new Error("迁移需要空文件夹，以免覆盖已有文件。可新建文件夹，或选择仅切换路径。")', 'new Error("Cần chọn thư mục trống khi di chuyển để tránh ghi đè tệp cũ. Bạn có thể tạo thư mục mới hoặc chọn chỉ đổi đường dẫn.")'),
    ('new Error("这不是 png、jpg、webp、gif 或 bmp 图片。")', 'new Error("Tệp này không phải ảnh PNG, JPG, WebP, GIF hay BMP.")'),
    ('new Error("这里有不止一套 Mod 文件，请分开导入。")', 'new Error("Thư mục này chứa nhiều bộ mod khác nhau. Hãy tách riêng rồi nhập từng bộ.")'),
    ('new Error(`「${_}」里已有同名 Mod，请先检查。`)', 'new Error(`Trong “${_}” đã có mod trùng tên. Hãy kiểm tra trước.`)'),
]

# Remaining English strings in main (from mi / N / SA / VA / new p(code, zh, en))
MAIN_EN_EXACT: list[tuple[str, str]] = [
    # VA / general component errors
    ('"The component list is invalid."', '"Danh sách thành phần không hợp lệ."'),
    ('"The downloaded size does not match the list."', '"Dung lượng tệp tải về không khớp với danh sách."'),
    ('"The download was interrupted. Check the network and retry, or use the Quark share."', '"Quá trình tải bị gián đoạn. Hãy kiểm tra mạng và thử lại."'),
    # N(...) log/status messages
    ('`Found the game (${i.label.en}): ${i.root}${i.launcher?`; launcher: ${i.launcher.exe}`:""}`',
     '`Đã tìm thấy game (${i.label.en}): ${i.root}${i.launcher?`; trình khởi chạy: ${i.launcher.exe}`:""}`'),
    ('`Game (${A.label.en}): ${i.exe}`', '`Thư mục game (${A.label.en}): ${i.exe}`'),
    ('`Published "${e.name}" DLSS5 parameters to shared RenoDX\\\\DLSS5\\\\Presets.`',
     '`Đã đồng bộ thông số DLSS5 của “${e.name}” sang RenoDX\\\\DLSS5\\\\Presets.`'),
    ('`Official launcher: ${s.exe}`', '`Trình khởi chạy chính thức: ${s.exe}`'),
    ('`Official launcher: ${s}`', '`Trình khởi chạy chính thức: ${s}`'),
    ('`ReShade DLSS5 installed (Binaries\\\\Win64\\\\${r}); ${o} files verified. Replaced files were backed up.`',
     '`Đã cài ReShade DLSS5 (Binaries\\\\Win64\\\\${r}), xác minh ${o} tệp. Các tệp gốc đã được sao lưu.`'),
    ('`Archived ${I.length} game/ReShade log file(s) to <toolbox>/logs/ before restore.`',
     '`Đã lưu trữ ${I.length} tệp nhật ký game/ReShade vào thư mục logs/ trước khi khôi phục.`'),
    ('`Signature restore skipped (${S}); continuing restore.`',
     '`Bỏ qua bước hoàn nguyên chữ ký (${S}), tiếp tục khôi phục.`'),
    ('`ReShade filters (${M} files)`', '`Bộ lọc ReShade (${M} tệp)`'),
    ('`Shared Intel runtime (${S} files)`', '`Thư viện Intel dùng chung (${S} tệp)`'),
    ('`Shared Streamline runtime (${f} files)`', '`Thư viện Streamline dùng chung (${f} tệp)`'),
    ('`Restore completed with missing items noted (restore continued): ${o.join("; ")}`',
     '`Khôi phục hoàn tất (có vài mục thiếu đã bỏ qua): ${o.join("; ")}`'),
    ('`Moved to the Recycle Bin / cleaned: ${Q.length} items.`',
     '`Đã chuyển vào Thùng rác / dọn sạch ${Q.length} mục.`'),
    ('"ReShade DLSS5 enhancement is on. Prefer the game’s built-in frame generation."',
     '"Đã bật tăng cường hình ảnh ReShade DLSS5. Nên ưu tiên tính năng tạo khung hình sẵn có trong game."'),
    ('"FreeCam & Anti-Dither enabled. See Function Mods for your key bindings."',
     '"Đã bật FreeCam & Chống mờ. Xem phím tắt chi tiết trong mục Mod chức năng."'),
    ('`Quality pack: ${MB(A).en}`', '`Gói đồ họa: ${MB(A).en}`'),
    ('`Restored ${s.repaired} missing Mod files from the library.`',
     '`Đã bổ sung ${s.repaired} tệp mod còn thiếu từ thư viện.`'),
    ('`Could not write settings before start: ${c.message}`',
     '`Không ghi được thiết lập trước khi mở game: ${c.message}`'),
    ('`Launching Silver Palace through TapTap (app ${i.appId}).`',
     '`Đang mở Silver Palace qua TapTap (mã ứng dụng ${i.appId}).`'),
    ('`Opened TapTap client; press Play there: ${i.clientExe}`',
     '`Đã mở TapTap — hãy nhấn Chơi trong đó: ${i.clientExe}`'),
    ('`Opened the official launcher; press Play there: ${n.exe}`',
     '`Đã mở trình khởi chạy chính thức — hãy nhấn Chơi trong đó: ${n.exe}`'),
    ('`Some Mod loader files were missing or out of date and were put in place before the start:\n${i}`',
     '`Một số tệp trình nạp mod còn thiếu hoặc cũ đã được tự động cập nhật trước khi mở game:\n${i}`'),
    ('`Mod components are missing or changed. Check Launch & settings and the following files.\n${i}`',
     '`Một số thành phần mod bị thiếu hoặc đã thay đổi. Hãy kiểm tra mục Khởi chạy & cài đặt cùng các tệp sau:\n${i}`'),
    ('"Missing or conflicting Mod files. "', '"Phát hiện tệp mod thiếu hoặc xung đột: "'),
    ('"Check components "', '"Cần kiểm tra thành phần: "'),
    ('\'The anti-cheat of the game (ACE) blocked the Mod injection, so this run has no Mods. This happens often when starting through the official launcher, most of all within minutes of closing the game. Turn off "Start through the official launcher" so the toolbox starts the game directly.\'',
     '"Hệ thống chống gian lận (ACE) đã chặn nạp mod trong phiên này (thường gặp khi mở qua trình khởi chạy chính thức, nhất là ngay sau khi vừa thoát game). Hãy tắt tùy chọn «Mở qua trình khởi chạy chính thức» để launcher mở thẳng game."'),
    ('"Choose a .sppreset.json preset or native DLSS5 .ini preset."',
     '"Hãy chọn tệp cấu hình .sppreset.json hoặc .ini DLSS5 gốc."'),
    ('`A leftover state folder from an earlier install is in use and cannot be moved. Close the program holding it (an antivirus, say) and retry: ${A}`',
     '`Thư mục tạm từ lần cài trước đang bị chương trình khác giữ (như phần mềm diệt virus). Hãy đóng lại rồi thử lại: ${A}`'),
    ('"A target changed while preparing installation."',
     '"Tệp đích đã thay đổi trong lúc chuẩn bị cài đặt."'),
    ('"Focus changed. Cancelled."',
     '"Cửa sổ đang chọn đã thay đổi nên thao tác bị hủy."'),
    ('"Change Mod hot reload (beta) in Launch & settings."',
     '"Hãy bật/tắt mục Nạp nóng mod (beta) trong Khởi chạy & cài đặt."'),
    ('`Could not check the Mod loader before the start: ${i.en}`',
     '`Không kiểm tra được trình nạp mod trước khi mở game: ${i.en}`'),
    ('"Exit the game and check the hot reload components."',
     '"Hãy thoát game và kiểm tra lại thành phần nạp nóng."'),
    ('"Some Mod folders could not be read. Check permissions and export feedback."',
     '"Không đọc được một số thư mục mod. Hãy kiểm tra quyền truy cập và xuất gói chẩn đoán."'),
    ('"The last game session used a different Mod folder. Restart the game and check again."',
     '"Phiên chơi trước đã dùng thư mục mod khác. Hãy khởi động lại game rồi kiểm tra lại."'),
    ('"The log records PAK directory filtering. It does not confirm individual mounts."',
     '"Nhật ký chỉ ghi nhận việc lọc thư mục PAK, chưa xác nhận từng mod đã nạp riêng lẻ."'),
    ('`Appearance Mods · ${o.en}${I} · ${n.paks} PAKs deployed`',
     '`Mod ngoại hình · ${o.en}${I} · đã triển khai ${n.paks} PAK`'),
    ('`${c.en} Loader log updated at ${E.toLocaleString("en-US")}.`',
     '`${c.en} Nhật ký nạp cập nhật lúc ${E.toLocaleString("vi-VN")}.`'),
    ('"If enabled Mods still have no effect in game"',
     '"Nếu mod đã bật mà vẫn chưa có tác dụng trong game"'),
    ('"Even outside Bilibili, you can try LuaAppOld. Exit the game, enable the Bilibili startup script under Mods → Function Mods, then choose Play with Mods. It replaces a game startup script. Turn it off if startup fails or it does not help."',
     '"Dù không chơi bản Bilibili, bạn vẫn có thể thử script LuaAppOld: thoát game, bật mục đó trong Mod → Mod chức năng rồi mở bằng Chơi với mod. Nếu lỗi hoặc không cải thiện thì tắt lại."'),
    ('"The last logged startup skipped or failed to load the engine. Restart the game and re-check."',
     '"Lần khởi chạy gần nhất đã bỏ qua hoặc không nạp được engine nạp nóng. Hãy khởi động lại game rồi kiểm tra."'),
    ('"AutoReload is incomplete or mismatched. Check your diagnostics bundle."',
     '"Thành phần AutoReload chưa đầy đủ hoặc lệch phiên bản. Hãy xuất gói chẩn đoán để kiểm tra."'),
    ('"The last outfit change could not be verified. Export diagnostics before restarting the game."',
     '"Lần đổi trang phục gần nhất chưa xác nhận được. Hãy xuất chẩn đoán trước khi khởi động lại game."'),
    ('"The last change was waiting for its character. Switch to that character and wait briefly."',
     '"Lần đổi vừa rồi đang chờ đúng nhân vật xuất hiện. Hãy chuyển sang nhân vật đó và đợi một chút."'),
    ('"The last AutoReload record shows a completed reload cycle. Check the appearance in game."',
     '"Nhật ký AutoReload ghi nhận chu kỳ nạp lại đã xong. Hãy kiểm tra trang phục trực tiếp trong game."'),
    ('"No mount records yet. Switch appearances in a scene and export diagnostics."',
     '"Chưa có bản ghi gắn mod. Hãy thử đổi trang phục trong game rồi xuất gói chẩn đoán."'),
    ('`Engine log updated ${new Date(l.logTime).toLocaleString("en-US")}. It mentions ${l.mountEvidence.length} mounted PAKs, ${l.reloadScans} scans and ${l.failures.length} warnings. Verify appearance in game.`',
     '`Nhật ký engine cập nhật lúc ${new Date(l.logTime).toLocaleString("vi-VN")}: ${l.mountEvidence.length} PAK đã gắn, ${l.reloadScans} lần quét, ${l.failures.length} cảnh báo. Hãy kiểm tra ngoại hình trong game.`'),
    ('"No engine log yet. Re-check after entering the game."',
     '"Chưa có nhật ký engine. Hãy vào game rồi kiểm tra lại."'),
    ('"Live appearance Mods · Legacy deployment needs update"',
     '"Mod ngoại hình trực tiếp · Cần cập nhật bản triển khai cũ"'),
    ('"Live appearance Mods · Toolbox auto reload"',
     '"Mod ngoại hình trực tiếp · Tự động nạp nóng"'),
    ('"PAKs in another folder"', '"Có tệp PAK ở thư mục khác"'),
    ('`Found ${n.otherPaks} PAKs outside the active folder. Check for another manager\'s deployment.`',
     '`Phát hiện ${n.otherPaks} tệp PAK nằm ngoài thư mục mod đang dùng. Hãy kiểm tra xem có trình quản lý mod khác không.`'),
    ('\'Use "Roll back interrupted install" on the Restore page.\'',
     '"Hãy chọn «Hoàn tác lần cài bị gián đoạn» trong mục Khôi phục."'),
    ('`Another ${a} is in the game folder`', '`Phát hiện một tệp ${a} khác trong thư mục game`'),
    ('`Feedback bundle exported: ${i}`', '`Đã xuất gói chẩn đoán: ${i}`'),
    ('`Diff ready for v${A}: ${i.changed.length} changed files, ${ue(i.download)} MB to download (of ${ue(i.total)} MB).`',
     '`Đã đối chiếu v${A}: ${i.changed.length} tệp thay đổi, cần tải ${ue(i.download)} / ${ue(i.total)} MB.`'),
    ('`Downloading incremental update (${ue(i)} / ${ue(n)} MB)`',
     '`Đang tải bản cập nhật (${ue(i)} / ${ue(n)} MB)`'),
    ('`Downloading ${s.en} (${ue(I)} / ${ue(r)} MB)`',
     '`Đang tải ${s.en} (${ue(I)} / ${ue(r)} MB)`'),
    ('`Installed quality pack: ${vt[i].en} v${n?.version??"?"}`',
     '`Đã cài gói đồ họa: ${vt[i].en} v${n?.version??"?"}`'),
    ('`Removed the quality pack: ${vt[A].en}. Files already in the game stay; Restore still removes them.`',
     '`Đã gỡ gói đồ họa ${vt[A].en}. Các tệp đã cài trong game vẫn giữ nguyên (dùng mục Khôi phục để gỡ hẳn).`'),

    # Azur Promilia SA(...) messages
    ('"This build has no Mod loader"', '"Phiên bản này không kèm trình nạp mod"'),
    ('"Download a build that includes the Mod loader."', '"Hãy tải bản có kèm trình nạp mod."'),
    ('"No game selected"', '"Chưa chọn game"'),
    ('"Select AzurPromilia.exe (or AzurPromiliaJP.exe on JP) on the Play page first."', '"Hãy chọn AzurPromilia.exe (hoặc AzurPromiliaJP.exe bản Nhật) ở trang Chơi trước."'),
    ('"Could not list processes"', '"Không kiểm tra được danh sách tiến trình"'),
    ('"Could not confirm the game is not already running."', '"Chưa xác nhận được game đã thoát hay chưa."'),
    ('"The game is already running"', '"Game đang chạy"'),
    ('"Mods are loaded as the game starts. Exit the game completely first."', '"Mod chỉ được nạp khi game khởi động. Hãy thoát hẳn game trước."'),
    ('"The official launcher is open"', '"Trình khởi chạy chính thức đang mở"'),
    ('"A Mod start launches the game directly. With the launcher open it may start another copy of the game without the loader, and the Mods will not show. Quit the official launcher from the tray first."', '"Chơi với mod mở game trực tiếp; nếu trình khởi chạy chính thức đang mở, nó có thể bật thêm một cửa sổ game không có mod. Hãy thoát hẳn nó ở khay hệ thống trước."'),
    ('"Rocket manager is running"', '"Rocket Manager đang chạy"'),
    ('"Rocket may inject its own copy of the loader too. Quit Rocket from the tray first."', '"Rocket có thể tự nạp chồng trình nạp mod riêng. Hãy thoát Rocket ở khay hệ thống trước."'),
    ('"NVIDIA Smooth Motion is on"', '"Đang bật NVIDIA Smooth Motion"'),
    ('"Make sure NVIDIA Smooth Motion is off"', '"Hãy tắt NVIDIA Smooth Motion"'),
    ('`${n?"The last game log shows driver Smooth Motion on. ":"The toolbox cannot read this driver setting directly. "}Mods do not work while it is on. Turn Smooth Motion off for Azur Promilia in NVIDIA App → Graphics.`',
     '`${n?"Nhật ký gần nhất cho thấy driver đang bật Smooth Motion. ":"Launcher không đọc trực tiếp được thiết lập driver này. "}Mod không hoạt động khi bật tính năng này — hãy tắt Smooth Motion cho Azur Promilia trong NVIDIA App → Graphics.`'),
    ('"The game ran on DX12 last time"', '"Lần chơi trước game dùng DX12"'),
    ('"Mods need DX11. A Mod start passes -dx11; if the game still runs DX12 (chosen in its settings or launcher), the Mods will not show. Switch back to DX11."', '"Mod yêu cầu DX11. Chơi với mod sẽ tự truyền -dx11; nếu game vẫn chạy DX12 thì mod sẽ không hiện — hãy đổi lại sang DX11."'),
    ('"The game used DX11 last time"', '"Lần chơi trước game dùng DX11"'),
    ('"The Mod loader hooks DX11 only, so this is fine."', '"Trình nạp mod chỉ hỗ trợ DX11 nên cấu hình này hoàn toàn ổn."'),
    ('"Windows required the game to run as administrator, so UAC was shown. While the game runs as administrator the toolbox cannot switch Mods live; use the keys or F10 in game."', '"Windows yêu cầu chạy game với quyền Quản trị viên (hiện hộp UAC). Khi đó launcher không thể đổi mod trực tiếp — hãy dùng phím tắt hoặc F10 trong game."'),
    ('\'The anti-cheat of the game (ACE) blocked the Mod injection, so this run has no Mods. This happens often when starting through the official launcher: turn off "Start through official launcher" under Advanced and try again; if it still fails, exit the game, wait a few minutes and restart the PC.\'',
     '"Hệ thống chống gian lận (ACE) đã chặn nạp mod trong phiên này. Hãy tắt tùy chọn «Mở qua trình khởi chạy chính thức» trong phần Nâng cao rồi thử lại; nếu vẫn lỗi, hãy đợi vài phút hoặc khởi động lại máy."'),
    ('"The anti-cheat of the game (ACE) blocked the Mod injection, so this run has no Mods. Exit the game, wait a few minutes for the anti-cheat service to stop, and try again; if it still fails, restart the PC and use the Mod start first."',
     '"Hệ thống chống gian lận (ACE) đã chặn nạp mod trong phiên này. Hãy thoát game, đợi vài phút cho dịch vụ chống gian lận dừng hẳn rồi thử lại; nếu vẫn lỗi, khởi động lại máy rồi mở bằng Chơi với mod."'),
    ('`Injection failed; the game runs without Mods: ${M.detail??""}`',
     '`Nạp mod thất bại, game sẽ chạy bản gốc: ${M.detail??""}`'),
    ('`Another add-on in the game handed back ${M.redirectedTo} instead of the loader (OptiScaler intercepts d3d11.dll by file name). Turn on "Inject under another name" under Advanced and try again.`',
     '`Một plugin khác đã chiếm quyền và trả về ${M.redirectedTo} thay vì trình nạp mod (OptiScaler chặn d3d11.dll theo tên). Hãy bật «Nạp dưới tên khác» trong mục Nâng cao rồi thử lại.`'),
    ('"The game process exited within seconds, taking the loader with it. Usually the official launcher or another copy of the game took over: close the launcher and every game window, then start with Mods again."',
     '"Tiến trình game thoát ngay sau vài giây kéo theo trình nạp mod. Thường do trình khởi chạy chính thức hoặc cửa sổ game khác ghi đè — hãy đóng hết rồi mở lại bằng Chơi với mod."'),
    ('"The loader was not seen in the game process (the game may have exited, or injection failed). If there are no Mods in game, export a feedback bundle under Diagnostics and send it to us."',
     '"Không thấy trình nạp mod trong tiến trình game. Nếu vào game chưa có mod, hãy xuất gói chẩn đoán ở mục Chẩn đoán."'),
    ('`ReShade was not injected, so this run has Mods only: ${G.detail??""}`',
     '`Không nạp được ReShade, phiên này chỉ có mod: ${G.detail??""}`'),
    ('"ReShade was not seen in the game process; this run may have Mods only."',
     '"Không thấy ReShade trong tiến trình game; phiên này có thể chỉ chạy mod."'),
    ('`The function Mod runtime (Lua) was not injected: ${y.detail??""}`',
     '`Không nạp được thành phần mod chức năng (Lua): ${y.detail??""}`'),
    ('"The function Mod runtime (Lua) was not seen in the game process."',
     '"Không thấy thành phần mod chức năng (Lua) trong tiến trình game."'),

    # Silver Palace & core new p(code, zh, en) strings (167 entries)
    ('"Use a local folder, not a network path or a drive root."',
     '"Hãy chọn thư mục trên ổ đĩa cục bộ, không dùng đường dẫn mạng hay thư mục gốc của ổ đĩa."'),
    ('`Cannot access the import folder “${B.dirname(A)}”. Copy the Mod to a regular local folder and try again.`',
     '`Không truy cập được thư mục nhập “${B.dirname(A)}”. Hãy chép mod sang thư mục thường trên máy rồi thử lại.`'),
    ('`“${e}” is a symlink or junction. Use its actual local path or choose a regular folder.`',
     '`“${e}” là liên kết tượng trưng (symlink/junction). Hãy chọn đường dẫn thư mục thật trên máy.`'),
    ('"Invalid relative file name."', '"Tên tệp tương đối không hợp lệ."'),
    ('"Unsupported file name."', '"Tên tệp không được hỗ trợ."'),
    ('"A file path escapes its managed directory."', '"Đường dẫn tệp vượt ra ngoài thư mục được quản lý."'),
    ('"File verification failed before committing the copy."', '"Kiểm tra toàn vẹn tệp thất bại nên chưa ghi dữ liệu."'),
    ('"The state file exceeds the size limit."', '"Tệp trạng thái vượt quá giới hạn dung lượng."'),
    ('"This is not a valid toolbox component (.sppack), or the file is damaged. Download it again."',
     '"Tệp không phải gói thành phần (.sppack) hợp lệ hoặc đã bị hỏng. Hãy tải lại."'),
    ('"This is not a valid filter pack, or the file is damaged. Download it again."',
     '"Tệp không phải gói bộ lọc hợp lệ hoặc đã bị hỏng. Hãy tải lại."'),
    ('"This is a quality pack. Import it on the Updates page."',
     '"Đây là gói đồ họa GPU — hãy nhập trong mục Cập nhật."'),
    ('"Local filter pack files were modified and cannot be patched. Download the full filter pack instead."',
     '"Tệp bộ lọc trên máy đã bị chỉnh sửa nên không thể vá lẻ. Hãy tải bản đầy đủ."'),
    ('"The development filter pack comes from resources/stage and cannot be removed here."',
     '"Gói bộ lọc bản phát triển lấy từ resources/stage nên không xóa tại đây được."'),
    ('`Invalid hotkey: ${e}`', '`Phím tắt không hợp lệ: ${e}`'),
    ('"The in-game panel hotkey cannot be empty."', '"Phím mở bảng trong game không được để trống."'),
    ('`Hotkey conflict: ${mt(n)} is used twice.`', '`Trùng phím tắt: ${mt(n)} đang bị gán 2 lần.`'),
    ('"ReShade.ini was not found. Reinstall ReShade DLSS5."',
     '"Không tìm thấy ReShade.ini. Hãy cài lại ReShade DLSS5."'),
    ('"Could not confirm the game has exited. Nothing was written; try again."',
     '"Chưa xác nhận được game đã thoát nên chưa ghi tệp. Hãy thử lại."'),
    ('"Exit Silver Palace completely before changing these files."',
     '"Hãy thoát hẳn Silver Palace trước khi sửa các tệp này."'),
    ('"Game files are being updated. Please try again."',
     '"Tệp game đang được cập nhật. Vui lòng thử lại sau."'),
    ("`No permission to write to the game folder: ${A}. If the game is under a protected folder such as Program Files, run the toolbox as administrator; allow the toolbox in your antivirus's Controlled Folder Access.`",
     "`Không có quyền ghi vào thư mục game: ${A}. Nếu game nằm trong Program Files, hãy mở launcher bằng quyền Quản trị viên hoặc cấp phép trong Controlled Folder Access.`"),
    ('`The game folder is missing: ${A}. Choose the game root again.`',
     '`Không tìm thấy thư mục game: ${A}. Hãy chọn lại đường dẫn game.`'),
    ('`Cannot lock the game folder (${i??"unknown"}). Close other installer windows and check write permissions: ${A}`',
     '`Không khóa được thư mục game (${i??"không rõ"}). Hãy đóng các trình cài đặt khác và kiểm tra quyền ghi: ${A}`'),
    ('"Silver Palace components are not on the download server yet. Download the quality pack from the Quark share and import it here."',
     '"Máy chủ chưa có thành phần Silver Palace. Hãy thử kiểm tra lại sau hoặc nhập tệp .sppack thủ công."'),
    ('"The download failed verification. Try again or use the Quark share."',
     '"Tệp tải về không qua được kiểm tra toàn vẹn. Hãy thử tải lại."'),
    ('`The filter record ${A} is damaged. Delete it, then sync the filters again.`',
     '`Bản ghi bộ lọc ${A} đã bị hỏng. Hãy xóa nó rồi đồng bộ lại bộ lọc.`'),
    ('"ReShade DLSS5 is not in the game yet. Install it on the home page first, then pick a filter."',
     '"Chưa cài ReShade DLSS5 vào game. Hãy cài ở trang Chơi trước rồi mới chọn bộ lọc."'),
    ('"This preset is not in the game; sync the filters first."',
     '"Cấu hình này chưa có trong game — hãy đồng bộ bộ lọc trước."'),
    ('`Too many files (over ${Za}); choose only the presets and the shaders they need.`',
     '`Quá nhiều tệp (vượt ${Za}). Chỉ nên chọn các cấu hình và shader thực sự cần dùng.`'),
    ('"Invalid preset name."', '"Tên cấu hình không hợp lệ."'),
    ('"Only WebP, PNG or JPEG pictures are supported."', '"Chỉ hỗ trợ ảnh WebP, PNG hoặc JPEG."'),
    ('"The picture is too large (over 1 MB)."', '"Ảnh quá lớn (vượt quá 1 MB)."'),
    ('"Archives cannot be unpacked here; extract it first."',
     '"Chưa hỗ trợ giải nén tại đây — hãy giải nén tệp trước rồi nhập thư mục."'),
    ('"The files to import are too large (over 2 GB)."', '"Dung lượng tệp nhập quá lớn (vượt quá 2 GB)."'),
    ('"No ReShade preset (an .ini with Techniques=) or shader was found."',
     '"Không tìm thấy cấu hình ReShade (.ini có Techniques=) hoặc shader nào."'),
    ('"Choose the Silver Palace game folder on the home page first."',
     '"Hãy chọn thư mục game Silver Palace ở trang Chơi trước."'),
    ('"This build cannot download the filter pack."', '"Phiên bản này không hỗ trợ tải gói bộ lọc."'),
    ('"Choose a filter pack file (.sppack or .sppatch)."', '"Hãy chọn tệp gói bộ lọc (.sppack hoặc .sppatch)."'),
    ('`The game started before the filter switcher was in it, so presets cannot be switched from here this time; restart the game once. For now press ${I} / ${r} in the game for the next / previous preset, or ${c} for the ReShade panel and pick one at the top.`',
     '`Phiên chơi này mở trước khi cài plugin chuyển bộ lọc nên chưa đổi trực tiếp tại đây được. Tạm thời hãy bấm ${I} / ${r} trong game (hoặc mở ReShade bằng ${c}), rồi khởi động lại game một lần để dùng tính năng đổi nhanh.`'),
    ('"This preset is not in the game yet (filters cannot be copied while it runs). Exit the game, press Sync, then pick it."',
     '"Cấu hình này chưa có trong game (không chép được khi game đang chạy). Hãy thoát game, nhấn Đồng bộ rồi chọn lại."'),
    ('"The bundled extractor is missing or was modified. Install 7-Zip or download the toolbox again."',
     '"Bộ giải nén tích hợp bị thiếu hoặc đã thay đổi. Hãy cài 7-Zip hoặc tải lại launcher."'),
    ('"The archive is password-protected. Extract it with 7-Zip first, then drop the folder in."',
     '"Tệp nén có đặt mật khẩu. Hãy giải nén bằng 7-Zip trước rồi kéo thư mục vào."'),
    ('"The archive could not be read (damaged, or not zip / 7z / rar)."',
     '"Không đọc được tệp nén (tệp hỏng hoặc không phải ZIP / 7Z / RAR)."'),
    ('`Extraction failed (7-Zip exit code ${a}): ${o.trim().split(/\\r?\\n/).slice(-2).join(" ").slice(0,200)}`',
     '`Giải nén thất bại (mã lỗi 7-Zip ${a}): ${o.trim().split(/\\r?\\n/).slice(-2).join(" ").slice(0,200)}`'),
    ('`The "${t}" component is missing or incomplete. Download the quality pack again on the Updates page.`',
     '`Thành phần “${t}” bị thiếu hoặc chưa đủ. Hãy tải lại gói GPU trong mục Cập nhật.`'),
    ('"This is not a valid quality pack, or the file is damaged. Download it again from the Updates page or the Quark share."',
     '"Đây không phải gói đồ họa hợp lệ hoặc tệp đã hỏng. Hãy tải lại trong mục Cập nhật."'),
    ('"This is a filter pack. Import it on the ReShade Filters page."',
     '"Đây là gói bộ lọc — hãy nhập ở mục Bộ lọc."'),
    ('"Invalid preset ID."', '"Mã cấu hình không hợp lệ."'),
    ('"Invalid preset filename."', '"Tên tệp cấu hình không hợp lệ."'),
    ('"Built-in preset not found."', '"Không tìm thấy cấu hình mặc định."'),
    ('"Preset file not found; it may have been moved or deleted."',
     '"Không tìm thấy tệp cấu hình (có thể đã bị di chuyển hoặc xóa)."'),
    ('"Shared RenoDX preset not found."', '"Không tìm thấy cấu hình RenoDX dùng chung."'),
    ('"Select Silver Palace on the Home page first."', '"Hãy chọn thư mục Silver Palace ở trang Chơi trước."'),
    ('"ReShade DLSS5 is not installed in the game yet."', '"Chưa cài ReShade DLSS5 vào game."'),
    ('"No [RenoDX.DLSS5] parameters were found in ReShade.ini yet."',
     '"Chưa thấy mục [RenoDX.DLSS5] trong ReShade.ini."'),
    ('"Install ReShade DLSS5 before applying presets."',
     '"Hãy cài ReShade DLSS5 trước khi áp dụng cấu hình."'),
    ('"Preset file is too large (over 4 MB)."', '"Tệp cấu hình quá lớn (vượt quá 4 MB)."'),
    ('"Invalid preset JSON format."', '"Định dạng JSON của cấu hình không hợp lệ."'),
    ('"Not a valid Silver Palace preset file (.sppreset.json)."',
     '"Không phải tệp cấu hình Silver Palace (.sppreset.json) hợp lệ."'),
    ('"No valid [RenoDX.DLSS5] settings found in this .ini file."',
     '"Không tìm thấy thông số [RenoDX.DLSS5] hợp lệ trong tệp .ini này."'),
    ('"No valid preset files were imported."', '"Không có tệp cấu hình hợp lệ nào được nhập."'),
    ('"This preset is already in your user folder."', '"Cấu hình này đã có sẵn trong thư mục của bạn."'),
    ('"Built-in presets cannot be deleted."', '"Không thể xóa cấu hình mặc định."'),
    ('"Shared cross-game presets may be used by other games; manage them from the shared folder."',
     '"Cấu hình dùng chung có thể đang được game khác sử dụng — hãy quản lý trực tiếp trong thư mục dùng chung."'),
    ('`Could not stage update file ${t}. Windows security scanning may be holding it. Retry shortly or use the full installer.`',
     '`Không tạm lưu được tệp cập nhật ${t} (có thể phần mềm diệt virus đang quét). Hãy thử lại sau ít phút.`'),
    ('"The in-app updater did not become ready in time. Retry or use the full installer."',
     '"Trình cập nhật không phản hồi kịp. Hãy thử lại hoặc dùng bản cài đầy đủ."'),
    ('"Could not create the update staging folder. Retry shortly or use the full installer."',
     '"Không tạo được thư mục tạm để cập nhật. Hãy thử lại sau."'),
    ('"Could not create an update staging folder. Retry shortly or use the full installer."',
     '"Không tạo được thư mục tạm để cập nhật. Hãy thử lại sau."'),
    ('"Could not start the in-app updater. Use the full installer or Quark share."',
     '"Không khởi chạy được trình cập nhật tự động. Hãy dùng bản cài đầy đủ."'),
    ('"In-app updates are not available in development builds."',
     '"Bản phát triển không hỗ trợ cập nhật tự động."'),
    ('"The toolbox folder is not writable, so it cannot update itself. Move it to a folder you own, or use the full installer."',
     '"Không ghi được vào thư mục launcher để tự cập nhật. Hãy chuyển sang thư mục có quyền ghi."'),
    ('"Unknown runtime file."', '"Tệp thư viện chạy không xác định."'),
    ('"Unknown Streamline runtime file."', '"Tệp thư viện Streamline không xác định."'),
    ('"Unknown game payload file."', '"Tệp dữ liệu game không xác định."'),
    ('"Unknown file scope."', '"Phạm vi tệp không xác định."'),
    ('"The Streamline runtime folder is not set."', '"Chưa thiết lập thư mục thư viện Streamline."'),
    ('"Duplicate package file."', '"Có tệp bị trùng trong gói."'),
    ('"A required package file is missing."', '"Thiếu tệp bắt buộc trong gói."'),
    ('"The package must contain exactly one DLSS5 add-on."', '"Gói phải chứa đúng 1 addon DLSS5."'),
    ('"The installation state is unreadable. Keep Binaries\\\\Win64\\\\.sp-dlss5 for recovery."',
     '"Không đọc được trạng thái cài đặt. Hãy giữ nguyên thư mục Binaries\\\\Win64\\\\.sp-dlss5 để khôi phục."'),
    ('"Unsupported installation state. Keep the state and backups for recovery."',
     '"Phiên bản trạng thái cài đặt không được hỗ trợ. Hãy giữ nguyên tệp trạng thái và bản sao lưu."'),
    ('"Invalid or duplicate installation file ID."', '"Mã tệp cài đặt không hợp lệ hoặc bị trùng."'),
    ('"Invalid shared runtime record."', '"Bản ghi thư viện dùng chung không hợp lệ."'),
    ('"Invalid backup record."', '"Bản ghi sao lưu không hợp lệ."'),
    ('"A backup is missing or corrupt. Nothing was restored."',
     '"Bản sao lưu bị thiếu hoặc hỏng nên chưa khôi phục tệp nào."'),
    ('"A managed file was replaced by a directory. Restore stopped."',
     '"Một tệp được quản lý đã bị thay bằng thư mục nên quá trình khôi phục đã dừng."'),
    ('"A file changed outside this installer. Automatic rollback stopped; keep the journal."',
     '"Có tệp bị chỉnh sửa ngoài launcher nên tự động hoàn tác đã dừng. Hãy giữ nguyên nhật ký cài đặt."'),
    ('`A leftover state folder from an earlier install is in use and cannot be moved. Close the program holding it (an antivirus, say) and retry: ${I}`',
     '`Thư mục tạm từ lần cài trước đang bị chương trình khác giữ (như phần mềm diệt virus). Hãy đóng lại rồi thử lại: ${I}`'),
    ('"An installation was interrupted. Run recovery before retrying."',
     '"Có lần cài đặt bị gián đoạn trước đó. Hãy chạy khôi phục trước khi thử lại."'),
    ('"A payload file conflicts with an existing directory."',
     '"Một tệp trong gói bị trùng tên với thư mục sẵn có."'),
    ('"A different shared runtime already exists. It was not overwritten."',
     '"Đã có một thư viện dùng chung khác phiên bản nên không ghi đè."'),
    ('"The payload changed after verification."', '"Dữ liệu gói đã thay đổi sau khi kiểm tra toàn vẹn."'),
    ('"Installation committed, but staging cleanup failed. Keep the installation record."',
     '"Đã cài xong nhưng chưa dọn được thư mục tạm. Hãy giữ nguyên bản ghi cài đặt."'),
    ('"An installation record exists. Use uninstall instead of recovery."',
     '"Đã có bản ghi cài đặt hoàn chỉnh — hãy dùng Gỡ cài đặt thay vì Khôi phục."'),
    ('"Unexpected recovery phase. Keep the journal."',
     '"Giai đoạn khôi phục không hợp lệ. Hãy giữ nguyên nhật ký cài đặt."'),
    ('"No installation record. No files were removed."',
     '"Chưa có bản ghi cài đặt nên không xóa tệp nào."'),
    ('"Installation is not committed. Use recovery instead."',
     '"Lần cài trước chưa hoàn tất — hãy dùng Khôi phục."'),
    ('"A bundled script was modified. Stopped; download the toolbox again."',
     '"Script tích hợp đã bị chỉnh sửa. Đã dừng để an toàn — hãy tải lại launcher."'),
    ('"Turn off Use Mods in Launch & settings first."',
     '"Hãy tắt mục Dùng mod trong Khởi chạy & cài đặt trước."'),
    ('"Hot reload components missing. Reinstall the toolbox."',
     '"Thiếu thành phần nạp nóng. Hãy tải lại launcher."'),
    ('"There are no logs to export yet. Play the game once first."',
     '"Chưa có nhật ký nào để xuất. Hãy mở game chơi thử một lần trước."'),
    ('"Select a valid Silver Palace game folder first."',
     '"Hãy chọn thư mục cài Silver Palace hợp lệ trước."'),
    ('`Missing bundled FreeCamDither file: ${f}`', '`Thiếu tệp FreeCamDither đi kèm: ${f}`'),
    ('`FreeCamDither file verification failed: ${C}`', '`Kiểm tra tệp FreeCamDither thất bại: ${C}`'),
    ('"Unknown or changed files found. Check ue4ss/Mods/AutoReload."',
     '"Phát hiện tệp lạ hoặc đã bị sửa. Hãy kiểm tra ue4ss/Mods/AutoReload."'),
    ('"Auto reload is unavailable in this build."', '"Bản này chưa hỗ trợ tự động nạp nóng."'),
    ('"Your UE4SS build differs from the bundled runtime. Existing files were preserved."',
     '"Bản UE4SS trên máy khác với bản đi kèm; launcher giữ nguyên các tệp hiện có."'),
    ('"The hot reload folder is an external link. The link and files were preserved. Turn off hot reload in Launch & settings for normal mode."',
     '"Thư mục nạp nóng là liên kết ngoài (symlink) nên đã giữ nguyên. Hãy tắt Nạp nóng trong Khởi chạy & cài đặt để dùng chế độ thường."'),
    ('"Automatic reload components are missing. Reinstall the toolbox."',
     '"Thiếu thành phần tự động nạp nóng. Hãy tải lại launcher."'),
    ('"The Mod loader needs repair. Exit the game and launch it from the toolbox."',
     '"Trình nạp mod cần sửa chữa. Hãy thoát game rồi mở lại từ launcher."'),
    ('`The Mod contains a link at “${i}”. Import a copy containing the actual files instead.`',
     '`Mod có chứa liên kết tượng trưng tại “${i}”. Hãy nhập bản sao gồm tệp thật.`'),
    ('`Could not verify the game folder “${t}”. Select SilverPalaceClient.exe on Home.`',
     '`Không xác minh được thư mục game “${t}”. Hãy chọn SilverPalaceClient.exe ở trang Chơi.`'),
    ('"Exit the game and check or update automatic reload."',
     '"Hãy thoát game rồi kiểm tra hoặc cập nhật tự động nạp nóng."'),
    ('"Exit the game and restart it from the toolbox to configure automatic reload before switching or importing Mods."',
     '"Hãy thoát game rồi mở lại từ launcher để cấu hình nạp nóng trước khi bật/tắt hoặc nhập mod."'),
    ('"Hot reload components are missing or changed. Exit the game and check Launch & settings."',
     '"Thành phần nạp nóng bị thiếu hoặc thay đổi. Hãy thoát game và kiểm tra mục Khởi chạy & cài đặt."'),
    ('"Hot reload settings are unavailable."', '"Chưa khả dụng thiết lập nạp nóng."'),
    ('"First enable live appearance Mods and verify the components."',
     '"Hãy bật mod ngoại hình trực tiếp và kiểm tra thành phần trước."'),
    ('"The hot reload folder is an external link. The link and files were left intact. Continue using normal mode."',
     '"Thư mục nạp nóng là liên kết ngoài nên đã giữ nguyên. Hãy tiếp tục dùng chế độ thường."'),
    ('"Enable Use Mods first."', '"Hãy bật Dùng mod trước."'),
    ('"The loader is incomplete or outdated. Launch from the toolbox once, then exit and retry."',
     '"Trình nạp mod chưa đủ hoặc đã cũ. Hãy mở game từ launcher một lần, thoát ra rồi thử lại."'),
    ('"Exit the game before switching the Bilibili startup script."',
     '"Hãy thoát game trước khi bật/tắt script khởi động Bilibili."'),
    ('"Select the Silver Palace game folder first."', '"Hãy chọn thư mục Silver Palace trước."'),
    ('"This is not a Silver Palace install. Select SilverPalaceClient.exe in the game folder (CN or Global)."',
     '"Đây không phải thư mục Silver Palace. Hãy chọn SilverPalaceClient.exe (bản CN hoặc Global)."'),
    ('"That is the game itself, not the official launcher."',
     '"Đây là tệp chạy game, không phải trình khởi chạy chính thức."'),
    ('"Select the official launcher exe."', '"Hãy chọn tệp .exe của trình khởi chạy chính thức."'),
    ('"Launcher does not match this game. Select Launcher.exe in the launcher folder."',
     '"Trình khởi chạy không khớp với bản game này. Hãy chọn đúng Launcher.exe."'),
    ('"The installation record is damaged. Keep Binaries\\\\Win64\\\\.sp-dlss5 and contact us."',
     '"Bản ghi cài đặt bị hỏng. Hãy giữ nguyên Binaries\\\\Win64\\\\.sp-dlss5 để khôi phục."'),
    ('"An uninstall is unfinished. Finish it on the Restore page."',
     '"Lần gỡ cài đặt trước chưa xong. Hãy hoàn tất trong mục Khôi phục."'),
    ('"Install ReShade DLSS5 before changing in-game settings."',
     '"Hãy cài ReShade DLSS5 trước khi chỉnh thiết lập trong game."'),
    ('"The game is running. Exit it first, or it will overwrite these settings on exit."',
     '"Game đang chạy — hãy thoát game trước kẻo khi tắt game sẽ ghi đè lại thiết lập."'),
    ('"The game is running. Exit it before switching how ReShade loads."',
     '"Hãy thoát game trước khi đổi cách nạp ReShade."'),
    ('"Bundled Rust helper (sp-helper.exe) was not found."',
     '"Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm."'),
    ('"Bundled resources folder is unavailable."', '"Không tìm thấy thư mục tài nguyên đi kèm."'),
    ('"Bundled MFG 6x payload was not found in resources\\\\silver\\\\mfg6x."',
     '"Không tìm thấy gói MFG 6× trong resources\\\\silver\\\\mfg6x."'),
    ('"The game is already running."', '"Game đang chạy rồi."'),
    ('"Game selection changed. Please try again."', '"Lựa chọn game đã thay đổi. Hãy thử lại."'),
    ('"On Home, choose the official Launcher.exe for this installation."',
     '"Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi."'),
    ('"Unable to open TapTap. Check the client installation."',
     '"Không mở được TapTap. Hãy kiểm tra lại ứng dụng TapTap."'),
    ('"Mod loader components are incomplete. Check Launch & settings."',
     '"Thành phần trình nạp mod chưa đầy đủ. Hãy kiểm tra Khởi chạy & cài đặt."'),
    ('"This build cannot update itself; use the full installer or Quark share."',
     '"Bản này không tự cập nhật trực tiếp; hãy tải bản cài đặt mới."'),
    ('"This build cannot check components."', '"Bản này không hỗ trợ kiểm tra thành phần."'),
    ('"This build cannot download components."', '"Bản này không hỗ trợ tải thành phần."'),
    ('"The update server has no quality pack for this version yet; download it from the Quark share and import it."',
     '"Máy chủ chưa có gói đồ họa cho phiên bản này. Hãy thử lại sau hoặc nhập tệp .sppack thủ công."'),
    ('"The game is running. Exit it before removing a quality pack."',
     '"Hãy thoát game trước khi gỡ gói đồ họa."'),
    ('"The Quark share link is not available right now. Try again later."',
     '"Liên kết tải dự phòng hiện chưa khả dụng. Hãy thử lại sau."'),
    ('`The toolbox folder is not writable (${t}). Move the toolbox out of system folders (e.g. to D:\\\\Games) and download again.`',
     '`Không ghi được vào thư mục launcher (${t}). Hãy chuyển launcher ra khỏi thư mục hệ thống (ví dụ D:\\\\Games) rồi tải lại.`'),
    ('"The administrator prompt was cancelled, so nothing started."',
     '"Bạn đã hủy hộp cấp quyền Quản trị viên nên thao tác chưa chạy."'),
    ('"No share link for the filter pack yet; check for filter updates first."',
     '"Chưa có liên kết tải gói bộ lọc — hãy kiểm tra cập nhật bộ lọc trước."'),
    ('`Could not open: ${T}`', '`Không mở được: ${T}`'),
    ('"Enable this mod first."', '"Hãy bật mod này trước."'),
    ('"Refresh the list and check the key."', '"Hãy làm mới danh sách và kiểm tra lại phím tắt."'),
    ('"No Silver Palace window found for this installation."',
     '"Không tìm thấy cửa sổ Silver Palace của bản cài này."'),
    ('"Release held keys and try again from the toolbox."',
     '"Hãy thả các phím đang giữ rồi thử lại."'),
    ('"Could not send the key. Switch to the game and press it manually."',
     '"Không gửi được phím. Hãy chuyển sang cửa sổ game và bấm thủ công."'),
    ('"Click once in the toolbox."', '"Hãy bấm chuột vào cửa sổ launcher một lần."'),
    ('"Start Silver Palace and enter the game first."', '"Hãy mở Silver Palace và vào game trước."'),
]


def polish_renderer(path: pathlib.Path) -> None:
    src = path.read_text("utf-8")
    orig = src
    src, c1 = _replace_exact(src, RENDERER_EXACT_PAIRS)
    src, c2 = _replace_t2_by_zh(src, RENDERER_T2_VI)
    import sys as _sys
    _d = str(pathlib.Path(__file__).resolve().parent)
    if _d not in _sys.path:
        _sys.path.insert(0, _d)
    import polish_vi_extra as _extra
    src, c3 = _extra.apply_extra_renderer(src)
    if src != orig:
        path.write_text(src, "utf-8")
    print(f"[polish_vi] renderer: exact={c1}, t2_vi={c2}, extra={c3}, changed={src != orig}")


def polish_main(path: pathlib.Path) -> None:
    src = path.read_text("utf-8")
    orig = src
    src, c1 = _replace_exact(src, MAIN_RAW_ERRORS)
    src, c2 = _replace_exact(src, MAIN_EN_EXACT)
    import sys as _sys
    _d = str(pathlib.Path(__file__).resolve().parent)
    if _d not in _sys.path:
        _sys.path.insert(0, _d)
    import polish_vi_extra as _extra
    src, c3 = _extra.apply_extra_main(src)
    if src != orig:
        path.write_text(src, "utf-8")
    print(f"[polish_vi] main: raw_errors={c1}, en_exact={c2}, extra={c3}, changed={src != orig}")


def main() -> None:
    r = pathlib.Path("localized-index-BKBZt0e8.js")
    m = pathlib.Path("localized-index.cjs")
    if r.exists():
        polish_renderer(r)
    if m.exists():
        polish_main(m)


if __name__ == "__main__":
    main()
