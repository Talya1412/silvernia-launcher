exec(open('ext.py').read().split('for n,v in walk(h):')[0])
import hashlib,shutil
P=pathlib.Path
dest=P('../../outputs/SilverPalace-VI-1.7.5')
sha=lambda x:hashlib.sha256(x).hexdigest()
body=bytearray()
for n,v in walk(h):
 if 'offset' not in v:continue
 i=off+int(v['offset']);data=b[i:i+v['size']]
 local=P('localized-'+P(n).name)
 if n in ('out/main/index.cjs','out/renderer/assets/index-dbcWqAnE.js'):data=local.read_bytes()
 if n=='out/preload/index.cjs' and P('localized-preload.cjs').exists():data=P('localized-preload.cjs').read_bytes()
 if n=='out/renderer/index.html':data=data.replace(b'zh-CN',b'vi-VN').replace('蓝色星原画面工具箱'.encode(),'Silvernia Launcher'.encode()).replace('Bộ công cụ đồ họa Silver Palace'.encode(),'Silvernia Launcher'.encode())
 if n.endswith('.css') and n.startswith('out/renderer'):
  data+=b'\nhtml[lang="vi-VN"] body{font-family:"Segoe UI",Arial,sans-serif}html[lang="vi-VN"] :is(button,input,select,textarea){font-family:inherit}html[lang="vi-VN"] .h-sw-name{letter-spacing:0;font-size:12px}\n.silver-view .spw-links{flex-wrap:wrap!important;gap:6px!important}.silver-view .spw-links>button{flex:1 1 auto!important;min-width:max-content!important;padding:0 9px!important;min-height:30px!important;font-size:11.5px!important;gap:5px!important}.silver-view .spw-links>button>svg{display:inline-block!important;flex-shrink:0!important}.wd-silver .wd-footer section{flex-wrap:wrap!important;gap:8px!important}.wd-silver .wd-footer section>button{flex:1 1 auto!important;min-width:max-content!important;padding:0 14px!important}\n'
 v['offset']=str(len(body));v['size']=len(data)
 size=4194304
 v['integrity']=dict(algorithm='SHA256',hash=sha(data),blockSize=size,blocks=[sha(data[j:j+size]) for j in range(0,len(data),size)] or [sha(b'')])
 body+=data
header=json.dumps(h,ensure_ascii=False,separators=(',',':')).encode()
padded=header+b'\0'*(-len(header)%4)
target=dest/'resources/app.asar'
target.write_bytes(struct.pack('<IIII',4,len(padded)+8,len(padded)+4,len(header))+padded+body)
for src,to in [('../runtime/electron.exe','SilverniaLauncher.exe'),('../runtime/locales/vi.pak','locales/vi.pak')]:
 if not (dest/to).exists():shutil.copyfile(src,dest/to)
if (dest/'SilverPalaceToolbox.exe').exists():(dest/'SilverPalaceToolbox.exe').unlink()
if (dest/'resources/silver/icon.ico').exists():shutil.copyfile(dest/'resources/silver/icon.ico',dest/'resources/icon.ico')
b=target.read_bytes()
off=8+struct.unpack_from('<I',b,4)[0]
h=json.loads(b[16:16+struct.unpack_from('<I',b,12)[0]])
for n,v in walk(h):
 if 'offset' not in v:continue
 i=off+int(v['offset']);data=b[i:i+v['size']]
 assert sha(data)==v['integrity']['hash']
 if n.startswith('out/renderer/'):
  f=P('mock')/n;f.parent.mkdir(exist_ok=True,parents=True);f.write_bytes(data)
print('ASAR verified',len(list(walk(h))),sha(b))

