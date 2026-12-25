function spBbcodeToHtml(input) {
  let s = String(input || "");
  const hasBreaks = /<br\s*\/?>/i.test(s);
  s = hasBreaks ? s.replace(/\r?\n/g, "").replace(/<br\s*\/?>/gi, "\n") : s.replace(/\r\n/g, "\n");
  s = s.replace(/&(?!#?\w+;)/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const attr = (v) => String(v || "").trim().replace(/^["']|["']$/g, "").replace(/"/g, "&quot;");
  const video = (v) => (/(?:v=|youtu\.be\/|embed\/|shorts\/)([\w-]{11})/.exec(v)?.[1] || /^[\w-]{11}$/.exec(v.trim())?.[0] || "");
  s = s.replace(/\[code\]([\s\S]*?)\[\/code\]/gi, (_, c) => `<pre><code>${c.replace(/\[/g, "&#91;")}</code></pre>`);
  s = s.replace(/\[youtube\]([\s\S]*?)\[\/youtube\]/gi, (all, v) => (video(v) ? `<iframe src="https://www.youtube.com/embed/${video(v)}"></iframe>` : all));
  s = s.replace(/\[img[^\]]*\]([\s\S]*?)\[\/img\]/gi, (_, u) => `<img src="${attr(u)}">`);
  s = s.replace(/\[url=([^\]]*)\]([\s\S]*?)\[\/url\]/gi, (_, u, text) => `<a href="${attr(u)}">${text}</a>`);
  s = s.replace(/\[url\]([\s\S]*?)\[\/url\]/gi, (_, u) => `<a href="${attr(u)}">${u}</a>`);
  s = s.replace(/\[list(=[^\]]*)?\]([\s\S]*?)\[\/list\]/gi, (_, ordered, body) => {
    const items = body.replace(/\[\/\*\]/g, "").split(/\[\*\]/).map((x) => x.replace(/^\s+|\s+$/g, "")).filter(Boolean);
    const tag = ordered ? "ol" : "ul";
    return `<${tag}>${items.map((x) => `<li>${x}</li>`).join("")}</${tag}>`;
  });
  s = s.replace(/\[\*\]/g, "• ").replace(/\[\/\*\]/g, "").replace(/\[line\]/gi, "<hr>");
  const pairs = { b: "strong", i: "em", u: "u", s: "s", heading: "h4", quote: "blockquote", spoiler: "details" };
  for (const [from, to] of Object.entries(pairs)) {
    s = s.replace(new RegExp(`\\[${from}(?:=[^\\]]*)?\\]`, "gi"), to === "details" ? "<details><summary>Spoiler</summary>" : `<${to}>`);
    s = s.replace(new RegExp(`\\[\\/${from}\\]`, "gi"), `</${to}>`);
  }
  s = s.replace(/\[\/?(?:size|color|font|center|left|right|justify|indent)(?:=[^\]]*)?\]/gi, "");
  s = s.replace(/\n{3,}/g, "\n\n").replace(/\n*(<\/?(?:ul|ol|li|h4|blockquote|details|summary|hr|pre)[^>]*>)\n*/g, "$1").replace(/\n/g, "<br>");
  return s;
}
function spPlainHtml(text) {
  return String(text || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/https?:\/\/[^\s<>&"'，。）)]+/g, (u) => `<a href="${u}">${u}</a>`).replace(/\r?\n/g, "<br>");
}
function spBodyHtml(body) {
  if (!body?.text) return "";
  return body.format === "bbcode" ? spBbcodeToHtml(body.text) : body.format === "html" ? body.text : spPlainHtml(body.text);
}
function spDetectLang(text) {
  const t = String(text || "").normalize("NFC");
  const letters = (t.match(/\p{L}/gu) || []).length;
  if (!letters) return "";
  if ((t.match(/[\u4e00-\u9fff]/g) || []).length / letters > 0.3) return "zh";
  if ((t.match(/[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/gi) || []).length / letters > 0.06) return "vi";
  return "en";
}
async function spTranslateText(text, targetLang, sourceLang = "auto") {
  const res = await window.silver.translateText({ text, sourceLang, targetLang });
  if (!res?.ok) throw new Error("translate failed");
  return String(res.value?.text ?? res.text ?? "");
}
async function spTranslateLines(lines, targetLang, translate = spTranslateText) {
  const out = lines.slice(), langs = lines.map(spDetectLang), todo = lines.map((_, i) => i).filter((i) => lines[i].trim() && langs[i] && langs[i] !== targetLang).sort((a, b) => langs[a].localeCompare(langs[b]) || a - b);
  let failed = 0;
  const one = async (i) => {
    try {
      const got = (await translate(lines[i].slice(0, 12000), targetLang, langs[i])).replace(/\r?\n/g, " ").trim();
      if (got) out[i] = got;
    } catch {
      failed++;
    }
  };
  for (let at = 0; at < todo.length; ) {
    const batch = [];
    let size = 0;
    while (at < todo.length && (!batch.length || langs[todo[at]] === langs[batch[0]] && size + lines[todo[at]].length + 1 <= 12000)) {
      size += lines[todo[at]].length + 1;
      batch.push(todo[at++]);
    }
    let got = null;
    if (batch.length > 1) {
      try {
        got = (await translate(batch.map((i) => lines[i]).join("\n"), targetLang, langs[batch[0]])).split(/\r?\n/);
      } catch {
      }
    }
    if (got && got.length === batch.length) {
      batch.forEach((i, n) => {
        if (got[n].trim()) out[i] = got[n].trim();
      });
      continue;
    }
    for (let k = 0; k < batch.length; k += 4) await Promise.all(batch.slice(k, k + 4).map(one));
  }
  if (todo.length && (failed >= todo.length || todo.every((i) => out[i] === lines[i]) && todo.some((i) => lines[i].trim().split(" ").length >= 4))) throw new Error("translate failed");
  return out;
}
const SP_BLOCK_TAGS = new Set(["p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "table", "thead", "tbody", "tr", "td", "th", "details", "summary", "hr", "br", "img", "pre", "code", "iframe", "span"]);
function spHtmlUnits(html) {
  const doc = new DOMParser().parseFromString(String(html || ""), "text/html");
  const units = [];
  let run = [];
  const flush = () => {
    if (run.length && /\p{L}/u.test(run.map((n) => n.textContent).join(""))) units.push(run);
    run = [];
  };
  const skip = new Set(["pre", "code", "img", "iframe", "script", "style"]);
  const walk = (parent) => {
    for (const node of Array.from(parent.childNodes)) {
      if (node.nodeType === 3) {
        run.push(node);
        continue;
      }
      if (node.nodeType !== 1) continue;
      const tag = node.tagName.toLowerCase();
      const block = SP_BLOCK_TAGS.has(tag) || !!node.querySelector("br,img,pre,code,iframe,p,div,li,ul,ol,h1,h2,h3,h4,h5,h6,table");
      if (!block) {
        run.push(node);
        continue;
      }
      flush();
      if (!skip.has(tag)) walk(node);
      flush();
    }
  };
  walk(doc.body);
  flush();
  const texts = units.map((u) => u.map((n) => n.textContent).join("").replace(/\s+/g, " ").trim());
  return {
    texts,
    apply(next) {
      units.forEach((u, i) => {
        if (next[i] === texts[i]) return;
        u[0].parentNode.insertBefore(doc.createTextNode(` ${next[i]} `), u[0]);
        u.forEach((n) => n.remove());
      });
      return doc.body.innerHTML;
    }
  };
}
async function spTranslateParts(parts, targetLang) {
  const prepared = parts.map((p) => (p.html ? spHtmlUnits(p.value) : { texts: String(p.value || "").split("\n"), apply: (next) => next.join("\n") }));
  const flat = await spTranslateLines(prepared.flatMap((p) => p.texts), targetLang);
  let at = 0;
  return prepared.map((p) => p.apply(flat.slice(at, (at += p.texts.length))));
}
const SP_RICH_TAGS = new Set(["p", "br", "h1", "h2", "h3", "h4", "h5", "h6", "strong", "b", "em", "i", "u", "s", "ul", "ol", "li", "code", "pre", "blockquote", "a", "img", "hr", "span", "div", "table", "thead", "tbody", "tr", "td", "th", "details", "summary"]);
const spHttpUrl = (v, only) => {
  try {
    const u = new URL(String(v || ""));
    return u.protocol === "https:" || !only && u.protocol === "http:" ? u.href : "";
  } catch {
    return "";
  }
};
const spVideoId = (v) => /(?:youtube(?:-nocookie)?\.com\/(?:embed\/|watch\?v=|shorts\/)|youtu\.be\/)([\w-]{11})/.exec(String(v || ""))?.[1] || "";
function spOpenUrl(url) {
  void window.silver?.openExternalUrl?.(url);
}
function SpVideoCard({ id }) {
  const t2 = useT();
  const url = `https://www.youtube.com/watch?v=${id}`;
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-video", title: url, onClick: () => spOpenUrl(url), children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: `https://i.ytimg.com/vi/${id}/hqdefault.jpg`, alt: "", loading: "lazy", referrerPolicy: "no-referrer" }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Play, { size: 16 }),
      t2("在 YouTube 观看", "Xem trên YouTube")
    ] })
  ] });
}
function spRichNodes(html, onImage) {
  const doc = new DOMParser().parseFromString(String(html || ""), "text/html");
  let count = 0;
  const walk = (parent, depth) => {
    const out = [];
    if (depth > 40) return out;
    for (const node of Array.from(parent.childNodes)) {
      if (++count > 4e3) break;
      if (node.nodeType === 3) {
        out.push(node.textContent);
        continue;
      }
      if (node.nodeType !== 1) continue;
      const tag = node.tagName.toLowerCase(), key = count;
      if (tag === "iframe") {
        const id = spVideoId(node.getAttribute("src"));
        if (id) out.push(/* @__PURE__ */ jsxRuntimeExports.jsx(SpVideoCard, { id }, key));
        continue;
      }
      if (tag === "script" || tag === "style" || tag === "object" || tag === "svg" || tag === "template") continue;
      if (!SP_RICH_TAGS.has(tag)) {
        out.push(...walk(node, depth + 1));
        continue;
      }
      if (tag === "br" || tag === "hr") {
        out.push(reactExports.createElement(tag, { key }));
        continue;
      }
      if (tag === "img") {
        const src = spHttpUrl(node.getAttribute("src"), true);
        if (src) out.push(reactExports.createElement("img", { key, src, alt: node.getAttribute("alt") || "", loading: "lazy", decoding: "async", referrerPolicy: "no-referrer", onClick: () => onImage?.(src), onError: (e) => {
          e.currentTarget.hidden = true;
        } }));
        continue;
      }
      const props = { key };
      if (tag === "a") {
        const href = spHttpUrl(node.getAttribute("href"), false);
        if (href) {
          props.href = href;
          props.title = href;
          props.onClick = (e) => {
            e.preventDefault();
            spOpenUrl(href);
          };
          props.onAuxClick = (e) => e.preventDefault();
        }
      }
      out.push(reactExports.createElement(tag, props, ...walk(node, depth + 1)));
    }
    return out;
  };
  return walk(doc.body, 0);
}
function SpRichText({ html, onImage, className = "" }) {
  const nodes = reactExports.useMemo(() => spRichNodes(html, onImage), [html]);
  if (!html) return null;
  return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: `spd-rich ${className}`.trim(), "data-ugc": true, children: nodes });
}
function spMergeImages(catalog, detail) {
  const order = [], byKey = new Map();
  for (const item of [...catalog.map((url) => ({ url, caption: "" })), ...detail]) {
    if (!item?.url) continue;
    const key = item.url.replace(/\/\d+-\d+_([^/]+)$/, "/$1");
    const prev = byKey.get(key);
    if (!prev) {
      byKey.set(key, { url: item.url, caption: item.caption || "" });
      order.push(key);
    } else {
      if (item.url === key) prev.url = item.url;
      prev.caption = prev.caption || item.caption || "";
    }
  }
  return order.map((k) => byKey.get(k));
}
function spCollectionEn(mod, members) {
  const zh = mod.collectionName || "";
  const list = (members && members.length ? members : [mod]).filter((m) => m.collectionName === zh || m === mod);
  for (const m of list) {
    if (m.variantName) continue;
    const zn = String(m.name || ""), en = String(m.nameEn || "").trim();
    if (!en || !zn.includes("-")) continue;
    const zrest = zn.split("-").slice(1).join("-").trim();
    if (zh && zrest !== zh) continue;
    const sep = en.includes(" - ") ? " - " : en.includes("-") ? "-" : "";
    if (!sep) continue;
    const rest = en.split(sep).slice(1).join(sep).trim();
    if (rest) return rest;
  }
  return "";
}
function spCollectionLabel(mod, members, lang) {
  if (lang === "vi") return (wsAutoTr() && mod.collectionVi) || mod.collectionName || (wsAutoTr() && mod.nameVi) || mod.name;
  if (lang === "zh") return mod.collectionName || mod.name;
  return spCollectionEn(mod, members) || mod.collectionName || mod.nameEn || mod.name;
}
function spVariantLabel(m, mod, members, lang) {
  if (lang === "vi") return (wsAutoTr() && m.variantVi) || m.variantName || (wsAutoTr() && m.nameVi) || m.name;
  if (lang === "zh") return m.variantName || m.name;
  const coll = spCollectionEn(mod, members);
  const en = String(m.nameEn || "").trim();
  if (en && coll) {
    const at = en.indexOf(coll);
    if (at >= 0) {
      const rest = en.slice(at + coll.length).replace(/^[\s\-–—]+/, "").trim();
      if (rest) return rest;
    }
  }
  return en || m.variantName || m.name;
}
const SP_DETAIL_TR = new Map();
const SP_SOURCE_NAMES = { modulus: "Modulus", gamebanana: "GameBanana", nexus: "Nexus Mods" };
function spCatName(name, lang) {
  if (!name || lang === "zh") return name || "";
  const low = String(name).trim().toLowerCase();
  if (!low) return name;
  const card = typeof catalog$1 !== "undefined" && catalog$1.find((c) => [c.name, ...c.aliases || []].flatMap((pair) => pair ? Object.values(pair) : []).some((v) => String(v).toLowerCase() === low));
  if (card) return card.name["en-US"] || name;
  return globalThis.__SP_TR(lang, name, name);
}
const spCategory = (name, lang) => spCatName(name, lang);
function spTagName(tag, lang) {
  if (lang === "zh") return tag.name;
  const en = tag.nameEn || tag.name;
  if (lang === "en") return en;
  return globalThis.__SP_TR("vi", tag.name, en);
}
function spDetailParts(data, tab, desc) {
  if (tab === "desc") return [{ value: desc }, { html: true, value: spBodyHtml(data?.body) }, { html: true, value: spBodyHtml(data?.origin?.body) }];
  if (tab === "log") return (data?.updates?.length ? data.updates : data?.origin?.updates || []).flatMap((u) => [{ value: u.title }, { value: u.changes.map((c) => c.text.replace(/\n/g, " ")).join("\n") }, { html: true, value: u.html }]);
  return [...data?.comments || [], ...data?.origin?.comments || []].map((c) => ({ html: true, value: c.html }));
}
function SpWorkshopDetail({ mod, list, character, choose, close, open: open2 }) {
  const t2 = useT();
  const lang = useStore((s) => s.lang);
  const autoTr = useWorkshop((s) => s.autoTranslate);
  const ref = reactExports.useRef(null);
  const [index, setIndex] = reactExports.useState(0);
  const [full, expand] = reactExports.useState(false);
  const [failed2, reject] = reactExports.useState([]);
  const [tab, setTab] = reactExports.useState("desc");
  const [load, setLoad] = reactExports.useState({ state: "loading" });
  const [nonce, setNonce] = reactExports.useState(0);
  const [more, setMore] = reactExports.useState({ main: 1, origin: 1, busy: false });
  const [shown, setShown] = reactExports.useState(() => autoTr && lang === "vi");
  const [tr, setTr] = reactExports.useState({});
  reactExports.useEffect(() => {
    const dialog = ref.current;
    if (dialog.showModal) dialog.showModal();
    else dialog.open = true;
    return () => dialog.close?.();
  }, []);
  reactExports.useEffect(() => {
    let alive = true;
    setLoad((old) => ({ state: "loading", data: old.data }));
    window.silver.workshopDetail({ modId: mod.id, force: nonce > 0 }).then((res) => {
      if (!alive) return;
      if (res?.ok) setLoad({ state: "ready", data: res.value });
      else setLoad({ state: "error" });
    }).catch(() => alive && setLoad({ state: "error" }));
    return () => {
      alive = false;
    };
  }, [mod.id, nonce]);
  reactExports.useEffect(() => {
    setShown(autoTr && lang === "vi");
  }, [lang, autoTr]);
  const raw = load.data;
  const data = reactExports.useMemo(() => raw?.source === "modulus" && raw.body.text.trim() === (mod.description || "").trim() ? { ...raw, body: { format: "text", text: "" } } : raw, [raw]);
  const origin = data?.origin;
  const title = lang === "vi" ? autoTr && mod.nameVi || mod.nameEn || mod.name : lang === "en" ? mod.nameEn || mod.name : mod.name;
  const desc = ((lang === "vi" ? autoTr && mod.descriptionVi || mod.descriptionEn || mod.description : lang === "en" ? mod.descriptionEn || mod.description : mod.description || mod.descriptionEn) || "").trim();
  const loc = globalThis.__SP_LOC(lang);
  const day = (v) => v ? new Date(v).toLocaleDateString(loc) : "";
  const num = (v) => Number(v || 0).toLocaleString(loc);
  const pick = (key) => {
    const own = data?.[key];
    return own?.length ? own : origin?.[key] || [];
  };
  const files = pick("files"), updates = pick("updates"), requirements = pick("requirements"), embeds = pick("embeds"), credits = pick("credits");
  const comments = data?.comments || [], originComments = origin?.comments || [];
  const commentsTotal = (data?.commentsTotal || 0) + (origin?.commentsTotal || 0);
  const nexusOnly = data?.source === "nexus";
  const stats = data?.stats || { views: 0, likes: 0, downloads: mod.downloadCount || 0, comments: 0 };
  const stat = (key) => stats[key] || origin?.stats?.[key] || 0;
  const shortcuts2 = ((lang === "zh" ? mod.hotkeys || mod.hotkeysEn : mod.hotkeysEn || mod.hotkeys) || "").split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  const gallery = spMergeImages([mod.imageUrl, ...mod.images || []].filter(Boolean), [...data?.images || [], ...origin?.images || []]).filter((i) => !failed2.includes(i.url));
  const current = Math.max(0, Math.min(index, gallery.length - 1));
  const step = (by) => setIndex((current + by + gallery.length) % gallery.length);
  const showImage = (url) => {
    const at = gallery.findIndex((i) => i.url === url);
    if (at >= 0) setIndex(at);
  };
  const tabs = [
    ["desc", t2("描述", "Mô tả"), null],
    files.length && ["files", t2("文件", "Tệp"), files.length],
    updates.length && ["log", t2("更新日志", "Nhật ký cập nhật"), updates.length],
    (commentsTotal || nexusOnly) && ["comments", t2("评论", "Bình luận"), commentsTotal || null],
    ["info", t2("信息", "Thông tin"), null]
  ].filter(Boolean);
  const active = tabs.some((x) => x[0] === tab) ? tab : "desc";
  const translatable = active === "desc" || active === "log" || active === "comments";
  const parts = reactExports.useMemo(() => translatable ? spDetailParts(data, active, desc) : [], [data, active, desc]);
  const foreign = reactExports.useMemo(() => {
    const sample = parts.map((p) => p.html ? String(p.value).replace(/<[^>]*>/g, "\n") : p.value).join("\n").split("\n").filter((l) => l.trim()).slice(0, 80);
    return sample.some((l) => spDetectLang(l) && spDetectLang(l) !== lang);
  }, [parts, lang]);
  const trKey = `${mod.id}|${active}|${lang}|${comments.length}|${originComments.length}|${data?.fetchedAt || ""}`;
  reactExports.useEffect(() => {
    if (!shown || !foreign || !data) return;
    const cached2 = SP_DETAIL_TR.get(trKey);
    if (cached2) {
      setTr((old) => ({ ...old, [trKey]: cached2 }));
      return;
    }
    let alive = true;
    setTr((old) => ({ ...old, [trKey]: "busy" }));
    spTranslateParts(parts, lang).then((values) => {
      if (SP_DETAIL_TR.size > 100) SP_DETAIL_TR.clear();
      SP_DETAIL_TR.set(trKey, values);
      if (alive) setTr((old) => ({ ...old, [trKey]: values }));
    }).catch(() => alive && setTr((old) => ({ ...old, [trKey]: "error" })));
    return () => {
      alive = false;
    };
  }, [shown, foreign, trKey]);
  const done = shown && Array.isArray(tr[trKey]) ? tr[trKey] : null;
  const value = (i, fallback) => done ? done[i] : fallback;
  const loadMore = async (fromOrigin) => {
    const key = fromOrigin ? "origin" : "main", page = more[key] + 1;
    setMore((old) => ({ ...old, busy: true }));
    const res = await window.silver.workshopComments({ modId: mod.id, page, origin: fromOrigin }).catch(() => null);
    setMore((old) => ({ ...old, busy: false, [key]: res?.ok ? page : old[key] }));
    if (!res?.ok) {
      useStore.getState().showToast("warn", t2("评论加载失败。", "Không tải được bình luận."), 2400);
      return;
    }
    setLoad((old) => {
      const next = { ...old.data }, target = fromOrigin ? { ...next.origin } : next;
      const seen = new Set(target.comments.map((c) => c.id));
      const fresh = res.value.comments.filter((c) => !seen.has(c.id));
      target.comments = [...target.comments, ...fresh];
      if (!fresh.length) target.commentsTotal = target.comments.length;
      if (fromOrigin) next.origin = target;
      return { ...old, data: next };
    });
  };
  const tabKeys = (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    e.stopPropagation();
    const at = tabs.findIndex((x) => x[0] === active);
    const next = tabs[(at + (e.key === "ArrowLeft" ? -1 : 1) + tabs.length) % tabs.length][0];
    setTab(next);
    e.currentTarget.parentNode.querySelector(`[data-tab="${next}"]`)?.focus();
  };
  const chip = (Icon2, count, label) => count > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { title: label, "aria-label": `${label}: ${num(count)}`, children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx(Icon2, { size: 13 }),
    num(count)
  ] });
  const originHeading = origin && /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: origin.source === "gamebanana" ? t2("GameBanana 原帖", "Bài gốc trên GameBanana") : t2("Nexus Mods 原帖", "Bài gốc trên Nexus Mods") });
  const commentList = (items, offset) => items.map((c, i) => /* @__PURE__ */ jsxRuntimeExports.jsxs("article", { className: "spd-comment" + (c.pinned ? " is-pinned" : ""), children: [
    c.avatar ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { className: "spd-avatar", src: c.avatar, alt: "", loading: "lazy", referrerPolicy: "no-referrer" }) : /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "spd-avatar", "data-ugc": true, children: (c.author || "?").slice(0, 1) }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("b", { "data-ugc": true, children: c.author }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: day(c.date) }),
        c.pinned && /* @__PURE__ */ jsxRuntimeExports.jsx(Pin, { size: 12 })
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(SpRichText, { html: value(offset + i, c.html), onImage: showImage }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("footer", { children: [
        c.likes > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Heart, { size: 12 }),
          num(c.likes)
        ] }),
        c.replies > 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: t2(`${c.replies} 条回复`, `${c.replies} trả lời`) })
      ] })
    ] })
  ] }, `${c.id}-${i}`));
  const moreButton = (source, fromOrigin) => source && source.source !== "nexus" && source.comments.length < source.commentsTotal && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-btn", disabled: more.busy, onClick: () => void loadMore(fromOrigin), children: t2("查看更多评论", "Xem thêm bình luận") });
  const fileCard = (f) => /* @__PURE__ */ jsxRuntimeExports.jsxs("article", { className: "spd-file", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("b", { "data-ugc": true, children: f.name }),
      f.version && /* @__PURE__ */ jsxRuntimeExports.jsx("em", { "data-ugc": true, children: "v" + f.version.replace(/^v/i, "") })
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-file-meta", children: [
      f.size > 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: formatModSize(f.size) }),
      f.date && /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: day(f.date) }),
      f.downloads > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx(Download, { size: 12 }),
        num(f.downloads)
      ] }),
      f.scan && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: `${t2("安全扫描", "Quét an toàn")}: ${f.scan}` })
    ] }),
    f.desc && /* @__PURE__ */ jsxRuntimeExports.jsx("p", { "data-ugc": true, children: f.desc }),
    f.md5 && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-md5", title: t2("点击复制", "Nhấp để sao chép"), onClick: () => void spCopy(f.md5, t2("已复制 MD5", "Đã sao chép MD5")), children: [
      "MD5 ",
      /* @__PURE__ */ jsxRuntimeExports.jsx("code", { children: f.md5 }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(Copy, { size: 12 })
    ] }),
    f.url && /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-btn", title: f.url, onClick: () => spOpenUrl(f.url), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(Download, { size: 13 }),
      t2("下载此文件", "Tải tệp này")
    ] })
  ] }, f.id || f.name);
  const skeleton = load.state === "loading" && !data && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spd-skeleton", role: "status", "aria-label": t2("正在加载详情…", "Đang tải chi tiết…"), children: [1, 2, 3, 4, 5].map((i) => /* @__PURE__ */ jsxRuntimeExports.jsx("i", {}, i)) });
  const problem = (load.state === "error" || data?.partial?.length > 0 && load.state === "ready") && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-error", role: "alert", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: load.state === "error" ? t2("无法加载详情。", "Không tải được chi tiết.") : t2("部分详情暂时无法加载。", "Một phần chi tiết chưa tải được.") }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-btn", onClick: () => setNonce((n) => n + 1), children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13 }),
      t2("重试", "Thử lại")
    ] })
  ] });
  let offset = 0;
  const logItems = active === "log" && updates.map((u, i) => {
    const at = i * 3, translated = done ? done[at + 1].split("\n") : null;
    return /* @__PURE__ */ jsxRuntimeExports.jsxs("article", { className: "spd-update", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("header", { children: [
        u.version && /* @__PURE__ */ jsxRuntimeExports.jsx("em", { "data-ugc": true, children: "v" + u.version.replace(/^v/i, "") }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("b", { "data-ugc": true, children: value(at, u.title) }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: day(u.date) })
      ] }),
      u.changes.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsx("ul", { children: u.changes.map((c, n) => /* @__PURE__ */ jsxRuntimeExports.jsxs("li", { children: [
        c.cat && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "spd-cat", "data-ugc": true, children: c.cat }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { "data-ugc": true, children: translated?.[n] ?? c.text })
      ] }, n)) }),
      /* @__PURE__ */ jsxRuntimeExports.jsx(SpRichText, { html: value(at + 2, u.html), onImage: showImage })
    ] }, `${u.date}-${i}`);
  });
  const labels2 = { quark: t2("夸克网盘下载", "Tải qua Quark"), "quark-backup": t2("夸克备用下载", "Tải bản dự phòng"), pikpak: t2("PikPak 下载", "Tải qua PikPak"), gamebanana: "GameBanana", nexus: "Nexus Mods" };
  return /* @__PURE__ */ jsxRuntimeExports.jsx(
    "dialog",
    {
      ref,
      className: "wd-view wd-silver spd" + (full ? " wd-full" : ""),
      "aria-label": t2("创意工坊 Mod 详情", "Chi tiết mod Workshop"),
      onCancel: (e) => {
        e.preventDefault();
        if (full) expand(false);
        else close();
      },
      onClick: (e) => {
        if (e.target === e.currentTarget) close();
      },
      onKeyDown: (e) => {
        if (e.target instanceof HTMLSelectElement || e.target.getAttribute?.("role") === "tab" || gallery.length < 2) return;
        if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
          e.preventDefault();
          step(e.key === "ArrowLeft" ? -1 : 1);
        }
      },
      children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-layout", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "wd-stage", children: gallery.length ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { className: "wd-image", type: "button", "aria-label": full ? t2("还原图片", "Thu về kích thước cũ") : t2("放大图片", "Phóng to ảnh"), onClick: () => expand(!full), children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: gallery[current].url, alt: title, referrerPolicy: "no-referrer", onError: () => {
              reject((old) => [...old, gallery[current].url]);
              expand(false);
            } }, gallery[current].url),
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: full ? /* @__PURE__ */ jsxRuntimeExports.jsx(Minimize2, { size: 17 }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Expand, { size: 17 }) })
          ] }),
          gallery[current].caption && /* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "spd-caption", "data-ugc": true, children: gallery[current].caption }),
          gallery.length > 1 && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "wd-prev", "aria-label": t2("上一张", "Ảnh trước"), onClick: () => step(-1), children: /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronLeft, { size: 22 }) }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "wd-next", "aria-label": t2("下一张", "Ảnh tiếp theo"), onClick: () => step(1), children: /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronRight, { size: 22 }) }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "wd-strip", children: gallery.map((item, i) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", "aria-label": `${t2("图片", "Ảnh")} ${i + 1}`, "aria-pressed": i === current, ref: (el) => {
              if (el && i === current) el.scrollIntoView?.({ block: "nearest", inline: "nearest" });
            }, onClick: () => setIndex(i), children: /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: item.url, alt: "", loading: "lazy", referrerPolicy: "no-referrer" }) }, item.url)) })
          ] })
        ] }) : /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-missing", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(ImageOff, { size: 36 }),
          t2("暂无预览图", "Chưa có ảnh")
        ] }) }),
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-side", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-head", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: spCatName(character || mod.characterName, lang) || t2("创意工坊", "Kho mod") }),
            /* @__PURE__ */ jsxRuntimeExports.jsx(LikeButton, { modId: mod.id, className: "ws-like is-modal" }),
            /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "wd-close", "aria-label": t2("关闭", "Đóng"), onClick: close, children: /* @__PURE__ */ jsxRuntimeExports.jsx(X, { size: 18 }) })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-title", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("h2", { "data-ugc": true, children: title }),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-meta", children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("b", { "data-ugc": true, children: "v" + (data?.version?.replace(/^v/i, "") || workshopVersion(mod)) }),
              (data?.author?.name || mod.author || origin?.author?.name) && /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { className: "spd-author", "data-ugc": true, children: [
                (data?.author?.avatar || origin?.author?.avatar) && /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: data?.author?.avatar || origin.author.avatar, alt: "", referrerPolicy: "no-referrer" }),
                data?.author?.name || mod.author || origin?.author?.name
              ] }),
              !!mod.fileSize && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: formatModSize(mod.fileSize) }),
              (data?.updated || mod.updatedAt) && /* @__PURE__ */ jsxRuntimeExports.jsx("time", { children: day(data?.updated || mod.updatedAt.replace(" ", "T")) })
            ] }),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-stats", children: [
              chip(Eye, stat("views"), t2("浏览", "Lượt xem")),
              chip(Heart, stat("likes"), t2("点赞", "Lượt thích")),
              chip(Download, stat("downloads"), t2("下载量", "Lượt tải")),
              chip(Users, commentsTotal || stat("comments"), t2("评论", "Bình luận")),
              [...data?.ratings || [], ...origin?.ratings || []].map((r, i) => /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "spd-rating", "data-ugc": true, children: r }, i))
            ] }),
            /* @__PURE__ */ jsxRuntimeExports.jsx(WorkshopSiblings, { mod, list, choose, t: t2 })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-tabbar", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsx("div", { role: "tablist", "aria-label": t2("Mod 详情", "Chi tiết mod"), children: tabs.map(([id, label, count]) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", role: "tab", "data-tab": id, "aria-selected": active === id, tabIndex: active === id ? 0 : -1, onClick: () => setTab(id), onKeyDown: tabKeys, children: [
              label,
              count ? /* @__PURE__ */ jsxRuntimeExports.jsx("small", { children: count }) : null
            ] }, id)) }),
            translatable && foreign && data && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-btn spd-translate", disabled: tr[trKey] === "busy", onClick: () => {
              if (tr[trKey] === "error") {
                setShown(false);
                setTr((old) => ({ ...old, [trKey]: void 0 }));
                setTimeout(() => setShown(true), 0);
              } else setShown(!shown);
            }, children: tr[trKey] === "busy" && shown ? t2("正在翻译…", "Đang dịch bài…") : tr[trKey] === "error" && shown ? t2("翻译失败，重试", "Dịch lỗi, thử lại") : shown ? t2("查看原文", "Xem bản gốc") : lang === "vi" ? "Dịch sang Tiếng Việt" : lang === "zh" ? "翻译为中文" : "Translate to English" })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-copy spd-panel", role: "tabpanel", tabIndex: 0, children: [
            problem,
            active === "desc" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
              !!shortcuts2.length && /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { className: "wd-shortcuts", "aria-label": t2("快捷键", "Phím tắt"), children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: t2("快捷键", "Phím tắt") }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("ul", { children: shortcuts2.map((line, i) => {
                  const pair = /^(.{1,60}?)[：:]\s*(.+)$/.exec(line);
                  return /* @__PURE__ */ jsxRuntimeExports.jsx("li", { "data-ugc": true, children: pair ? /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
                    /* @__PURE__ */ jsxRuntimeExports.jsx("kbd", { children: pair[1].trim() }),
                    /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: pair[2] })
                  ] }) : line }, i);
                }) })
              ] }),
              desc && /* @__PURE__ */ jsxRuntimeExports.jsx("p", { className: "spd-desc", "data-ugc": true, children: value(0, desc) }),
              skeleton,
              /* @__PURE__ */ jsxRuntimeExports.jsx(SpRichText, { html: value(1, spBodyHtml(data?.body)), onImage: showImage }),
              origin?.body?.text && originHeading,
              origin?.body?.text && /* @__PURE__ */ jsxRuntimeExports.jsx(SpRichText, { html: value(2, spBodyHtml(origin.body)), onImage: showImage }),
              embeds.map(spVideoId).filter(Boolean).map((id) => /* @__PURE__ */ jsxRuntimeExports.jsx(SpVideoCard, { id }, id)),
              requirements.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: t2("前置要求", "Yêu cầu") }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("ul", { children: requirements.map((r, i) => /* @__PURE__ */ jsxRuntimeExports.jsx("li", { "data-ugc": true, children: r.url ? /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-link", title: r.url, onClick: () => spOpenUrl(r.url), children: r.name }) : r.name }, i)) })
              ] }),
              !!mod.tags?.length && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "wd-tags", children: mod.tags.map((tag) => /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: spTagName(tag, lang) }, tag.id ?? tag.name)) }),
              /* @__PURE__ */ jsxRuntimeExports.jsx("small", { children: t2("站内下载会自动安装。使用网盘时，将压缩包或文件夹拖到「角色与皮肤」的对应角色卡片上。", "Tải trực tiếp sẽ tự cài. Nếu tải qua ổ đám mây, hãy kéo tệp nén hoặc thư mục vào đúng thẻ nhân vật ở mục Nhân vật & trang phục.") })
            ] }),
            active === "files" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
              files.filter((f) => !f.archived).map(fileCard),
              files.some((f) => f.archived) && /* @__PURE__ */ jsxRuntimeExports.jsxs("details", { className: "spd-archived", children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("summary", { children: t2(`旧版本文件（${files.filter((f) => f.archived).length}）`, `Tệp cũ đã lưu trữ (${files.filter((f) => f.archived).length})`) }),
                files.filter((f) => f.archived).map(fileCard)
              ] })
            ] }),
            active === "log" && logItems,
            active === "comments" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
              nexusOnly && !comments.length && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-hint", children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: t2("Nexus Mods 的评论请在网页上查看。", "Bình luận của Nexus Mods cần xem trên trang web.") }),
                /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-btn", onClick: () => spOpenUrl(data.pageUrl + "?tab=posts"), children: [
                  t2("在 Nexus 打开", "Mở trên Nexus"),
                  /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 13 })
                ] })
              ] }),
              commentList(comments, offset),
              moreButton(data, false),
              origin && originComments.length > 0 && originHeading,
              commentList(originComments, comments.length),
              moreButton(origin, true)
            ] }),
            active === "info" && /* @__PURE__ */ jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [
              skeleton,
              /* @__PURE__ */ jsxRuntimeExports.jsx("dl", { className: "spd-info", children: [
                [t2("作者", "Tác giả"), data?.author?.name || mod.author || origin?.author?.name],
                [t2("分类", "Phân loại"), spCategory(data?.category || origin?.category || mod.characterName, lang)],
                [t2("发布日期", "Ngày đăng"), day(data?.added || origin?.added)],
                [t2("更新日期", "Ngày cập nhật"), day(data?.updated || origin?.updated)],
                [t2("许可协议", "Giấy phép"), data?.license || origin?.license],
                [t2("订阅", "Người theo dõi"), stat("subscribers") || ""],
                [t2("感谢", "Lời cảm ơn"), stat("thanks") || ""],
                [t2("来源", "Nguồn"), [data?.source, origin?.source].filter(Boolean).map((id) => SP_SOURCE_NAMES[id] || id).join(" · ")],
                ["ID", [mod.id, mod.gbModId && `GameBanana ${mod.gbModId}`, mod.nexusModId && `Nexus ${mod.nexusModId}`].filter(Boolean).join(" · ")]
              ].filter((row) => row[1]).map(([k, v]) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("dt", { children: k }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("dd", { "data-ugc": true, children: v })
              ] }, k)) }),
              credits.length > 0 && /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: t2("鸣谢", "Ghi công") }),
                credits.map((c, i) => /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { "data-ugc": true, children: [
                  /* @__PURE__ */ jsxRuntimeExports.jsx("b", { children: c.group }),
                  /* @__PURE__ */ jsxRuntimeExports.jsx("ul", { children: c.people.map((p, n) => /* @__PURE__ */ jsxRuntimeExports.jsx("li", { children: p.role ? `${p.name} — ${p.role}` : p.name }, n)) })
                ] }, i))
              ] }),
              data?.pageUrl && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-link", "data-ugc": true, onClick: () => spOpenUrl(data.pageUrl), children: data.pageUrl })
            ] })
          ] }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-footer", children: [
            /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { children: [
              /* @__PURE__ */ jsxRuntimeExports.jsx("h3", { children: t2("选择下载方式", "Chọn nguồn tải") }),
              /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", onClick: () => open2(), children: [
                t2("打开原页面", "Mở trang gốc"),
                /* @__PURE__ */ jsxRuntimeExports.jsx(ExternalLink, { size: 13 })
              ] })
            ] }),
            /* @__PURE__ */ jsxRuntimeExports.jsxs("section", { children: [
              (mod.gbModUrl || mod.nexusModId) && /* @__PURE__ */ jsxRuntimeExports.jsx(DirectModBtn, { mod, detail: true }),
              mod.sources.filter((s) => !["quark", "quark-backup", "pikpak"].includes(s.id)).map((s) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", "data-service": s.id, title: labels2[s.id], "aria-label": labels2[s.id], "data-short": s.id === "gamebanana" ? "GameBanana" : "Nexus", onClick: () => open2(s), children: [
                /* @__PURE__ */ jsxRuntimeExports.jsx(CloudDownload, { size: 16 }),
                /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: labels2[s.id] })
              ] }, s.id))
            ] }),
            !mod.hasDirectInstall && !mod.sources.length && /* @__PURE__ */ jsxRuntimeExports.jsx("small", { children: t2("下载链接准备中，请稍后刷新。", "Liên kết tải đang được chuẩn bị. Vui lòng làm mới sau.") })
          ] })
        ] })
      ] })
    }
  );
}
