function spBbcodeToHtml(input) {
  let s = String(input || "");
  const hasBreaks = /<br\s*\/?>/i.test(s);
  s = hasBreaks ? s.replace(/\r?\n/g, "").replace(/<br\s*\/?>/gi, "\n") : s.replace(/\r\n/g, "\n");
  s = s.replace(/&(?!#?\w+;)/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const attr = (v) => String(v || "").trim().replace(/^["']|["']$/g, "").replace(/"/g, "&quot;");
  const video = (v) => {
    const text = v.trim().replace(/&amp;/gi, "&");
    return /^[\w-]{11}$/.test(text) ? text : spVideoId(text);
  };
  s = s.replace(/\[code\]([\s\S]*?)\[\/code\]/gi, (_, c) => `<pre><code>${c.replace(/\[/g, "&#91;")}</code></pre>`);
  s = s.replace(/\[youtube\]([\s\S]*?)\[\/youtube\]/gi, (all, v) => (video(v) ? `<iframe src="https://www.youtube.com/embed/${video(v)}"></iframe>` : all));
  s = s.replace(/\[img[^\]]*\]([\s\S]*?)\[\/img\]/gi, (_, u) => `<img src="${attr(u)}">`);
  s = s.replace(/\[url=([^\]]*)\]([\s\S]*?)\[\/url\]/gi, (_, u, text) => `<a href="${attr(u)}">${text}</a>`);
  s = s.replace(/\[url\]([\s\S]*?)\[\/url\]/gi, (_, u) => `<a href="${attr(u)}">${u}</a>`);
  const pairs = { b: "strong", i: "em", u: "u", s: "s", heading: "h4", quote: "blockquote", spoiler: "details" };
  const pairRe = /\[(?:(b|i|u|s|heading|quote|spoiler)(?:=[^\]]*)?|\/(b|i|u|s|heading|quote|spoiler))\]/gi;
  const isolatePairs = (item) => {
    const stack = [];
    let out = "", at = 0;
    for (const m of item.matchAll(pairRe)) {
      out += item.slice(at, m.index);
      if (m[1]) {
        const key = m[1].toLowerCase(), to = pairs[key];
        stack.push({ key, to });
        out += to === "details" ? "<details><summary>Spoiler</summary>" : `<${to}>`;
      } else {
        const key = m[2].toLowerCase();
        const idx = stack.map((x) => x.key).lastIndexOf(key);
        if (idx >= 0) {
          while (stack.length > idx) out += `</${stack.pop().to}>`;
        }
      }
      at = m.index + m[0].length;
    }
    out += item.slice(at);
    while (stack.length) out += `</${stack.pop().to}>`;
    return out;
  };
  const renderList = (ordered, body) => {
    const items = body.replace(/\[\/\*\]/g, "").split(/\[\*\]/).map((x) => x.trim()).filter(Boolean);
    const tag = ordered ? "ol" : "ul";
    return `<${tag}>${items.map((x) => `<li>${isolatePairs(x)}</li>`).join("")}</${tag}>`;
  };
  // Close inside-out so an inner terminator cannot end its parent's list.
  // Keep the previous flat behavior for unbalanced or unusually deep markup.
  const listStack = [], listParts = [];
  const appendListText = (v) => (listStack.length ? listStack[listStack.length - 1].parts : listParts).push(v);
  let listAt = 0, listOk = true;
  for (const m of s.matchAll(/\[(\/list|list(=[^\]]*)?)\]/gi)) {
    appendListText(s.slice(listAt, m.index));
    if (m[1][0] === "/") {
      if (!listStack.length) { listOk = false; break; }
      const top = listStack.pop();
      appendListText(renderList(top.ordered, top.parts.join("")));
    } else {
      if (listStack.length === 32) { listOk = false; break; }
      listStack.push({ ordered: Boolean(m[2]), parts: [] });
    }
    listAt = m.index + m[0].length;
  }
  if (listOk && !listStack.length) {
    listParts.push(s.slice(listAt));
    s = listParts.join("");
  } else {
    s = s.replace(/\[list(=[^\]]*)?\]([\s\S]*?)\[\/list\]/gi, (_, ordered, body) => renderList(ordered, body));
  }
  s = s.replace(/\[\*\]/g, "• ").replace(/\[\/\*\]/g, "").replace(/\[line\]/gi, "<hr>");
  for (const [from, to] of Object.entries(pairs)) {
    s = s.replace(new RegExp(`\\[${from}(?:=[^\\]]*)?\\]`, "gi"), to === "details" ? "<details><summary>Spoiler</summary>" : `<${to}>`);
    s = s.replace(new RegExp(`\\[\\/${from}\\]`, "gi"), `</${to}>`);
  }
  s = s.replace(/\[\/?(?:size|color|font|center|left|right|justify|indent)(?:=[^\]]*)?\]/gi, "");
  s = s.replace(/\n{3,}/g, "\n\n").replace(/\n*(<\/?(?:ul|ol|li|h4|blockquote|details|summary|hr|pre)[^>]*>)\n*/g, "$1").replace(/\n/g, "<br>");
  return s;
}
function spPlainHtml(text) {
  const escape = (value) => value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  // Match raw URLs before escaping, retaining balanced URL parentheses but
  // leaving surrounding unmatched closing punctuation in the surrounding text.
  const value = String(text || ""), urls = /https?:\/\//g, output = [];
  let at = 0, match;
  while ((match = urls.exec(value))) {
    let end = urls.lastIndex, depth = 0;
    for (; end < value.length; end++) {
      const ch = value[end];
      if (/[\s<>"'，。）]/.test(ch)) break;
      if (ch === "(") depth++;
      else if (ch === ")") {
        if (!depth) break;
        depth--;
      }
    }
    const url = value.slice(match.index, end), safe = escape(url);
    output.push(escape(value.slice(at, match.index)));
    output.push(spHttpUrl(url, false) ? `<a href="${safe}">${safe}</a>` : safe);
    at = urls.lastIndex = end;
  }
  output.push(escape(value.slice(at)));
  return output.join("").replace(/\r?\n/g, "<br>");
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
  const translated = res?.value?.text ?? res?.text;
  if (res?.ok !== true || typeof translated !== "string" || (text.trim() && !translated.trim())) {
    throw new Error("translate failed");
  }
  return translated;
}
const SP_TRANSLATION_LIMIT = 12000;
function spTranslationPieces(line) {
  const pieces = [];
  for (let start = 0; start < line.length; ) {
    let end = Math.min(line.length, start + SP_TRANSLATION_LIMIT);
    if (end < line.length) {
      // IPC accepts at most 12,000 characters; a conservative UTF-16 bound
      // also accommodates astral characters. Prefer a nearby word boundary.
      const before = line.charCodeAt(end - 1), after = line.charCodeAt(end);
      if (before >= 0xd800 && before <= 0xdbff && after >= 0xdc00 && after <= 0xdfff) end--;
      for (let split = end; split > start + SP_TRANSLATION_LIMIT / 2; split--) {
        if (/\s/.test(line[split - 1])) { end = split; break; }
      }
    }
    pieces.push(line.slice(start, end));
    start = end;
  }
  return pieces;
}
async function spTranslateLines(lines, targetLang, translate = spTranslateText, isActive = () => true) {
  const ensureActive = () => {
    if (!isActive()) throw new Error("translation canceled");
  };
  const request = async (text, from) => {
    ensureActive();
    const result = await translate(text, targetLang, from);
    ensureActive();
    if (typeof result !== "string" || !result.trim()) throw new Error("translate failed");
    return result;
  };
  ensureActive();
  const out = lines.slice(), langs = lines.map(spDetectLang), todo = lines.map((_, i) => i).filter((i) => lines[i].trim() && langs[i] && langs[i] !== targetLang).sort((a, b) => langs[a].localeCompare(langs[b]) || a - b);
  let failed = 0;
  const one = async (i) => {
    try {
      const source = lines[i];
      if (source.length <= SP_TRANSLATION_LIMIT) {
        const got = (await request(source, langs[i])).replace(/\r?\n/g, " ").trim();
        if (got) out[i] = got;
      } else {
        // A partially translated long line must never overwrite the tail.
        const translated = [];
        for (const piece of spTranslationPieces(source)) {
          const body = piece.trim();
          if (!body) { translated.push(piece); continue; }
          const at = piece.indexOf(body);
          const got = (await request(body, langs[i])).replace(/\r?\n/g, " ").trim();
          if (!got) throw new Error("empty long-line translation");
          translated.push(piece.slice(0, at) + got + piece.slice(at + body.length));
        }
        out[i] = translated.join("");
      }
    } catch {
      ensureActive();
      failed++;
    }
  };
  for (let at = 0; at < todo.length; ) {
    ensureActive();
    const batch = [];
    let size = 0;
    while (at < todo.length && (!batch.length || langs[todo[at]] === langs[batch[0]] && size + lines[todo[at]].length + 1 <= SP_TRANSLATION_LIMIT)) {
      size += lines[todo[at]].length + 1;
      batch.push(todo[at++]);
    }
    let got = null;
    if (batch.length > 1) {
      try {
        got = (await request(batch.map((i) => lines[i]).join("\n"), langs[batch[0]])).split(/\r?\n/);
      } catch {
        ensureActive();
      }
    }
    let pending = batch;
    if (got && got.length === batch.length) {
      pending = batch.filter((i, n) => {
        const row = got[n].trim();
        if (!row) return true;
        out[i] = row;
        return false;
      });
    }
    // A correctly sized but incomplete batch is not a successful row
    // translation. Retry only missing rows instead of discarding valid work.
    for (let k = 0; k < pending.length; k += 4) {
      ensureActive();
      await Promise.all(pending.slice(k, k + 4).map(one));
    }
  }
  ensureActive();
  if (todo.length && (failed >= todo.length || todo.every((i) => out[i] === lines[i]) && todo.some((i) => lines[i].trim().split(" ").length >= 4))) throw new Error("translate failed");
  return out;
}
function spHtmlUnits(html) {
  const doc = new DOMParser().parseFromString(String(html || ""), "text/html");
  const units = [];
  const skip = new Set(["pre", "code", "img", "iframe", "script", "style", "object", "svg", "template"]);
  const walk = (parent) => {
    for (const node of parent.childNodes) {
      if (node.nodeType === 3) {
        const raw = node.textContent || "";
        const text = raw.replace(/\s+/g, " ").trim();
        if (/\p{L}/u.test(text)) {
          units.push({ node, text, before: raw.match(/^\s*/)[0], after: raw.match(/\s*$/)[0] });
        }
      } else if (node.nodeType === 1 && !skip.has(node.tagName.toLowerCase())) {
        walk(node);
      }
    }
  };
  walk(doc.body);
  return {
    texts: units.map((u) => u.text),
    apply(next) {
      units.forEach((u, i) => {
        const translated = next[i];
        if (typeof translated === "string" && translated.trim() && translated !== u.text) {
          u.node.textContent = u.before + translated.trim() + u.after;
        }
      });
      return doc.body.innerHTML;
    }
  };
}
async function spTranslateParts(parts, targetLang, isActive = () => true) {
  if (!isActive()) throw new Error("translation canceled");
  const prepared = parts.map((p) => (p.html ? spHtmlUnits(p.value) : { texts: String(p.value || "").split("\n"), apply: (next) => next.join("\n") }));
  const flat = await spTranslateLines(prepared.flatMap((p) => p.texts), targetLang, spTranslateText, isActive);
  if (!isActive()) throw new Error("translation canceled");
  let at = 0;
  return prepared.map((p) => p.apply(flat.slice(at, (at += p.texts.length))));
}
const SP_RICH_TAGS = new Set(["p", "br", "h1", "h2", "h3", "h4", "h5", "h6", "strong", "b", "em", "i", "u", "s", "ul", "ol", "li", "code", "pre", "blockquote", "a", "img", "hr", "span", "div", "table", "thead", "tbody", "tr", "td", "th", "details", "summary"]);
const spHttpUrl = (v, onlyHttps) => {
  if (typeof v !== "string" || /[\u0000-\u001f\u007f]/.test(v)) return "";
  try {
    const u = new URL(v.trim());
    if (u.username || u.password) return "";
    return u.protocol === "https:" || !onlyHttps && u.protocol === "http:" ? u.href : "";
  } catch {
    return "";
  }
};
function spVideoId(v) {
  const safe = spHttpUrl(v, false);
  if (!safe) return "";
  const u = new URL(safe), host = u.hostname;
  if (u.port) return "";
  let id = "";
  if (host === "youtu.be") {
    id = /^\/([\w-]{11})\/?$/.exec(u.pathname)?.[1] || "";
  } else if (["youtube.com", "www.youtube.com", "m.youtube.com", "youtube-nocookie.com", "www.youtube-nocookie.com"].includes(host)) {
    if (u.pathname === "/watch") id = u.searchParams.get("v") || "";
    else id = /^\/(?:embed|shorts)\/([\w-]{11})\/?$/.exec(u.pathname)?.[1] || "";
  }
  return /^[\w-]{11}$/.test(id) ? id : "";
}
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
function spRichNodes(html, onImage, imageLabel = "View image") {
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
        const alt = node.getAttribute("alt") || "";
        if (src) {
          const props = { key, src, alt, loading: "lazy", decoding: "async", referrerPolicy: "no-referrer", onError: (e) => {
            e.currentTarget.hidden = true;
          } };
          if (onImage) Object.assign(props, {
            role: "button", tabIndex: 0, "aria-label": alt ? imageLabel + ": " + alt : imageLabel,
            onClick: () => onImage(src),
            onKeyDown: (e) => {
              if (e.key !== "Enter" && e.key !== " ") return;
              e.preventDefault();
              e.stopPropagation();
              onImage(src);
            }
          });
          out.push(reactExports.createElement("img", props));
        }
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
  const label = useT()("查看图片", "Xem ảnh");
  const nodes = reactExports.useMemo(() => spRichNodes(html, onImage, label), [html, onImage, label]);
  if (!html) return null;
  return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: `spd-rich ${className}`.trim(), "data-ugc": true, children: nodes });
}
function spGalleryKey(safe) {
  const u = new URL(safe);
  // Only known GameBanana preview paths use this thumbnail naming convention.
  if (["images.gamebanana.com", "files.gamebanana.com"].includes(u.hostname) && u.pathname.startsWith("/img/ss/mods/")) {
    u.pathname = u.pathname.replace(/\/\d+-\d+_([^/]+)$/, "/$1");
  }
  return u.href;
}
function spMergeImages(catalog, detail, failed = []) {
  const byKey = new Map();
  const rejected = new Set(Array.isArray(failed) ? failed.map((v) => spHttpUrl(v, true)) : []);
  const detailImages = Array.isArray(detail) ? detail : [];
  // An explicit, unambiguous thumbnail association identifies one picture
  // even across different hosts. Never infer an association from filenames.
  const primaries = new Set();
  const owners = new Map();
  for (const item of detailImages) {
    const full = spHttpUrl(item?.url, true);
    if (!full) continue;
    primaries.add(spGalleryKey(full));
    const thumb = spHttpUrl(item?.thumb, true);
    if (!thumb || thumb === full) continue;
    if (!owners.has(thumb)) owners.set(thumb, full);
    else if (owners.get(thumb) !== full) owners.set(thumb, "");
  }
  const items = [
    ...(Array.isArray(catalog) ? catalog : []).map((url) => {
      const thumb = spHttpUrl(url, true);
      const full = thumb && owners.get(thumb);
      return full && !primaries.has(spGalleryKey(thumb)) ? { url: full, thumb } : { url: thumb };
    }),
    ...detailImages
  ];
  for (const item of items) {
    const primary = spHttpUrl(item?.url, true);
    const thumb = spHttpUrl(item?.thumb, true);
    if (!primary && !thumb) continue;
    const key = spGalleryKey(primary || thumb);
    const entry = byKey.get(key) || { url: "", caption: "", rank: -1 };
    if (!entry.caption && typeof item.caption === "string") entry.caption = item.caption;
    const offer = (url, rank) => {
      if (url && !rejected.has(url) && rank > entry.rank) {
        entry.url = url;
        entry.rank = rank;
      }
    };
    // The detail API supplies an explicit thumbnail, which may use an
    // entirely different path. Preserve it even with no catalog preview.
    offer(thumb, 0);
    offer(primary, primary === key ? 2 : 1);
    byKey.set(key, entry);
  }
  return Array.from(byKey.values()).filter((entry) => entry.url).map(({ url, caption }) => ({ url, caption }));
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
const spDetailRecord = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
// Cache only completed translations of the exact displayed source. Bound both
// entry count and retained UTF-16 units (including keys and array overhead).
const SP_DETAIL_CACHE_ENTRIES = 100;
const SP_DETAIL_CACHE_UNITS = 1000000;
let spDetailCacheUnits = 0;
function spDetailCacheGet(key) {
  const entry = SP_DETAIL_TR.get(key);
  if (!entry) return null;
  SP_DETAIL_TR.delete(key);
  SP_DETAIL_TR.set(key, entry);
  return entry.values;
}
function spDetailCachePut(key, values) {
  const cost = key.length + values.reduce((n, value) => n + value.length + 16, 0);
  const previous = SP_DETAIL_TR.get(key);
  if (previous) {
    SP_DETAIL_TR.delete(key);
    spDetailCacheUnits -= previous.cost;
  }
  if (cost > SP_DETAIL_CACHE_UNITS) return;
  while (SP_DETAIL_TR.size >= SP_DETAIL_CACHE_ENTRIES || spDetailCacheUnits + cost > SP_DETAIL_CACHE_UNITS) {
    const oldest = SP_DETAIL_TR.keys().next().value;
    const entry = SP_DETAIL_TR.get(oldest);
    SP_DETAIL_TR.delete(oldest);
    spDetailCacheUnits -= entry.cost;
  }
  SP_DETAIL_TR.set(key, { values, cost });
  spDetailCacheUnits += cost;
}
const spDetailText = (v) => typeof v === "string" ? v : "";
const spDetailNum = (v) => typeof v === "number" && Number.isSafeInteger(v) && v >= 0 ? v : 0;
const spDetailStrings = (v) => Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
const spDetailRows = (v, map) => Array.isArray(v) ? v.filter(spDetailRecord).map(map).filter(Boolean) : [];
const spCommentRow = (c) => {
  if (!Number.isSafeInteger(c.id) || c.id <= 0 || typeof c.html !== "string") return null;
  return { ...c, author: spDetailText(c.author), avatar: spDetailText(c.avatar),
    date: spDetailText(c.date), likes: spDetailNum(c.likes), replies: spDetailNum(c.replies), pinned: c.pinned === true };
};
const spUniqueComments = (comments) => {
  const seen = new Set();
  return comments.filter((c) => {
    if (seen.has(c.id)) return false;
    seen.add(c.id);
    return true;
  });
};
function spDetailPayload(v, allowOrigin = true) {
  if (!spDetailRecord(v) || !["modulus", "gamebanana", "nexus"].includes(v.source)) return null;
  const comments = spUniqueComments(spDetailRows(v.comments, spCommentRow));
  const normalized = {
    ...v,
    body: { format: ["html", "bbcode", "text"].includes(v.body?.format) ? v.body.format : "text", text: spDetailText(v.body?.text) },
    author: { name: spDetailText(v.author?.name), avatar: spDetailText(v.author?.avatar) },
    category: spDetailText(v.category), version: spDetailText(v.version), license: spDetailText(v.license),
    pageUrl: spDetailText(v.pageUrl), added: spDetailText(v.added), updated: spDetailText(v.updated), fetchedAt: spDetailText(v.fetchedAt),
    partial: spDetailStrings(v.partial), ratings: spDetailStrings(v.ratings), embeds: spDetailStrings(v.embeds),
    images: spDetailRows(v.images, (i) => {
      const url = spDetailText(i.url), thumb = spDetailText(i.thumb);
      return url || thumb ? { url, thumb, caption: spDetailText(i.caption) } : null;
    }),
    files: spDetailRows(v.files, (f) => ({
      ...f, id: typeof f.id === "string" ? f.id : spDetailNum(f.id), name: spDetailText(f.name), version: spDetailText(f.version),
      size: spDetailNum(f.size), date: spDetailText(f.date), downloads: spDetailNum(f.downloads),
      scan: spDetailText(f.scan), desc: spDetailText(f.desc), md5: spDetailText(f.md5), url: spDetailText(f.url), archived: f.archived === true
    })),
    updates: spDetailRows(v.updates, (u) => ({
      version: spDetailText(u.version), title: spDetailText(u.title), date: spDetailText(u.date), html: spDetailText(u.html),
      changes: spDetailRows(u.changes, (c) => ({ text: spDetailText(c.text), cat: spDetailText(c.cat) }))
    })),
    requirements: spDetailRows(v.requirements, (r) => ({ name: spDetailText(r.name), url: spDetailText(r.url) })),
    credits: spDetailRows(v.credits, (c) => ({
      group: spDetailText(c.group), people: spDetailRows(c.people, (p) => ({ name: spDetailText(p.name), role: spDetailText(p.role) }))
    })),
    comments,
    commentsTotal: Math.max(comments.length, spDetailNum(v.commentsTotal)),
    commentsPage: Math.max(1, spDetailNum(v.commentsPage)),
    stats: spDetailRecord(v.stats) ? Object.fromEntries(["views", "likes", "downloads", "comments", "subscribers", "thanks"].map((k) => [k, spDetailNum(v.stats[k])])) : void 0,
    origin: allowOrigin ? spDetailPayload(v.origin, false) : null
  };
  return normalized;
}
function spDetailLoadResult(old, res) {
  const payload = res?.ok === true ? spDetailPayload(res.value) : null;
  return payload ? { state: "ready", data: payload } : { ...old, state: "error" };
}
function spAppendCommentPage(target, res, expected) {
  const v = res?.value;
  if (res?.ok !== true || !spDetailRecord(v) || v.commentsPage !== expected ||
      expected !== target.commentsPage + 1 || !Array.isArray(v.comments) ||
      !Number.isSafeInteger(v.commentsTotal) || v.commentsTotal < 0) return null;
  const rows = spDetailRows(v.comments, spCommentRow);
  // An inconsistent response is retryable, not a signal to hide the button.
  if (rows.length !== v.comments.length || (!rows.length && v.commentsTotal > target.comments.length)) return null;
  const comments = spUniqueComments([...target.comments, ...rows]);
  return { ...target, comments, commentsPage: expected, commentsTotal: Math.max(comments.length, v.commentsTotal) };
}
function spDetailParts(data, tab, desc) {
  if (tab === "desc") return [{ value: desc }, { html: true, value: spBodyHtml(data?.body) }, { html: true, value: spBodyHtml(data?.origin?.body) }];
  if (tab === "log") return (data?.updates?.length ? data.updates : data?.origin?.updates || []).flatMap((u) => [{ value: u.title }, { value: u.changes.map((c) => c.text.replace(/\n/g, " ")).join("\n") }, { html: true, value: u.html }]);
  return [...data?.comments || [], ...data?.origin?.comments || []].map((c) => ({ html: true, value: c.html }));
}
function spDetailTabTarget(tabs, active, key) {
  if (!tabs.length) return "";
  if (key === "Home") return tabs[0][0];
  if (key === "End") return tabs[tabs.length - 1][0];
  if (key !== "ArrowLeft" && key !== "ArrowRight") return "";
  const at = Math.max(0, tabs.findIndex((x) => x[0] === active));
  return tabs[(at + (key === "ArrowLeft" ? -1 : 1) + tabs.length) % tabs.length][0];
}
function SpWorkshopDetail({ mod, list, character, choose, close, open: open2 }) {
  const t2 = useT();
  const lang = useStore((s) => s.lang);
  const autoTr = useWorkshop((s) => s.autoTranslate);
  const ref = reactExports.useRef(null);
  const [index, setIndex] = reactExports.useState(0);
  const [full, expand] = reactExports.useState(false);
  const [failed2, reject] = reactExports.useState([]);
  const [inlineMedia, setInlineMedia] = reactExports.useState([]);
  const [tab, setTab] = reactExports.useState("desc");
  const [load, setLoad] = reactExports.useState({ state: "loading" });
  const [nonce, setNonce] = reactExports.useState(0);
  const [more, setMore] = reactExports.useState({ busy: false });
  const paging = reactExports.useRef({ generation: 0, pending: false });
  const [translationView, setTranslationView] = reactExports.useState(() => ({ lang, autoTr, shown: !!(autoTr && lang === "vi") }));
  // The manual toggle belongs to its language/preferences. Compute the new
  // default during render, before any effects can schedule another request.
  const shown = translationView.lang === lang && translationView.autoTr === autoTr ? translationView.shown : !!(autoTr && lang === "vi");
  const setShown = (next) => setTranslationView({ lang, autoTr, shown: !!next });
  const [tr, setTr] = reactExports.useState({ key: "", value: void 0 });
  const [trAttempt, setTrAttempt] = reactExports.useState(0);
  reactExports.useEffect(() => {
    const dialog = ref.current;
    if (dialog.showModal) dialog.showModal();
    else dialog.open = true;
    return () => dialog.close?.();
  }, []);
  reactExports.useEffect(() => {
    let alive = true;
    const generation = ++paging.current.generation;
    paging.current.pending = false;
    setMore({ busy: false });
    setLoad((old) => ({ ...old, state: "loading" }));
    Promise.resolve().then(() => alive ? window.silver.workshopDetail({ modId: mod.id, force: nonce > 0 }) : null).then((res) => {
      if (alive) setLoad((old) => spDetailLoadResult(old, res));
    }).catch(() => alive && setLoad((old) => spDetailLoadResult(old, null)));
    return () => {
      alive = false;
      if (generation === paging.current.generation) paging.current.generation++;
    };
  }, [mod.id, nonce]);
  reactExports.useEffect(() => {
    setTranslationView((old) => old.lang === lang && old.autoTr === autoTr ? old : { lang, autoTr, shown: !!(autoTr && lang === "vi") });
  }, [lang, autoTr]);
  const raw = load.data;
  const data = reactExports.useMemo(() => raw?.source === "modulus" && raw.body.text.trim() === (mod.description || "").trim() ? { ...raw, body: { format: "text", text: "" } } : raw, [raw, mod.description]);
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
  const gallery = reactExports.useMemo(() => spMergeImages(
    [mod.imageUrl, ...(Array.isArray(mod.images) ? mod.images : [])],
    [...data?.images || [], ...origin?.images || [], ...inlineMedia], failed2
  ), [mod.imageUrl, mod.images, data?.images, origin?.images, inlineMedia, failed2]);
  const current = Math.max(0, Math.min(index, gallery.length - 1));
  const step = (by) => {
    if (gallery.length > 1) setIndex((current + by + gallery.length) % gallery.length);
  };
  const showImage = reactExports.useMemo(() => (url) => {
    const safe = spHttpUrl(url, true);
    if (!safe) return;
    const key = spGalleryKey(safe);
    const at = gallery.findIndex((i) => spGalleryKey(i.url) === key);
    if (at >= 0) setIndex(at);
    else if (!failed2.includes(safe)) {
      setInlineMedia((old) => old.some((i) => spGalleryKey(i.url) === key) ? old : [...old, { url: safe, caption: "" }]);
      setIndex(gallery.length);
    }
  }, [gallery, failed2]);
  const tabs = [
    ["desc", t2("描述", "Mô tả"), null],
    files.length && ["files", t2("文件", "Tệp"), files.length],
    updates.length && ["log", t2("更新日志", "Nhật ký cập nhật"), updates.length],
    (commentsTotal || nexusOnly) && ["comments", t2("评论", "Bình luận"), commentsTotal || null],
    ["info", t2("信息", "Thông tin"), null]
  ].filter(Boolean);
  const active = tabs.some((x) => x[0] === tab) ? tab : "desc";
  // If refreshed metadata removes the current tab, do not resurrect the old
  // selection when a subsequent refresh makes that tab available again.
  reactExports.useEffect(() => {
    if (tab !== active) setTab(active);
  }, [tab, active]);
  const tabPrefix = "silver-workshop-" + String(mod.id);
  const panelId = tabPrefix + "-panel";
  const tabId = (id) => tabPrefix + "-tab-" + id;
  const translatable = active === "desc" || active === "log" || active === "comments";
  const parts = reactExports.useMemo(() => translatable ? spDetailParts(data, active, desc) : [], [data, active, desc]);
  const foreign = reactExports.useMemo(() => {
    const sample = parts.map((p) => p.html ? String(p.value).replace(/<[^>]*>/g, "\n") : p.value).join("\n").split("\n").filter((l) => l.trim()).slice(0, 80);
    return sample.some((l) => spDetectLang(l) && spDetectLang(l) !== lang);
  }, [parts, lang]);
  // A failed detail fetch must not make the available catalog description
  // untranslatable. Keep its cached translation distinct from fuller detail.
  const catalogOnly = !data && load.state === "error" && active === "desc" && !!desc;
  const canTranslate = translatable && foreign && !!(data || catalogOnly);
  const detailKind = data ? "detail" : "catalog";
  const trKey = reactExports.useMemo(() => JSON.stringify([mod.id, active, lang, detailKind,
    parts.map((part) => [!!part.html, String(part.value ?? "")])]), [mod.id, active, lang, detailKind, parts]);
  const trValue = tr.key === trKey ? tr.value : void 0;
  reactExports.useEffect(() => {
    if (!shown || !canTranslate) {
      // Do not retain translation arrays from old tabs/documents in dialog state.
      setTr((old) => old.key === trKey || !old.key ? old : { key: "", value: void 0 });
      return;
    }
    if (Array.isArray(trValue)) return;
    const cached = spDetailCacheGet(trKey);
    if (cached) {
      setTr({ key: trKey, value: cached });
      return;
    }
    let alive = true;
    setTr({ key: trKey, value: "busy" });
    spTranslateParts(parts, lang, () => alive).then((values) => {
      if (!alive) return;
      spDetailCachePut(trKey, values);
      setTr({ key: trKey, value: values });
    }).catch(() => alive && setTr({ key: trKey, value: "error" }));
    return () => {
      alive = false;
    };
  }, [shown, canTranslate, trKey, trAttempt]);
  const done = shown && Array.isArray(trValue) ? trValue : null;
  const value = (i, fallback) => typeof done?.[i] === "string" ? done[i] : fallback;
  const loadMore = async (fromOrigin) => {
    const target = fromOrigin ? data?.origin : data;
    if (!target || load.state === "loading" || paging.current.pending || target.commentsPage >= 500) return;
    const page = target.commentsPage + 1, generation = paging.current.generation;
    paging.current.pending = true;
    setMore({ busy: true });
    let res;
    try {
      res = await window.silver.workshopComments({ modId: mod.id, page, origin: fromOrigin });
    } catch {
      res = null;
    }
    if (generation !== paging.current.generation) return;
    paging.current.pending = false;
    setMore({ busy: false });
    const merged = spAppendCommentPage(target, res, page);
    if (!merged) {
      useStore.getState().showToast("warn", t2("评论加载失败。", "Không tải được bình luận."), 2400);
      return;
    }
    setLoad((old) => {
      if (old.data !== raw) return old;
      return { ...old, data: fromOrigin ? { ...old.data, origin: merged } : { ...old.data, ...merged, body: old.data.body } };
    });
  };
  const tabKeys = (e) => {
    const next = spDetailTabTarget(tabs, active, e.key);
    if (!next) return;
    e.preventDefault();
    e.stopPropagation();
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
  const moreButton = (source, fromOrigin) => source && source.source !== "nexus" && source.commentsPage < 500 && source.comments.length < source.commentsTotal && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-btn", disabled: more.busy || load.state === "loading", onClick: () => void loadMore(fromOrigin), children: t2("查看更多评论", "Xem thêm bình luận") });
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
  const busyStatus = load.state === "loading" && data ? t2("正在重新加载详情…", "Đang tải lại chi tiết…") :
      more.busy ? t2("正在加载评论…", "Đang tải bình luận…") : "";
  const skeleton = load.state === "loading" && !data && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spd-skeleton", role: "status", "aria-label": t2("正在加载详情…", "Đang tải chi tiết…"), children: [1, 2, 3, 4, 5].map((i) => /* @__PURE__ */ jsxRuntimeExports.jsx("i", {}, i)) });
  const problem = (load.state === "error" || data?.partial?.length > 0 && load.state === "ready") && /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "spd-error", role: "alert", children: [
    /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: load.state === "error" ? t2("无法加载详情。", "Không tải được chi tiết.") : t2("部分详情暂时无法加载。", "Một phần chi tiết chưa tải được.") }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", className: "spd-btn", onClick: () => { paging.current.generation++; setNonce((n) => n + 1); }, children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx(RefreshCw, { size: 13 }),
      t2("重试", "Thử lại")
    ] })
  ] });
  let offset = 0;
  const logItems = active === "log" && updates.map((u, i) => {
    const at = i * 3, translated = typeof done?.[at + 1] === "string" ? done[at + 1].split("\n") : null;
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
            /* @__PURE__ */ jsxRuntimeExports.jsx("div", { role: "tablist", "aria-orientation": "horizontal", "aria-label": t2("Mod 详情", "Chi tiết mod"), children: tabs.map(([id, label, count]) => /* @__PURE__ */ jsxRuntimeExports.jsxs("button", { type: "button", role: "tab", id: tabId(id), "aria-controls": panelId, "data-tab": id, "aria-selected": active === id, tabIndex: active === id ? 0 : -1, onClick: () => setTab(id), onKeyDown: tabKeys, children: [
              label,
              count ? /* @__PURE__ */ jsxRuntimeExports.jsx("small", { children: count }) : null
            ] }, id)) }),
            canTranslate && /* @__PURE__ */ jsxRuntimeExports.jsx("button", { type: "button", className: "spd-btn spd-translate", disabled: trValue === "busy", onClick: () => {
              if (trValue === "error") {
                setTr({ key: trKey, value: void 0 });
                setShown(true);
                setTrAttempt((n) => n + 1);
              } else setShown(!shown);
            }, children: trValue === "busy" && shown ? t2("正在翻译…", "Đang dịch bài…") : trValue === "error" && shown ? t2("翻译失败，重试", "Dịch lỗi, thử lại") : shown ? t2("查看原文", "Xem bản gốc") : lang === "vi" ? "Dịch sang Tiếng Việt" : lang === "zh" ? "翻译为中文" : "Translate to English" })
          ] }),
          busyStatus && /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "spd-hint", role: "status", children: busyStatus }),
          /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "wd-copy spd-panel", role: "tabpanel", id: panelId, "aria-labelledby": tabId(active),
            "aria-busy": load.state === "loading" || more.busy || (shown && trValue === "busy"), tabIndex: 0, children: [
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
