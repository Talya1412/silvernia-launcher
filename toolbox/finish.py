from pathlib import Path as P
import re,json
p=next(P('.').glob('localized-*.js'));q=P('localized-index.cjs')
rd=lambda f:P(f).read_text('utf8')
js=lambda x:json.dumps(x,ensure_ascii=False,separators=(',',':'))
s=rd(p);m=rd(q)
a=json.loads(rd('characters.json'))
text={}
for en,vi in [('Gravitas|Ignis|Glacies|Alba|Radiatio|Fulmen|Ferrugo','Trọng lực|Thiêu đốt|Đóng băng|Thanh tẩy|Phóng xạ|Điện kích|Ăn mòn'),('Skill Striker|Resonance Striker|Universal Support|Sustain Healer|Resonance Breaker|Skill Support|Skill Breaker|Resonance Support','Tấn công kỹ năng|Tấn công cộng hưởng|Hỗ trợ đa năng|Hồi máu duy trì|Phá thế cộng hưởng|Hỗ trợ kỹ năng|Phá thế kỹ năng|Hỗ trợ cộng hưởng'),('Hero|Witness|Outlaw|Guardian|Saviour|Victim','Anh hùng|Nhân chứng|Kẻ ngoài vòng pháp luật|Hộ vệ|Người cứu giúp|Nạn nhân')]:
 text.update(zip(en.split('|'),vi.split('|'),strict=True))
for i,(c,line) in enumerate(zip(a,rd('bios').splitlines(),strict=True)):
 for key in ['element','identity','combatStyle']:
  if c[key]:c[key]['en-US']=text[c[key]['en-US']]
 for key,v in zip(['epithet','role','quote','profile'],line.split('|'),strict=True):
  if not v:continue
  v=v.replace('\\n','\n')
  if v=='=':v=a[0][key]['en-US']
  elif key=='quote':v='“'+v+'”'
  if c[key]:c[key]['en-US']=v
start=s.index('JSON.parse(`',s.index('const rows = /* @__PURE__ */ JSON.parse(`'))
end=s.index('`);',start)+2
s=s[:start]+'JSON.parse('+js(js(a))+')'+s[end:]
for key,v in zip('GPU PACK|MODE|PARAMETERS|OVERLAY|DARKROOM|GALLERY|EVENT LOG|COMPONENTS|APP|BACKUP|FILTER|CHARACTERS'.split('|'),'GÓI GPU|CHẾ ĐỘ|THÔNG SỐ|HIỂN THỊ|PHÒNG ẢNH|THƯ VIỆN|NHẬT KÝ|THÀNH PHẦN|ỨNG DỤNG|SAO LƯU|BỘ LỌC|'.split('|'),strict=True):
 s=s.replace('en: '+js(key),'en: '+js(v))
s=s.replace('String(both)+"gồm','String(both)+", gồm').replace('String(NAMES$2[NEW_GAME].zh)','String(NAMES$2[NEW_GAME].en)').replace('String(game2)+" nữa"','String(game2)').replace(' · by MODULUS ·',' · MODULUS ·').replace('"-lượt"','" lượt"').replace(' : "中"',' : "中文"')
for v in ['c','card']:
 s=s.replace(v+'.epithet?.[loc] || '+v+'.name[alt]',v+'.epithet?.[loc] || (lang === "en" ? "" : '+v+'.name[alt])')
mods=dict(x.split('|') for x in rd('modsvi').splitlines())
s='const viModName=name=>Object.entries('+js(mods)+').reduce((str,[en,vi])=>str.replaceAll(en,vi),name);\n'+s
s=s.replace('lang === "en" && mod.nameEn ? mod.nameEn : mod.name','lang === "en" && mod.nameEn ? viModName(mod.nameEn) : mod.name').replace('?? mod.characterName;', '?? (lang==="en" && mod.characterName==="功能" ? "Chức năng" : mod.characterName);')
s=s.replace('mod.nameEn,\n','mod.nameEn, workshopTitle(mod, lang),\n')
news={'sp-redeem-20261214':['Tổng hợp mã quà Silver Palace','Chọn Sao chép bên cạnh từng mã hoặc Sao chép tất cả. Trong trò chơi, vào Cài đặt → Mã quà rồi dán mã để nhận thưởng.\n\nMã mới và tin sự kiện sẽ được cập nhật tại đây.'],'sp-showcase-20261213':['Giao diện mới cho Bộ lọc và Cấu hình','Trong mục Bộ lọc, bạn có thể so sánh ảnh gốc, DLSS5 và các lớp hiệu ứng trên cùng một màn hình. Chọn Đổi ảnh hoặc nhấn Ctrl+V để thay ảnh so sánh theo từng loại.\n\nMục Cấu hình nay chia thành hai cột. Bạn có thể lưu, xuất để chia sẻ hoặc kéo thả để nhập cấu hình của người khác.'],'sp-tips-20261212':['Sử dụng công cụ và khôi phục an toàn','1. Silver Palace có sẵn tính năng tạo khung hình. Thông thường bạn không cần bật thêm tính năng này trong tiện ích.\n\n2. Công cụ sao lưu tệp gốc trước khi ghi thay đổi. Vào Khôi phục và gỡ cài đặt để trở về trạng thái trước khi cài.']}
i=s.index('const BUILTIN_ANNOUNCEMENTS')
s=s[:i]+'const viNews='+js(news)+';\nfunction viBulletin(item){const n=viNews[item.id];return n?{...item,title:n[0],content:n[1],codes:(item.codes||[]).map((c,i)=>({...c,label:["Quà ra mắt","Quà phiên bản","Mã tiếp tế","Mã tiếp tế"][i]||c.label}))}:item}\n'+s[i:]
s=s.replace('const setOpen = useStore((s) => s.setAnnouncementOpen);','const setOpen = useStore((s) => s.setAnnouncementOpen);')
s=s.replace('const items = feed ?? silverItems;','const rawBulletins = feed ?? silverItems; const bulletinLang=useStore((s)=>s.lang); const items=reactExports.useMemo(()=>bulletinLang==="en"?rawBulletins.map(viBulletin):rawBulletins,[rawBulletins,bulletinLang]);')
s=s.replace('return { title: lang === "en" ? titles.en : titles.zh, body, bilingual:', 'if(lang==="en" && titles.en.includes("Silver Palace function Mods, PAK presets and Bilibili fixes") && body.includes("1. Function Mods by installation method")) return {title:"1.7.4 · Mod chức năng, cấu hình PAK và sửa lỗi Bilibili",body:'+js(rd('release').strip())+',bilingual:true};return { title: lang === "en" ? titles.en : titles.zh, body, bilingual:')
for num,note in [(2,'Phù hợp với GPU cao cấp như RTX 4070 Ti hoặc dòng RTX 50. Hai lượt kết xuất nơ-ron DLSS5 dùng mô hình C với tông ấm và ánh sáng cân bằng, giúp chi tiết và bề mặt rõ hơn. Nếu FPS thấp, hãy chuyển sang bản 1 lượt hoặc mở bảng trong game bằng phím tắt rồi đặt Điểm can thiệp thành Trước khi nâng độ phân giải để giảm tải GPU.'),(1,'Phù hợp với GPU phổ thông hoặc khi bạn muốn tăng FPS. Bản này giữ mô hình C và màu sắc của bản 2 lượt nhưng chỉ kết xuất một lượt để giảm tải GPU. Nếu FPS vẫn thấp, hãy mở bảng trong game và đặt Điểm can thiệp thành Trước khi nâng độ phân giải. Khi GPU còn dư hiệu năng, bạn có thể chuyển sang bản 2 lượt.')]:
 name=f'Silver Palace Balanced ({num}-Pass DLSS5)'
 i=m.index('noteEn:',m.index(name));j=m.index(',author:',i)
 m=m[:i]+'noteEn:'+js(note)+m[j:]
 m=m.replace(name,f'Silver Palace cân bằng (DLSS5, {num} lượt)')
m=m.replace('Silver Palace Toolbox Built-in','Có sẵn trong bộ công cụ Silver Palace')
p.write_text(s,'utf8');q.write_text(m,'utf8')
print('bulletins',s.count('rawBulletins'))
s=s.replace('lang === "zh" ? "VI" : "中文"','lang === "zh" ? "VI" : "ZH"').replace('children: "TOP"','children: "HẠNG"').replace('Thả .sppreset.json xuống đây để nhập','Thả tệp .sppreset.json vào đây để nhập')
m=m.replace('a.setTitle(t.name.zh)','a.setTitle(t.name.en)')
p.write_text(s,'utf8');q.write_text(m,'utf8')
s=s.replace('String(game2)+"lần đầu','String(game2)+" lần đầu').replace('String(NAMES$2[game2].zh)','String(NAMES$2[game2].en)').replace('Điểm can thiệp','Thời điểm xử lý')
m=m.replace('Điểm can thiệp','Thời điểm xử lý')
s=s.replace('\\\" . Vì hai','\\\". Vì hai').replace('có vẻ thuộc về','có vẻ dành cho')
s,n=re.subn(r'\(""\+String\(enabled\)\+" Mod".*?Bật Dùng mod rồi vào game\?"\)',r'("Bạn đã bật "+String(enabled)+" mod, nhưng tùy chọn Dùng mod ở trang chính vẫn đang tắt.\\n\\nBật tùy chọn này và vào game?")',s)
assert n==1,n
s=s.replace('Bộ công cụ hiện hỗ trợ ','Giờ bạn có thể quản lý cả ').replace(' nữa · nhấp để chuyển',' · Nhấp để chuyển')
s=s.replace('bạn có thể thêm lối tắt','bạn có thể thêm lối tắt')
s=s.replace('Tấn công kỹ năng','Sát thương kỹ năng').replace('Tấn công cộng hưởng','Sát thương cộng hưởng').replace('Người cứu giúp','Vị cứu tinh').replace('Hồi máu duy trì','Hồi máu liên tục')
s=s.replace('Giờ bạn có thể dùng chung một ứng dụng cho','Bạn có thể dùng cùng một ứng dụng để quản lý')
s=s.replace('Đã hỗ trợ thêm ','Nay hỗ trợ cả ')
s=s.replace('Đã bật 0 / 0 Mod','Chưa bật mod nào')
s=s.replace('Gói đồ họa · RTX 20/30/40 và dòng khác','Gói đồ họa · RTX 20/30/40 và các dòng khác')
p.write_text(s,'utf8');q.write_text(m,'utf8')

for zh,vi in {'轻':'Nhẹ','重':'Cao','取消应用':'Ngừng áp dụng','移到回收站':'Chuyển vào Thùng rác','删除':'Xóa','关闭滤镜':'Tắt bộ lọc','去安装':'Đến trang cài đặt','导出 / 导入预设':'Xuất hoặc nhập cấu hình','全部角色':'Mọi nhân vật','当前滤镜':'Bộ lọc đang dùng','仅滤镜':'Chỉ bộ lọc','滤镜效果':'Hiệu ứng','设键':'Gán phím','取消安装':'Hủy cài đặt','确认重置':'Đặt lại','确认还原':'Khôi phục','已安装最新':'Đã cập nhật','性能消耗：轻':'Mức tải thấp','已开启':'Đã bật','已关闭':'Đã tắt','刷新组件':'Làm mới danh sách'}.items():
 s=re.sub(r't2\("'+zh+r'", "[^"]*"\)',lambda _: 't2('+js(zh)+', '+js(vi)+')',s)
s=s.replace('số"+String(index','số "+String(index').replace('đủ (khoảng"+String','đủ (khoảng "+String').replace('+" Thông số DLSS5"','+" thông số DLSS5"')
s=s.replace('Mức tải GPU','Mức tải GPU').replace('Phù hợp với GPU cao cấp','Dành cho GPU cao cấp')
m=m.replace('Phù hợp với GPU cao cấp như RTX 4070 Ti hoặc dòng RTX 50. Hai lượt kết xuất nơ-ron DLSS5 dùng mô hình C với tông ấm và ánh sáng cân bằng, giúp chi tiết và bề mặt rõ hơn. Nếu FPS thấp, hãy chuyển sang bản 1 lượt hoặc mở bảng trong game bằng phím tắt rồi đặt Thời điểm xử lý thành Trước khi nâng độ phân giải để giảm tải GPU.','Dành cho GPU mạnh như RTX 4070 Ti hoặc dòng RTX 50. DLSS5 xử lý hình ảnh hai lượt để làm rõ chi tiết mà vẫn giữ tông màu ấm và ánh sáng tự nhiên của mô hình C. Nếu game bị giật, hãy thử bản 1 lượt hoặc vào bảng DLSS5 trong game, chọn Thời điểm xử lý → Trước khi nâng độ phân giải.').replace('Phù hợp với GPU phổ thông hoặc khi bạn muốn tăng FPS. Bản này giữ mô hình C và màu sắc của bản 2 lượt nhưng chỉ kết xuất một lượt để giảm tải GPU. Nếu FPS vẫn thấp, hãy mở bảng trong game và đặt Thời điểm xử lý thành Trước khi nâng độ phân giải. Khi GPU còn dư hiệu năng, bạn có thể chuyển sang bản 2 lượt.','Chọn bản này nếu bạn dùng GPU phổ thông hoặc muốn chơi mượt hơn. DLSS5 chỉ xử lý hình ảnh một lượt nhưng vẫn giữ tông màu của bản 2 lượt. Nếu FPS còn thấp, hãy mở bảng DLSS5 trong game, chọn Thời điểm xử lý → Trước khi nâng độ phân giải.')
p.write_text(s,'utf8');q.write_text(m,'utf8')
for orig,vi in {'Enable ':'Bật ', ', disable ':', tắt ', ' PAK Mods':' mod PAK','Applied “':'Đã áp dụng “','. Skipped ':'. Đã bỏ qua ',' duplicates or invalid files.':' tệp trùng hoặc không hợp lệ.','Appearance ':'Ngoại hình · ','Replace "':'Thay cấu hình "','" with the current selection?':'" bằng danh sách đang chọn?', ' Turning off ':' Sẽ tắt ',' and disable ':' và tắt ','. Mods outside the preset will be turned off.':'. Các mod ngoài cấu hình này sẽ tắt.','Applied "':'Đã áp dụng "',' duplicate or invalid files.':' tệp trùng hoặc không hợp lệ.','Missing ':'Thiếu ',' Mods. Install them before applying.':' mod. Hãy cài đủ trước khi áp dụng.','Turning off ':'Sẽ tắt ','Disable ':'Tắt '}.items():
 for mark in ['"',"'"]:
  s=s.replace(mark+orig+mark,mark+vi+mark)
s=s.replace('t2("后退", "Quay lại")','t2("后退", "Lùi")').replace('+"bật/tắt FreeCam','+" · Bật/tắt FreeCam').replace('+"bật/tắt Anti-Dither','+" · Bật/tắt Anti-Dither').replace('+"khóa hoặc mở khóa camera','+" · Khóa hoặc mở khóa camera').replace('Tìm CN / EN tên, bí danh, da, hay ID...','Tìm theo tên, biệt danh, trang phục hoặc ID…').replace('placeholder: "English"','placeholder: "Tên tiếng Anh"')
s=s.replace('choice("en", "English")','choice("en", "Tiếng Việt")')
p.write_text(s,'utf8')
