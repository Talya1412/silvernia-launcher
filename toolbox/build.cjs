const fs=require('fs'),read=f=>JSON.parse(fs.readFileSync(f,'utf8')),d=read('vi.json'),rows=read('rows.json'),fx=read('../../outputs/silverpalace-toolbox/modules/reshade-filters/files/filters.json')
let tr=x=>x.split('\n').map(z=>z.replace(/^(\s*)(.*?)(\s*)$/u,(_,l,m,r)=>l+(d[m]||m)+r)).join('\n').replace(/bệ phóng|súng phóng tên lửa|bộ phóng tên lửa/gi,'trình khởi chạy').replace(/nạp đạn/gi,'nạp dữ liệu')
let texts={}
for(let p of Object.values(fx.presets)){texts[p.title.en]=p.title.vi;texts[p.noteEn]=p.noteVi}
for(let [k,v] of Object.entries(fx.tagNames))texts[v]=fx.tagNamesVi[k]
for(let f of new Set(rows.map(r=>r[0]))){
 let s=fs.readFileSync(f,'utf8'),last=s.length
 for(let [file,i,j,a,e,type] of rows.filter(r=>r[0]==f).sort((a,b)=>b[1]-a[1])){
 if(j>last && a.join('')==='v · ')continue; if(j>last)throw Error(i)
 let y=a.map(t=>JSON.stringify(tr(t)))
 let val=e.length?'('+y.map((t,n)=>t+(n<e.length?'+String('+e[n]+')':'')).join('+')+')':y[0]
 s=s.slice(0,i)+val+s.slice(j);last=i
 }
 if(f.includes('renderer')){
const extra={
' enabled / ':' đang bật / ',' Mods':' mod','Delete group "':'Xóa nhóm "','Cannot safely overwrite "':'Không thể ghi đè an toàn lên "','". Check the game Mods folder or refresh and recover a complete set into the library.':'". Kiểm tra thư mục mod của game hoặc làm mới rồi khôi phục trọn bộ vào thư viện.','New folder: ':'Thư mục mới · ','Move ':'Di chuyển ',' Mods and their previews to this empty folder? Switching only leaves the old library and deployed Mods in place. They may still load.':' mod và ảnh xem trước vào thư mục trống này? Nếu chỉ đổi đường dẫn, thư viện cũ và mod đã cài sẽ ở nguyên vị trí và vẫn có thể được nạp.','Switch to this folder? Deployed copies will stay in place.':'Đổi sang thư mục này? Các bản đã cài vẫn ở nguyên vị trí.','Move the library folder and preview for "':'Chuyển thư mục và ảnh xem trước của "','" to the Recycle Bin and remove the game copy. Refresh the Mod list after restoring the folder.':'" vào Thùng rác và xóa bản trong game. Hãy làm mới danh sách mod sau khi khôi phục thư mục.','A preset named ':'Đã có cấu hình tên ',' exists.':'.',' is not a valid Azur preset.':' không phải cấu hình Azur hợp lệ.','Imported ':'Đã nhập ',' preset(s).':' cấu hình.','Select the matching frame source first (':'Hãy chọn nguồn khung hình phù hợp trước (','Applied ':'Đã áp dụng ','Saves frame generation, graphics settings and hotkeys (':'Lưu thiết lập tạo khung hình, đồ họa và phím tắt (','). Filters are referenced by file name.':'). Bộ lọc được tham chiếu theo tên tệp.','Switch to ':'Chuyển sang ',' first (now ':' trước (hiện là ','Switch to ascending':'Đổi sang tăng dần','Switch to descending':'Đổi sang giảm dần','skins':'trang phục','skin':'trang phục','A new built-in function Mod':'Một mod chức năng mới có sẵn',' new built-in function Mods':' mod chức năng mới có sẵn'}
const walk=require('acorn-walk'),ac=require('acorn'),changes=[]
walk.simple(ac.parse(s,{sourceType:'module',ecmaVersion:'latest'}),{CallExpression(x){let [m,n]=x.arguments;if(n&&['t2','tr','tr$1','t','_t'].includes(s.slice(x.callee.start,x.callee.end))&&['BinaryExpression','ConditionalExpression','TemplateLiteral'].includes(n.type))walk.simple(n,{Literal(l){let z=extra[l.value]||d[l.value];if(typeof z==='string'&&!['desc','en','zh'].includes(l.value))changes.push([l.start,l.end,JSON.stringify(z)])},TemplateElement(l){if(extra[l.value.raw])changes.push([l.start,l.end,extra[l.value.raw]])}})}})
for(let [i,j,v] of changes.sort((a,b)=>b[0]-a[0]))s=s.slice(0,i)+v+s.slice(j)

 s='const viFX=x=>Object.prototype.hasOwnProperty.call('+JSON.stringify(texts)+',x)?('+JSON.stringify(texts)+')[x]:x;\n'+s
 s=s.replaceAll('preset.title?.[lang] || preset.name','viFX(preset.title?.[lang]) || preset.name').replaceAll('tagNames?.[name] ?? name','viFX(tagNames?.[name]) ?? name').replace(/\b(preset|inspectedPreset)\.note\.en/g,'viFX($&)')
 .replaceAll('lang: "zh"','lang: "en"').replace('preference === "en" || preference === "zh" ? preference : lang','preference === "zh" ? "zh" : "en"').replaceAll('modulus.ui.language','modulus.ui.language.vi').replaceAll(/(toLocale(?:Time|Date)?String\([^)]*?)"en-US"/g,'$1"vi-VN"')
 for(let [en,vi] of Object.entries({'CASE FILES':'HỒ SƠ','WORKSHOP':'KHO MOD','LOADER':'TRÌNH NẠP','GRAPHICS':'ĐỒ HỌA','FILTER DARKROOM':'PHÒNG ẢNH','PRESET VAULT':'THƯ VIỆN','HOTKEYS':'PHÍM TẮT','DIAGNOSTICS':'CHẨN ĐOÁN','UPDATES':'CẬP NHẬT','RECOVERY':'KHÔI PHỤC','OTHER GAMES':'TRÒ CHƠI KHÁC','SYSTEM':'HỆ THỐNG','MENU':'DANH MỤC','DETAILS':'CHI TIẾT','by MODULUS':'bởi MODULUS'}))s=s.replaceAll('"'+en+'"','"'+vi+'"')
 }
 require('acorn').parse(s,{ecmaVersion:'latest',sourceType:f.endsWith('cjs')?'script':'module'})
 fs.writeFileSync('localized-'+f.split('/').pop(),s)
}


