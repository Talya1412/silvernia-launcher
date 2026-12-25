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
    '\nhtml[lang="vi-VN"] body,html[lang="en-US"] body{font-family:"Segoe UI",Arial,sans-serif}'
    'html[lang="zh-CN"] body{font-family:"Microsoft YaHei UI","PingFang SC","Segoe UI",sans-serif}'
    'html[lang="vi-VN"] :is(button,input,select,textarea),html[lang="en-US"] :is(button,input,select,textarea),html[lang="zh-CN"] :is(button,input,select,textarea){font-family:inherit}'
    'html[lang="vi-VN"] .h-sw-name,html[lang="en-US"] .h-sw-name{letter-spacing:0;font-size:12px}\n'
    '.sp-lang-dd{position:relative;z-index:40;display:inline-flex;align-items:center;align-self:center;margin-right:6px;-webkit-app-region:no-drag}\n'
    '.titlebar-actions{align-items:center!important}\n'
    '.sp-star-btn{display:inline-flex;align-items:center;justify-content:center;align-self:center;flex:none;box-sizing:border-box;width:28px;height:28px;margin:0 6px 0 0;padding:0;line-height:0;border-radius:999px;border:1px solid rgba(255,240,210,.22);background:linear-gradient(160deg,rgba(255,244,220,.12),rgba(20,14,11,.36));backdrop-filter:blur(18px);-webkit-backdrop-filter:blur(18px);color:rgba(246,232,196,.82);cursor:pointer;box-shadow:inset 0 1px 0 rgba(255,250,234,.28);transition:transform .18s cubic-bezier(.22,1,.36,1),color .18s ease,border-color .18s ease,box-shadow .2s ease;-webkit-app-region:no-drag}\n'
    '.sp-star-btn svg{display:block;flex:none}\n'
    '.sp-star-btn:hover{color:#ffe28a;border-color:rgba(248,214,136,.62);box-shadow:inset 0 1px 0 rgba(255,252,240,.46),0 0 14px rgba(248,208,108,.32);transform:scale(1.08)}\n'
    '.sp-star-btn.is-starred{color:#ffd86b;border-color:rgba(255,216,107,.68);background:linear-gradient(145deg,rgba(255,216,107,.28),rgba(204,148,48,.16));box-shadow:inset 0 1px 0 rgba(255,250,224,.56),0 0 16px rgba(255,212,96,.36)}\n'
    '@keyframes sp-star-pop{0%{transform:scale(1)}40%{transform:scale(1.38) rotate(-14deg)}72%{transform:scale(.94) rotate(6deg)}100%{transform:scale(1) rotate(0)}}\n'
    '.sp-star-btn.is-burst svg{animation:sp-star-pop .62s cubic-bezier(.22,1,.36,1)}\n'
    '.sp-star-backdrop{position:fixed;inset:0;z-index:10050;display:grid;place-items:center;background:rgba(8,6,5,.58);backdrop-filter:blur(10px);-webkit-backdrop-filter:blur(10px);animation:sp-fade-in .2s ease;-webkit-app-region:no-drag}\n'
    '.sp-star-modal{width:min(380px,90vw);padding:26px 24px 22px;border-radius:20px;border:1px solid rgba(255,232,172,.38);background:linear-gradient(155deg,rgba(38,26,19,.96),rgba(16,11,9,.98));box-shadow:inset 0 1px 0 rgba(255,250,232,.42),0 24px 64px rgba(0,0,0,.62),0 0 42px rgba(242,196,92,.14);text-align:center;color:#f6eedb;animation:sp-pop-in .26s cubic-bezier(.22,1,.36,1)}\n'
    '.sp-star-hero{width:62px;height:62px;margin:0 auto 14px;border-radius:50%;display:grid;place-items:center;color:#ffd86b;background:radial-gradient(circle at 35% 30%,rgba(255,228,136,.32),rgba(202,148,46,.12));border:1px solid rgba(255,220,124,.52);box-shadow:0 0 28px rgba(255,212,96,.28);animation:sp-star-pop .65s cubic-bezier(.22,1,.36,1)}\n'
    '.sp-star-modal h3{margin:0 0 8px;font-size:18px;font-weight:700;color:#fff4d4}\n'
    '.sp-star-modal p{margin:0 0 18px;font-size:13px;line-height:1.55;color:rgba(240,228,204,.84)}\n'
    '.sp-star-actions{display:flex;justify-content:center}\n'
    '.sp-star-ok{height:34px;padding:0 24px;border-radius:999px;border:1px solid rgba(255,232,176,.62);background:linear-gradient(135deg,rgba(248,212,126,.34),rgba(204,154,62,.24));color:#fff8e4;font:600 13px/1 "Segoe UI",sans-serif;cursor:pointer;box-shadow:inset 0 1px 0 rgba(255,252,240,.52);transition:transform .16s ease,filter .16s ease}\n'
    '.sp-star-ok:hover{transform:translateY(-1px);filter:brightness(1.1)}\n'
    '.sp-lang-btn{display:inline-flex;align-items:center;gap:5px;box-sizing:border-box;height:28px;padding:0 10px;border-radius:999px;border:1px solid rgba(255,240,210,.22);background:linear-gradient(160deg,rgba(255,244,220,.12),rgba(20,14,11,.36));backdrop-filter:blur(18px);-webkit-backdrop-filter:blur(18px);color:#f6eedb;font:600 11.5px/1 "Segoe UI","Microsoft YaHei UI",sans-serif;cursor:pointer;box-shadow:inset 0 1px 0 rgba(255,250,234,.32);transition:border-color .16s ease,background .16s ease,box-shadow .16s ease;-webkit-app-region:no-drag}\n'
    '.sp-lang-btn:hover,.sp-lang-btn.is-open{border-color:rgba(248,214,136,.58);background:linear-gradient(145deg,rgba(248,214,136,.24),rgba(26,18,14,.52));box-shadow:inset 0 1px 0 rgba(255,252,240,.46),0 4px 16px rgba(0,0,0,.28)}\n'
    '.sp-lang-chev{transition:transform .2s cubic-bezier(.22,1,.36,1);opacity:.82}\n'
    '.sp-lang-chev.is-open{transform:rotate(180deg)}\n'
    '.sp-lang-menu{position:absolute;top:calc(100% + 7px);right:0;min-width:162px;padding:5px;border-radius:14px;border:1px solid rgba(255,240,210,.26);background:linear-gradient(160deg,rgba(28,20,16,.96),rgba(14,10,8,.98));backdrop-filter:blur(32px) saturate(1.8);-webkit-backdrop-filter:blur(32px) saturate(1.8);box-shadow:inset 0 1px 0 rgba(255,250,234,.36),0 18px 44px rgba(0,0,0,.60);display:flex;flex-direction:column;gap:2px;z-index:9999;-webkit-app-region:no-drag}\n'
    '.sp-lang-opt{display:flex;align-items:center;gap:8px;width:100%;padding:7px 10px;border:0;border-radius:9px;background:transparent;color:rgba(244,234,214,.88);font:500 12px/1.2 "Segoe UI","Microsoft YaHei UI",sans-serif;cursor:pointer;text-align:left;transition:background .14s ease,color .14s ease}\n'
    '.sp-lang-opt:hover{background:rgba(255,242,216,.11);color:#fff8e6}\n'
    '.sp-lang-opt.on{background:linear-gradient(135deg,rgba(248,214,136,.28),rgba(214,168,86,.14));color:#fff8e6;font-weight:600;box-shadow:inset 0 1px 0 rgba(255,252,240,.38)}\n'
    '.sp-lang-code{font-size:10.5px;font-weight:700;padding:2px 6px;border-radius:999px;background:rgba(255,244,220,.10);color:#f3d48c;min-width:30px;text-align:center}\n'
    '.sp-lang-name{flex:1}\n'
    '.sp-upd-err{margin:8px 0;padding:8px 12px;border-radius:10px;font-size:12px;color:#ffb4b4;background:rgba(210,72,72,.16);border:1px solid rgba(235,96,96,.36)}\n'
    '.sp-upd-prog{display:flex;align-items:center;gap:10px;margin:10px 0;font-size:12px;color:#f4dfaa}\n'
    '.sp-upd-bar{flex:1;height:6px;border-radius:999px;background:rgba(255,244,220,.12);overflow:hidden}\n'
    '.sp-upd-bar i{display:block;height:100%;background:linear-gradient(90deg,#d8a84e,#ffe5a3);border-radius:999px;transition:width .18s ease}\n'
    '.sp-upd-sha{margin-top:6px;font-size:11.5px;color:#98e8ba;font-family:Consolas,monospace}\n'
    '.sp-md-wrap{margin:10px 0 4px;border-radius:12px;border:1px solid rgba(255,240,210,.16);background:linear-gradient(160deg,rgba(255,244,220,.05),rgba(14,10,8,.42));overflow:hidden}\n'
    '.sp-md-head{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:7px 12px;border-bottom:1px solid rgba(255,240,210,.10);background:rgba(255,244,220,.04)}\n'
    '.sp-md-meta{font-size:11px;font-weight:600;color:rgba(244,222,170,.88);letter-spacing:.02em}\n'
    '.sp-md-tog{padding:2px 9px;border-radius:999px;border:1px solid rgba(248,214,136,.32);background:rgba(248,214,136,.09);color:#f6e2b3;font-size:11px;cursor:pointer;transition:background .15s ease,border-color .15s ease}\n'
    '.sp-md-tog:hover{background:rgba(248,214,136,.20);border-color:rgba(248,214,136,.58)}\n'
    '.sp-md-body{max-height:260px;overflow-y:auto;padding:10px 14px 12px;font-size:12.5px;line-height:1.55;color:rgba(242,232,214,.9)}\n'
    '.sp-md-h{margin:0 0 8px;font-size:13.5px;font-weight:700;color:#f5d58e}\n'
    '.sp-md-p{margin:0 0 7px}.sp-md-p:last-child{margin-bottom:0}\n'
    '.sp-md-ul{margin:0 0 8px;padding-left:18px;display:flex;flex-direction:column;gap:5px}\n'
    '.sp-md-ul li::marker{color:#e2b561}\n'
    '.sp-md-code{padding:1px 5px;border-radius:5px;background:rgba(255,244,220,.10);border:1px solid rgba(255,240,210,.16);color:#ffe8b8;font:500 11.5px/1.3 Consolas,"Cascadia Code",monospace}\n'
    '.case-traits{font-size:9.8px!important;min-width:0!important;overflow:hidden!important;text-overflow:ellipsis!important}\n'
    '.sp-sec-strip{display:flex;flex-wrap:wrap;gap:6px;padding-bottom:10px;margin-bottom:8px;border-bottom:1px solid rgba(255,240,210,.08)}\n'
    '.sp-ar-row{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:8px 11px;border-radius:10px;margin-bottom:6px;border:1px solid rgba(255,240,210,.09);background:rgba(16,12,9,.36)}\n'
    '.sp-ar-row:last-child{margin-bottom:0}\n'
    '.sp-ar-row.is-warn{border-color:rgba(240,178,82,.34);background:rgba(240,178,82,.08)}\n'
    '.sp-ar-row.is-error{border-color:rgba(232,96,96,.40);background:rgba(232,96,96,.09)}\n'
    '.sp-ar-row.is-fixed{border-color:rgba(104,211,152,.36);background:rgba(74,173,120,.10)}\n'
    '.sp-ar-main{display:flex;flex-direction:column;gap:2px;min-width:0}\n'
    '.sp-ar-main strong{font-size:12.5px;color:#f6eedb}\n'
    '.sp-ar-main span{font-size:11.5px;color:rgba(232,218,194,.72)}\n'
    '.sp-ar-toolbar{display:flex;flex-wrap:wrap;align-items:center;gap:6px;margin-bottom:10px}\n'
    '.sp-ar-actions{display:flex;align-items:center;gap:7px;flex-shrink:0}\n'
    '.sp-ar-empty{padding:10px 6px;font-size:12px;color:rgba(232,218,194,.6)}\n'
    '.sp-ar-log{margin-top:10px;padding:8px 10px;border-radius:10px;background:rgba(10,7,6,.56);border:1px solid rgba(255,240,210,.12);max-height:180px;overflow-y:auto;display:flex;flex-direction:column;gap:5px}\n'
    '.sp-ar-log-row{display:flex;gap:8px;align-items:flex-start;font-size:11.5px;color:rgba(236,226,208,.82)}\n'
    '.sp-ar-log-row code{flex-shrink:0;color:#f2d28a;font:500 10.5px/1.4 Consolas,monospace}\n'
    '.sp-ab-cmds{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-top:10px}\n'
    '.sp-ab-code{cursor:pointer}.sp-ab-code:hover{border-color:rgba(248,214,136,.55)}.sp-ab-code:focus-visible{outline:2px solid #ffe2a0;outline-offset:2px}\n'
    '.sp-copy-path{min-width:0;margin:0;padding:0;border:0;border-radius:4px;background:none;font:inherit;text-align:left;cursor:pointer}'
    '.h-path.sp-copy-path{display:flex;align-items:center;gap:6px;width:100%;font-size:13.5px;color:#fff}.h-path.sp-copy-path>span{flex:0 1 auto;min-width:0}'
    '.h-launcher button.sp-copy-path{display:inline-flex;align-items:center;gap:5px;flex:0 1 auto;font-size:12px}'
    '.sp-launcher-path.sp-copy-path>span{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}'
    '.sp-copy-path:hover{color:#ffe9ba}.sp-copy-path:focus-visible{outline:2px solid #ffe2a0;outline-offset:2px}'
    '.sp-copy-ico{flex:none;opacity:0;transition:opacity .15s ease}.sp-copy-path:hover .sp-copy-ico,.sp-copy-path:focus-visible .sp-copy-ico,.sp-copy-ico.is-done{opacity:.92}\n'
    '.home-left .wsx-shelf-all{text-shadow:0 1px 8px rgba(0,0,0,.95)!important;color:rgba(255,246,226,.92)!important}\n'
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
    # --- Fix Image 3: Presets filter tab bar overflow into detail panel ---
    '.pr-split{grid-template-columns:clamp(288px,29vw,372px) minmax(0,1fr)!important}\n'
    '.pr-lib{min-width:0!important;overflow:hidden!important}\n'
    '.pr-lib-top{min-width:0!important;overflow:hidden!important}\n'
    '.pr-tab-seg{display:flex!important;flex-wrap:wrap!important;gap:4px!important;width:100%!important;min-width:0!important;box-sizing:border-box!important;height:auto!important;padding:4px!important}\n'
    '.pr-tab-seg button{flex:1 1 calc(50% - 4px)!important;min-width:0!important;height:26px!important;padding:0 8px!important;font-size:11.5px!important;white-space:nowrap!important;overflow:hidden!important;text-overflow:ellipsis!important}\n'
    # --- Release Notes Tiếng Việt tab & badge ---
    '.sp-rn-badge{display:inline-flex;align-items:center;margin-left:10px;padding:2px 9px;border-radius:999px;font-size:11px;font-weight:600;color:#ffe7b3;background:linear-gradient(90deg,rgba(216,179,106,.18),rgba(255,228,163,.32),rgba(216,179,106,.18));background-size:200% 100%;border:1px solid rgba(216,179,106,.45);animation:sp-shimmer 1.6s linear infinite}\n'
    '.sp-notes-swap{animation:sp-fade-in .28s cubic-bezier(.22,1,.36,1)}\n'
    # --- Hotkey Safety Guide ---
    '.sp-hk-row{display:flex;align-items:flex-start;gap:12px;padding:11px 12px;border-radius:9px;margin-bottom:8px;border:1px solid rgba(255,255,255,.07);background:rgba(14,11,9,.46);transition:transform .22s cubic-bezier(.22,1,.36,1),border-color .22s ease,background .22s ease}\n'
    '.sp-hk-row:last-child{margin-bottom:0}\n'
    '.sp-hk-row:hover{transform:translateX(3px)}\n'
    '.sp-hk-row.is-bad{border-color:rgba(232,96,96,.28);background:linear-gradient(90deg,rgba(232,96,96,.09),rgba(14,11,9,.36))}\n'
    '.sp-hk-row.is-bad:hover{border-color:rgba(232,96,96,.52)}\n'
    '.sp-hk-row.is-bad .sp-hk-ico{color:#f58a8a}\n'
    '.sp-hk-row.is-warn{border-color:rgba(240,174,81,.28);background:linear-gradient(90deg,rgba(240,174,81,.09),rgba(14,11,9,.36))}\n'
    '.sp-hk-row.is-warn:hover{border-color:rgba(240,174,81,.52)}\n'
    '.sp-hk-row.is-warn .sp-hk-ico{color:#f6c177}\n'
    '.sp-hk-row.is-ok{border-color:rgba(104,211,152,.26);background:linear-gradient(90deg,rgba(104,211,152,.08),rgba(14,11,9,.36))}\n'
    '.sp-hk-row.is-ok:hover{border-color:rgba(104,211,152,.48)}\n'
    '.sp-hk-row.is-ok .sp-hk-ico{color:#7ee2ac}\n'
    '.sp-hk-ico{flex:none;margin-top:2px;display:flex;align-items:center}\n'
    '.sp-hk-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:6px}\n'
    '.sp-hk-title{font-size:12.5px;font-weight:600;color:#f5ecd9}\n'
    '.sp-hk-keys{display:flex;flex-wrap:wrap;gap:5px}\n'
    '.sp-hk-note{font-size:11.5px;line-height:1.45;color:rgba(230,218,196,.68)}\n'
    # --- AAA Obsidian-Gold Animations, Motion & VFX (GPU-composited) ---
    '@keyframes sp-page-enter{0%{opacity:0;transform:translate3d(0,12px,0) scale(.992)}100%{opacity:1;transform:translate3d(0,0,0) scale(1)}}\n'
    '@keyframes sp-panel-rise{0%{opacity:0;transform:translate3d(0,14px,0)}100%{opacity:1;transform:translate3d(0,0,0)}}\n'
    '@keyframes sp-shimmer{0%{background-position:200% 0}100%{background-position:-200% 0}}\n'
    '@keyframes sp-aurora-drift{0%,100%{opacity:.52;transform:translate3d(-1.5%,-1%,0) scale(1)}50%{opacity:.82;transform:translate3d(1.5%,1.2%,0) scale(1.04)}}\n'
    '@keyframes sp-cta-glow{0%,100%{box-shadow:0 6px 22px rgba(214,175,98,.26),0 0 0 0 rgba(214,175,98,.28)}50%{box-shadow:0 10px 30px rgba(235,198,120,.46),0 0 0 6px rgba(214,175,98,0)}}\n'
    '@keyframes sp-cta-sheen{0%{transform:translateX(-140%) skewX(-22deg)}32%,100%{transform:translateX(260%) skewX(-22deg)}}\n'
    '@keyframes sp-pop-in{0%{opacity:0;transform:translate3d(0,8px,0) scale(.96)}100%{opacity:1;transform:translate3d(0,0,0) scale(1)}}\n'
    '@keyframes sp-toast-in{0%{opacity:0;transform:translate3d(20px,0,0) scale(.96)}100%{opacity:1;transform:translate3d(0,0,0) scale(1)}}\n'
    '@keyframes sp-bar-glow{0%,100%{box-shadow:0 0 8px rgba(216,179,106,.55)}50%{box-shadow:0 0 18px rgba(243,213,144,.9)}}\n'
    # Ambient drifting obsidian-gold bokeh / starlight layer (zero CPU JS, click-through)
    '.content-stage::before{content:"";position:absolute;inset:0;pointer-events:none;z-index:0;background:'
    'radial-gradient(620px 340px at 14% 8%,rgba(226,184,102,.10),transparent 65%),'
    'radial-gradient(520px 300px at 88% 82%,rgba(196,136,78,.09),transparent 65%),'
    'radial-gradient(2px 2px at 18% 26%,rgba(255,232,179,.45),transparent 100%),'
    'radial-gradient(1.5px 1.5px at 72% 18%,rgba(255,232,179,.38),transparent 100%),'
    'radial-gradient(2px 2px at 56% 64%,rgba(232,196,120,.32),transparent 100%),'
    'radial-gradient(1.5px 1.5px at 84% 48%,rgba(255,236,196,.35),transparent 100%),'
    'radial-gradient(1.5px 1.5px at 31% 78%,rgba(232,196,120,.30),transparent 100%);'
    'animation:sp-aurora-drift 18s ease-in-out infinite;will-change:transform,opacity}\n'
    '.content-stage>.content{position:relative;z-index:1}\n'
    # Smooth page & panel entrances + hover specular rim
    '.page,.notes,.pr-split,.sp-web-pane{animation:sp-page-enter .34s cubic-bezier(.22,1,.36,1) both}\n'
    '.gpanel{animation:sp-panel-rise .42s cubic-bezier(.22,1,.36,1) both;transition:border-color .24s ease,box-shadow .28s ease,transform .24s cubic-bezier(.22,1,.36,1)}\n'
    '.gpanel:nth-child(2){animation-delay:.04s}.gpanel:nth-child(3){animation-delay:.08s}.gpanel:nth-child(4){animation-delay:.12s}.gpanel:nth-child(5){animation-delay:.16s}\n'
    '.gpanel::after{content:"";position:absolute;left:14px;right:14px;top:0;height:1px;pointer-events:none;background:linear-gradient(90deg,transparent,rgba(245,214,148,.42),transparent);opacity:0;transition:opacity .26s ease}\n'
    '.gpanel:hover{border-color:rgba(216,179,106,.34);box-shadow:0 12px 32px rgba(0,0,0,.28),0 0 24px rgba(216,179,106,.05)}\n'
    '.gpanel:hover::after{opacity:1}\n'
    # Alive Play CTA with periodic gold shimmer sweep & breathing aura
    '.play-button{overflow:hidden;transition:transform .2s cubic-bezier(.22,1,.36,1),filter .2s ease,box-shadow .25s ease!important;animation:sp-cta-glow 3.2s ease-in-out infinite}\n'
    '.play-button::after{content:"";position:absolute;top:0;bottom:0;left:0;width:36%;pointer-events:none;background:linear-gradient(90deg,transparent,rgba(255,250,232,.55),transparent);animation:sp-cta-sheen 4.6s cubic-bezier(.4,0,.2,1) infinite}\n'
    '.play-button:hover:not(:disabled){transform:translateY(-2px) scale(1.012);filter:brightness(1.08)}\n'
    '.play-button:active:not(:disabled){transform:translateY(0) scale(.975)}\n'
    # Tactile diamond buttons (preserve existing ::before/::after frame!)
    '.pbtn{transition:transform .18s cubic-bezier(.22,1,.36,1),filter .2s ease,box-shadow .24s ease!important}\n'
    '.pbtn:hover:not(:disabled){transform:translateY(-1.5px);filter:brightness(1.08)}\n'
    '.pbtn:active:not(:disabled){transform:translateY(0) scale(.965)}\n'
    '.pbtn.gold:hover:not(:disabled){box-shadow:0 6px 20px rgba(216,179,106,.3)}\n'
    '.sp-web-pill,.sp-src-tab,.sp-ws-toggle,.sp-ws-update-btn,.sp-adv-btn,.notes-lang button,.seg button,.keycap{transition:transform .18s cubic-bezier(.22,1,.36,1),border-color .2s ease,background .2s ease,color .2s ease,box-shadow .22s ease!important}\n'
    '.sp-web-pill:hover,.sp-src-tab:hover,.sp-ws-toggle:hover,.notes-lang button:hover,.seg button:hover,.keycap:hover{transform:translateY(-1px)}\n'
    '.sp-web-pill:active,.sp-src-tab:active,.sp-ws-toggle:active,.notes-lang button:active,.seg button:active,.keycap:active{transform:scale(.96)}\n'
    '.keycap.capturing{animation:sp-cta-glow 1.3s ease-in-out infinite;border-color:rgba(243,210,132,.85)!important}\n'
    # Elastic diamond toggles (override rigid transition:none!)
    '.tog{transition:background .25s ease,border-color .25s ease,box-shadow .28s ease!important}\n'
    '.tog::after{transition:transform .32s cubic-bezier(.34,1.56,.64,1),left .28s cubic-bezier(.34,1.56,.64,1),background .22s ease,box-shadow .25s ease!important}\n'
    '.tog.on{box-shadow:0 0 14px rgba(232,140,180,.34)!important}\n'
    '.tog.on::after{transition:transform .32s cubic-bezier(.34,1.56,.64,1),left .28s cubic-bezier(.34,1.56,.64,1),background .22s ease,box-shadow .25s ease!important;transform:rotate(225deg) scale(1.06)!important}\n'
    '.tog:hover:not(:disabled){transform:scale(1.04)}\n'
    # Sidebar nav micro-motion & glowing active indicator
    '.nav-item{transition:transform .2s cubic-bezier(.22,1,.36,1),background .22s ease,color .2s ease,box-shadow .24s ease!important}\n'
    '.nav-item:hover:not(.active){transform:translateX(3px)}\n'
    '.nav-item svg{transition:transform .24s cubic-bezier(.22,1,.36,1)}\n'
    '.nav-item:hover svg,.nav-item.active svg{transform:scale(1.1)}\n'
    '.nav-item.active::before{animation:sp-bar-glow 2.8s ease-in-out infinite}\n'
    '.brand svg,.brand img{transition:transform .48s cubic-bezier(.22,1,.36,1),filter .3s ease}\n'
    '.brand:hover svg,.brand:hover img{transform:rotate(45deg) scale(1.06);filter:drop-shadow(0 0 10px rgba(226,184,102,.65))}\n'
    # Mod & preset cards hover depth
    '.sw-card{transition:transform .24s cubic-bezier(.22,1,.36,1),border-color .22s ease,box-shadow .26s ease!important}\n'
    '.sw-card:hover{transform:translateY(-3px);box-shadow:0 14px 28px rgba(0,0,0,.38),0 0 18px rgba(216,179,106,.12)!important}\n'
    '.sw-card-cover img{transition:transform .42s cubic-bezier(.22,1,.36,1)}\n'
    '.sw-card:hover .sw-card-cover img{transform:scale(1.05)}\n'
    '.pr-row{transition:transform .18s cubic-bezier(.22,1,.36,1),background .18s ease,border-color .18s ease!important}\n'
    '.pr-row:hover{transform:translateX(2px)}\n'
    # Pop-in modals & toasts
    '.fx-cover-modal,.wd-view{animation:sp-pop-in .26s cubic-bezier(.22,1,.36,1) both}\n'
    '.wsx-toast-dock>*{animation:sp-toast-in .28s cubic-bezier(.22,1,.36,1) both}\n'
    # Respect accessibility motion preference
    '@media(prefers-reduced-motion:reduce){.content-stage::before,.page,.notes,.pr-split,.sp-web-pane,.gpanel,.play-button,.play-button::after,.nav-item.active::before,.keycap.capturing,.sp-rn-badge,.sp-notes-swap,.fx-cover-modal,.wd-view,.wsx-toast-dock>*{animation:none!important}.gpanel,.pbtn,.play-button,.tog,.tog::after,.nav-item,.sw-card,.pr-row,.sp-hk-row{transition:none!important}}\n'
    # --- v2 Live VFX Engine Styles (shimmering borders, stagger, title sheen — no cursor glow/spotlight) ---
    # Stronger blurred silky page transitions & staggered rows inside panels
    # Fix backdrop-filter root bug: keep page transitions opacity/transform-clean (no filter:blur) so nested Liquid Glass always blurs wallpaper!
    '@keyframes sp-page-silk{0%{opacity:0;transform:translate3d(0,12px,0)}100%{opacity:1;transform:none}}\n'
    '@keyframes sp-row-in{0%{opacity:0;transform:translate3d(-6px,0,0)}100%{opacity:1;transform:none}}\n'
    '@keyframes sp-text-shimmer{0%{background-position:0% 50%}100%{background-position:200% 50%}}\n'
    '@keyframes sp-nav-sweep{0%{transform:translateX(-110%);opacity:0}35%{opacity:.55}100%{transform:translateX(120%);opacity:0}}\n'
    '@keyframes sp-dot-pulse{0%,100%{box-shadow:0 0 0 0 rgba(104,211,152,.65)}60%{box-shadow:0 0 0 7px rgba(104,211,152,0)}}\n'
    '.page,.notes,.pr-split,.sp-web-pane{animation:sp-page-silk .44s cubic-bezier(.16,1,.3,1) both!important}\n'
    '.gpanel>.gpanel-body>.grow,.gpanel>.gpanel-body>.row,.gpanel>.gpanel-body>.sp-hk-row{animation:sp-row-in .36s cubic-bezier(.22,1,.36,1) both}\n'
    '.gpanel>.gpanel-body>:nth-child(2){animation-delay:.04s}.gpanel>.gpanel-body>:nth-child(3){animation-delay:.08s}.gpanel>.gpanel-body>:nth-child(4){animation-delay:.12s}.gpanel>.gpanel-body>:nth-child(5){animation-delay:.16s}.gpanel>.gpanel-body>:nth-child(6){animation-delay:.2s}.gpanel>.gpanel-body>:nth-child(7){animation-delay:.24s}\n'
    '.gpanel,.notes,.pr-detail,.sw-card,.sp-hk-row{position:relative}\n'
    '.gpanel>*,.notes>*,.pr-detail>*,.sw-card>*{position:relative;z-index:1}\n'
    # Metallic animated gold gradient on brand title & section headings
    '.brand-title{background:linear-gradient(95deg,#f6eedb 0%,#f0c975 32%,#fff6df 50%,#d9a954 68%,#f6eedb 100%);background-size:220% auto;-webkit-background-clip:text;background-clip:text;-webkit-text-fill-color:transparent;animation:sp-text-shimmer 7s linear infinite}\n'
    # Active sidebar light sweep aura
    '.nav-item.active{overflow:hidden}\n'
    '.nav-item.active::after{content:"";position:absolute;inset:0;pointer-events:none;background:linear-gradient(90deg,transparent,rgba(255,226,156,.22),transparent);animation:sp-nav-sweep 3.8s ease-in-out infinite}\n'
    # Richer Play button liquid-gold glow & faster diagonal shimmer
    '.play-button::after{width:46%!important;animation:sp-cta-sheen 3.1s cubic-bezier(.35,0,.2,1) infinite!important}\n'
    '.play-button:hover:not(:disabled){box-shadow:0 10px 36px rgba(244,200,108,.55),0 0 0 1px rgba(255,240,198,.75)!important}\n'
    # Live pulsing dot on status pills
    '.sp-ws-dot{animation:sp-dot-pulse 2.2s ease-out infinite}\n'
    # Turn off all VFX cleanly when user clicks ✧ VFX
    'html.sp-vfx-off .content-stage::before,html.sp-vfx-off .play-button,html.sp-vfx-off .play-button::after,html.sp-vfx-off .nav-item.active::before,html.sp-vfx-off .nav-item.active::after,html.sp-vfx-off .brand-title,html.sp-vfx-off .page,html.sp-vfx-off .gpanel,html.sp-vfx-off .gpanel>.gpanel-body>*,html.sp-vfx-off .sp-ws-dot{animation:none!important}\n'
    'html.sp-vfx-off .brand-title{-webkit-text-fill-color:#f4ecd8!important}\n'
    '@media(prefers-reduced-motion:reduce){#sp-vfx-canvas{display:none!important}.brand-title,.nav-item.active::after,.nav-item.on::after,.nav-item.on::before,.sp-ws-dot,.gpanel>.gpanel-body>*{animation:none!important}}\n'
    # === APPLE-STYLE OBSIDIAN-GOLD LIQUID GLASS THEME ===
    '.silver-view{--chrome:rgba(20,14,11,.24)!important;--surface:rgba(26,18,14,.32)!important;--surface-2:rgba(255,242,216,.07)!important;--surface-hi:rgba(255,236,198,.14)!important;--line:rgba(255,240,210,.16)!important;--line-2:rgba(255,234,194,.26)!important}\n'
    # Floating Liquid Glass Sidebar (lets hero wallpaper & light refract cleanly behind it)
    '.sidebar.nav{margin:10px 0 10px 10px!important;border-radius:18px!important;padding:16px 10px 14px 14px!important;background:linear-gradient(155deg,rgba(255,242,216,.13) 0%,rgba(28,19,14,.28) 38%,rgba(14,10,8,.38) 100%)!important;border:1px solid rgba(255,240,210,.22)!important;backdrop-filter:blur(32px) saturate(1.85) brightness(1.08)!important;-webkit-backdrop-filter:blur(32px) saturate(1.85) brightness(1.08)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.42),inset 1px 0 0 rgba(255,244,218,.22),inset 0 -1px 0 rgba(255,212,140,.14),0 18px 46px rgba(0,0,0,.38)!important;text-shadow:0 1px 6px rgba(0,0,0,.65)}\n'
    '.sidebar.nav.is-collapsed{padding-left:8px!important;padding-right:8px!important}\n'
    # Liquid Glass active pill & hovered nav items
    '.sidebar.nav .nav-item{border-radius:12px!important;margin-bottom:3px;overflow:hidden!important}\n'
    '.sidebar.nav:not(.is-collapsed) .nav-item.on,.sidebar.nav:not(.is-collapsed) .nav-item.active{padding-left:15px!important}\n'
    '.sidebar.nav .nav-item:hover:not(.on):not(.active){background:rgba(255,242,216,.09)!important;box-shadow:inset 0 1px 0 rgba(255,248,230,.2)}\n'
    '.sidebar.nav .nav-item.on,.sidebar.nav .nav-item.active{border-radius:12px!important;background:linear-gradient(135deg,rgba(248,214,136,.28) 0%,rgba(214,168,86,.13) 55%,rgba(255,242,216,.07) 100%)!important;border:1px solid rgba(255,232,178,.40)!important;backdrop-filter:blur(18px) saturate(1.65)!important;-webkit-backdrop-filter:blur(18px) saturate(1.65)!important;box-shadow:inset 0 1px 0 rgba(255,252,240,.52),inset 0 -1px 0 rgba(214,168,86,.22),0 6px 20px rgba(0,0,0,.26),0 0 18px rgba(232,188,104,.16)!important}\n'
    '.sidebar.nav .nav-item.on::before,.sidebar.nav .nav-item.active::before{content:""!important;position:absolute!important;left:5px!important;top:9px!important;bottom:9px!important;width:3px!important;height:auto!important;border-radius:99px!important;transform:none!important;background:linear-gradient(180deg,#fff3d2,#e2b561)!important;box-shadow:0 0 10px rgba(255,226,156,.9)!important;opacity:1!important}\n'
    '.sidebar.nav .nav-item.on::after,.sidebar.nav .nav-item.active::after{content:""!important;position:absolute!important;inset:0!important;width:auto!important;border:0!important;pointer-events:none!important;background:linear-gradient(90deg,transparent,rgba(255,226,156,.22),transparent)!important;animation:sp-nav-sweep 3.8s ease-in-out infinite!important}\n'
    '.sidebar.nav.is-collapsed .nav-item.on::before,.sidebar.nav.is-collapsed .nav-item.active::before{display:none!important}\n'
    '.sidebar.nav .nav-item.on svg,.sidebar.nav .nav-item.active svg{color:#f5d592!important;transform:scale(1.08)}\n'
    '.sidebar.nav .nav-item.on{animation:none!important}\n'
    # Liquid Glass Topbar & Statusbar
    '.titlebar{background:linear-gradient(180deg,rgba(255,244,220,.09) 0%,rgba(20,14,11,.26) 100%)!important;border-bottom:1px solid rgba(255,240,210,.18)!important;backdrop-filter:blur(28px) saturate(1.8) brightness(1.08)!important;-webkit-backdrop-filter:blur(28px) saturate(1.8) brightness(1.08)!important;box-shadow:inset 0 -1px 0 rgba(255,248,232,.14),0 6px 24px rgba(0,0,0,.22)!important}\n'
    '.footer,.footer.status-bar{background:linear-gradient(180deg,rgba(22,15,11,.24) 0%,rgba(12,8,7,.36) 100%)!important;border-top:1px solid rgba(255,240,210,.18)!important;backdrop-filter:blur(28px) saturate(1.8) brightness(1.06)!important;-webkit-backdrop-filter:blur(28px) saturate(1.8) brightness(1.06)!important;box-shadow:inset 0 1px 0 rgba(255,248,232,.26)!important}\n'
    # Liquid Glass Panels, Presets, Release Notes, Hotkey Rows & Drawers
    '.gpanel,.pr-split,.notes,.sp-adv-body,.sp-ws-drawer{border-radius:16px!important;background:linear-gradient(155deg,rgba(255,244,220,.10) 0%,rgba(26,18,14,.30) 45%,rgba(16,11,9,.40) 100%)!important;border:1px solid rgba(255,240,210,.20)!important;backdrop-filter:blur(28px) saturate(1.85) brightness(1.08)!important;-webkit-backdrop-filter:blur(28px) saturate(1.85) brightness(1.08)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.36),inset 1px 0 0 rgba(255,242,216,.16),inset 0 -1px 0 rgba(255,214,142,.10),0 18px 44px rgba(0,0,0,.32)!important}\n'
    '.gpanel:hover{border-color:rgba(255,232,182,.38)!important;box-shadow:inset 0 1px 0 rgba(255,252,240,.46),inset 1px 0 0 rgba(255,244,220,.22),0 22px 50px rgba(0,0,0,.38),0 0 26px rgba(232,188,104,.09)!important}\n'
    '.sp-hk-row{border-radius:12px!important;backdrop-filter:blur(18px) saturate(1.5)!important;box-shadow:inset 0 1px 0 rgba(255,248,230,.18)}\n'
    '.notes-head{background:linear-gradient(180deg,rgba(255,244,220,.09),rgba(255,244,220,.02))!important;border-bottom:1px solid rgba(255,240,210,.14)!important}\n'
    # Frosted Liquid Glass Pills, Segmented Controls, Keycaps & Web Bar
    '.seg,.notes-lang,.sp-web-bar{background:linear-gradient(160deg,rgba(255,244,220,.10),rgba(18,13,10,.30))!important;border:1px solid rgba(255,240,210,.22)!important;border-radius:12px!important;backdrop-filter:blur(22px) saturate(1.75)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.30),0 4px 16px rgba(0,0,0,.20)!important}\n'
    '.sp-web-bar{border-radius:0!important}\n'
    '.sp-web-pill,.sp-src-tab,.sp-ws-toggle,.keycap,.sp-mini-input,.sp-mini-select{background:linear-gradient(165deg,rgba(255,244,220,.10),rgba(20,14,11,.28))!important;border:1px solid rgba(255,240,210,.20)!important;backdrop-filter:blur(16px) saturate(1.6)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.28)}\n'
    '.sp-web-pill.on,.sp-src-tab.on,.notes-lang button.active,.seg button.active,.seg button[aria-selected="true"]{box-shadow:inset 0 1px 0 rgba(255,252,240,.55),0 4px 14px rgba(216,174,92,.25)!important}\n'
    # Liquid Glass Cards, Modals & Toasts (no per-card backdrop-filter inside large scrollable grids -> zero tab-open stall!)
    '.sw-card,.spw-card{border-radius:14px!important;background:linear-gradient(155deg,rgba(255,244,220,.085) 0%,rgba(24,17,13,.66) 46%,rgba(14,10,8,.78) 100%)!important;border:1px solid rgba(255,240,210,.18)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.28),0 10px 26px rgba(0,0,0,.28)!important;content-visibility:auto;contain-intrinsic-size:232px 320px}\n'
    '.spw-grid,.sw-grid{contain:layout style}\n'
    '.fx-cover-modal,.wd-view,.wsx-toast{border-radius:18px!important;border:1px solid rgba(255,240,210,.26)!important;backdrop-filter:blur(34px) saturate(1.9) brightness(1.08)!important;-webkit-backdrop-filter:blur(34px) saturate(1.9) brightness(1.08)!important;box-shadow:inset 0 1px 0 rgba(255,252,240,.46),inset 1px 0 0 rgba(255,244,220,.18),0 24px 64px rgba(0,0,0,.48)!important}\n'
    # Soft glossy liquid glass sheen on Home bottom bar / quick tweaks surface
    '.home-right{width:274px!important}\n'
    '.home-rail,.home-tweaks,.h-panel,.h-loc,.h-quick{background:linear-gradient(155deg,rgba(255,244,220,.08) 0%,rgba(20,14,11,.24) 48%,rgba(12,8,7,.34) 100%)!important;border:1px solid rgba(255,240,210,.17)!important;border-radius:16px!important;backdrop-filter:blur(24px) saturate(1.75) brightness(1.06)!important;-webkit-backdrop-filter:blur(24px) saturate(1.75) brightness(1.06)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.32),inset 1px 0 0 rgba(255,242,216,.12),0 14px 36px rgba(0,0,0,.28)!important}\n'
    '.h-loc{padding:10px 14px!important}\n'
    '.h-quick{padding:10px 13px!important}\n'
    # Liquid Glass capsule on Play CTA & subtle inner rim on toggle switches
    '.play-button{border-radius:12px!important;border:1px solid rgba(255,242,202,.68)!important;box-shadow:inset 0 1px 0 rgba(255,255,245,.72),inset 0 -2px 8px rgba(138,94,32,.28),0 10px 30px rgba(214,175,98,.32)!important}\n'
    '.tog{border:1px solid rgba(255,240,210,.26)!important;backdrop-filter:blur(12px)!important;box-shadow:inset 0 1px 0 rgba(255,250,234,.22),inset 0 2px 6px rgba(0,0,0,.28)!important}\n'
    # Remove opaque page fill so full-bleed hero wallpaper shines through floating glass panels
    '.silver-view .body{gap:0;position:relative}\n'
    # === FULL ZEN WALLPAPER MODE (hides sidebar, titlebar, footer, top-right credits cleanly) ===
    '.titlebar,.footer,.footer.status-bar,.sidebar.nav,.h-credits>*{transition:opacity .28s ease,transform .32s cubic-bezier(.22,1,.36,1)}\n'
    ':is(.app,body):has(.home-screen.is-zen) .titlebar{position:absolute!important;top:0!important;left:0!important;right:0!important;opacity:0!important;transform:translateY(-16px)!important;pointer-events:none!important;z-index:0!important}\n'
    ':is(.app,body):has(.home-screen.is-zen) .footer,:is(.app,body):has(.home-screen.is-zen) .footer.status-bar{position:absolute!important;bottom:0!important;left:0!important;right:0!important;opacity:0!important;transform:translateY(16px)!important;pointer-events:none!important;z-index:0!important}\n'
    ':is(.app,body):has(.home-screen.is-zen) .sidebar.nav{position:absolute!important;top:0!important;left:0!important;bottom:0!important;opacity:0!important;transform:translateX(-24px)!important;pointer-events:none!important;z-index:0!important}\n'
    ':is(.app,body):has(.home-screen.is-zen) .update-banner,:is(.app,body):has(.home-screen.is-zen) .wsx-toast-dock{opacity:0!important;pointer-events:none!important}\n'
    '.page.home-screen.is-zen .h-credits>:not(.h-zen-eye){opacity:0!important;transform:translateY(-8px)!important;pointer-events:none!important}\n'
    '.page.home-screen.is-zen .h-zen-eye{position:fixed!important;top:16px!important;right:16px!important;z-index:9999!important;width:34px!important;height:34px!important;border-radius:999px!important;background:rgba(18,12,10,.38)!important;border:1px solid rgba(255,240,210,.28)!important;backdrop-filter:blur(16px)!important;-webkit-backdrop-filter:blur(16px)!important;color:#fff3d6!important;opacity:.48!important;box-shadow:0 8px 24px rgba(0,0,0,.35)!important}\n'
    '.page.home-screen.is-zen .h-zen-eye:hover{opacity:1!important;transform:scale(1.08)!important}\n'
    # === COMPREHENSIVE RESHADE 6.8 FPS OSD STYLES ===
    '.sp-fps-saved{display:inline-flex;align-items:center;gap:4px;font-size:11.5px;color:#8ee8b5;padding:3px 9px;border-radius:999px;background:rgba(74,173,120,.14);border:1px solid rgba(104,211,152,.32)}\n'
    '.sp-fps-grid{grid-template-columns:minmax(0,1.25fr) minmax(240px,.95fr)!important;gap:16px!important;align-items:stretch!important}\n'
    '.sp-fps-col{min-width:0;display:flex;flex-direction:column;gap:2px}\n'
    '.sp-fps-style-row{display:flex;align-items:center;gap:10px;flex-wrap:wrap}\n'
    '.sp-fps-swatches{display:inline-flex;align-items:center;gap:7px}\n'
    '.sp-fps-swatch{width:20px;height:20px;border-radius:999px;border:2px solid rgba(255,255,255,.22);cursor:pointer;padding:0;transition:transform .16s ease,box-shadow .18s ease,border-color .16s ease}\n'
    '.sp-fps-swatch:hover:not(:disabled){transform:scale(1.12)}\n'
    '.sp-fps-swatch.on{border-color:#fff!important;box-shadow:0 0 0 2px rgba(255,236,184,.45),0 0 12px rgba(255,226,156,.55)!important;transform:scale(1.08)}\n'
    '.sp-fps-preview-col{display:flex;flex-direction:column;min-width:0}\n'
    '.sp-fps-prev-head{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:4px}\n'
    '.sp-fps-key-pill{display:inline-flex;align-items:center;gap:4px;padding:2px 8px;border-radius:999px;font-size:11px;color:#f4dfaa;background:rgba(255,244,220,.08);border:1px solid rgba(255,236,192,.22)}\n'
    '.sp-fps-preview{flex:1;min-height:178px!important;border-radius:14px!important;border:1px solid rgba(255,240,210,.2)!important}\n'
    '.sp-fps-chip{background:rgba(10,8,7,.64)!important;border:1px solid rgba(255,240,210,.2)!important;backdrop-filter:blur(10px)!important;padding:7px 10px!important;border-radius:8px!important;font-family:"Segoe UI",system-ui,sans-serif!important;font-variant-numeric:tabular-nums}\n'
    '.sp-fps-main{font-size:11.5px;line-height:1.25}\n'
    '.sp-fps-main b{font-size:18px;font-weight:700}\n'
    '.sp-fps-line{font-size:11px;line-height:1.35;opacity:.92}\n'
    '.sp-fps-preset{font-size:10px;opacity:.72;max-width:160px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}\n'
    '.sp-fps-off{position:absolute;inset:0;display:grid;place-items:center;padding:14px;text-align:center;font-size:12px;color:rgba(240,232,216,.6)}\n'
    '.sp-fps-toast{position:absolute;padding:3px 8px;border-radius:6px;font-size:10px;color:#f4ecdc;background:rgba(16,12,10,.66);border:1px solid rgba(255,240,210,.18);opacity:.85}\n'
    '.sp-fps-toast.corner-0{top:8px;left:8px}.sp-fps-toast.corner-1{top:8px;right:8px}.sp-fps-toast.corner-2{bottom:8px;left:8px}.sp-fps-toast.corner-3{bottom:8px;right:8px}\n'
    '.sp-fps-toggles{display:flex;flex-wrap:wrap;gap:7px;margin-top:12px;padding-top:12px;border-top:1px solid rgba(255,240,210,.10)}\n'
    '.sp-fps-keys{margin-top:10px;padding-top:8px;border-top:1px solid rgba(255,240,210,.08)}\n'
    # === SCALABLE MULTI-ROW WORKSHOP CHARACTER PICKER & PROGRESSIVE FOOTER ===
    '.spw-char-box{display:flex;flex-direction:column;gap:8px;margin-top:8px;padding-top:8px;border-top:1px solid rgba(255,240,210,.10)}\n'
    '.spw-char-bar{display:flex;align-items:center;gap:7px;flex-wrap:wrap}\n'
    '.spw-char-quick{display:flex;align-items:center;gap:6px;flex-wrap:wrap}\n'
    '.spw-char-pill{display:inline-flex;align-items:center;gap:5px;height:28px;padding:2px 9px 2px 4px;border-radius:999px;border:1px solid rgba(255,240,210,.18);background:rgba(255,244,220,.06);color:rgba(244,234,214,.86);font-size:12px;cursor:pointer;transition:background .16s ease,border-color .16s ease,color .16s ease,transform .14s ease}\n'
    '.spw-char-pill:not(:has(.mod-card-art)){padding-left:10px}\n'
    '.spw-char-pill .mod-card-art{width:20px;height:20px;border-radius:50%;flex:none;overflow:hidden}\n'
    '.spw-char-pill b{font-size:10.5px;font-weight:600;padding:1px 5px;border-radius:999px;background:rgba(255,255,255,.08);color:rgba(242,226,194,.78);font-variant-numeric:tabular-nums}\n'
    '.spw-char-pill:hover{border-color:rgba(245,214,148,.48);background:rgba(255,240,204,.12);color:#fff6e2}\n'
    '.spw-char-pill.on{border-color:rgba(245,212,138,.65);background:linear-gradient(135deg,rgba(244,208,128,.28),rgba(204,156,74,.14));color:#fff7e3;box-shadow:inset 0 1px 0 rgba(255,250,236,.42)}\n'
    '.spw-char-pill.on b{background:rgba(255,232,176,.26);color:#fff4d8}\n'
    '.spw-char-search{margin-left:auto;display:inline-flex;align-items:center;gap:6px;height:28px;min-width:155px;max-width:210px;padding:0 9px;border-radius:999px;border:1px solid rgba(255,240,210,.20);background:rgba(16,11,9,.38);color:rgba(240,228,204,.78)}\n'
    '.spw-char-search input{flex:1;min-width:0;border:0;outline:0;background:transparent;color:#f6eedb;font-size:12px}\n'
    '.spw-char-search input::placeholder{color:rgba(228,214,190,.48)}\n'
    '.spw-char-search button{border:0;background:transparent;color:rgba(240,228,204,.66);cursor:pointer;padding:0;display:grid;place-items:center}\n'
    '.spw-char-toggle{display:inline-flex;align-items:center;gap:5px;height:28px;padding:0 11px;border-radius:999px;border:1px solid rgba(245,214,148,.34);background:rgba(244,208,128,.10);color:#f5dfa6;font-size:12px;font-weight:600;cursor:pointer;transition:background .16s ease,border-color .16s ease}\n'
    '.spw-char-toggle:hover,.spw-char-toggle.on{background:rgba(244,208,128,.22);border-color:rgba(245,214,148,.62);color:#fff8e4}\n'
    '.spw-char-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(142px,1fr));gap:6px;max-height:224px;overflow-y:auto;padding:6px;border-radius:12px;background:rgba(14,10,8,.42);border:1px solid rgba(255,240,210,.14)}\n'
    '.spw-char-tile{display:flex;align-items:center;gap:7px;min-width:0;padding:4px 8px 4px 5px;border-radius:10px;border:1px solid rgba(255,240,210,.12);background:rgba(255,244,220,.04);color:#efe4ce;font-size:12px;cursor:pointer;text-align:left;transition:background .15s ease,border-color .15s ease}\n'
    '.spw-char-tile .mod-card-art{width:24px;height:24px;border-radius:50%;flex:none;overflow:hidden}\n'
    '.spw-char-tile span{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}\n'
    '.spw-char-tile b{font-size:10.5px;color:rgba(238,220,184,.72);background:rgba(255,255,255,.07);padding:1px 6px;border-radius:999px;font-variant-numeric:tabular-nums}\n'
    '.spw-char-tile:hover{border-color:rgba(245,214,148,.46);background:rgba(255,240,204,.11)}\n'
    '.spw-char-tile.on{border-color:rgba(245,212,138,.7);background:linear-gradient(135deg,rgba(244,208,128,.26),rgba(204,156,74,.14));color:#fff8e6}\n'
    '.spw-char-empty{grid-column:1/-1;padding:16px;text-align:center;font-size:12px;color:rgba(232,218,194,.62)}\n'
    '.spw-more-wrap{display:flex;justify-content:center;padding:16px 0 6px}\n'
    '.spw-more-btn{padding:8px 18px;border-radius:999px;border:1px solid rgba(245,214,148,.34);background:rgba(28,20,15,.55);color:#f4dfaa;font-size:12.5px;font-weight:600;cursor:pointer;transition:background .18s ease,border-color .18s ease}\n'
    '.spw-more-btn:hover{background:rgba(244,208,128,.20);border-color:rgba(245,214,148,.65)}\n'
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
    if n == 'package.json':
        pkg = json.loads(data.decode('utf-8'))
        pkg['version'] = '1.7.6.11'
        data = (json.dumps(pkg, ensure_ascii=False, indent=2) + '\n').encode('utf-8')
    if n == 'out/renderer/index.html':
        data = (
            data.replace(b'zh-CN', b'en-US')
            .replace('蓝色星原画面工具箱'.encode(), 'Silvernia Launcher'.encode())
            .replace('Bộ công cụ đồ họa Silver Palace'.encode(), 'Silvernia Launcher'.encode())
        )
        if b'frame-src' not in data:
            data = data.replace(
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183",
                b"connect-src 'self' https://dl.modulus.top ws://127.0.0.1:5183; frame-src 'self' https://silverpalacetools.com https://silverpalacewikivietnam.com",
            )
        if b"object-src 'none'" not in data:
            data = data.replace(
                b"default-src 'self';",
                b"default-src 'self'; object-src 'none'; base-uri 'self'; form-action 'none';",
            )
    if n.endswith('.css') and n.startswith('out/renderer'):
        for marker in (b'\nhtml[lang="vi-VN"] body,html[lang="en-US"] body{', b'\nhtml[lang="vi-VN"] body{'):
            if marker in data:
                data = data[:data.index(marker)]
                break
        data += EXTRA_CSS + P(__file__).with_name('workshop_detail.css').read_bytes()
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
