function parseAnnouncementsPayload(raw) {
  const list = Array.isArray(raw) ? raw : raw && typeof raw === "object" && Array.isArray(raw.announcements) ? raw.announcements : null;
  if (!list) return null;
  const out = [];
  const seen2 = /* @__PURE__ */ new Set();
  for (const entry of list) {
    if (!entry || typeof entry !== "object") continue;
    const obj = entry;
    const id = typeof obj.id === "string" ? obj.id.trim() : "";
    const title = typeof obj.title === "string" ? obj.title.trim() : "";
    if (!id || !title || seen2.has(id)) continue;
    seen2.add(id);
    const publishedAt = typeof obj.publishedAt === "string" && obj.publishedAt.trim() ? obj.publishedAt.trim() : "";
    const content = typeof obj.content === "string" && obj.content.trim() ? obj.content.trim() : void 0;
    const images2 = [];
    if (isSafeHttpsUrl(obj.image)) images2.push(obj.image.trim());
    if (Array.isArray(obj.images)) {
      for (const img of obj.images) {
        if (isSafeHttpsUrl(img) && !images2.includes(img.trim())) images2.push(img.trim());
      }
    }
    const codes = Array.isArray(obj.codes) ? obj.codes.map(normalizeCode).filter((c) => c !== null) : [];
    const links = Array.isArray(obj.links) ? obj.links.map(normalizeLink).filter((l) => l !== null) : [];
    if (!content && images2.length === 0 && codes.length === 0) continue;
    out.push({
      id,
      title,
      publishedAt,
      tag: normalizeTag(obj.tag),
      pinned: Boolean(obj.pinned),
      popup: typeof obj.popup === "boolean" ? obj.popup : void 0,
      content,
      images: images2,
      codes,
      links
    });
  }
  return sortAnnouncements(out);
}
