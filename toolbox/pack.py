import hashlib, json, pathlib, shutil, struct

P = pathlib.Path
src_asar = P('resources/app.asar')
b = src_asar.read_bytes()
off = 8 + struct.unpack_from('<I', b, 4)[0]
h = json.loads(b[16:16 + struct.unpack_from('<I', b, 12)[0]])


def walk(d, p=''):
    for k, v in d['files'].items():
        n = p + k
        if 'files' in v:
            yield from walk(v, n + '/')
        else:
            yield n, v


dest = P('../../outputs/SilverPalace-VI-1.7.6')
sha = lambda x: hashlib.sha256(x).hexdigest()

EXTRA_CSS = (
    '\nhtml[lang="vi-VN"] body{font-family:"Segoe UI",Arial,sans-serif}'
    'html[lang="vi-VN"] :is(button,input,select,textarea){font-family:inherit}'
    'html[lang="vi-VN"] .h-sw-name{letter-spacing:0;font-size:12px}\n'
    '.silver-view .spw-links{flex-wrap:wrap!important;gap:6px!important}'
    '.silver-view .spw-links>button{flex:1 1 auto!important;min-width:max-content!important;padding:0 9px!important;min-height:30px!important;font-size:11.5px!important;gap:5px!important}'
    '.silver-view .spw-links>button>svg{display:inline-block!important;flex-shrink:0!important}'
    '.wd-silver .wd-footer section{flex-wrap:wrap!important;gap:8px!important}'
    '.wd-silver .wd-footer section>button{flex:1 1 auto!important;min-width:max-content!important;padding:0 14px!important}\n'
    '.sp-web-pane{flex:1;min-width:0;min-height:0;display:flex;flex-direction:column;background:#0e0c0a}'
    '.sp-web-bar{display:flex;align-items:center;gap:8px;padding:7px 12px;background:rgba(20,16,13,.96);border-bottom:1px solid rgba(216,179,106,.24);flex-shrink:0}'
    '.sp-web-nav,.sp-web-actions{display:flex;align-items:center;gap:5px;flex-shrink:0}'
    '.sp-web-navbtn{display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border-radius:7px;border:1px solid rgba(255,255,255,.12);background:rgba(255,255,255,.04);color:#efe3cc;cursor:pointer;transition:background .15s,border-color .15s}'
    '.sp-web-navbtn:hover:not(:disabled){background:rgba(216,179,106,.18);border-color:rgba(216,179,106,.5)}'
    '.sp-web-navbtn:disabled{opacity:.35;cursor:default}'
    '.sp-web-pills{display:flex;align-items:center;gap:4px;flex:1;min-width:0;overflow-x:auto;scrollbar-width:none;padding:1px 0}'
    '.sp-web-pills::-webkit-scrollbar{display:none}'
    '.sp-web-pill{flex:0 0 auto;padding:4px 9px;border-radius:6px;border:1px solid rgba(255,255,255,.1);background:rgba(255,255,255,.035);color:rgba(243,233,214,.84);font-size:11.5px;font-weight:500;cursor:pointer;white-space:nowrap;transition:all .15s}'
    '.sp-web-pill:hover{background:rgba(216,179,106,.16);border-color:rgba(216,179,106,.45);color:#fff6e2}'
    '.sp-web-pill.on{background:rgba(216,179,106,.26);border-color:#d8b36a;color:#fff6e2;font-weight:600}'
    '.sp-web-pill.accent{background:linear-gradient(180deg,rgba(216,179,106,.32),rgba(182,141,70,.2));border-color:rgba(216,179,106,.65);color:#fbe8be;font-weight:600}'
    '.sp-web-select{height:28px;padding:0 8px;border-radius:6px;border:1px solid rgba(216,179,106,.34);background:#1b1714;color:#f5ebd8;font-size:11.5px;cursor:pointer;outline:none}'
    '.sp-web-badge{padding:3px 8px;border-radius:999px;font-size:11px;font-weight:600;background:rgba(74,173,120,.22);border:1px solid rgba(104,211,152,.55);color:#aef0c9;white-space:nowrap}'
    '.sp-web-stage{position:relative;flex:1;min-width:0;min-height:0;display:flex;flex-direction:column}'
    '.sp-web-progress{position:absolute;top:0;left:0;right:0;height:2px;z-index:10;background:linear-gradient(90deg,transparent,#d8b36a,transparent);animation:sp-web-load 1.1s linear infinite}'
    '@keyframes sp-web-load{0%{transform:translateX(-100%)}100%{transform:translateX(100%)}}'
    '.sp-spin{animation:sp-rot .8s linear infinite}@keyframes sp-rot{to{transform:rotate(360deg)}}\n'
    '.sidebar.nav:not(.is-collapsed) .nav-item{padding-right:8px;gap:9px}'
    '.sidebar.nav .nav-item .nav-label{letter-spacing:-0.015em}\n'
).encode('utf-8')

body = bytearray()
for n, v in walk(h):
    if 'offset' not in v:
        continue
    i = off + int(v['offset'])
    data = b[i:i + v['size']]
    local = P('localized-' + P(n).name)
    if n in ('out/main/index.cjs', 'out/renderer/assets/index-BKBZt0e8.js'):
        data = local.read_bytes()
    if n == 'out/preload/index.cjs' and P('localized-preload.cjs').exists():
        data = P('localized-preload.cjs').read_bytes()
    if n == 'out/renderer/index.html':
        data = (
            data.replace(b'zh-CN', b'vi-VN')
            .replace('蓝色星原画面工具箱'.encode(), 'Silvernia Launcher'.encode())
            .replace('Bộ công cụ đồ họa Silver Palace'.encode(), 'Silvernia Launcher'.encode())
            .replace(
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183",
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183; frame-src 'self' https://silverpalacetools.com https://silverpalacewikivietnam.com",
            )
        )
    if n.endswith('.css') and n.startswith('out/renderer'):
        data += EXTRA_CSS
    v['offset'] = str(len(body))
    v['size'] = len(data)
    size = 4194304
    v['integrity'] = dict(
        algorithm='SHA256',
        hash=sha(data),
        blockSize=size,
        blocks=[sha(data[j:j + size]) for j in range(0, len(data), size)] or [sha(b'')],
    )
    body += data

header = json.dumps(h, ensure_ascii=False, separators=(',', ':')).encode()
padded = header + b'\0' * (-len(header) % 4)
target = dest / 'resources/app.asar'
target.write_bytes(struct.pack('<IIII', 4, len(padded) + 8, len(padded) + 4, len(header)) + padded + body)

for src, to in [('../runtime/electron.exe', 'SilverniaLauncher.exe'), ('../runtime/locales/vi.pak', 'locales/vi.pak')]:
    if not (dest / to).exists():
        shutil.copyfile(src, dest / to)
if (dest / 'SilverPalaceToolbox.exe').exists():
    (dest / 'SilverPalaceToolbox.exe').unlink()
if (dest / 'resources/silver/icon.ico').exists():
    shutil.copyfile(dest / 'resources/silver/icon.ico', dest / 'resources/icon.ico')

b2 = target.read_bytes()
off2 = 8 + struct.unpack_from('<I', b2, 4)[0]
h2 = json.loads(b2[16:16 + struct.unpack_from('<I', b2, 12)[0]])
for n, v in walk(h2):
    if 'offset' not in v:
        continue
    i = off2 + int(v['offset'])
    data = b2[i:i + v['size']]
    assert sha(data) == v['integrity']['hash']
    if n.startswith('out/renderer/'):
        f = P('mock') / n
        f.parent.mkdir(exist_ok=True, parents=True)
        f.write_bytes(data)
print('ASAR verified', len(list(walk(h2))), sha(b2))
