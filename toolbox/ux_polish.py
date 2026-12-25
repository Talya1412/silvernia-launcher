# -*- coding: utf-8 -*-
"""UX Polish module for Silvernia Launcher v1.7.6:
  1. Auto-translate Release Notes into Tiếng Việt (default tab 'Tiếng Việt', keeps 'English' & '中文',
     instant polished VI for v1.7.6 + live cached auto-translation for future remote notes).
  2. Hotkey Safety Guide ('Phím không nên đặt & tránh xung đột') on both Hotkeys tabs,
     fixed stale 'mặc định F6' hint -> 'mặc định End', and live warning toast in KeyCapture$1
     when assigning F1-F6, F7, or Insert.
  3. Fix leftover 'Plugin FG: Đóng' -> 'Plugin FG: Tắt' on Presets detail card.
"""
from __future__ import annotations

PRELOAD_ADD = 'translateText:e=>s("silver:translate-text",e),geminiKeyGet:()=>s("silver:gemini-key-get"),geminiKeySet:e=>s("silver:gemini-key-set",e),'


def apply_preload(pre: str) -> str:
    if 'geminiKeyGet:' in pre:
        return pre
    if 'translateText:' in pre:
        return pre.replace('translateText:e=>s("silver:translate-text",e),', PRELOAD_ADD, 1)
    anchor = 'onOneClick:e=>u("silver:oneclick",e),'
    assert pre.count(anchor) == 1, f"ux_polish preload anchor count: {pre.count(anchor)}"
    return pre.replace(anchor, anchor + PRELOAD_ADD, 1)


MAIN_BLOCK = r'''
const _uxTrCache=new Map();
const _uxGeminiKeyPath=()=>B.resolve(m.app.getPath("userData"),"gemini-api-key.txt");
const _uxReadGeminiKey=async()=>{try{if(process.env.GEMINI_API_KEY)return process.env.GEMINI_API_KEY.trim();const k=(await w.readFile(_uxGeminiKeyPath(),"utf8")).trim();return k.length>=16?k:""}catch{return""}};
const _uxGeminiTranslate=async(txt,key,tl="vi")=>{const url=`https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-lite:generateContent?key=${encodeURIComponent(key)}`;const ctl=new AbortController();const tm=setTimeout(()=>ctl.abort(),9000);const inst=tl==="en"?"Translate the following Markdown release notes or mod text into natural, concise English for gamers. Keep Markdown structure (##, -, **, backticks), proper nouns, usernames, URLs, hotkeys (F1-F12, Alt+O, End...), filenames, and technical terms intact. Return ONLY the translation:\n\n":tl==="zh"?"将以下 Markdown 更新日志或 Mod 文本翻译为自然简洁的简体中文。保留 Markdown 结构（##、-、**、反引号）、专有名词、用户名、URL、快捷键、文件名及技术术语。仅返回译文：\n\n":"Dịch đoạn sau sang tiếng Việt tự nhiên, súc tích chuẩn cộng đồng mod game. Giữ nguyên tên riêng, username, URL, phím tắt (F1-F12, Alt+O, End...), tên tệp và thuật ngữ như Bikini, Gothic, PAK, ReShade, DLSS5, FreeCam, Anti-Dither, UI, HUD, FPS, UID. Chỉ trả về bản dịch:\n\n";try{const res=await fetch(url,{method:"POST",signal:ctl.signal,headers:{"Content-Type":"application/json"},body:JSON.stringify({contents:[{parts:[{text:inst+txt}]}],generationConfig:{temperature:0.15}})});if(!res.ok)return"";const j=await res.json();const out=String(j?.candidates?.[0]?.content?.parts?.[0]?.text||"").trim();return tl==="vi"?_uxPostVi(out):out}catch{return""}finally{clearTimeout(tm)}};
const _uxProtect=s=>{const toks=[];const rep=(re,src)=>src.replace(re,m2=>{toks.push(m2);return`__SPTK${toks.length-1}__`});let out=String(s||"");out=out.replace(/\b(Author|Tác giả)\s*[:：]\s*([^|\r\n]{1,64})/gi,(_m,lbl,name)=>{toks.push(name.trim());return`Tác giả: __SPTK${toks.length-1}__`});out=out.replace(/\bCategory\s*[:：]\s*(Skins?|Gameplay|Misc\/Other|Other\/Misc|Misc|Other|UI|GUI|HUD|Tools?|Utilities|Characters?|Textures?|Presets?|ReShade|Shaders?|Audio|Sound|Patches|Fixes)\b/gi,(_m,cat)=>{const c=cat.toLowerCase();const vi=c.startsWith("skin")?"Trang phục":c==="gameplay"?"Lối chơi":c==="ui"||c==="gui"||c==="hud"?"Giao diện":c.startsWith("tool")||c==="utilities"?"Công cụ":c.startsWith("char")?"Nhân vật":c.startsWith("tex")?"Texture":c==="audio"||c==="sound"?"Âm thanh":c==="patches"||c==="fixes"?"Bản vá":c==="presets"||c==="reshade"||c==="shaders"?"Cấu hình đồ họa":"Khác";return`Danh mục: ${vi}`});out=out.replace(/\bSource\s*[:：]/gi,"Nguồn:");out=rep(/https?:\/\/\S+/g,out);out=rep(/\b(?:Ctrl|Shift|Alt)\+(?:Ctrl|Shift|Alt\+)*[A-Za-z0-9\[\]\\]+/g,out);out=rep(/\b(?:F(?:1[0-2]|[1-9])|Home|End|Insert|Backspace|Delete|Escape|Anti-Dither|FreeCam|Hot\s?Reload|AutoReload|ReShade|DLSS5|DLSS|MFG|PAK|Mod|Overlay|MuninMenu|BenthamMenu|Bilibili|LuaAppOld|SpLocalContent|GameBanana|Nexus Mods)\b/g,out);return{out,toks}};
const _uxPreNorm=s=>String(s||"").replace(/____+/g," - ").replace(/\bstock[- ]bust\b/gi,"default bust size").replace(/\bthicc[- ]body\b/gi,"curvier body").replace(/\bBedroom Eyes\b/gi,"alluring sleepy eyes").replace(/\bKeybind Unlocker\b/gi,"hotkey unlocker").replace(/\bTreasure Highlight\b/gi,"treasure radar").replace(/\bpure PAK\b/gi,"standalone PAK file").replace(/\bbody mesh\b/gi,"character 3D mesh").replace(/\btriangles\b/gi,"polygons").replace(/\bretexture\b/gi,"recolor textures").replace(/\bminimap\b/gi,"mini-map").replace(/\bHot Spring\b/gi,"onsen bath").replace(/\bBattle Damage\b/gi,"battle-worn outfit").replace(/\bBraless\b/gi,"no bra").replace(/\bSkirtless\b/gi,"no skirt");
const _uxRestore=(s,toks)=>String(s||"").replace(/__\s*SPTK\s*(\d+)\s*__/gi,(_m,i)=>toks[Number(i)]??_m);
const _uxPostVi=s=>String(s||"").replace(/Danh mục:\s*Da\b/gi,"Danh mục: Trang phục").replace(/Thể loại:\s*Trò chơi\b/gi,"Danh mục: Lối chơi").replace(/Khác\/Khác/gi,"Khác").replace(/\bMắt phòng ngủ\b/gi,"Mắt quyến rũ").replace(/\btrình mở khóa liên kết phím\b/gi,"Mở khóa gán phím").replace(/\bhình tam giác\b/gi,"đa giác").replace(/\blưới cơ thể\b/gi,"mô hình cơ thể").replace(/\bbản đồ nhỏ\b/gi,"minimap").replace(/\bđịnh dạng PAK thuần túy\b/gi,"tệp PAK thuần").replace(/\bkhông có áo ngực\b/gi,"không áo lót").replace(/\bCởi váy\b/gi,"Bỏ váy").replace(/\bMuning\b/g,"Munin").replace(/\bMáy Nước Nóng\b/gi,"Suối nước nóng").replace(/\btập tin\b/gi,"tệp").replace(/\bbộ công cụ\b/gi,"launcher").replace(/\btrò chơi\b/gi,"game").replace(/\bchìa khóa\b/gi,"phím tắt").replace(/\s+([,.;:!?])/g,"$1").replace(/[ \t]{2,}/g," ").trim();
const _uxDetectLang=s=>{const t=String(s||"");return/[\u4e00-\u9fff]/.test(t)?"zh":/[ăâđêôơưàáạảãèéẹẻẽìíịỉĩòóọỏõùúụủũỳýỵỷỹ]/i.test(t)?"vi":"en"};
const _uxTranslateOne=async(txt,sl,tl="vi")=>{const src=String(txt||"").trim();if(!src)return"";const srcL=sl==="auto"?_uxDetectLang(src):(sl||"en");if(srcL===tl)return src;const ck=`v5|${srcL}->${tl}|${src}`;if(_uxTrCache.has(ck))return _uxTrCache.get(ck);const gKey=await _uxReadGeminiKey();if(gKey){const gm=await _uxGeminiTranslate(src,gKey,tl);if(gm){_uxTrCache.set(ck,gm);return gm}}const useVi=tl==="vi";const pre=useVi&&srcL==="en"?_uxPreNorm(src):src;const{out,toks}=useVi?_uxProtect(pre):{out:pre,toks:[]};const gl=l=>l==="zh"?"zh-CN":l;const url=`https://translate.googleapis.com/translate_a/single?client=gtx&sl=${gl(srcL)}&tl=${gl(tl)}&dt=t&q=${encodeURIComponent(out)}`;const ctl=new AbortController();const tm=setTimeout(()=>ctl.abort(),6500);try{const res=await fetch(url,{signal:ctl.signal,headers:{"User-Agent":"Mozilla/5.0"}});if(!res.ok)return src;const j=await res.json();const joined=Array.isArray(j?.[0])?j[0].map(p=>Array.isArray(p)?String(p[0]||""):"").join(""):"";const cleaned=useVi?_uxPostVi(_uxRestore(joined||out,toks)):String(joined||out).trim();if(cleaned)_uxTrCache.set(ck,cleaned);return cleaned||src}catch{return src}finally{clearTimeout(tm)}};
n("silver:gemini-key-get",async()=>({ok:!0,hasKey:!!(await _uxReadGeminiKey())}));
n("silver:gemini-key-set",async raw=>{const k=String(raw??"").trim();const fp=_uxGeminiKeyPath();if(!k){await w.rm(fp,{force:!0}).catch(()=>{});_uxTrCache.clear();return{ok:!0,hasKey:!1}}if(/\s/.test(k)||k.length<16||k.length>200)throw new Error("API key Gemini không hợp lệ.");await w.mkdir(B.dirname(fp),{recursive:!0});await w.writeFile(fp,k,"utf8");_uxTrCache.clear();return{ok:!0,hasKey:!0}});
n("silver:translate-text",async o=>{const req=g.z.object({text:g.z.string().max(12000),sourceLang:g.z.enum(["en","zh","vi","auto"]).optional(),targetLang:g.z.enum(["vi","en","zh"]).optional()}).parse(o);const sl=req.sourceLang||"en";const tl=req.targetLang||"vi";const lines=req.text.split(/\r?\n/);const out=[];const letters=v=>/[a-zA-Z\u4e00-\u9fff]{4}/.test(v);const oneLine=async ln=>{const tr=await _uxTranslateOne(ln,sl,tl);if(tr&&tr!==ln)return tr;if(!letters(ln))return ln;const r2=await _uxTranslateOne(ln,sl,tl);return r2&&r2!==ln?r2:ln};for(let i=0;i<lines.length;){let chunk="",j=i;while(j<lines.length&&chunk.length+lines[j].length+1<=1400){chunk+=(chunk?"\n":"")+lines[j];j++}if(!chunk.trim()){out.push(chunk);i=j;continue}const cl=chunk.split("\n");const tr=await _uxTranslateOne(chunk,sl,tl);const tlLines=tr.split("\n");if(tr!==chunk&&tlLines.length===cl.length){for(let k=0;k<cl.length;k++)if(tlLines[k]===cl[k]&&letters(cl[k]))tlLines[k]=await oneLine(cl[k]);out.push(tlLines.join("\n"))}else{const res=[];for(const ln of cl)res.push(ln.trim()?await oneLine(ln):ln);out.push(res.join("\n"))}i=j}return{ok:!0,text:out.join("\n")}});
'''


def apply_main(cjs: str) -> str:
    payload = ''.join(line.strip() for line in MAIN_BLOCK.splitlines() if line.strip())
    end_tok = 'return{ok:!0,text:out.join("\\n")}});'
    launch_end_tok = 'cur.launch_args=clean;await _wsWriteJson(sp,cur);return{ok:!0,args:clean}});'
    old_idx = cjs.find('const _uxTrCache=new Map();')
    if old_idx >= 0 and 'silver:translate-text' in cjs:
        end_idx = cjs.find(end_tok, old_idx)
        if end_idx > old_idx:
            after_pos = end_idx + len(end_tok)
            if cjs[after_pos:after_pos + len(launch_end_tok)] == launch_end_tok:
                # Fix legacy bug where MAIN_BLOCK was injected inside silver:launch-args-set handler
                return cjs[:old_idx] + launch_end_tok + payload + cjs[after_pos + len(launch_end_tok):]
            return cjs[:old_idx] + payload + cjs[after_pos:]
        return cjs
    if 'silver:translate-text' in cjs:
        return cjs
    anchor = 'n("silver:launch-args-set",'
    idx = cjs.find(anchor)
    assert idx > 0, "ux_polish main launch-args-set anchor not found"
    end = cjs.find(launch_end_tok, idx)
    if end > idx:
        ins = end + len(launch_end_tok)
        return cjs[:ins] + payload + cjs[ins:]
    end = cjs.find('});', idx)
    assert end > idx, "ux_polish main launch-args-set end not found"
    return cjs[:end + 3] + payload + cjs[end + 3:]


RELEASE_NOTES_NEW = r'''function ReleaseNotes({ notes }) {
  const t2 = useT$1();
  const lang = useStore$1((s) => s.lang);
  const isVi = lang === "en";
  const [shown, setShown] = reactExports.useState(isVi ? "vi" : lang);
  const [autoVi, setAutoVi] = reactExports.useState({ title: "", body: "", busy: false, key: "" });
  reactExports.useEffect(() => { setShown(lang === "en" ? "vi" : lang); }, [lang, notes]);
  const enLoc = localizeReleaseNotes(notes, "en");
  const zhLoc = localizeReleaseNotes(notes, "zh");
  const baseLoc = shown === "zh" ? zhLoc : enLoc;
  const sig = `${enLoc.title || ""}\n---\n${enLoc.body || ""}`;
  reactExports.useEffect(() => {
    if (shown !== "vi" || (!enLoc.title && !enLoc.body)) return;
    const isV176 = /1\.7\.6/.test(enLoc.title || "") && /hot reload/i.test(enLoc.body || "");
    if (isV176) {
      setAutoVi({
        key: sig,
        busy: false,
        title: "1.7.6 · Bảng phủ Mod, Nạp nóng (beta) & Chống mờ Silver Palace",
        body: [
          "1. Đổi trang phục trực tiếp với Nạp nóng Mod (beta)",
          "Nạp nóng mặc định được bật. Trước phiên chơi đầu tiên, hãy bật ít nhất 1 mod ngoại trang rồi mở game từ launcher. Khi nạp nóng đã sẵn sàng, bạn có thể nhập và bật trang phục mới ngay khi đang chơi; nếu nhân vật chưa xuất hiện, launcher sẽ tự chờ để nạp.",
          "Lưu ý bản Silvernia Launcher: mặc định phím Hoàn nguyên / Áp lại là F12 (tránh trùng F6 chụp ảnh & F7 mod tủ đồ) và phím ép nạp lại là F10. Bạn có thể đổi sang 2 phím F khác nhau tại Phím tắt → Điều khiển Mod.",
          "Để tắt nạp nóng, thoát game rồi vào Mod → Trình nạp mod. Mod thông thường vẫn hoạt động khi chọn trước khi mở game. Hãy thoát game nếu cần thay thế, xóa mod hoặc đổi script khởi động.",
          "2. Chống mờ độc lập (Anti-Dither) & FreeCam",
          "Mục Mod chức năng tích hợp sẵn Anti-Dither v1.1 dạng PAK độc lập (tự bật lần đầu khi bật Dùng mod; có nhớ trạng thái nếu bạn tắt hoặc xóa).",
          "Mặc định F9 bật/tắt FreeCam, F11 khóa góc nhìn và F8 bật/tắt hiệu ứng Anti-Dither riêng của FreeCam. Chỉ nên bật 1 gói cấu hình camera tại một thời điểm.",
          "3. Mở bảng phủ Mod nhanh (mặc định Alt+O)",
          "Silvernia Launcher dùng Alt+O thay cho Alt+W gốc để không trùng tổ hợp Alt+WASD di chuyển trong game. Bấm vào ô phím trong Phím tắt nếu bạn muốn đổi sang tổ hợp khác.",
          "4. Kiểm tra trước khi khởi chạy & tối ưu FastLaunch v3",
          "Tự động áp dụng lại tối ưu nạp nhanh UE5.4 Engine.ini, cấu hình ReShade SkipLoadingDisabledEffects=1, cache tọa độ nút Chơi và bảo vệ tệp Proxy DLL (UE4SS / Việt hóa / ReShade).",
          "5. Quản lý trang phục & khôi phục lỗi hiển thị",
          "Nếu nhân vật trong suốt hoặc lệch texture sau khi đổi đồ, nhấn F10 để ép nạp lại. Dùng mục Khôi phục → Snapshots để sao lưu nhanh cấu hình và danh sách mod trước khi thử mod mới.",
          "6. Tạo khung hình (MFG 6×) & hành vi cửa sổ",
          "Ưu tiên dùng tạo khung hình có sẵn trong game hoặc gói mở khóa MFG 6× (phím bảng nổi Alt+Home). DLSS5 NR dùng phím bật/tắt mặc định là End (không dùng Insert hay F6)."
        ].join("\n\n")
      });
      return;
    }
    const cacheKey = "sp_rn_vi4_" + sig.length + "_" + Array.from(sig.slice(0, 120)).reduce((h, c) => ((h * 31) + c.charCodeAt(0)) | 0, 0).toString(16);
    try {
      const hit = JSON.parse(localStorage.getItem(cacheKey) || "null");
      if (hit && hit.body) { setAutoVi({ key: sig, busy: false, title: hit.title || enLoc.title, body: hit.body }); return; }
    } catch {}
    if (!window.silver?.translateText) {
      setAutoVi({ key: sig, busy: false, title: enLoc.title, body: enLoc.body });
      return;
    }
    let alive = true;
    setAutoVi({ key: sig, busy: true, title: enLoc.title, body: enLoc.body });
    const srcLang = enLoc.body ? "en" : "zh";
    Promise.all([
      enLoc.title ? window.silver.translateText({ text: enLoc.title, sourceLang: srcLang }).catch(() => null) : Promise.resolve(null),
      (enLoc.body || zhLoc.body) ? window.silver.translateText({ text: enLoc.body || zhLoc.body, sourceLang: srcLang }).catch(() => null) : Promise.resolve(null)
    ]).then(([trT, trB]) => {
      if (!alive) return;
      const srcT = enLoc.title || zhLoc.title, srcB = enLoc.body || zhLoc.body;
      const nextT = (trT?.ok && trT.value?.text && trT.value.text.trim() !== srcT.trim()) ? trT.value.text : "";
      const nextB = (trB?.ok && trB.value?.text && trB.value.text.trim() !== srcB.trim()) ? trB.value.text : "";
      if (!nextB) {
        setAutoVi({ key: sig, busy: false, title: "", body: "" });
        return;
      }
      setAutoVi({ key: sig, busy: false, title: nextT, body: nextB });
      try { localStorage.setItem(cacheKey, JSON.stringify({ title: nextT, body: nextB })); } catch {}
    });
    return () => { alive = false; };
  }, [shown, sig]);
  const display = shown === "vi" ? { title: autoVi.title || enLoc.title, body: autoVi.body || enLoc.body } : baseLoc;
  if (!display.title && !display.body) return null;
  const choice = (value, label) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", role: "tab", "aria-selected": shown === value, className: shown === value ? "active" : "", onClick: () => setShown(value), children: label });
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { className: "notes sp-notes-anim", "aria-label": t2("更新说明", "Ghi chú phát hành"), children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { className: "notes-head", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("strong", { className: "notes-title", children: [
        display.title,
        shown === "vi" && autoVi.busy && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-rn-badge", children: "Đang tự dịch…" })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "notes-lang", role: "tablist", "aria-label": t2("说明语言", "Ngôn ngữ ghi chú"), children: [
        choice("vi", "Tiếng Việt"),
        choice("en", "English"),
        zhLoc.body && choice("zh", "中文")
      ] })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "notes-body sp-notes-swap", tabIndex: 0, children: String(display.body || "").split(/^(\d+\.[ \t]+[^\n]+)$/gm).map(
      (block, i) => i % 2 ? /* @__PURE__ */ jsxRuntimeExports.jsx("strong", { className: "notes-heading", children: block }, i) : block
    ) }, shown + (autoVi.busy ? "_b" : "_r"))
  ] });
}'''

HOTKEY_GUIDE_COMPONENT = r'''
function HotkeyAvoidGuide() {
  const row = (icon, tone, title, keys, note) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: `sp-hk-row is-${tone}`, children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-hk-ico", children: icon }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-hk-main", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-hk-title", children: title }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-hk-keys", children: keys.map((k) => /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sp-kbd", children: k }, k)) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "sp-hk-note", children: note })
    ] })
  ] });
  return /* @__PURE__ */ jsxRuntimeExports.jsxs(Panel$1, {
    title: "Phím không nên đặt & tránh xung đột",
    en: "KEY SAFETY",
    icon: /* @__PURE__ */ jsxRuntimeExports.jsx(Keyboard, { size: 15 }),
    children: [
      row(/* @__PURE__ */ jsxRuntimeExports.jsx(CircleX, { size: 15 }), "bad", "Tránh tuyệt đối — Phím hệ thống Silver Palace", ["F1–F6", "Alt+W/A/S/D", "W/A/S/D", "Space", "Shift", "Ctrl", "Esc", "Tab", "1–4", "E/Q/R/T/B/C/L/H/J", "Enter"], "Game dùng trực tiếp khi chơi & chụp ảnh (F6 = Photo Mode). Gán trùng sẽ làm liệt thao tác hoặc mở nhầm menu game."),
      row(/* @__PURE__ */ jsxRuntimeExports.jsx(CircleAlert, { size: 15 }), "warn", "Không nên đặt — Trùng mod Workshop & phím lạ", ["F7", "Insert"], "F7 đang bị 11+ mod tủ đồ chiếm dụng (Bentham-Braless, MuninMenu…). Phím Insert dễ trùng mặc định ReShade và thiếu trên nhiều bàn phím laptop."),
      row(/* @__PURE__ */ jsxRuntimeExports.jsx(CircleCheck, { size: 15 }), "ok", "Phím an toàn đang dùng trên Silvernia Launcher", ["Home (DLSS5)", "Shift+Home (ReShade)", "Alt+Home (MFG 6×)", "End (Bật/tắt NR)", "Alt+O (Bảng Mod)", "F12 / F10 (Nạp nóng)", "F9 / F8 / F11 (FreeCam)", "Ctrl+F10 (FPS)", "Ctrl+F11 (Dự phòng)", "Ctrl+[ / ] (Bộ lọc)"], "Đã tách hoàn toàn khỏi phím game & mod tủ đồ. Nếu muốn đổi, ưu tiên tổ hợp Alt / Ctrl + phím chữ hoặc F8–F12.")
    ]
  });
}
'''


def apply_renderer(js: str, nl: str = "\r\n") -> str:
    # 1. Replace ReleaseNotes with Tiếng Việt default + auto-translate
    if 'sp_rn_vi4_' not in js:
        start = js.find('function ReleaseNotes({ notes }) {')
        end_marker = '\n_enum(["zh", "en"]);'
        end = js.find(end_marker, start)
        if end < 0:
            end = js.find('\r\n_enum(["zh", "en"]);', start)
        assert start > 0 and end > start, f"ux_polish ReleaseNotes anchor missing (start={start}, end={end})"
        js = js[:start] + RELEASE_NOTES_NEW.replace("\n", nl) + js[end:]

    # 2. Add HotkeyAvoidGuide component & mount inside KeysPage$1()
    if 'function HotkeyAvoidGuide(' not in js:
        anchor_k = 'function KeysPage$1() {'
        assert anchor_k in js, "ux_polish KeysPage$1 anchor missing"
        js = js.replace(anchor_k, HOTKEY_GUIDE_COMPONENT.replace("\n", nl) + anchor_k, 1)

    mount_old = '/* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, { title: t2("面板兼容模式", "Chế độ tương thích"), hint: t2("若按快捷键面板未弹出，开启后改用 ReShade 内置渲染界面。", "Bật nếu bảng điều khiển không hiện trong game."), children: /* @__PURE__ */ jsxRuntimeExports.jsx(Toggle$1, { checked: s.compatPanel, disabled: !ready, onChange: (compatPanel) => void saveSettings$1({ compatPanel }) }) })\r\n        ]\r\n      }\r\n    )\r\n  ] });'
    mount_old_lf = mount_old.replace("\r\n", "\n")
    if 'HotkeyAvoidGuide, {}' not in js:
        target = mount_old if mount_old in js else mount_old_lf
        assert target in js, "ux_polish HotkeyAvoidGuide mount anchor missing"
        rep = target[:-6] + "," + nl + "    /* @__PURE__ */ jsxRuntimeExports.jsx(HotkeyAvoidGuide, {})" + nl + "  ] });"
        js = js.replace(target, rep, 1)

    # 3. Fix stale 'mặc định F6' hint on DLSS5 NR toggle row -> 'mặc định End'
    js = js.replace(
        '"Bật/tắt kết xuất nơ-ron DLSS5 trong game (mặc định F6, chỉ dùng một phím, nhấn Backspace để xóa)."',
        '"Bật/tắt kết xuất nơ-ron DLSS5 trong game (mặc định End — tránh F1–F6, F7 và Insert; chỉ dùng một phím, nhấn Backspace để xóa)."'
    )

    # 4. Live amber conflict warning in KeyCapture$1 when choosing F1-F6, F7 (bare), or Insert
    old_kc = 'const vk = vkFromCode$1(event.code);\r\n      if (!vk) return;\r\n      onChange(formatKeySpec$1({ vk, ctrl: modifiers && event.ctrlKey, shift: modifiers && event.shiftKey, alt: modifiers && event.altKey }));'
    old_kc_lf = old_kc.replace("\r\n", "\n")
    if '_spWarnKey' not in js:
        kc_t = old_kc if old_kc in js else old_kc_lf
        assert kc_t in js, "ux_polish KeyCapture$1 anchor missing"
        new_kc = (
            'const vk = vkFromCode$1(event.code);' + nl +
            '      if (!vk) return;' + nl +
            '      const _spHasMod = modifiers && (event.ctrlKey || event.shiftKey || event.altKey);' + nl +
            '      const _spWarnKey = vk === 45 ? "Insert dễ trùng ReShade mặc định & thiếu trên laptop — nên dùng End." : (!_spHasMod && vk >= 112 && vk <= 117) ? "F1–F6 là phím hệ thống Silver Palace (F6 = chụp ảnh) — nên tránh!" : (!_spHasMod && vk === 118) ? "F7 đang trùng nhiều mod tủ đồ Workshop (Bentham, Munin…) — nên đổi sang F8–F12 hoặc Alt/Ctrl!" : "";' + nl +
            '      if (_spWarnKey) try { useStore.getState().showToast("warn", "⚠ " + _spWarnKey, 4200); } catch {}' + nl +
            '      onChange(formatKeySpec$1({ vk, ctrl: modifiers && event.ctrlKey, shift: modifiers && event.shiftKey, alt: modifiers && event.altKey }));'
        )
        js = js.replace(kc_t, new_kc, 1)

    # 5. Fix leftover 'Plugin FG: Đóng' -> 'Plugin FG: Tắt' in Presets detail card
    js = js.replace('] }) : t2("关闭", "Đóng") })', '] }) : t2("关闭", "Tắt") })')

    # 6. Optional Gemini API key row inside AdvancedBootProxyPanel
    gem_comp = r'''
function GeminiTranslateRow() {
  const [hasKey, setHasKey] = reactExports.useState(false);
  const [draft, setDraft] = reactExports.useState("");
  const [busy, setBusy] = reactExports.useState(false);
  reactExports.useEffect(() => {
    window.silver?.geminiKeyGet?.().then((r) => { if (r?.ok && r.value) setHasKey(!!r.value.hasKey); }).catch(() => {});
  }, []);
  const save = async (val) => {
    if (!window.silver?.geminiKeySet || busy) return;
    setBusy(true);
    try {
      const r = await window.silver.geminiKeySet(val);
      if (r?.ok && r.value) {
        setHasKey(!!r.value.hasKey);
        setDraft("");
        useStore.getState().showToast("ok", r.value.hasKey ? "Đã lưu Gemini API key — auto-dịch sẽ ưu tiên Gemini 2.5 Flash Lite!" : "Đã xóa Gemini key — dùng lại bộ dịch nhanh có sẵn.", 3200);
      } else {
        useStore.getState().showToast("warn", r?.error?.message?.en || "API key Gemini không hợp lệ.", 3200);
      }
    } finally { setBusy(false); }
  };
  return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { marginTop: "10px", paddingTop: "8px", borderTop: "1px solid rgba(255,255,255,0.06)" }, children: /* @__PURE__ */ jsxRuntimeExports.jsx(Row$1, {
    title: hasKey ? "Dịch AI bằng Gemini (đang bật)" : "Dịch AI bằng Gemini (tùy chọn)",
    hint: "Dán API key miễn phí từ Google AI Studio (gemini-2.5-flash-lite) để dịch mod mượt như người thật; để trống sẽ tự bỏ qua tên riêng & dùng bộ dịch nhanh.",
    children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { style: { display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("input", { type: "password", className: "sp-mini-input", placeholder: hasKey ? "Đã lưu key (nhập để đổi)" : "AIza…", value: draft, onChange: (e) => setDraft(e.target.value), style: { width: "170px" } }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "gold", disabled: busy || !draft.trim(), onClick: () => void save(draft.trim()), children: "Lưu" }),
      hasKey && /* @__PURE__ */ jsxRuntimeExports.jsx(Btn$1, { size: "sm", variant: "obsidian", disabled: busy, onClick: () => void save(""), children: "Xóa" })
    ] })
  }) });
}
'''
    if 'function GeminiTranslateRow(' not in js:
        anc = 'function AdvancedBootProxyPanel('
        if anc in js:
            js = js.replace(anc, gem_comp.replace("\n", nl) + anc, 1)
    # Ensure GeminiTranslateRow is always placed cleanly AFTER the Proxy DLL status strip
    _old_gem_mount = '/* @__PURE__ */ jsxRuntimeExports.jsx(GeminiTranslateRow, {}),' + nl + '      '
    if _old_gem_mount in js:
        js = js.replace(_old_gem_mount, '', 1)
    if 'GeminiTranslateRow, {}' not in js:
        end_p = '}, p.name)) })'
        idx_p = js.find('function AdvancedBootProxyPanel(')
        if idx_p >= 0:
            mg = js.find(end_p, idx_p)
            if mg > idx_p:
                pos = mg + len(end_p)
                gem_div = (
                    ',' + nl
                    + '      /* @__PURE__ */ jsxRuntimeExports.jsx("div", { style: { marginTop: "10px", paddingTop: "8px", borderTop: "1px solid rgba(255,255,255,0.08)" }, children: /* @__PURE__ */ jsxRuntimeExports.jsx(GeminiTranslateRow, {}) })'
                )
                js = js[:pos] + gem_div + js[pos:]

    return js
