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
    '.sp-web-bar{display:flex;align-items:center;gap:10px;padding:8px 14px;background:rgba(18,14,11,.94);backdrop-filter:blur(12px);border-bottom:1px solid rgba(216,179,106,.2);flex-shrink:0}'
    '.sp-web-nav,.sp-web-actions{display:flex;align-items:center;gap:6px;flex-shrink:0}'
    '.sp-web-navbtn{display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border-radius:8px;border:1px solid rgba(255,255,255,.1);background:rgba(255,255,255,.04);color:#efe3cc;cursor:pointer;transition:background .16s,border-color .16s,transform .12s}'
    '.sp-web-navbtn:hover:not(:disabled){background:rgba(216,179,106,.18);border-color:rgba(216,179,106,.5);transform:translateY(-0.5px)}'
    '.sp-web-navbtn:disabled{opacity:.32;cursor:default}'
    '.sp-web-pills{display:flex;align-items:center;gap:6px;flex:1;min-width:0;overflow-x:auto;scrollbar-width:none;padding:1px 0}'
    '.sp-web-pills::-webkit-scrollbar{display:none}'
    '.sp-web-pill{flex:0 0 auto;padding:5px 11px;border-radius:7px;border:1px solid rgba(255,255,255,.08);background:rgba(255,255,255,.03);color:rgba(243,233,214,.8);font-size:11.5px;font-weight:500;cursor:pointer;white-space:nowrap;transition:all .16s}'
    '.sp-web-pill:hover{background:rgba(216,179,106,.15);border-color:rgba(216,179,106,.4);color:#fff6e2}'
    '.sp-web-pill.on{background:rgba(216,179,106,.22);border-color:rgba(216,179,106,.75);color:#fff8e8;font-weight:600;box-shadow:0 0 12px rgba(216,179,106,.14)}'
    '.sp-web-pill.accent{background:linear-gradient(180deg,rgba(216,179,106,.3),rgba(176,134,64,.18));border-color:rgba(216,179,106,.62);color:#fce9bf;font-weight:600}'
    '.sp-web-select{height:28px;padding:0 10px;border-radius:7px;border:1px solid rgba(216,179,106,.28);background:#1b1613;color:#f5ebd8;font-size:11.5px;cursor:pointer;outline:none;transition:border-color .16s}'
    '.sp-web-select:hover{border-color:rgba(216,179,106,.55)}'
    '.sp-web-badge{padding:3px 9px;border-radius:999px;font-size:11px;font-weight:600;background:rgba(74,173,120,.2);border:1px solid rgba(104,211,152,.5);color:#aef0c9;white-space:nowrap}'
    '.sp-web-stage{position:relative;flex:1;min-width:0;min-height:0;display:flex;flex-direction:column}'
    '.sp-web-progress{position:absolute;top:0;left:0;right:0;height:2px;z-index:10;background:linear-gradient(90deg,transparent,#d8b36a,transparent);animation:sp-web-load 1.1s linear infinite}'
    '@keyframes sp-web-load{0%{transform:translateX(-100%)}100%{transform:translateX(100%)}}'
    '@keyframes sp-fade-in{from{opacity:0;transform:translateY(-4px)}to{opacity:1;transform:translateY(0)}}'
    '.sp-spin{animation:sp-rot .8s linear infinite}@keyframes sp-rot{to{transform:rotate(360deg)}}\n'
    '.sp-adv-bar{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-top:8px;padding:8px 0 2px;border-top:1px solid rgba(255,255,255,.07)}'
    '.sp-adv-btn{display:inline-flex;align-items:center;gap:7px;padding:5px 11px;border-radius:8px;border:1px solid rgba(216,179,106,.26);background:rgba(216,179,106,.06);color:#ecd8ad;font-size:12px;font-weight:600;cursor:pointer;transition:all .16s}'
    '.sp-adv-btn:hover,.sp-adv-btn.on{background:rgba(216,179,106,.16);border-color:rgba(216,179,106,.55);color:#fff5dc}'
    '.sp-adv-chev{transition:transform .18s ease}'
    '.sp-adv-btn.on .sp-adv-chev,.sp-adv-chev.is-open{transform:rotate(180deg)}'
    '.sp-adv-meta{font-size:11.5px;color:rgba(229,213,183,.58);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}'
    '.sp-adv-body{margin-top:10px;padding:6px 14px 12px;border-radius:10px;background:rgba(9,7,6,.45);border:1px solid rgba(216,179,106,.16);animation:sp-fade-in .18s ease}'
    '.sp-adv-body>.row{padding:11px 0}'
    '.sp-adv-body>.row:last-child{border-bottom:none}'
    '.sp-mini-select,.sp-mini-input{height:30px;padding:0 9px;border-radius:7px;border:1px solid rgba(216,179,106,.32);background:rgba(22,18,15,.92);color:#f6efe2;font-size:12px;outline:none;transition:border-color .15s}'
    '.sp-mini-select:hover,.sp-mini-select:focus,.sp-mini-input:focus{border-color:rgba(216,179,106,.7)}'
    '.sp-kbd-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:8px;margin-top:12px;padding-top:12px;border-top:1px solid rgba(255,255,255,.06)}'
    '.sp-kbd-chip{display:flex;align-items:center;gap:8px;padding:6px 10px;border-radius:7px;background:rgba(255,255,255,.025);border:1px solid rgba(255,255,255,.06);font-size:11.5px;color:rgba(236,225,204,.8);white-space:nowrap;min-width:0;overflow:hidden}'
    '.sp-kbd-chip>span{overflow:hidden;text-overflow:ellipsis}'
    '.sp-kbd{display:inline-flex;align-items:center;justify-content:center;padding:2px 6px;border-radius:5px;border:1px solid rgba(216,179,106,.4);background:linear-gradient(180deg,rgba(42,33,24,.95),rgba(24,19,15,.95));color:#f3d89c;font:600 10.5px/1.2 "Segoe UI",system-ui,sans-serif;white-space:nowrap;box-shadow:0 1px 0 rgba(0,0,0,.55)}'
    '.sp-ws-bar{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;margin:12px 0 10px}'
    '.sp-src-tabs{display:flex;align-items:center;gap:7px;flex-wrap:wrap}'
    '.sp-src-tab{display:inline-flex;align-items:center;gap:7px;padding:6px 12px;border-radius:8px;border:1px solid rgba(255,255,255,.09);background:rgba(255,255,255,.035);color:rgba(235,226,208,.8);font-size:12px;font-weight:500;cursor:pointer;transition:all .16s}'
    '.sp-src-tab:hover{background:rgba(216,179,106,.12);border-color:rgba(216,179,106,.35);color:#fff6e2}'
    '.sp-src-tab.on{background:rgba(216,179,106,.18);color:#fff6e2;font-weight:600;box-shadow:0 0 14px rgba(216,179,106,.12)}'
    '.sp-src-dot{width:7px;height:7px;border-radius:50%;flex-shrink:0}'
    '.sp-src-count{font-size:11px;opacity:.62;font-variant-numeric:tabular-nums}'
    '.sp-ws-dot{display:inline-block;width:6px;height:6px;border-radius:50%;background:#68d398;box-shadow:0 0 6px rgba(104,211,152,.7)}'
    '.sp-ws-iconbtn{display:inline-flex;align-items:center;justify-content:center;width:30px;height:30px;border-radius:8px;border:1px solid rgba(216,179,106,.32);background:rgba(216,179,106,.08);color:#f3d89c;cursor:pointer;transition:all .16s;flex-shrink:0}'
    '.sp-ws-iconbtn:hover{background:rgba(216,179,106,.2);border-color:rgba(216,179,106,.65);color:#fff8e8}'
    '.spw-filter .dm-trigger{display:none!important}'
    '.spw-filter .gpanel-head{align-items:center;gap:12px}'
    '.spw-meta{flex-wrap:wrap;row-gap:4px}'
    '.sp-ws-update-btn{display:inline-flex;align-items:center;gap:6px;padding:6px 12px;border-radius:8px;border:1px solid rgba(255,255,255,.11);background:rgba(255,255,255,.04);color:rgba(235,226,208,.86);font-size:11.5px;font-weight:500;cursor:pointer;transition:all .16s}'
    '.sp-ws-update-btn:hover:not(:disabled){border-color:rgba(216,179,106,.5);color:#fff5dc;background:rgba(216,179,106,.14)}'
    '.sp-ws-update-btn.has-updates{background:linear-gradient(180deg,rgba(216,179,106,.3),rgba(176,134,64,.2));border-color:rgba(216,179,106,.7);color:#fff1cc;font-weight:600}'
    '.sp-ws-hintbar{display:flex;align-items:center;gap:8px;margin:0 0 10px;padding:7px 12px;border-radius:8px;background:rgba(240,157,81,.09);border:1px solid rgba(240,157,81,.26);font-size:12px;color:#f5cfa0}'
    '.sp-ws-hintbar>span{flex:1}'
    '.sp-ws-drawer{margin:0 0 12px;padding:12px;border-radius:10px;background:rgba(12,9,8,.68);border:1px solid rgba(216,179,106,.22);animation:sp-fade-in .18s ease}'
    '.sp-ws-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(175px,1fr));gap:8px}'
    '.sp-ws-toggle{display:flex;align-items:center;gap:8px;padding:8px 11px;border-radius:8px;border:1px solid rgba(255,255,255,.09);background:rgba(255,255,255,.03);color:rgba(235,226,208,.76);font-size:12px;cursor:pointer;transition:all .16s;text-align:left}'
    '.sp-ws-toggle>span{flex:1}'
    '.sp-ws-toggle>b{font-size:11px;font-weight:600;padding:1px 7px;border-radius:999px;background:rgba(255,255,255,.07);color:rgba(235,226,208,.65)}'
    '.sp-ws-toggle:hover{border-color:rgba(216,179,106,.38);color:#fff5dc}'
    '.sp-ws-toggle.on{border-color:rgba(104,211,152,.45);background:rgba(74,173,120,.12);color:#ecfff3}'
    '.sp-ws-toggle.on>b{background:rgba(104,211,152,.22);color:#aef0c9}'
    '.sp-ws-keyrow{display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-top:10px;padding-top:10px;border-top:1px solid rgba(255,255,255,.07)}\n'
    '.sidebar.nav:not(.is-collapsed) .nav-item{padding-right:12px;gap:10px}\n'
    '.silver-view .row-hint{max-width:600px;color:rgba(224,212,191,.62)}\n'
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
        )
        if b'frame-src' not in data:
            data = data.replace(
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183",
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183; frame-src 'self' https://silverpalacetools.com https://silverpalacewikivietnam.com",
            )
    if n.endswith('.css') and n.startswith('out/renderer'):
        marker = b'\nhtml[lang="vi-VN"] body{'
        if marker in data:
            data = data[:data.index(marker)]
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
