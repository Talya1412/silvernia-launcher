import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { upgradeWorkshopDetailState } from './workshop-state-upgrade.mjs';

const script = readFileSync(process.env.SILVERNIA_TEST_UI_SOURCE ?? new URL('../toolbox/workshop_detail_ui.js', import.meta.url), 'utf8');
const fixtures = {
  mod: { id: 22, name: 'Mẫu mod', gameId: 'silver-palace', description: 'Mô tả từ kho', sources: [], images: [], tags: [] },
  detail: { source: 'modulus', body: { format: 'text', text: 'Bài viết đầy đủ' }, comments: [{ id: 1, author: 'Alpha', html: 'First' }], commentsTotal: 4, commentsPage: 1, partial: ['comments'], version: '1.2', files: [], updates: [], images: [], embeds: [], credits: [], requirements: [] }
};
const page = (n, total, comments) => ({ ok: true, value: { commentsPage: n, commentsTotal: total, comments } });
const replyDetail = (data) => ({ ok: true, value: data });
function nodes(tree) {
  if (!tree) return [];
  if (Array.isArray(tree)) return tree.flatMap(nodes);
  if (typeof tree !== 'object') return [];
  return [tree, ...nodes(tree.props?.children)];
}
function asText(tree) {
  if (Array.isArray(tree)) return tree.map(asText).join('');
  if (tree == null || typeof tree === 'boolean') return '';
  if (typeof tree !== 'object') return String(tree);
  return asText(tree.props?.children);
}
const settle = async () => {
  for (let n = 0; n < 24; n++) await Promise.resolve();
};
function harness(detailQueue, pages, mod = fixtures.mod, translations = []) {
  let cursor = 0, effects = [], tree, uiLang = "vi";
  const slots = [], toasts = [], requests = [];
  const modal = {opened: 0, closed: 0, dismissed: 0};
  const dialog = { showModal() { modal.opened++; }, close() { modal.closed++; } };
  class DOMParser { parseFromString() { return {body:{childNodes:[],innerHTML:""}}; } }
  const React = {
    useState(init) {
      const n = cursor++;
      if (!slots[n]) slots[n] = { value: typeof init === 'function' ? init() : init };
      return [slots[n].value, (update) => { slots[n].value = typeof update === 'function' ? update(slots[n].value) : update; }];
    },
    useRef(init) {
      const n = cursor++;
      return (slots[n] ??= { current: init });
    },
    useMemo(compute) { cursor++; return compute(); },
    useEffect(run, deps) {
      const n = cursor++;
      const previous = slots[n];
      if (!previous || !deps.every((v, i) => Object.is(v, previous.deps[i])) || deps.length !== previous.deps.length) {
        effects.push(() => {
          previous?.clean?.();
          slots[n] = { deps, clean: run() };
        });
      }
    }
  };
  function jsx(type, props, key) { return { type, props, key }; }
  const useStore = (selector) => selector({ lang: uiLang });
  useStore.getState = () => ({ showToast: (...args) => toasts.push(args) });
  const context = {
    URL, DOMParser, reactExports: React, jsxRuntimeExports: { jsx, jsxs: jsx, Fragment: 'Fragment' },
    useT: () => (_zh, vi) => vi, useStore, useWorkshop: (selector) => selector({ autoTranslate: false }),
    __SP_LOC: () => 'vi-VN', __SP_TR: (_lang, _name, fallback) => fallback, wsAutoTr: () => false,
    workshopVersion: () => '1', formatModSize: String,
    window: { silver: {
      async workshopDetail(req) {
        requests.push(['detail', req]);
        if (!detailQueue.length) throw new Error('unexpected detail request');
        return detailQueue.shift();
      },
      async translateText(req) {
        requests.push(['translate',req]);
        if (!translations.length) throw new Error('unexpected mock translation request');
        return translations.shift();
      },
      async workshopComments(req) {
        requests.push(['comments', req]);
        if (!pages.length) throw new Error('unexpected comments request');
        return pages.shift();
      }
    } }
  };
  for (const [, name] of script.matchAll(/jsxRuntimeExports\.jsx[s]?\(([A-Za-z_$][\w$]*),/g)) {
    if (!Object.hasOwn(context, name)) context[name] = name;
  }
  for (const name of ['Eye', 'Heart', 'Download', 'Users']) context[name] = name;
  runInNewContext(script + '\nglobalThis.Detail = SpWorkshopDetail;', context);
  function render() {
    cursor = 0; effects = [];
    tree = context.Detail({ mod, list: [], choose() {}, close() { modal.dismissed++; }, open() {} });
    tree.props.ref.current = dialog;
    effects.forEach((run) => run());
    return tree;
  }
  function button(label) {
    return nodes(tree).find((n) => n.type === 'button' && asText(n).trim() === label);
  }
  function tab(id) {
    const btn = nodes(tree).find((n) => n.props?.['data-tab'] === id);
    assert(btn, 'tab missing: ' + id);
    btn.props.onClick();
    render();
  }
  async function ready() { render(); await settle(); render(); }
  function unmount() { slots.forEach((slot)=>slot?.clean?.()); }
  function retainedTranslationArrays() {
    return slots.reduce((total, slot) => {
      const v=slot?.value;
      return total+(v && typeof v==="object" && !Array.isArray(v) ? Object.values(v).filter(Array.isArray).length : 0);
    },0);
  }
  return { render, button, tab, ready, requests, toasts, modal, unmount, retainedTranslationArrays, setLanguage(lang) { uiLang = lang; render(); }, get tree() { return tree; } };
}
function fallbackBodyVisible(tree) {
  return nodes(tree).some((n) => n.props?.html === 'Bài viết đầy đủ');
}

test('malformed detail subfields remain renderable with safe empty arrays and text fallbacks', async () => {
  const detail = {
    ...fixtures.detail, version: 12, body: null, images: [null, { url: 44 }],
    files: [null, { id: 1, name: 'one', version: 34 }], updates: [null, { title: 'Update', changes: null }],
    credits: [{ group: 'Thanks', people: null }], ratings: [null, { value: 'junk' }]
  };
  const app = harness([replyDetail(detail)], []);
  await app.ready();
  app.tab('files');
  assert.match(asText(app.tree), /one/);
  app.tab('log');
  assert.match(asText(app.tree), /Update/);
  app.tab('info');
  assert.match(asText(app.tree), /Thanks/);
});

test('failed page stays retryable and valid pages deduplicate comments and respect totals', async () => {
  const two = { id: 2, author: 'Beta', html: 'Second' };
  const app = harness([replyDetail(fixtures.detail)], [
    page(1, 0, []), // Rust failure sentinel for page 2
    page(2, 4, [two, two, fixtures.detail.comments[0]]),
    page(3, 2, [])
  ]);
  await app.ready();
  app.tab('comments');
  app.button('Xem thêm bình luận').props.onClick();
  await settle(); app.render();
  assert.equal(app.toasts.length, 1);
  assert(app.button('Xem thêm bình luận'), 'retry must remain visible');
  app.button('Xem thêm bình luận').props.onClick();
  await settle(); app.render();
  assert.equal(nodes(app.tree).filter((n) => n.props?.className === 'spd-comment').length, 2);
  assert(app.button('Xem thêm bình luận'));
  app.button('Xem thêm bình luận').props.onClick();
  await settle(); app.render();
  assert(!app.button('Xem thêm bình luận'), 'valid terminal page may remove button');
  assert.deepEqual(app.requests.filter(([k]) => k === 'comments').map(([, req]) => req.page), [2, 2, 3]);
});

test('a malformed refresh keeps previously loaded detail visible with retry', async () => {
  const app = harness([replyDetail(fixtures.detail), { ok: true, value: [] }], []);
  await app.ready();
  assert(fallbackBodyVisible(app.tree));
  app.button('Thử lại').props.onClick();
  app.render(); await settle(); app.render();
  assert(fallbackBodyVisible(app.tree));
  assert(app.button('Thử lại'));
});

test('an old page completion cannot overwrite a refreshed detail payload', async () => {
  let resolve;
  const pending = new Promise((r) => { resolve = r; });
  const newDetail = { ...fixtures.detail, comments: [{ id: 7, author: 'New', html: 'New' }], partial: [], commentsTotal: 1 };
  const app = harness([replyDetail(fixtures.detail), replyDetail(newDetail)], [pending]);
  await app.ready();
  app.tab('comments');
  app.button('Xem thêm bình luận').props.onClick();
  app.render();
  app.button('Thử lại').props.onClick();
  app.render(); await settle(); app.render();
  resolve(page(2, 10, [{ id: 8, author: 'Old', html: 'stale old' }]));
  await settle();
  app.render();
  assert.equal(nodes(app.tree).filter((n) => n.props?.className === 'spd-comment').length, 1);
  assert.match(asText(app.tree), /New/);
  assert(!asText(app.tree).includes('Old'));
});

test('non-array, wrong-page, duplicate-only terminal claims and inconsistent empty responses remain honest', () => {
  const context = {};
  runInNewContext(script + '\nglobalThis.merge = spAppendCommentPage;', context);
  const target = { ...fixtures.detail, comments: fixtures.detail.comments };
  assert.equal(context.merge(target, {ok:true,value:{commentsPage:2,commentsTotal:0,comments:{}}}, 2), null);
  assert.equal(context.merge(target, page(2, 4, []), 2), null);
  assert.equal(context.merge(target, page(2, 4, [{id:2,html:3}]), 2), null);
  const known = context.merge(target, page(2, 4, target.comments), 2);
  assert.equal(known.comments.length, 1);
  assert.equal(known.commentsTotal, 4);
  assert.equal(known.commentsPage, 2);
});


test('packed detail-state migration is idempotent and refuses unknown helper edits', () => {
  const combined = script + "\nfunction WorkshopDetail(props) { return props; }\n";
  assert.equal(upgradeWorkshopDetailState(combined, script), combined);
  const modified = combined.replace("const spDetailRecord = (v)", "const spDetailRecord = (v) /* unknown upstream */");
  assert.throws(() => upgradeWorkshopDetailState(modified, script), /Unknown packed/);
  assert.equal(upgradeWorkshopDetailState("const unrelated = 0;", script), "const unrelated = 0;");
});


test('dialog gallery survives malformed catalog image lists and can select an inline preview', async () => {
  const app = harness([replyDetail(fixtures.detail)], [], { ...fixtures.mod, imageUrl: 9, images: { invalid: true } });
  await app.ready();
  assert.match(asText(app.tree), /Chưa có ảnh/);
  const inline = nodes(app.tree).find((n) => typeof n.props?.onImage === "function");
  assert(inline, "inline image selection callback is present");
  const imageUrl = "https://cdn.example.invalid/description-image.png";
  inline.props.onImage(imageUrl);
  app.render();
  assert(nodes(app.tree).some((n)=>n.type === "img" && n.props?.src === imageUrl));
});

test('a failed full-size gallery image displays a usable GameBanana thumbnail', async () => {
  const thumb = "https://images.gamebanana.com/img/ss/mods/220-90_art.png";
  const full = "https://images.gamebanana.com/img/ss/mods/art.png";
  const app = harness([replyDetail({ ...fixtures.detail, images: [{ url: full, caption: "Art" }] })], [], { ...fixtures.mod, imageUrl: thumb, images: [] });
  await app.ready();
  const galleryImage = nodes(app.tree).find((n)=>n.type === "img" && n.props?.src === full && typeof n.props.onError === "function");
  assert(galleryImage);
  galleryImage.props.onError();
  app.render();
  assert(nodes(app.tree).some((n)=>n.type === "img" && n.props?.src === thumb));
  assert.match(asText(app.tree), /Art/);
});


const activeTab = (app) => nodes(app.tree).find((n) => n.props?.role === "tab" && n.props?.["aria-selected"]);
const detailPanel = (app) => nodes(app.tree).find((n) => n.props?.role === "tabpanel");
const hasStatus = (app, text) => nodes(app.tree).some((n) => n.props?.role === "status" && asText(n) === text);

test('focused detail tabs handle Home/End and wrap directional navigation with focus', async () => {
  const app = harness([replyDetail(fixtures.detail)], []);
  await app.ready();
  const focus = [];
  let prevent = 0, stop = 0;
  function press(key) {
    activeTab(app).props.onKeyDown({
      key,
      preventDefault() { prevent++; },
      stopPropagation() { stop++; },
      currentTarget: { parentNode: { querySelector(selector) { return { focus: () => focus.push(selector) }; } } }
    });
    app.render();
  }
  assert.equal(activeTab(app).props["data-tab"], "desc");
  press("End"); assert.equal(activeTab(app).props["data-tab"], "info");
  press("ArrowRight"); assert.equal(activeTab(app).props["data-tab"], "desc");
  press("ArrowLeft"); assert.equal(activeTab(app).props["data-tab"], "info");
  press("Home"); assert.equal(activeTab(app).props["data-tab"], "desc");
  press("Enter"); assert.equal(activeTab(app).props["data-tab"], "desc");
  assert.deepEqual(focus, ['[data-tab="info"]','[data-tab="desc"]','[data-tab="info"]','[data-tab="desc"]']);
  assert.equal(prevent,4); assert.equal(stop,4);
});

test('the dynamic detail panel identifies and is controlled by the currently selected tab', async () => {
  const app = harness([replyDetail(fixtures.detail)], []);
  await app.ready();
  function assertRelation(expected) {
    const panel = detailPanel(app), chosen = activeTab(app);
    assert.equal(chosen.props["data-tab"],expected);
    assert.equal(typeof panel.props.id,"string");
    assert.equal(panel.props["aria-labelledby"],chosen.props.id);
    assert.equal(chosen.props.tabIndex,0);
    for(const tab of nodes(app.tree).filter((n)=>n.props?.role==="tab")) {
      assert.equal(tab.props["aria-controls"],panel.props.id);
      assert.equal(tab.props.tabIndex,tab===chosen?0:-1);
    }
  }
  assertRelation("desc");
  app.tab("comments"); assertRelation("comments");
});

test('removed selected tab stays on fallback even if its metadata returns later', async () => {
  const absent = { ...fixtures.detail, comments: [], commentsTotal: 0, partial: ["comments"] };
  const app = harness([replyDetail(fixtures.detail), replyDetail(absent), replyDetail(fixtures.detail)], []);
  await app.ready();
  app.tab("comments");
  assert.equal(activeTab(app).props["data-tab"],"comments");
  app.button("Thử lại").props.onClick(); app.render(); await settle(); app.render(); app.render();
  assert.equal(activeTab(app).props["data-tab"],"desc");
  app.button("Thử lại").props.onClick(); app.render(); await settle(); app.render(); app.render();
  assert(nodes(app.tree).some((n)=>n.props?.["data-tab"]==="comments"));
  assert.equal(activeTab(app).props["data-tab"],"desc");
});

test('cached detail announces a refresh and page loading without losing visible data', async () => {
  let refresh, pageDone;
  const nextDetail = new Promise((r)=>{refresh=r;});
  const nextPage = new Promise((r)=>{pageDone=r;});
  const app = harness([replyDetail(fixtures.detail),nextDetail],[nextPage]);
  await app.ready();
  assert.equal(detailPanel(app).props["aria-busy"],false);
  app.button("Thử lại").props.onClick(); app.render(); await settle(); app.render();
  assert.equal(detailPanel(app).props["aria-busy"],true);
  assert(hasStatus(app,"Đang tải lại chi tiết…"));
  assert(fallbackBodyVisible(app.tree));
  refresh(replyDetail(fixtures.detail)); await settle(); app.render();
  assert.equal(detailPanel(app).props["aria-busy"],false);
  assert(!hasStatus(app,"Đang tải lại chi tiết…"));
  app.tab("comments");app.button("Xem thêm bình luận").props.onClick();app.render();
  assert.equal(detailPanel(app).props["aria-busy"],true);
  assert(hasStatus(app,"Đang tải bình luận…"));
  assert(app.button("Xem thêm bình luận").props.disabled);
  pageDone(page(2,1,[]));await settle();app.render();
  assert.equal(detailPanel(app).props["aria-busy"],false);
  assert(!hasStatus(app,"Đang tải bình luận…"));
});


test('failed detail fetch still permits translating visible catalog text and separates later detailed cache', async () => {
  const mod = {...fixtures.mod, description: "An English catalog description"};
  const detail = {...fixtures.detail, body:{format:"text",text:""}, fetchedAt:""};
  const app = harness([{ok:false},replyDetail(detail)],[],mod,[
    {ok:true,value:{text:"Bản dịch từ danh mục"}},
    {ok:true,value:{text:"Bản dịch khi có chi tiết"}}
  ]);
  await app.ready();
  assert.match(asText(app.tree),/An English catalog description/);
  const translate = app.button("Dịch sang Tiếng Việt");
  assert(translate, "catalog fallback remains manually translatable");
  translate.props.onClick(); app.render(); await settle(); app.render();
  assert.match(asText(app.tree),/Bản dịch từ danh mục/);
  assert.equal(app.requests.filter(([kind])=>kind==="translate").length,1);
  app.button("Xem bản gốc").props.onClick(); app.render();
  assert.match(asText(app.tree),/An English catalog description/);
  app.button("Dịch sang Tiếng Việt").props.onClick(); app.render(); await settle(); app.render();
  assert.match(asText(app.tree),/Bản dịch từ danh mục/);
  assert.equal(app.requests.filter(([kind])=>kind==="translate").length,1,"fallback translation cache reused");
  app.button("Thử lại").props.onClick(); app.render(); await settle(); app.render(); await settle(); app.render();
  assert.match(asText(app.tree),/Bản dịch khi có chi tiết/);
  assert.equal(app.requests.filter(([kind])=>kind==="translate").length,2,"full detail has distinct cache");
});

test('catalog translation failure can retry directly without toggling via an asynchronous timer', async () => {
  const mod = {...fixtures.mod, description:"An English catalog description"};
  const app = harness([{ok:false}],[],mod,[{ok:false},{ok:true,value:{text:"Đã dịch lại"}}]);
  await app.ready();
  const translate=app.button("Dịch sang Tiếng Việt");
  assert(translate);
  translate.props.onClick();app.render();await settle();app.render();
  assert(app.button("Dịch lỗi, thử lại"));
  assert.match(asText(app.tree),/An English catalog description/);
  app.button("Dịch lỗi, thử lại").props.onClick();app.render();await settle();app.render();
  assert.match(asText(app.tree),/Đã dịch lại/);
  assert(app.button("Xem bản gốc"));
});

test('native dialog lifecycle handlers: Escape collapses expanded preview then dismisses, and cleanup closes once', async () => {
  const imageUrl="https://cdn.example.invalid/preview.png";
  const app = harness([replyDetail(fixtures.detail)],[],{...fixtures.mod,imageUrl});
  await app.ready();
  assert.equal(app.modal.opened,1);
  const enlarge=nodes(app.tree).find((n)=>n.type==="button"&&n.props?.["aria-label"]==="Phóng to ảnh");
  assert(enlarge);enlarge.props.onClick();app.render();
  assert(nodes(app.tree).some((n)=>n.props?.["aria-label"]==="Thu về kích thước cũ"));
  let prevented=0;
  app.tree.props.onCancel({preventDefault(){prevented++;}});app.render();
  assert.equal(app.modal.dismissed,0);
  assert(nodes(app.tree).some((n)=>n.props?.["aria-label"]==="Phóng to ảnh"));
  app.tree.props.onCancel({preventDefault(){prevented++;}});
  assert.equal(prevented,2);
  assert.equal(app.modal.dismissed,1);
  app.unmount();
  assert.equal(app.modal.closed,1);
});

test('backdrop closes only on the dialog surface, not on a child click', async () => {
  const app = harness([replyDetail(fixtures.detail)],[]);
  await app.ready();
  const surface={};
  app.tree.props.onClick({target:{},currentTarget:surface});
  assert.equal(app.modal.dismissed,0);
  app.tree.props.onClick({target:surface,currentTarget:surface});
  assert.equal(app.modal.dismissed,1);
});


test('refresh with the same timestamp/count but different log content cannot reuse stale translation', async () => {
  const detail1 = { ...fixtures.detail, fetchedAt: "", updates:[{title:"First English update",changes:[],html:""}] };
  const detail2 = { ...detail1, updates:[{title:"Second English update",changes:[],html:""}] };
  const app=harness([replyDetail(detail1),replyDetail(detail2)],[],fixtures.mod,[
    {ok:true,value:{text:"Bản cập nhật thứ nhất"}},
    {ok:true,value:{text:"Bản cập nhật thứ hai"}}
  ]);
  await app.ready();app.tab("log");
  app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  assert.match(asText(app.tree),/Bản cập nhật thứ nhất/);
  app.button("Thử lại").props.onClick();app.render();await settle();app.render();await settle();app.render();
  assert.match(asText(app.tree),/Bản cập nhật thứ hai/);
  assert(!asText(app.tree).includes("Bản cập nhật thứ nhất"));
  assert.equal(app.requests.filter(([kind])=>kind==="translate").length,2);
});

test('abandoned translation cannot overwrite a newer visible same-tab result in shared cache', async () => {
  let releaseOld;
  const old = new Promise(r=>{releaseOld=r;});
  const mod = {...fixtures.mod,description:"An English catalog description"};
  const detail={...fixtures.detail,body:{format:"text",text:""}};
  const app=harness([replyDetail(detail)],[],mod,[old,{ok:true,value:{text:"Bản dịch mới"}}]);
  await app.ready();
  app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  assert.equal(app.requests.filter(([kind])=>kind==="translate").length,1);
  app.tab("info");app.tab("desc");await settle();app.render();
  assert.match(asText(app.tree),/Bản dịch mới/);
  releaseOld({ok:true,value:{text:"Bản dịch cũ hết hạn"}});await settle();app.render();
  assert.match(asText(app.tree),/Bản dịch mới/);
  // Leaving the tab releases the active local array; returning must use the
  // bounded shared cache, not a retained per-dialog translation.
  app.tab("info"); app.render(); app.tab("desc"); await settle(); app.render();
  assert.match(asText(app.tree),/Bản dịch mới/);
  app.button("Xem bản gốc").props.onClick();app.render();
  app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  assert.match(asText(app.tree),/Bản dịch mới/);
  assert(!asText(app.tree).includes("Bản dịch cũ hết hạn"));
});

test('a dialog retains only one active translation array as refreshes change source content', async () => {
  const details=Array.from({length:6},(_,i)=>replyDetail({...fixtures.detail,fetchedAt:String(i),
    updates:[{title:"English update number "+i,changes:[],html:""}]}));
  const replies=Array.from({length:6},(_,i)=>({ok:true,value:{text:"Bản cập nhật "+i}}));
  const app=harness(details,[],fixtures.mod,replies);
  await app.ready();app.tab("log");
  app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  for(let i=1;i<6;i++){
    app.button("Thử lại").props.onClick();app.render();await settle();app.render();await settle();app.render();
    assert.match(asText(app.tree),new RegExp("Bản cập nhật "+i));
  }
  assert.equal(app.retainedTranslationArrays(),1);
});

test('shared successful translation cache has a bounded text budget, bounded entries and LRU eviction', () => {
  const ctx={};
  runInNewContext(script+'\nglobalThis.cache={put:spDetailCachePut,get:spDetailCacheGet,stats:()=>({entries:SP_DETAIL_TR.size,units:spDetailCacheUnits,maxEntries:SP_DETAIL_CACHE_ENTRIES,maxUnits:SP_DETAIL_CACHE_UNITS})};',ctx);
  const {put,get,stats}=ctx.cache;
  const text="x".repeat(250000);
  for(let i=0;i<20;i++) put("large-"+i,[text]);
  assert(stats().units<=stats().maxUnits);
  assert(stats().entries<=3);
  assert.equal(get("large-0"),null);
  assert.equal(get("large-19")[0].length,text.length);
  put("oversized",["y".repeat(stats().maxUnits+1)]);
  assert.equal(get("oversized"),null);
  for(let i=0;i<100;i++) put("small-"+i,["short"]);
  assert.equal(stats().entries,100);
  assert(get("small-0"));
  put("new",["updated"]);
  assert(get("small-0"),"recently read item stays in cache");
  assert.equal(get("small-1"),null,"least-recent item evicted");
  assert(stats().units<=stats().maxUnits);
});
test('detail-only supplied GameBanana thumbnail survives failure of full-size image', async () => {
  const full = "https://images.gamebanana.com/img/ss/mods/detail.png";
  const thumb = "https://images.gamebanana.com/img/ss/mods/220-90_detail.png";
  const detail = {...fixtures.detail,source:"gamebanana",images:[{url:full,thumb,caption:"Detail caption"}]};
  const app=harness([replyDetail(detail)],[],{...fixtures.mod,imageUrl:"",images:[]});
  await app.ready();
  const preview=()=>nodes(app.tree).find((n)=>n.type==="img" && typeof n.props?.onError==="function");
  assert.equal(preview()?.props.src,full);
  preview().props.onError();app.render();
  assert.equal(preview()?.props.src,thumb,"server-provided thumb is an available fallback");
  assert.match(asText(app.tree),/Detail caption/);
  preview().props.onError();app.render();
  assert.match(asText(app.tree),/Chưa có ảnh/);
});

test('malformed detail primary can still show its valid provided thumbnail', async () => {
  const thumb="https://cdn.example.invalid/thumb.png";
  const detail={...fixtures.detail,images:[{url:null,thumb,caption:"Thumbnail only"}]};
  const app=harness([replyDetail(detail)],[],{...fixtures.mod,imageUrl:"",images:[]});
  await app.ready();
  assert(nodes(app.tree).some(n=>n.type==="img" && n.props?.src===thumb));
  assert.match(asText(app.tree),/Thumbnail only/);
});
async function canceledLongTranslation(changeState) {
  let release;
  const first=new Promise(r=>{release=r;});
  const description="English words ".repeat(2000)+"End of source";
  const detail={...fixtures.detail,body:{format:"text",text:""}};
  const app=harness([replyDetail(detail)],[],{...fixtures.mod,description},
    [first,{ok:true,value:{text:"Second chunk"}},{ok:true,value:{text:"Third chunk"}}]);
  await app.ready();app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  const calls=()=>app.requests.filter(([kind])=>kind==="translate").length;
  assert.equal(calls(),1,"first bounded chunk in flight");
  changeState(app);
  release({ok:true,value:{text:"First chunk"}});await settle();
  assert.equal(calls(),1,"abandoned work must not issue further IPC requests");
}

test('switching away from a translating long description stops scheduling further chunks',async()=>{
  await canceledLongTranslation(app=>app.tab("info"));
});

test('closing a modal during translation stops scheduling additional chunks after the in-flight one returns',async()=>{
  await canceledLongTranslation(app=>app.unmount());
});

test('malformed successful translation object does not replace visible source with object coercion', async()=>{
  const mod={...fixtures.mod,description:"An English catalog description"};
  const app=harness([{ok:false}],[],mod,[{ok:true,value:{text:{unexpected:"object"}}}]);
  await app.ready();app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  assert.match(asText(app.tree),/An English catalog description/);
  assert(!asText(app.tree).includes("[object Object]"));
  assert(app.button("Dịch lỗi, thử lại"));
});

test('truthy non-boolean success envelope is not an accepted translation',async()=>{
  const mod={...fixtures.mod,description:"An English catalog description"};
  const app=harness([{ok:false}],[],mod,[{ok:"false",value:{text:"wrong successful result"}}]);
  await app.ready();app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  assert.match(asText(app.tree),/An English catalog description/);
  assert(!asText(app.tree).includes("wrong successful result"));
  assert(app.button("Dịch lỗi, thử lại"));
});

test('language switch does not auto-request the new language using the previous manual toggle',async()=>{
  let resolveOld;
  const old=new Promise(r=>{resolveOld=r;});
  const mod={...fixtures.mod,description:"An English catalog description"};
  const detail={...fixtures.detail,body:{format:"text",text:""}};
  const app=harness([replyDetail(detail)],[],mod,[old,{ok:true,value:{text:"中文翻译"}}]);
  await app.ready();app.button("Dịch sang Tiếng Việt").props.onClick();app.render();await settle();app.render();
  const translations=()=>app.requests.filter(([kind])=>kind==="translate").map(([,req])=>req);
  assert.equal(translations().length,1);
  assert.equal(translations()[0].targetLang,"vi");
  app.setLanguage("zh");app.render();await settle();app.render();
  assert.equal(translations().length,1,"new target requires its own manual toggle when autoTranslate is off");
  const control=app.button("翻译为中文");
  assert(control);
  control.props.onClick();app.render();await settle();app.render();
  assert.equal(translations().length,2);
  assert.equal(translations()[1].targetLang,"zh");
  assert.match(asText(app.tree),/中文翻译/);
  resolveOld({ok:true,value:{text:"Bản dịch cũ"}});await settle();app.render();
  assert.match(asText(app.tree),/中文翻译/);
  assert(!asText(app.tree).includes("Bản dịch cũ"));
});
