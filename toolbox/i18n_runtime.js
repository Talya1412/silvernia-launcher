;(function () {
  const HAN = /[\u4e00-\u9fff]/;
  const VID = /[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵÀÁẢÃẠẰẮẲẴẶẦẤẨẪẬÈÉẺẼẸỀẾỂỄỆÌÍỈĨỊÒÓỎÕỌỒỐỔỖỘỜỚỞỠỢÙÚỦŨỤỪỨỬỮỰỲÝỶỸỴ]/;
  const own = (m, k) => Object.prototype.hasOwnProperty.call(m, k);
  const maps = {};
  const memo = new Map();
  const map = (name) => {
    if (maps[name]) return maps[name];
    const x = globalThis.__SP_X;
    const out = Object.create(null);
    if (name === "en") Object.assign(out, globalThis.__SP_EN, x.en);
    else if (name === "vi") Object.assign(out, x.vi);
    else for (const k of Object.keys(x.src)) out[k] = x.src[k][name === "srcEn" ? 0 : 1];
    return (maps[name] = { exact: out, tpl: null });
  };
  const templates = (m) => {
    if (m.tpl) return m.tpl;
    const out = [];
    for (const key of Object.keys(m.exact)) {
      if (!/\{\d+\}/.test(key)) continue;
      const parts = key.split(/\{(\d+)\}/);
      const fixed = parts.filter((_, i) => !(i % 2));
      const text = fixed.join("");
      const letters = (text.match(/\p{L}/gu) || []).length;
      const han = (text.match(/[\u4e00-\u9fff]/g) || []).length;
      const short = han < 2 && letters < 6 && !(letters >= 3 && VID.test(text));
      if (short && !han) continue;
      const re = new RegExp("^" + fixed.map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("([\\s\\S]*?)") + "$");
      out.push({ re, ids: parts.filter((_, i) => i % 2), anchor: fixed.reduce((a, b) => (b.length > a.length ? b : a), ""), size: text.length, short, value: m.exact[key] });
    }
    return (m.tpl = out.sort((a, b) => b.size - a.size));
  };
  const exact = (m, key) => {
    if (own(m.exact, key)) return m.exact[key];
    const t = key.trim();
    if (t && t !== key && own(m.exact, t)) return key.replace(t, () => m.exact[t]);
    return undefined;
  };
  const capture = (name, m, part) => {
    const hit = exact(m, part);
    if (hit !== undefined) return hit;
    const pieces = part.split(/( · |、|；)/);
    if (pieces.length < 2) return part;
    const zh = name === "srcZh";
    return pieces.map((p, i) => (i % 2 ? (zh ? p : p === "、" ? ", " : p === "；" ? "; " : p) : exact(m, p) ?? p)).join("");
  };
  const lookup = (name, key) => {
    if (typeof key !== "string" || !key) return undefined;
    const id = name + "\u0000" + key;
    if (memo.has(id)) return memo.get(id);
    const m = map(name);
    let out = exact(m, key);
    if (out === undefined && key.length <= 4000) {
      for (const t of templates(m)) {
        if (!key.includes(t.anchor)) continue;
        const hit = t.re.exec(key);
        if (!hit || (t.short && hit.slice(1).some((v) => HAN.test(v)))) continue;
        const got = {};
        t.ids.forEach((n, i) => (got[n] = capture(name, m, hit[i + 1])));
        out = t.value.replace(/\{(\d+)\}/g, (all, n) => (n in got ? got[n] : all));
        break;
      }
    }
    if (memo.size >= 2000) memo.clear();
    memo.set(id, out);
    return out;
  };
  globalThis.__SP_L = lookup;
  globalThis.__SP_TR = function (lang, zh, vi) {
    if (lang === "zh") return (typeof zh === "string" && !HAN.test(zh) ? lookup("srcZh", zh) : undefined) ?? zh ?? vi ?? "";
    if (lang === "vi") return lookup("vi", zh) ?? vi ?? zh ?? "";
    return lookup("en", zh) ?? lookup("srcEn", vi) ?? vi ?? zh ?? "";
  };
  globalThis.__SP_PICK = function (o, lang) {
    if (!o) return "";
    if (typeof o === "string") return globalThis.__SP_TR(lang, o, o);
    if (lang === "en" && o.vi !== undefined && typeof o.en === "string" && !HAN.test(o.en) && !VID.test(o.en)) return o.en;
    const vi = o.vi ?? o.en ?? o.zh ?? "";
    return globalThis.__SP_TR(lang, o.zh ?? vi, vi);
  };
  globalThis.__SP_LOC = (lang) => (lang === "zh" ? "zh-CN" : lang === "vi" ? "vi-VN" : "en-US");
  globalThis.__SP_SYS_LANG = function () {
    try {
      const l = (navigator.language || "").toLowerCase();
      return l.startsWith("zh") ? "zh" : l.startsWith("vi") ? "vi" : "en";
    } catch {
      return "en";
    }
  };
  globalThis.__SP_APPLY_HTML_LANG = function (lang) {
    globalThis.__SP_LANG = lang;
    try {
      document.documentElement.lang = globalThis.__SP_LOC(lang);
    } catch {}
  };
  const show = (s) => {
    const lang = globalThis.__SP_LANG;
    if (!lang || typeof s !== "string" || s.length > 600) return s;
    if (HAN.test(s)) return (lang === "en" ? lookup("en", s) : lang === "vi" ? lookup("vi", s) : undefined) ?? s;
    if (lang !== "vi" && VID.test(s)) return lookup(lang === "en" ? "srcEn" : "srcZh", s) ?? s;
    return s;
  };
  const walk = (v) => {
    if (typeof v === "string") return show(v);
    if (!Array.isArray(v)) return v;
    let out = v;
    for (let i = 0; i < v.length; i++) {
      const next = walk(v[i]);
      if (next !== v[i]) {
        if (out === v) out = v.slice();
        out[i] = next;
      }
    }
    return out;
  };
  const PROPS = ["children", "title", "placeholder", "aria-label", "alt", "data-short"];
  globalThis.__SP_GUARD_PROPS = function (props) {
    if (!props || props["data-ugc"]) return props;
    let out = props;
    for (const k of PROPS) {
      const v = props[k];
      if (v === undefined) continue;
      const next = walk(v);
      if (next !== v) {
        if (out === props) out = { ...props };
        out[k] = next;
      }
    }
    return out;
  };
  globalThis.__SP_GUARD = function (rt) {
    const wrap = (fn) => (type, props, key) => fn(type, typeof type === "string" || type === rt.Fragment ? globalThis.__SP_GUARD_PROPS(props) : props, key);
    return { Fragment: rt.Fragment, jsx: wrap(rt.jsx), jsxs: wrap(rt.jsxs) };
  };
})();
