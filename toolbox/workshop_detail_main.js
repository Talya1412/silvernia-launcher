const _wdCache = new Map();
const _wdArr = (v, max = 100) => (Array.isArray(v) ? v.slice(0, max) : []);
const _wdStr = (v, max = 4000) => (typeof v === "string" || typeof v === "number" ? String(v).slice(0, max) : "");
const _wdNum = (v) => { const n = Number(v); return Number.isFinite(n) && n > 0 ? n : 0; };
const _wdUrl = (v) => { try { const u = new URL(String(v || "")); return u.protocol === "https:" ? u.href : ""; } catch { return ""; } };
const _wdIso = (v) => {
  if (!v) return "";
  const d = typeof v === "number" ? new Date(v * 1000) : new Date(String(v).replace(" ", "T"));
  return Number.isNaN(d.getTime()) ? "" : d.toISOString();
};
const _wdEntities = (v) => v.replace(/&nbsp;/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&#0?39;/g, "'").replace(/&quot;/g, '"').replace(/&amp;/g, "&");
const _wdText = (v) => _wdEntities(_wdStr(v, 20000).replace(/<br\s*\/?>/gi, "\n").replace(/<\/(p|li|h\d|div)>/gi, "\n").replace(/<[^>]*>/g, "")).replace(/\n{3,}/g, "\n\n").trim();
const _wdPlainHtml = (v) => _wdStr(v, 20000).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\r?\n/g, "<br>");
const _wdEmpty = (source, pageUrl) => ({
  source, pageUrl: _wdUrl(pageUrl), fetchedAt: new Date().toISOString(), partial: [], title: "",
  author: { name: "", avatar: "", url: "", title: "" }, category: "", version: "", license: "",
  stats: { views: 0, likes: 0, downloads: 0, comments: 0, subscribers: 0, thanks: 0 }, added: "", updated: "", ratings: [],
  images: [], body: { format: "text", text: "" }, files: [], updates: [], requirements: [], embeds: [], credits: [],
  comments: [], commentsTotal: 0, commentsPage: 1
});
const _wdGet = async (url, init = {}, force = false) => {
  const key = `${url}|${init.body || ""}`, hit = _wdCache.get(key);
  if (hit && !force && Date.now() - hit.at < 6e5) return hit.data;
  try {
    const res = await fetch(url, { ...init, headers: { "User-Agent": "SilverniaLauncher (+https://github.com/Talya1412/silvernia-launcher)", Accept: "application/json", ...init.headers }, signal: AbortSignal.timeout(15000) });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    let size = 0;
    const chunks = [];
    for await (const chunk of res.body) {
      size += chunk.length;
      if (size > 4194304) throw new Error("response too large");
      chunks.push(chunk);
    }
    const data = JSON.parse(Buffer.concat(chunks).toString("utf8"));
    _wdCache.delete(key);
    _wdCache.set(key, { at: Date.now(), data });
    while (_wdCache.size > 60) _wdCache.delete(_wdCache.keys().next().value);
    return data;
  } catch (e) {
    if (hit) return hit.data;
    throw e;
  }
};
const _wdPart = async (out, name, run) => {
  try { await run(); } catch { out.partial.push(name); }
};
const _wdGbFile = (f, archived) => ({
  id: _wdNum(f?._idRow), name: _wdStr(f?._sFile, 200), version: _wdStr(f?._sVersion, 60), size: _wdNum(f?._nFilesize), date: _wdIso(f?._tsDateAdded),
  downloads: _wdNum(f?._nDownloadCount), desc: _wdText(f?._sDescription), md5: _wdStr(f?._sMd5Checksum, 64),
  scan: [f?._sAnalysisResult, f?._sAvResult].map((v) => _wdStr(v, 40)).filter(Boolean).join(" · "), archived, category: "", url: _wdUrl(f?._sDownloadUrl)
});
const _wdGbProfile = (out, p) => {
  if (!p || typeof p !== "object" || !p._sName) throw new Error("invalid profile");
  const who = p._aSubmitter || {};
  out.title = _wdStr(p._sName, 300);
  out.author = { name: _wdStr(who._sName, 100), avatar: _wdUrl(who._sAvatarUrl), url: _wdUrl(who._sProfileUrl), title: _wdStr(who._sUserTitle, 80) };
  out.category = _wdStr(p._aCategory?._sName, 100);
  out.version = _wdStr(p._sVersion, 60);
  out.license = _wdText(p._sLicense);
  out.stats = { views: _wdNum(p._nViewCount), likes: _wdNum(p._nLikeCount), downloads: _wdNum(p._nDownloadCount), comments: _wdNum(p._nPostCount), subscribers: _wdNum(p._nSubscriberCount), thanks: _wdNum(p._nThanksCount) };
  out.added = _wdIso(p._tsDateAdded);
  out.updated = _wdIso(p._tsDateUpdated || p._tsDateModified);
  out.ratings = Object.values(p._aContentRatings || {}).slice(0, 10).map((v) => _wdStr(v, 80)).filter(Boolean);
  out.images = _wdArr(p._aPreviewMedia?._aImages, 40).map((i) => ({ url: _wdUrl(`${i?._sBaseUrl}/${i?._sFile}`), thumb: _wdUrl(`${i?._sBaseUrl}/${i?._sFile220 || i?._sFile}`), caption: _wdText(i?._sCaption) })).filter((i) => i.url);
  out.body = { format: "html", text: _wdStr(p._sText, 100000) };
  out.files = [..._wdArr(p._aFiles, 50).map((f) => _wdGbFile(f, false)), ..._wdArr(p._aArchivedFiles, 50).map((f) => _wdGbFile(f, true))];
  out.requirements = _wdArr(p._aRequirements, 30).map((r) => ({ name: _wdStr(r?.[0], 200), url: _wdUrl(r?.[1]) })).filter((r) => r.name);
  out.embeds = _wdArr(p._aEmbeddedMedia, 20).map(_wdUrl).filter(Boolean);
  out.credits = _wdArr(p._aCredits, 20).map((c) => ({ group: _wdStr(c?._sGroupName, 120), people: _wdArr(c?._aAuthors, 40).map((a) => ({ name: _wdStr(a?._sName, 100), role: _wdStr(a?._sRole, 120) })) }));
};
const _wdGbUpdates = (data) => _wdArr(data?._aRecords, 20).map((u) => ({
  title: _wdStr(u?._sName, 200), version: _wdStr(u?._sVersion, 60), date: _wdIso(u?._tsDateAdded), html: _wdStr(u?._sText, 20000),
  changes: _wdArr(u?._aChangeLog, 60).map((c) => ({ cat: _wdStr(c?.cat, 40), text: _wdText(c?.text) }))
}));
const _wdGbComments = (out, data, page) => {
  out.comments = _wdArr(data?._aRecords, 30).map((c) => ({
    id: _wdNum(c?._idRow), author: _wdStr(c?._aPoster?._sName, 100), avatar: _wdUrl(c?._aPoster?._sAvatarUrl), date: _wdIso(c?._tsDateAdded),
    html: _wdStr(c?._sText, 12000), likes: _wdNum(c?._nStampScore), replies: _wdNum(c?._nReplyCount), pinned: _wdNum(c?._iPinLevel) > 0
  }));
  out.commentsTotal = _wdNum(data?._aMetadata?._nRecordCount);
  out.commentsPage = page;
};
const _wdGbPosts = (id, page, force) => _wdGet(`https://gamebanana.com/apiv11/Mod/${id}/Posts?_nPage=${page}&_nPerpage=15&_sSort=popular`, {}, force);
const _wdGamebanana = async (id, force) => {
  const out = _wdEmpty("gamebanana", `https://gamebanana.com/mods/${id}`), base = `https://gamebanana.com/apiv11/Mod/${id}`;
  await Promise.all([
    _wdPart(out, "profile", async () => _wdGbProfile(out, await _wdGet(`${base}/ProfilePage`, {}, force))),
    _wdPart(out, "updates", async () => { out.updates = _wdGbUpdates(await _wdGet(`${base}/Updates?_nPage=1&_nPerpage=20`, {}, force)); }),
    _wdPart(out, "comments", async () => _wdGbComments(out, await _wdGbPosts(id, 1, force), 1))
  ]);
  return out;
};
const _WD_NEXUS_QUERY = "query($id:ID!,$game:ID!){mod(modId:$id,gameId:$game){name summary description endorsements downloads version author uploader{name avatar} category createdAt updatedAt adultContent pictureUrl modRequirements{nexusRequirements{nodes{modName modId notes url}}}} modFiles(modId:$id,gameId:$game){fileId name version category description sizeInBytes date totalDownloads changelogText}}";
const _wdNexusData = (out, data, id) => {
  const mod = data?.data?.mod;
  if (!mod) throw new Error("invalid profile");
  out.title = _wdStr(mod.name, 300);
  out.author = { name: _wdStr(mod.uploader?.name || mod.author, 100), avatar: _wdUrl(mod.uploader?.avatar), url: "", title: "" };
  out.category = _wdStr(mod.category, 100);
  out.version = _wdStr(mod.version, 60);
  out.stats.likes = _wdNum(mod.endorsements);
  out.stats.downloads = _wdNum(mod.downloads);
  out.added = _wdIso(mod.createdAt);
  out.updated = _wdIso(mod.updatedAt);
  out.ratings = mod.adultContent ? ["18+"] : [];
  out.images = _wdUrl(mod.pictureUrl) ? [{ url: _wdUrl(mod.pictureUrl), thumb: _wdUrl(mod.pictureUrl), caption: "" }] : [];
  out.body = { format: "bbcode", text: _wdStr(mod.description || mod.summary, 100000) };
  const files = _wdArr(data.data.modFiles, 60);
  out.files = files.map((f) => ({
    id: _wdNum(f?.fileId), name: _wdStr(f?.name, 200), version: _wdStr(f?.version, 60), size: _wdNum(f?.sizeInBytes), date: _wdIso(f?.date),
    downloads: _wdNum(f?.totalDownloads), desc: _wdText(String(f?.description || "").replace(/\[[^\]]*\]/g, "")), md5: "", scan: "",
    archived: /OLD_VERSION|ARCHIVED|REMOVED/i.test(String(f?.category)), category: _wdStr(f?.category, 40),
    url: `https://www.nexusmods.com/silverpalace/mods/${id}?tab=files&file_id=${_wdNum(f?.fileId)}`
  })).sort((a, b) => b.date.localeCompare(a.date));
  out.updates = files.map((f) => ({
    title: _wdStr(f?.name, 200), version: _wdStr(f?.version, 60), date: _wdIso(f?.date), html: "",
    changes: (Array.isArray(f?.changelogText) ? f.changelogText : f?.changelogText ? [f.changelogText] : []).slice(0, 60).map((text) => ({ cat: "", text: _wdText(text) })).filter((c) => c.text)
  })).filter((u) => u.changes.length).sort((a, b) => b.date.localeCompare(a.date));
  out.requirements = _wdArr(mod.modRequirements?.nexusRequirements?.nodes, 30).map((r) => ({ name: _wdStr(r?.modName, 200), url: _wdUrl(r?.url) || (_wdNum(r?.modId) ? `https://www.nexusmods.com/silverpalace/mods/${_wdNum(r.modId)}` : "") })).filter((r) => r.name);
};
const _wdNexus = async (id, force) => {
  const out = _wdEmpty("nexus", `https://www.nexusmods.com/silverpalace/mods/${id}`);
  await _wdPart(out, "profile", async () => _wdNexusData(out, await _wdGet("https://api.nexusmods.com/v2/graphql", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ query: _WD_NEXUS_QUERY, variables: { id: String(id), game: "11554" } }) }, force), id));
  return out;
};
const _wdModulusData = (out, mod) => {
  if (!mod || typeof mod !== "object" || !mod.name) throw new Error("invalid profile");
  out.title = _wdStr(mod.name, 300);
  out.author.name = _wdStr(mod.author, 100);
  out.category = _wdStr(mod.characterName, 100);
  out.version = _wdStr(mod.version || mod.variantVersion, 60);
  out.stats.downloads = _wdNum(mod.downloadCount);
  out.added = _wdIso(mod.publishedAt || mod.createdAt);
  out.updated = _wdIso(mod.updatedAt);
  out.ratings = mod.isNsfw ? ["18+"] : [];
  out.images = _wdArr(mod.images, 40).map((i) => ({ url: _wdUrl(i?.url), thumb: _wdUrl(i?.url), caption: "" })).filter((i) => i.url);
  out.body = { format: "text", text: _wdStr(mod.description, 50000) };
  const file = mod.directInstall;
  out.files = file?.enabled && file.fileName ? [{ id: _wdNum(mod.id), name: _wdStr(file.fileName, 200), version: out.version, size: _wdNum(file.fileSize), date: _wdIso(file.updatedAt), downloads: 0, desc: "", md5: "", scan: "", archived: false, category: "", url: "" }] : [];
};
const _wdModulusComments = (out, data, page) => {
  out.comments = _wdArr(data?.comments, 50).map((c) => ({
    id: _wdNum(c?.id), author: _wdStr(c?.nickname, 100), avatar: _wdUrl(c?.avatarUrl), date: _wdIso(c?.createdAt),
    html: _wdPlainHtml(c?.content), likes: _wdNum(c?.likes), replies: Array.isArray(c?.replies) ? c.replies.length : 0, pinned: false
  }));
  out.commentsTotal = _wdNum(data?.total) || out.comments.length;
  out.commentsPage = page;
};
const _wdModulusPosts = (id, page, force) => _wdGet(`https://modulus.top/api/mods/${id}/comments?page=${page}&limit=20`, {}, force);
const _wdModulus = async (id, force) => {
  const out = _wdEmpty("modulus", `https://modulus.top/mods/${id}`);
  await Promise.all([
    _wdPart(out, "profile", async () => _wdModulusData(out, (await _wdGet(`https://modulus.top/api/mods/${id}`, {}, force))?.mod)),
    _wdPart(out, "comments", async () => _wdModulusComments(out, await _wdModulusPosts(id, 1, force), 1))
  ]);
  return out;
};
const _wdSources = (mod) => {
  const source = mod.catalogSource || "modulus";
  const text = [mod.sourceUrl, mod.source_url, mod.pageUrl, mod.description, mod.descriptionEn].filter(Boolean).join(" ");
  const gb = _wsGbId(mod) || Number(/gamebanana\.com\/mods\/(\d+)/i.exec(text)?.[1] || 0);
  const nexus = Number(mod.nexusModId || /nexusmods\.com\/[a-z0-9]+\/mods\/(\d+)/i.exec(text)?.[1] || 0);
  if (source === "gamebanana") return { main: ["gamebanana", gb] };
  if (source === "nexus") return { main: ["nexus", nexus] };
  return { main: ["modulus", mod.id], origin: gb ? ["gamebanana", gb] : nexus ? ["nexus", nexus] : null };
};
const _wdLoad = ([source, id], force) => (source === "gamebanana" ? _wdGamebanana(id, force) : source === "nexus" ? _wdNexus(id, force) : _wdModulus(id, force));
const _wdFind = async (modId) => {
  if (!_wsMergedItems.length) {
    const [snap, extra] = await Promise.all([s.snapshot ?? s.load("cached"), _wsReadJson(_wsExtraFile, null)]);
    await _wsMergeAndOverlay(snap, extra);
  }
  const mod = _wsMergedItems.find((x) => x.id === modId);
  if (!mod) throw new Error("Không tìm thấy mod trong kho. Hãy làm mới danh sách.");
  return mod;
};
n("silver:workshop-detail", async (o) => {
  const req = g.z.object({ modId: g.z.number().int(), force: g.z.boolean().optional() }).parse(o);
  const plan = _wdSources(await _wdFind(req.modId));
  const [main, origin] = await Promise.all([_wdLoad(plan.main, !!req.force), plan.origin ? _wdLoad(plan.origin, !!req.force) : null]);
  if (origin) {
    if (origin.partial.includes("profile")) main.partial.push("origin");
    else main.origin = origin;
  }
  return main;
});
n("silver:workshop-comments", async (o) => {
  const req = g.z.object({ modId: g.z.number().int(), page: g.z.number().int().min(1).max(500), origin: g.z.boolean().optional() }).parse(o);
  const plan = _wdSources(await _wdFind(req.modId));
  const pick = req.origin ? plan.origin : plan.main;
  const out = _wdEmpty(pick?.[0] || "modulus", "");
  if (pick?.[0] === "gamebanana") _wdGbComments(out, await _wdGbPosts(pick[1], req.page, false), req.page);
  else if (pick?.[0] === "modulus") _wdModulusComments(out, await _wdModulusPosts(pick[1], req.page, false), req.page);
  return { comments: out.comments, commentsTotal: out.commentsTotal, commentsPage: out.commentsPage };
});
n("silver:open-external", async (o) => {
  const url = new URL(g.z.string().url().max(2000).parse(o));
  if (url.protocol !== "https:" && url.protocol !== "http:") throw new Error("Blocked external URL");
  await m.shell.openExternal(url.href);
  return { ok: !0 };
});
