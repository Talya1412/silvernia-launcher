from pathlib import Path
import json,re
p=next(Path('.').glob('localized-*.js'))
s=p.read_text('utf8')
e='请先关闭白银之城官方启动器。'
d={e:'Hãy thoát hẳn trình khởi chạy Silver Palace rồi thử lại.','这里有不止一套 Mod 文件，请分开导入。':'Có nhiều bộ mod trong thư mục này. Hãy nhập từng bộ riêng.','无效的 Mod 路径。':'Đường dẫn mod không hợp lệ.','找不到预览图。':'Không tìm thấy ảnh xem trước.','无效的预览图。':'Ảnh xem trước không hợp lệ.','图片超过 8 MB，请换一张小一点的。':'Ảnh vượt quá 8 MB. Hãy chọn ảnh nhỏ hơn.','这不是 png、jpg、webp、gif 或 bmp 图片。':'Hãy chọn ảnh PNG, JPG, WebP, GIF hoặc BMP.','请先选择有效的白银之城游戏目录。':'Hãy chọn đúng thư mục cài Silver Palace trước.','找不到 Mod 原件。':'Không tìm thấy tệp mod gốc.','无法打开 Mod 文件夹。':'Không mở được thư mục mod.','请拖入或粘贴一张图片。':'Hãy kéo thả hoặc dán một ảnh vào đây.','找不到 Mod 文件夹。':'Không tìm thấy thư mục mod.','Mod 路径设置不可用。':'Hiện không thể đổi nơi lưu mod.','迁移需要空文件夹，以免覆盖已有文件。可新建文件夹，或选择仅切换路径。':'Để tránh ghi đè, hãy chọn một thư mục trống hoặc chọn Chỉ đổi đường dẫn.','请选择空文件夹或已有的白银之城 Mod 库。':'Chọn thư mục trống hoặc thư viện mod Silver Palace có sẵn.','游戏副本已变化或库中有同名文件，请刷新后检查。':'Bản trong game đã thay đổi hoặc thư viện có tệp trùng tên. Hãy làm mới rồi kiểm tra lại.','游戏目录已有同名文件夹，请先检查。':'Đã có thư mục trùng tên trong game. Hãy kiểm tra lại.','Mod 文件已变化，请刷新。':'Tệp mod đã thay đổi. Hãy làm mới danh sách.','同名 Pak 已启用，请先禁用冲突的 Mod。':'Đang có một tệp PAK trùng tên hoạt động. Hãy tắt mod xung đột trước.','库中有其他文件，请先手动整理。':'Thư viện còn chứa các tệp khác. Hãy kiểm tra trước khi tiếp tục.','游戏副本已变化，取消移除。':'Bản trong trò chơi đã thay đổi nên ứng dụng đã hủy thao tác gỡ.','系统回收站不可用，已取消删除。':'Đã hủy xóa vì không truy cập được Thùng rác.','无法将 Mod 移到系统回收站，请检查文件占用和回收站设置。':'Không chuyển được mod vào Thùng rác. Hãy kiểm tra tệp đang mở và thiết lập Thùng rác.','原件已移到回收站，但游戏副本未能清理，请刷新并检查游戏 Mod 文件夹。':'Đã chuyển bản gốc vào Thùng rác nhưng chưa gỡ được bản trong game. Hãy làm mới và kiểm tra thư mục mod của game.','无效的分类文件夹名。':'Tên thư mục nhóm không hợp lệ.','游戏副本有变化，请先检查。':'Bản trong trò chơi đã thay đổi. Hãy kiểm tra lại.','Mod 库或启用清单已变化，请重新核对预设。':'Thư viện hoặc danh sách mod đang bật đã thay đổi. Hãy kiểm tra lại cấu hình.','应用后清单不一致。':'Danh sách mod sau khi áp dụng chưa khớp với cấu hình.','无效的 Mod 名称。':'Tên mod không hợp lệ.','Mod 文件不完整，请刷新。':'Mod còn thiếu tệp. Hãy làm mới danh sách.'}
start=s.index('const pick$1 = (text, lang)')
end=s.index('function useT()',start)
s=s[:start]+'const viModErrors=new Map('+json.dumps(list(d.items()),ensure_ascii=False)+');\nconst pick$1 = (text, lang) => lang === "en" ? (viModErrors.get(text.en) ?? viModErrors.get(text.zh) ?? text.en) : text.zh;\n'+s[end:]
i=s.index('async function run(label, fn, options = {})')
j=s.index('    const res = await fn();',i)
k=s.index('    if (res.ok)',j)
s=s[:j]+'''    let res = await fn();
    while (!res.ok && useStore.getState().lang === "en" &&
      [res.error?.message?.zh, res.error?.message?.en].includes("请先关闭白银之城官方启动器。")) {
      const answer = await useStore.getState().ask({
        tone: "warn", title: "Cần thoát trình khởi chạy Silver Palace",
        body: "Trình khởi chạy hoặc tiến trình nền vẫn đang hoạt động. Hãy đóng cửa sổ Silver Palace. Nếu biểu tượng vẫn còn cạnh đồng hồ Windows, nhấp chuột phải vào biểu tượng rồi chọn Thoát (Exit).\\n\\nĐợi vài giây rồi chọn Thử lại. Bạn không cần đóng Toolbox.",
        confirm: "Thử lại", cancel: "Hủy"
      });
      if (answer !== "confirm") {
        useStore.getState().setFooter("Đã hủy. Hãy thoát trình khởi chạy trước khi thay đổi mod.");
        return;
      }
      res = await fn();
    }
'''+s[k:]
p.write_text(s,'utf8')
