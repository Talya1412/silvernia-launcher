from pathlib import Path
import json, re

STATIC_VI = {
    "请先关闭白银之城官方启动器。": "Hãy thoát hẳn trình khởi chạy chính thức của Silver Palace rồi thử lại.",
    "Mod 存储路径配置无效。": "Cấu hình thư mục lưu mod không hợp lệ.",
    "Mod 路径已变化，请刷新。": "Đường dẫn thư viện mod đã thay đổi. Hãy làm mới danh sách.",
    "请选择本地 Mod 文件夹。": "Hãy chọn một thư mục mod trên ổ đĩa cục bộ.",
    "当前已使用这个 Mod 路径。": "Hiện đang sử dụng chính thư mục lưu mod này.",
    "请选择游戏目录和当前 Mod 库之外的独立文件夹。": "Hãy chọn một thư mục riêng nằm ngoài thư mục trò chơi và thư viện mod hiện tại.",
    "已有其他 Everlight 安装标记，请先检查。": "Đã có dấu vết cài đặt Everlight khác, hãy kiểm tra trước.",
    "Mod 中不能包含链接。": "Mod không được chứa liên kết tượng trưng (symlink/junction).",
    "请选择 Mod 文件夹、ZIP / 7Z / RAR 压缩包、模序自解压包（.exe），或 .pak / .ucas / .utoc 文件。": "Hãy chọn thư mục mod, tệp nén ZIP / 7Z / RAR, gói tự giải nén (.exe), hoặc tệp .pak / .ucas / .utoc.",
    "找到了 .ucas / .utoc，但没有同名的 .pak 文件。游戏要靠 .pak 才能加载 Mod，所以没有安装。": "Đã thấy tệp .ucas / .utoc nhưng thiếu tệp .pak cùng tên. Trò chơi cần tệp .pak để nạp mod nên chưa thể cài đặt.",
    "没有找到 Mod 文件（.pak，以及同名的 .ucas、.utoc）。": "Không tìm thấy tệp mod (.pak và tệp .ucas, .utoc cùng tên).",
    "这里有不止一套 Mod 文件，请分开导入。": "Có nhiều bộ mod trong thư mục này. Hãy nhập từng bộ riêng.",
    "无效的 Mod 路径。": "Đường dẫn mod không hợp lệ.",
    "找不到预览图。": "Không tìm thấy ảnh xem trước.",
    "无效的预览图。": "Ảnh xem trước không hợp lệ.",
    "图片超过 8 MB，请换一张小一点的。": "Ảnh vượt quá 8 MB. Hãy chọn ảnh nhỏ hơn.",
    "这不是 png、jpg、webp、gif 或 bmp 图片。": "Hãy chọn ảnh PNG, JPG, WebP, GIF hoặc BMP.",
    "请先选择有效的白银之城游戏目录。": "Hãy chọn đúng thư mục cài Silver Palace trước.",
    "找不到 Mod 原件。": "Không tìm thấy tệp mod gốc.",
    "无法打开 Mod 文件夹。": "Không mở được thư mục mod.",
    "请拖入或粘贴一张图片。": "Hãy kéo thả hoặc dán một ảnh vào đây.",
    "找不到 Mod 文件夹。": "Không tìm thấy thư mục mod.",
    "Mod 路径设置不可用。": "Hiện không thể đổi nơi lưu mod.",
    "迁移需要空文件夹，以免覆盖已有文件。可新建文件夹，或选择仅切换路径。": "Để tránh ghi đè, hãy chọn một thư mục trống hoặc chọn Chỉ đổi đường dẫn.",
    "请选择空文件夹或已有的白银之城 Mod 库。": "Chọn thư mục trống hoặc thư viện mod Silver Palace có sẵn.",
    "游戏副本已变化或库中有同名文件，请刷新后检查。": "Bản trong game đã thay đổi hoặc thư viện có tệp trùng tên. Hãy làm mới rồi kiểm tra lại.",
    "游戏目录已有同名文件夹，请先检查。": "Đã có thư mục trùng tên trong game. Hãy kiểm tra lại.",
    "Mod 文件已变化，请刷新。": "Tệp mod đã thay đổi. Hãy làm mới danh sách.",
    "同名 Pak 已启用，请先禁用冲突的 Mod。": "Đang có một tệp PAK trùng tên hoạt động. Hãy tắt mod xung đột trước.",
    "库中有其他文件，请先手动整理。": "Thư viện còn chứa các tệp khác. Hãy kiểm tra trước khi tiếp tục.",
    "游戏副本已变化，取消移除。": "Bản trong trò chơi đã thay đổi nên ứng dụng đã hủy thao tác gỡ.",
    "系统回收站不可用，已取消删除。": "Đã hủy xóa vì không truy cập được Thùng rác.",
    "无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。": "Không chuyển được mod vào Thùng rác. Hãy kiểm tra tệp đang mở và thiết lập Thùng rác.",
    "原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。": "Đã chuyển bản gốc vào Thùng rác nhưng chưa gỡ được bản trong game. Hãy làm mới và kiểm tra thư mục mod của game.",
    "无效的分类文件夹名。": "Tên thư mục nhóm không hợp lệ.",
    "游戏副本有变化，请先检查。": "Bản trong trò chơi đã thay đổi. Hãy kiểm tra lại.",
    "Mod 库或启用清单已变化，请重新核对预设。": "Thư viện hoặc danh sách mod đang bật đã thay đổi. Hãy kiểm tra lại cấu hình.",
    "应用后清单不一致。": "Danh sách mod sau khi áp dụng chưa khớp với cấu hình.",
    "无效的 Mod 名称。": "Tên mod không hợp lệ.",
    "无效的 Mod 来源。": "Nguồn mod không hợp lệ.",
    "Mod 文件不完整，请刷新。": "Mod còn thiếu tệp. Hãy làm mới danh sách.",
    "该链接已失效，请刷新创意工坊。": "Liên kết này đã hết hạn. Hãy làm mới Kho mod.",
    "请先选择游戏路径。": "Hãy chọn thư mục trò chơi trước.",
    "请先在首页选择游戏路径。": "Hãy chọn thư mục trò chơi ở trang Chơi trước.",
    "请重新选择 Mod 存储路径。": "Hãy chọn lại thư mục lưu mod.",
}

PREFIX_VI = [
    ("Mod 文件不完整，已停止迁移：", "Tệp mod không đầy đủ, đã dừng di chuyển: ", False),
    ("Mod 文件夹含其他文件，请先整理：", "Thư mục mod chứa tệp khác, hãy dọn trước: ", False),
    ("新路径存在同名文件夹，未覆盖：", "Đường dẫn mới đã có thư mục trùng tên, không ghi đè: ", False),
    ("检测到 Everlight 通知插件（ipc.asi），请先检查：", "Phát hiện plugin thông báo Everlight (ipc.asi), hãy kiểm tra trước: ", False),
    ("发现已有或被修改的文件，已停止操作：", "Phát hiện tệp đã có sẵn hoặc bị chỉnh sửa, đã dừng thao tác: ", False),
    ("找不到文件：", "Không tìm thấy tệp: ", False),
    ("缺少 Mod：", "Thiếu mod: ", True),
    ("同名 PAK 冲突：", "Xung đột tệp PAK trùng tên: ", True),
    ("游戏副本已变化：", "Bản mod trong trò chơi đã thay đổi: ", False),
    ("部分开关未能还原，请检查 Mod 管理页：", "Một số công tắc chưa thể khôi phục, hãy kiểm tra trang Quản lý mod: ", True),
]

helper_js = (
    f"const __viModErrMap=new Map({json.dumps(list(STATIC_VI.items()), ensure_ascii=False, separators=(',',':'))});"
    f"const __viModErrPfx={json.dumps(PREFIX_VI, ensure_ascii=False, separators=(',',':'))};"
    'function __viModErr(s){'
    'if(typeof s!=="string")return s;'
    'const hit=__viModErrMap.get(s);if(hit)return hit;'
    'for(const[p,v,j]of __viModErrPfx){if(s.startsWith(p)){const r=s.slice(p.length);return v+(j?r.replaceAll("、",", "):r)}}'
    'const m=/^「(.+)」里已有同名 Mod，请先检查。$/.exec(s);'
    'if(m)return `Trong "${m[1]}" đã có mod trùng tên, hãy kiểm tra trước.`;'
    'return s;}'
)

# 1. Patch localized-index.cjs
cjs_path = Path("localized-index.cjs")
cjs = cjs_path.read_text("utf8")

# Replace existing helper if re-running, otherwise insert before async function cy(a)
if "const __viModErrMap=" in cjs:
    cjs = re.sub(r"const __viModErrMap=.*?return s;\}", helper_js, cjs, count=1)
else:
    anchor = "async function cy(a){"
    assert cjs.count(anchor) == 1, f"expected 1 cy anchor, got {cjs.count(anchor)}"
    cjs = cjs.replace(anchor, helper_js + anchor, 1)

old_ret = 'const i=e instanceof Error?e.message:String(e);return{ok:!1,error:{code:"io",message:{zh:i,en:i}}}}'
new_ret = 'const i=e instanceof Error?e.message:String(e);return{ok:!1,error:{code:"io",message:{zh:i,en:__viModErr(i)}}}}'
if new_ret not in cjs:
    assert cjs.count(old_ret) == 1, f"expected 1 cy return, got {cjs.count(old_ret)}"
    cjs = cjs.replace(old_ret, new_ret, 1)

# Localize xg() needs-confirm English messages in localized-index.cjs
xg_replacements = [
    ('… (${d.length} in all)`:"")', '… (tổng cộng ${d.length})`:"")'),
    ('o.push(`This holds ${e.length} Mods; each is installed as its own Mod:\n${c(t.map(d=>"· "+d))}`)',
     'o.push(`Gói này gồm ${e.length} mod, mỗi mod sẽ được cài riêng:\n${c(t.map(d=>"· "+d))}`)'),
    ('o.push(`This holds ${e.length} Mods; each is installed as its own Mod:\r\n${c(t.map(d=>"· "+d))}`)',
     'o.push(`Gói này gồm ${e.length} mod, mỗi mod sẽ được cài riêng:\r\n${c(t.map(d=>"· "+d))}`)'),
    ('o.push(`"${d.stem}" has no ${Bn(d).join(" or ")}; the game may not load it.`)',
     'o.push(`"${d.stem}" thiếu tệp ${Bn(d).join(" hoặc ")}; trò chơi có thể không nạp được mod này.`)'),
    ('o.push(`These have no .pak of the same name and are skipped:\n${c(i.map(d=>"· "+d.stem))}`)',
     'o.push(`Các tệp này không có .pak cùng tên nên sẽ bị bỏ qua:\n${c(i.map(d=>"· "+d.stem))}`)'),
    ('o.push(`These have no .pak of the same name and are skipped:\r\n${c(i.map(d=>"· "+d.stem))}`)',
     'o.push(`Các tệp này không có .pak cùng tên nên sẽ bị bỏ qua:\r\n${c(i.map(d=>"· "+d.stem))}`)'),
    ('o.push("Install?")', 'o.push("Bạn có muốn cài đặt không?")'),
]
xg_hits = 0
for a, b in xg_replacements:
    if a in cjs:
        cjs = cjs.replace(a, b, 1)
        xg_hits += 1
print("cjs xg replacements applied:", xg_hits)
assert xg_hits >= 5 or 'Bạn có muốn cài đặt không?' in cjs

cjs_path.write_text(cjs, "utf8")

# 2. Patch localized-index-DVYq6viX.js
js_path = Path("localized-index-DVYq6viX.js")
js = js_path.read_text("utf8")

# Replace viModErrors + pick$1 cleanly with full helper fallback
start = js.index("const viModErrors=")
end = js.index("function useT()", start)
pick_block = (
    helper_js + "\n"
    'const pick$1 = (text, lang) => lang === "en" ? __viModErr(text.en ?? text.zh) : text.zh;\n'
)
js = js[:start] + pick_block + js[end:]

# Update run() retry loop so it works for both VI ("en") and ZH ("zh") cleanly
run_start = js.index("async function run(label, fn, options = {})")
loop_start = js.index("    let res = await fn();", run_start)
if_ok = js.index("    if (res.ok)", loop_start)
new_loop = '''    let res = await fn();
    while (!res.ok && [res.error?.message?.zh, res.error?.message?.en].includes("请先关闭白银之城官方启动器。")) {
      const retryLang = useStore.getState().lang;
      const answer = await useStore.getState().ask({
        tone: "warn",
        title: retryLang === "en" ? "Cần thoát trình khởi chạy Silver Palace" : "请先关闭白银之城官方启动器",
        body: retryLang === "en"
          ? "Trình khởi chạy hoặc tiến trình nền vẫn đang hoạt động. Hãy đóng cửa sổ Silver Palace. Nếu biểu tượng vẫn còn cạnh đồng hồ Windows, nhấp chuột phải vào biểu tượng rồi chọn Thoát (Exit).\\n\\nĐợi vài giây rồi chọn Thử lại. Bạn không cần đóng Toolbox."
          : "官方启动器或后台监控进程仍在运行。请关闭《白银之城》启动器窗口；如果系统托盘仍有图标，请右键托盘图标选择退出。\\n\\n稍等几秒后点击「重试」，无需关闭工具箱。",
        confirm: retryLang === "en" ? "Thử lại" : "重试",
        cancel: retryLang === "en" ? "Hủy" : "取消"
      });
      if (answer !== "confirm") {
        useStore.getState().setFooter(retryLang === "en"
          ? "Đã hủy. Hãy thoát trình khởi chạy trước khi thay đổi mod."
          : "已取消。请先关闭官方启动器再操作 Mod。");
        return;
      }
      res = await fn();
    }
'''
js = js[:loop_start] + new_loop + js[if_ok:]

# Fix leftover English in askClash
old_clash = '("thuộc "+String(label(owner))+""+String(old.label ? `, shown as "${old.label}"` : "")+", "+String(old.enabled ? "đang bật" : "disabled")+"")'
new_clash = '("thuộc "+String(label(owner))+""+String(old.label ? `, hiển thị là "${old.label}"` : "")+", "+String(old.enabled ? "đang bật" : "đang tắt")+"")'
if old_clash in js:
    js = js.replace(old_clash, new_clash, 1)
    print("askClash English remnant fixed")

js_path.write_text(js, "utf8")
print("Patched both localized-index.cjs and localized-index-DVYq6viX.js successfully")
