import { onceEol } from './anchors.mjs';

// Use one score basis for the entire source, not one per search result or
// per pair: missing weekly counts are zero, not lifetime downloads.
function weeklyCount(value) {
  return Number.isFinite(value) && value >= 0 ? value : undefined;
}

export function hasWeeklyDownloadCounts(mods) {
  return mods.some(mod => weeklyCount(mod.weeklyDownloadCount) !== undefined);
}

export function compareWeeklyHot(a, b, hasWeekly) {
  const eligibility = Number(a.downloadHotEligible === false) - Number(b.downloadHotEligible === false);
  if (eligibility) return eligibility;
  if (!!a.marketHot !== !!b.marketHot) return a.marketHot ? -1 : 1;
  if (a.marketHot) {
    const orderA = a.hotOrder > 0 ? a.hotOrder : Number.MAX_SAFE_INTEGER;
    const orderB = b.hotOrder > 0 ? b.hotOrder : Number.MAX_SAFE_INTEGER;
    if (orderA !== orderB) return orderA - orderB;
  }
  const field = hasWeekly ? 'weeklyDownloadCount' : 'downloadCount';
  return (weeklyCount(b[field]) ?? 0) - (weeklyCount(a[field]) ?? 0)
    || (b.updatedAt ?? '').localeCompare(a.updatedAt ?? '') || b.id - a.id;
}

function weeklyText(lang, vi, en, zh) {
  return lang === 'zh' ? zh : lang === 'vi' ? vi : en;
}

function weeklyLabel(lang) {
  return weeklyText(lang, 'Hot trong tuần', 'Weekly hot', '一周热门');
}

function weeklyFallback(lang) {
  return weeklyText(lang, 'Chưa có số liệu tuần. Dùng tổng lượt tải.',
    'Weekly data unavailable. Using total downloads.', '暂无一周数据，按总下载量排序。');
}

// Each instance is keyed by mod and URL. Remount only the failed image
// without mutating signed URLs or retrying automatically. The retry button
// is a sibling of the open button, never nested in it.
function WorkshopThumbnail({ mod, title, lang, render, hidden }) {
  const [attempt, setAttempt] = reactExports.useState(0);
  const [failed, setFailed] = reactExports.useState(false);
  const src = typeof mod.imageUrl === 'string' && mod.imageUrl.trim();
  const image = src && !failed ? jsxRuntimeExports.jsx('img', {
    src, alt: '', loading: 'lazy', decoding: 'async', draggable: false, referrerPolicy: 'no-referrer',
    onError: () => setFailed(true)
  }, attempt) : null;
  const label = weeklyText(lang, 'Thử lại ảnh', 'Retry image', '重试图片');
  const retry = failed && attempt < 2 && !hidden && jsxRuntimeExports.jsx('button', {
    type: 'button', className: 'ws-thumb-retry', 'aria-label': label + ': ' + title,
    onClick: event => {
      event.stopPropagation();
      setAttempt(attempt + 1);
      setFailed(false);
    },
    children: label
  });
  return jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, { children: [render(image), retry] });
}

const helpers = [weeklyCount, hasWeeklyDownloadCounts, compareWeeklyHot, weeklyText,
  weeklyLabel, weeklyFallback, WorkshopThumbnail].join('\n');

const oldImage = `mod.imageUrl && /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: mod.imageUrl, alt: "", loading: "lazy", decoding: "async", referrerPolicy: "no-referrer", onError: (e) => {
              e.currentTarget.hidden = true;
            } }, mod.imageUrl)`;
const open = image => `jsxRuntimeExports.jsxs("button", { className: "spw-open", "data-ugc": (mod.catalogSource || "modulus") !== "modulus" ? true : void 0, onClick: () => select(mod.id), "aria-label": title, children: [
            card ? /* @__PURE__ */ jsxRuntimeExports.jsx(Art, { card }) : /* @__PURE__ */ jsxRuntimeExports.jsx(Store, { size: 36 }),
            ${image},
            (card || mod.characterName) && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: card?.name[loc] || spCatName(mod.characterName, lang) })
          ] })`;

const thumbnail = (body, extra = '') =>
  `jsxRuntimeExports.jsx(WorkshopThumbnail, { mod, title, lang, ${extra}render: image => ${body} }, mod.id + ":" + mod.imageUrl)`;

export function weekly(source) {
  let out = source;
  const replace = (a, b) => { out = onceEol(out, a, b); };
  const hot = 'function hotWorkshopMods(mods, count = 3) {';
  replace(hot + '\n  return [...mods].sort((a, b) => b.downloadCount - a.downloadCount || (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "") || b.id - a.id)',
    `${helpers}\n${hot}
  const hasWeekly = hasWeeklyDownloadCounts(mods);
  return [...mods].sort((a, b) => compareWeeklyHot(a, b, hasWeekly))`);

  replace('const tile = /* @__PURE__ */ jsxRuntimeExports.jsxs(', 'const tile = image => jsxRuntimeExports.jsxs(');
  replace('mod.imageUrl ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: mod.imageUrl, alt: "", loading: "lazy", draggable: false }) :', 'image ||');
  replace(`if (!silver) return tile;
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sp-shelf-tile", children: [
    tile,
    /* @__PURE__ */ jsxRuntimeExports.jsx(LikeButton, { modId: mod.id, className: "ws-like" })`,
    `return jsxRuntimeExports.jsxs("div", { className: "sp-shelf-tile", children: [
    ${thumbnail('tile(image)', 'hidden, ')},
    silver && jsxRuntimeExports.jsx(LikeButton, { modId: mod.id, className: "ws-like" })`);

  replace('const [popular, sort] = reactExports.useState(false);',
    'const [sortMode, setSortMode] = reactExports.useState("latest");');
  const list = 'const list = reactExports.useMemo(() => entries.filter(({ mod, card }) =>';
  replace(list, `const hasWeekly = reactExports.useMemo(() => hasWeeklyDownloadCounts(entries.map(entry => entry.mod)), [entries]);\n  ${list}`);
  replace('(popular ? b.downloadCount - a.downloadCount :', 'sortMode === "weekly" ? compareWeeklyHot(a, b, hasWeekly) : (sortMode === "downloads" ? b.downloadCount - a.downloadCount :');
  replace('[entries, onlyUpdates, badges, target, query, popular, recent7]', '[entries, onlyUpdates, badges, target, query, sortMode, hasWeekly, recent7]');
  replace('[sourceFilter, target, query, onlyUpdates, popular, recent7]', '[sourceFilter, target, query, onlyUpdates, sortMode, recent7]');
  replace(`[t2("最新更新", "Mới nhất"), t2("下载最多", "Tải nhiều nhất")].map((label, i) => /* @__PURE__ */ jsxRuntimeExports.jsx("button", { "aria-pressed": popular === !!i, className: popular === !!i ? "on" : "", onClick: () => sort(!!i), children: label }, i)) })`,
    `[["latest", t2("最新更新", "Mới nhất")], ["downloads", t2("下载最多", "Tải nhiều nhất")], ["weekly", weeklyLabel(lang)]].map(([mode, label]) => jsxRuntimeExports.jsx("button", {
          type: "button", "aria-pressed": sortMode === mode, className: sortMode === mode ? "on" : "", onClick: () => setSortMode(mode), children: label
        }, mode)) })`);
  replace('children: t2("7 天内更新", "Cập nhật trong 7 ngày") })',
    `children: weeklyText(lang, "Cập nhật trong 7 ngày", "Updated in 7 days", "7 天内更新") }),
        sortMode === "weekly" && !hasWeekly && entries.length > 0 && jsxRuntimeExports.jsx("small", { className: "ws-weekly-note", role: "status", children: weeklyFallback(lang) })`);
  replace(open(oldImage), thumbnail(open('image')));

  // The alternate workshop view uses Segmented and a different card shell.
  const filtered = 'const filteredMods = reactExports.useMemo(() => {';
  replace(filtered, `const hasWeekly = reactExports.useMemo(() => hasWeeklyDownloadCounts(catalog2?.mods ?? []), [catalog2?.mods]);\n  ${filtered}`);
  const downloads = 'if (sort === "downloads") return b.downloadCount - a.downloadCount || b.id - a.id;';
  replace(downloads, `if (sort === "weekly") return compareWeeklyHot(a, b, hasWeekly);\n      ${downloads}`);
  replace('[catalog2?.mods, query, characterSlug, sort, kind, onlyUpdates, noticeIds]', '[catalog2?.mods, query, characterSlug, sort, kind, onlyUpdates, noticeIds, hasWeekly]');
  const option = '{ value: "downloads", label: t2("最多下载", "Tải nhiều nhất") }';
  replace(option, `${option},\n                  { value: "weekly", label: weeklyLabel(lang) }`);
  const strip = '/* @__PURE__ */ jsxRuntimeExports.jsxs(\n            "div",\n            {\n              className: "ws-char-strip",';
  replace(strip, `sort === "weekly" && !hasWeekly && catalog2?.mods?.length > 0 && jsxRuntimeExports.jsx("small", { className: "ws-weekly-note", role: "status", children: weeklyFallback(lang) }),\n          ${strip}`);
  const placeholder = 'jsxRuntimeExports.jsx("div", { className: "ws-card-placeholder", children: /* @__PURE__ */ jsxRuntimeExports.jsx(Store, { size: 24 }) })';
  replace('mod.imageUrl ? /* @__PURE__ */ jsxRuntimeExports.jsx("img", { src: mod.imageUrl, alt: title, loading: "lazy" }) : /* @__PURE__ */ ' + placeholder,
    thumbnail('image || ' + placeholder));
  return out;
}
