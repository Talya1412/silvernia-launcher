import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { upgradeWorkshopMedia } from './workshop-media-upgrade.mjs';
import { upgradeWorkshopRenderer } from './workshop-markup-upgrade.mjs';

const script = readFileSync(process.env.SILVERNIA_TEST_UI_SOURCE ?? new URL('../toolbox/workshop_detail_ui.js', import.meta.url), 'utf8');
const id = 'a1B2c3D4e5F';
const thumb = 'https://images.gamebanana.com/img/ss/mods/220-90_sample.png';
const full = 'https://images.gamebanana.com/img/ss/mods/sample.png';
function functions(extra = {}) {
  const ctx = {URL, ...extra};
  runInNewContext(script + '\nglobalThis.parts = { spHttpUrl, spVideoId, spMergeImages, spBbcodeToHtml, spPlainHtml, spBodyHtml, spRichNodes };', ctx);
  return ctx.parts;
}
test('YouTube video parsing accepts actual host and complete valid URLs, not substring lookalikes', () => {
  const { spVideoId: video } = functions();
  for (const url of [
    'https://www.youtube.com/watch?list=ignored&v=' + id + '&t=15',
    'https://m.youtube.com/watch?v=' + id,
    'https://youtu.be/' + id + '?si=ignored',
    'https://www.youtube.com/shorts/' + id,
    'https://www.youtube-nocookie.com/embed/' + id
  ]) assert.equal(video(url), id, url);
  for (const url of [
    'https://example.invalid/youtube.com/watch?v=' + id,
    'https://notyoutube.com/watch?v=' + id,
    'https://www.youtube.com.example.invalid/watch?v=' + id,
    'https://www.youtube.com/watch?v=' + id + 'x',
    'https://youtu.be/' + id + '/extra',
    'https://www.youtube.com:8443/watch?v=' + id,
    'https://name:pass@youtube.com/watch?v=' + id,
    'file:///youtube.com/watch?v=' + id,
    null, {text:id}
  ]) assert.equal(video(url), '', String(url));
});

test('BBCode keeps bare IDs and valid reordered query URLs but does not invent videos from unrelated sites', () => {
  const { spBbcodeToHtml: bb } = functions();
  for (const text of [id, 'https://www.youtube.com/watch?list=x&v=' + id]) {
    assert.match(bb('[youtube]' + text + '[/youtube]'), new RegExp('youtube\\.com/embed/' + id));
  }
  assert(!bb('[youtube]https://example.invalid/?v=' + id + '[/youtube]').includes('<iframe'));
  assert(!bb('[youtube]https://youtu.be/' + id + 'x[/youtube]').includes('<iframe'));
});

test('malformed image records are ignored and HTTPS previews remain valid', () => {
  const { spMergeImages: merge } = functions();
  const valid = 'https://cdn.example.invalid/art.png';
  assert.deepEqual(JSON.parse(JSON.stringify(merge([null, 4, {}, 'file:///local.png', 'http://example.invalid/a', valid],
    [null, {url: 5}, {url:'data:image/png;base64,x'}, {url: valid, caption:'Description'}]))), [{url:valid,caption:'Description'}]);
  assert.equal(merge({ images: [valid] }, 'not a list').length, 0);
});

test('GameBanana original falls back to its thumbnail after failure, with caption retained', () => {
  const { spMergeImages: merge } = functions();
  const detail = [{url:full,caption:'Gallery detail'}];
  assert.deepEqual(JSON.parse(JSON.stringify(merge([thumb],detail))), [{url:full,caption:'Gallery detail'}]);
  assert.deepEqual(JSON.parse(JSON.stringify(merge([thumb],detail,[full]))), [{url:thumb,caption:'Gallery detail'}]);
  assert.equal(merge([thumb],detail,[thumb,full]).length, 0);
});

test('arbitrary image file names are not deduplicated using GameBanana resize rules', () => {
  const {spMergeImages: merge, spHttpUrl: url} = functions();
  const one = 'https://cdn.example.invalid/220-90_sample.png', two = 'https://cdn.example.invalid/sample.png';
  assert.deepEqual(Array.from(merge([one,two], []), (x)=>x.url), [one,two]);
  assert.equal(url('https://name:pass@cdn.example.invalid/a',true),'');
  assert.equal(url('https://cdn.example.invalid/a\nb',true),'');
});

test('rich image actions are keyboard-accessible and invalid images are not emitted', () => {
  const valid = 'https://cdn.example.invalid/a.png';
  function image(src, alt) {
    const attrs = {src,alt};
    return {nodeType:1,tagName:'IMG',getAttribute:(k)=>attrs[k]??null};
  }
  class DOMParser {
    parseFromString() { return {body:{childNodes:[image(valid,'Preview'),image('file:///bad','bad')]}}; }
  }
  const {spRichNodes: rich} = functions({DOMParser, reactExports:{createElement:(tag,props)=>({tag,props})}});
  const clicks=[];
  const result=rich('synthetic',(src)=>clicks.push(src),'Xem ảnh');
  assert.equal(result.length,1);
  const props=result[0].props;
  assert.equal(props.role,'button'); assert.equal(props.tabIndex,0); assert.equal(props['aria-label'],'Xem ảnh: Preview');
  let prevent=0,stop=0;
  const keydown=(key)=>props.onKeyDown({key,preventDefault:()=>prevent++,stopPropagation:()=>stop++});
  keydown('ArrowRight');keydown('Enter');keydown(' ');
  assert.deepEqual(clicks,[valid,valid]); assert.equal(prevent,2);assert.equal(stop,2);
});
test('media upgrader is idempotent in upgraded sources and rejects unknown changes', () => {
  assert.equal(upgradeWorkshopMedia(script,script),script);
  assert.throws(()=>upgradeWorkshopMedia(script.replace('function spBbcodeToHtml(input) {','function spBbcodeToHtml(input) {/*unknown*/'),script),/Unknown packed/);
});
test('an explicit paired thumbnail is a fallback even outside GameBanana naming rules',()=>{
  const {spMergeImages: merge}=functions();
  const main='https://cdn.example.invalid/original.png', thumbnail='https://thumbs.example.invalid/other-id.png';
  const detail=[{url:main,thumb:thumbnail,caption:'Paired thumbnail'}];
  assert.deepEqual(JSON.parse(JSON.stringify(merge([],detail))),[{url:main,caption:'Paired thumbnail'}]);
  assert.deepEqual(JSON.parse(JSON.stringify(merge([],detail,[main]))),[{url:thumbnail,caption:'Paired thumbnail'}]);
  assert.equal(merge([],detail,[main,thumbnail]).length,0);
  assert.equal(merge([],[{url:main,thumb:'http://example.invalid/insecure'}],[main]).length,0);
});

test('plain Workshop HTTP(S) links keep the entire query string and fragment', () => {
  const {spBodyHtml: body} = functions();
  const text = 'https://example.invalid/guide?lang=vi&page=2&name=a%26b#next';
  const escaped = 'https://example.invalid/guide?lang=vi&amp;page=2&amp;name=a%26b#next';
  assert.equal(body({format:'plain',text}), '<a href="' + escaped + '">' + escaped + '</a>');
  assert.equal(body({format:'plain',text:'http://example.invalid/?a=1&b=2'}), '<a href="http://example.invalid/?a=1&amp;b=2">http://example.invalid/?a=1&amp;b=2</a>');
});

test('plain Workshop link formatting escapes HTML and attributes exactly once', () => {
  const {spPlainHtml: plain} = functions();
  const value = '<a title="Hi"> &lt; https://example.invalid/?a=1&b=&quot;" onclick="bad"> </a>';
  const escaped = 'https://example.invalid/?a=1&amp;b=&amp;quot;';
  assert.equal(plain(value), '&lt;a title=&quot;Hi&quot;&gt; &amp;lt; <a href="' + escaped + '">' + escaped + '</a>&quot; onclick=&quot;bad&quot;&gt; &lt;/a&gt;');
});

test('plain Workshop links retain punctuation boundaries, line breaks and literal spacing', () => {
  const {spPlainHtml: plain} = functions();
  const a='https://example.invalid/a?x=1&amp;y=2';
  const b='http://example.invalid/b';
  assert.equal(plain('See (https://example.invalid/a?x=1&y=2)。\r\nNext  '+b+'，done\n'), 'See (<a href="'+a+'">'+a+'</a>)。<br>Next  <a href="'+b+'">'+b+'</a>，done<br>');
});

test('plain links and their existing rich URL guard remain restricted to HTTP(S)', () => {
  const {spPlainHtml: plain,spHttpUrl: safe} = functions();
  for (const s of ['javascript:alert(1)','data:text/html,<b>hi</b>','file:///a','ftp://example.invalid/a','//example.invalid/a']) {
    assert.ok(!plain(s).includes('<a '),s);
    assert.equal(safe(s,false),'',s);
  }
  assert.equal(safe('https://name:pass@example.invalid/?x=1&y=2',false),'');
  assert.equal(safe('https://example.invalid/a\u0000b',false),'');
  const href='https://example.invalid/?x=1&y=2';
  assert.equal(safe(href,false),href);
  assert.equal(safe('http://example.invalid/?x=1&y=2',true),'');
});

test('plain formatter rejects malformed HTTP(S), credentials and embedded control characters before anchor emission', () => {
  const {spPlainHtml: plain, spHttpUrl: safe} = functions();
  for (const input of [
    'https://?x=1&y=2', 'http://[broken]/?x=1&y=2',
    'https://name@example.invalid/?x=1&y=2', 'https://name:pass@example.invalid/?x=1&y=2',
    'https://example.invalid/a\u0000b?x=1&y=2', 'https://example.invalid/a\u007fb?x=1&y=2'
  ]) {
    assert.equal(safe(input,false),'',input);
    assert.equal(plain(input),input.replaceAll('&','&amp;'),input);
    assert.ok(!plain(input).includes('<a '),input);
  }
  const valid = 'https://example.invalid/a?x=1&y=2#anchor';
  const escaped = 'https://example.invalid/a?x=1&amp;y=2#anchor';
  assert.equal(plain(valid), '<a href="'+escaped+'">'+escaped+'</a>');
  const unicode = 'https://example.invalid/Việt?x=1&y=2';
  const unicodeEscaped = 'https://example.invalid/Việt?x=1&amp;y=2';
  assert.equal(plain(unicode), '<a href="'+unicodeEscaped+'">'+unicodeEscaped+'</a>');
});

const oldPlainHtml = "function spPlainHtml(text) {\n  return String(text || \"\").replace(/&/g, \"&amp;\").replace(/</g, \"&lt;\").replace(/>/g, \"&gt;\").replace(/\"/g, \"&quot;\").replace(/https?:\\/\\/[^\\s<>&\"'\uff0c\u3002\uff09)]+/g, (u) => `<a href=\"${u}\">${u}</a>`).replace(/\\r?\\n/g, \"<br>\");\n}";
test('packed Workshop transform updates only exact legacy plain formatter in LF/CRLF', () => {
  const head = script.indexOf('function spPlainHtml('), tail = script.indexOf('function spBodyHtml(',head);
  const installed = script.slice(head,tail);
  assert.notEqual(installed.trim(),oldPlainHtml);
  for (const eol of ['\n','\r\n']) {
    const expected = ('/* before */\n'+script+'function WorkshopDetail(props) {}\n/* after */').replace(/\r\n/g,'\n').replace(/\n/g,eol);
    const legacy = expected.replace(installed.replace(/\r\n/g,'\n').replace(/\n/g,eol),oldPlainHtml.replace(/\n/g,eol)+eol);
    assert.notEqual(legacy,expected);
    for (const upgrade of [upgradeWorkshopMedia,upgradeWorkshopRenderer]) {
      assert.equal(upgrade(legacy,script),expected);
      assert.equal(upgrade(expected,script),expected);
      assert.throws(()=>upgrade(legacy.replace('function spPlainHtml(text) {','function spPlainHtml(text) {/*unknown*/'),script),/Unknown packed/);
      assert.throws(()=>upgrade(legacy.replace('function spPlainHtml(text) {','function spPlainHtml(text) {}\nfunction spPlainHtml(text) {'),script),/Unrecognized packed/);
      assert.equal(upgrade('const unrelated = 1;',script),'const unrelated = 1;');
    }
  }
});

test('plain links preserve balanced parentheses in a wiki-style path and nested query', () => {
  const {spPlainHtml: plain, spHttpUrl: safe} = functions();
  for (const input of [
    'https://example.invalid/wiki/Example_(topic)?tab=guide&lang=vi',
    'https://example.invalid/page?x=(a(b))&lang=vi',
    'http://example.invalid/a_(b_(c))#section'
  ]) {
    const escaped=input.replaceAll('&','&amp;');
    assert.equal(safe(input,false),input);
    assert.equal(plain(input),'<a href="'+escaped+'">'+escaped+'</a>');
  }
});

test('balanced links retain outer unmatched punctuation and adjacent links', () => {
  const {spPlainHtml: plain} = functions();
  const a='https://example.invalid/a_(b)?x=1&y=2', escaped=a.replaceAll('&','&amp;');
  const b='http://example.invalid/b';
  const link=x=>'<a href="'+x+'">'+x+'</a>';
  assert.equal(plain('('+a+'))'+b+'），done'), '('+link(escaped)+'))'+link(b)+'），done');
  assert.equal(plain(a+')trailing prose'),link(escaped)+')trailing prose');
  assert.equal(plain('('+b+')'), '('+link(b)+')');
  assert.equal(plain(a+')https://example.invalid/c'),link(escaped)+')'+link('https://example.invalid/c'));
});

test('parenthesis scanning does not bypass the existing URL validation or escaping', () => {
  const {spPlainHtml: plain, spHttpUrl: safe} = functions();
  const text='https://example.invalid/a_(b)?a=1&b=&quot;';
  const escaped='https://example.invalid/a_(b)?a=1&amp;b=&amp;quot;';
  assert.equal(plain('<b>"'+text+'" onclick="bad"</b>'), '&lt;b&gt;&quot;<a href="'+escaped+'">'+escaped+'</a>&quot; onclick=&quot;bad&quot;&lt;/b&gt;');
  for(const invalid of [
    'https://name:pass@example.invalid/a_(b)?x=1&y=2',
    'https://example.invalid/a_(b)\u0000bad?x=1&y=2',
    'https://example.invalid/a_(b)\u007fbad?x=1&y=2',
    'https://[broken]/a_(b)?x=1&y=2',
    'https://?q=(x)&y=2'
  ]) {
    assert.equal(safe(invalid,false),'');
    assert.equal(plain(invalid),invalid.replaceAll('&','&amp;'));
    assert.ok(!plain(invalid).includes('<a '),invalid);
  }
  for(const input of ['javascript:alert(1)','file:///a_(b)','ftp://example.invalid/a_(b)']) {
    assert.ok(!plain(input).includes('<a '),input);
  }
});

const previousPlainHtml = "function spPlainHtml(text) {\n  const escape = (value) => value.replace(/&/g, \"&amp;\").replace(/</g, \"&lt;\").replace(/>/g, \"&gt;\").replace(/\"/g, \"&quot;\");\n  // Match URLs before escaping: a query separator must stay part of the link.\n  return String(text || \"\").split(/(https?:\\/\\/[^\\s<>\"'\uff0c\u3002\uff09)]+)/g).map((part, i) => {\n    const safe = escape(part);\n    return i % 2 && spHttpUrl(part, false) ? `<a href=\"${safe}\">${safe}</a>` : safe;\n  }).join(\"\").replace(/\\r?\\n/g, \"<br>\");\n}";
test('packed migration upgrades the exact prior query-string formatter, preserving LF/CRLF and surrounding code', () => {
  const a=script.indexOf('function spPlainHtml('), b=script.indexOf('function spBodyHtml(',a);
  const installed=script.slice(a,b);
  assert.notEqual(installed.trim(),previousPlainHtml);
  for(const eol of ['\n','\r\n']) {
    const expected=('/* before */\n'+script+'function WorkshopDetail(props) {}\n/* after */').replace(/\r\n/g,'\n').replace(/\n/g,eol);
    const prev=expected.replace(installed.replace(/\r\n/g,'\n').replace(/\n/g,eol),previousPlainHtml.replace(/\n/g,eol)+eol);
    assert.notEqual(prev,expected);
    for(const upgrade of [upgradeWorkshopMedia,upgradeWorkshopRenderer]) {
      assert.equal(upgrade(prev,script),expected);
      assert.equal(upgrade(expected,script),expected);
      assert.throws(()=>upgrade(prev.replace('function spPlainHtml(text) {','function spPlainHtml(text) {/*unknown*/'),script),/Unknown packed/);
    }
  }
});

test('nested BBCode list keeps choices under their ordered parent and the following top-level item', () => {
  const {spBbcodeToHtml: bb} = functions();
  assert.equal(bb('[list=1][*]Choose an edition[list][*]Standard[*]Deluxe[/list][*]Read the guide[/list]'),
    '<ol><li>Choose an edition<ul><li>Standard</li><li>Deluxe</li></ul></li><li>Read the guide</li></ol>');
});
test('nested BBCode list preserves three levels, sibling lists, trailing text and inline formatting', () => {
  const {spBbcodeToHtml: bb} = functions();
  assert.equal(bb('before[LIST][*]group[list=1][*][b]pick[/b][list][*]A[/*][/list][/list] then [list][*]B[/list][*]last[/LIST]after'),
    'before<ul><li>group<ol><li><strong>pick</strong><ul><li>A</li></ul></li></ol> then <ul><li>B</li></ul></li><li>last</li></ul>after');
});
test('flat and malformed BBCode lists retain prior display, as do literal tags in code', () => {
  const {spBbcodeToHtml: bb} = functions();
  for(const [input,expected] of [
    ['[list=][*] A [/*][*] [*] B [/list]','<ol><li>A</li><li>B</li></ol>'],
    ['[list][*]open','[list]• open'],['close[/list]','close[/list]'],
    ['[list][*]A[/list][/list]','<ul><li>A</li></ul>[/list]'],
    ['[code][list][*]literal[/list][/code]','<pre><code>&#91;list]&#91;*]literal&#91;/list]</code></pre>']
  ]) assert.equal(bb(input),expected);
});
test('packed BBCode list migration accepts the exact old blocks for both line endings, preserves neighbors, rejects drift', () => {
  const start=script.indexOf('  const pairs = '), end=script.indexOf('  s = s.replace(/\\[\\/?(?:size', start);
  assert.ok(start>=0&&end>start);
  const oldBlock="  s = s.replace(/\\[list(=[^\\]]*)?\\]([\\s\\S]*?)\\[\\/list\\]/gi, (_, ordered, body) => {\n    const items = body.replace(/\\[\\/\\*\\]/g, \"\").split(/\\[\\*\\]/).map((x) => x.replace(/^\\s+|\\s+$/g, \"\")).filter(Boolean);\n    const tag = ordered ? \"ol\" : \"ul\";\n    return `<${tag}>${items.map((x) => `<li>${x}</li>`).join(\"\")}</${tag}>`;\n  });\n  s = s.replace(/\\[\\*\\]/g, \"• \").replace(/\\[\\/\\*\\]/g, \"\").replace(/\\[line\\]/gi, \"<hr>\");\n  const pairs = { b: \"strong\", i: \"em\", u: \"u\", s: \"s\", heading: \"h4\", quote: \"blockquote\", spoiler: \"details\" };\n  for (const [from, to] of Object.entries(pairs)) {\n    s = s.replace(new RegExp(`\\\\[${from}(?:=[^\\\\]]*)?\\\\]`, \"gi\"), to === \"details\" ? \"<details><summary>Spoiler</summary>\" : `<${to}>`);\n    s = s.replace(new RegExp(`\\\\[\\\\/${from}\\\\]`, \"gi\"), `</${to}>`);\n  }\n";
  const astraNestedBlock="  const renderList = (ordered, body) => {\n    const items = body.replace(/\\[\\/\\*\\]/g, \"\").split(/\\[\\*\\]/).map((x) => x.trim()).filter(Boolean);\n    const tag = ordered ? \"ol\" : \"ul\";\n    return `<${tag}>${items.map((x) => `<li>${x}</li>`).join(\"\")}</${tag}>`;\n  };\n  // Close inside-out so an inner terminator cannot end its parent's list.\n  // Keep the previous flat behavior for unbalanced or unusually deep markup.\n  const listStack = [], listParts = [];\n  const appendListText = (v) => (listStack.length ? listStack[listStack.length - 1].parts : listParts).push(v);\n  let listAt = 0, listOk = true;\n  for (const m of s.matchAll(/\\[(\\/list|list(=[^\\]]*)?)\\]/gi)) {\n    appendListText(s.slice(listAt, m.index));\n    if (m[1][0] === \"/\") {\n      if (!listStack.length) { listOk = false; break; }\n      const top = listStack.pop();\n      appendListText(renderList(top.ordered, top.parts.join(\"\")));\n    } else {\n      if (listStack.length === 32) { listOk = false; break; }\n      listStack.push({ ordered: Boolean(m[2]), parts: [] });\n    }\n    listAt = m.index + m[0].length;\n  }\n  if (listOk && !listStack.length) {\n    listParts.push(s.slice(listAt));\n    s = listParts.join(\"\");\n  } else {\n    s = s.replace(/\\[list(=[^\\]]*)?\\]([\\s\\S]*?)\\[\\/list\\]/gi, (_, ordered, body) => renderList(ordered, body));\n  }\n  s = s.replace(/\\[\\*\\]/g, \"• \").replace(/\\[\\/\\*\\]/g, \"\").replace(/\\[line\\]/gi, \"<hr>\");\n  const pairs = { b: \"strong\", i: \"em\", u: \"u\", s: \"s\", heading: \"h4\", quote: \"blockquote\", spoiler: \"details\" };\n  for (const [from, to] of Object.entries(pairs)) {\n    s = s.replace(new RegExp(`\\\\[${from}(?:=[^\\\\]]*)?\\\\]`, \"gi\"), to === \"details\" ? \"<details><summary>Spoiler</summary>\" : `<${to}>`);\n    s = s.replace(new RegExp(`\\\\[\\\\/${from}\\\\]`, \"gi\"), `</${to}>`);\n  }\n";
  for(const nl of ['\n','\r\n']) {
    const eol=(s)=>s.replace(/\r\n/g,'\n').replace(/\n/g,nl);
    const expected=eol('/* before */\n'+script+'function WorkshopDetail(props) {}\n/* after */');
    for (const hist of [oldBlock, astraNestedBlock]) {
      const legacy=eol('/* before */\n'+script.slice(0,start)+hist+script.slice(end)+'function WorkshopDetail(props) {}\n/* after */');
      for(const upgrade of [upgradeWorkshopMedia,upgradeWorkshopRenderer]) {
        assert.equal(upgrade(legacy,script),expected);
        assert.equal(upgrade(expected,script),expected);
        assert.throws(()=>upgrade(legacy.replace('function spBbcodeToHtml(input) {','function spBbcodeToHtml(input) {/*drift*/'),script),/Unknown packed/);
      }
    }
  }
});

test('BBCode list items isolate inline formatting tags across item boundaries without breaking outer wrappers', () => {
  const {spBbcodeToHtml: bb} = functions();
  assert.equal(bb('[list][*][b]one[*]two[/b][/list]'), '<ul><li><strong>one</strong></li><li>two</li></ul>');
  assert.equal(bb('[list][*][b][i]one[*]two[/i][/b][/list]'), '<ul><li><strong><em>one</em></strong></li><li>two</li></ul>');
  assert.equal(bb('[list][*][spoiler=note]hidden[*]next[/spoiler][/list]'), '<ul><li><details><summary>Spoiler</summary>hidden</details></li><li>next</li></ul>');
  assert.equal(bb('[b][list][*]one[*]two[/list][/b]'), '<strong><ul><li>one</li><li>two</li></ul></strong>');
  assert.equal(bb('[code][*][b]lit[/b][/code]'), '<pre><code>&#91;*]&#91;b]lit&#91;/b]</code></pre>');
});

test('BBCode nested list depth 32 stays structural while depth 33 falls back to legacy escaping <, >, &', () => {
  const {spBbcodeToHtml: bb} = functions();
  const makeNested = (depth, inner) => '[list][*]'.repeat(depth) + inner + '[/list]'.repeat(depth);
  const d32 = bb(makeNested(32, 'leaf'));
  assert.equal((d32.match(/<ul>/g) || []).length, 32);
  assert.equal((d32.match(/<\/ul>/g) || []).length, 32);
  assert.ok(d32.includes('<li>leaf</li>'));

  // Depth 33 exceeds the 32-level cap and falls back to the non-nested legacy regex,
  // preserving HTML escaping of <, >, & in the content.
  const d33 = bb(makeNested(33, 'a<b>&c'));
  assert.ok(!d33.includes('a<b>'), 'raw angle brackets must stay escaped on depth-33 fallback');
  assert.ok(d33.includes('a&lt;b&gt;&amp;c'), 'escaped text preserved on depth-33 fallback: ' + d33);
  assert.ok(d33.includes('[/list]'), 'depth-33 triggers whole-input legacy fallback leaving outer [/list] unmatched');
});

test('explicit cross-host detail thumbnail promotes its matching catalog slide without moving neighbors', () => {
  const {spMergeImages: merge} = functions();
  const prev='https://a.invalid/one', next='https://a.invalid/two';
  const small='https://thumbs.invalid/view.png?id=3', large='https://art.invalid/full.jpg';
  const from = (v) => JSON.parse(JSON.stringify(v));
  assert.deepEqual(from(merge([prev,small,next], [{url:large,thumb:small,caption:'Landscape'}])),
    [{url:prev,caption:''},{url:large,caption:'Landscape'},{url:next,caption:''}]);
});

test('a promoted catalog slide has one captioned fallback after the full image fails', () => {
  const {spMergeImages: merge} = functions();
  const small='https://thumbs.invalid/view.png?id=3', large='https://art.invalid/full.jpg';
  const pairs=[{url:large,thumb:small,caption:'Landscape'}, {url:large,thumb:small,caption:'Other caption'}];
  const view=(failed)=>JSON.parse(JSON.stringify(merge([small,large,small],pairs,failed)));
  assert.deepEqual(view([large]), [{url:small,caption:'Landscape'}]);
  assert.deepEqual(view([small]), [{url:large,caption:'Landscape'}]);
  assert.deepEqual(view([large,small]), []);
});

test('an ambiguous shared thumbnail, another explicit primary, and a different query are not collapsed', () => {
  const {spMergeImages: merge} = functions();
  const small='https://thumbs.invalid/preview?id=3', different='https://thumbs.invalid/preview?id=4';
  const a='https://art.invalid/a', b='https://art.invalid/b';
  const image=(url,thumb,caption)=>({url,thumb,caption});
  const view=detail=>Array.from(merge([small,different],detail), x=>[x.url,x.caption]);
  assert.deepEqual(view([image(a,small,'A'),image(b,small,'B')]),[[small,''],[different,''],[a,'A'],[b,'B']]);
  assert.deepEqual(view([image(a,small,'A'),image(small,'','Cover')]),[[small,'Cover'],[different,''],[a,'A']]);
  assert.deepEqual(view([image(a,small,'A')]),[[a,'A'],[different,'']]);
});

test('packed gallery upgrade accepts only the exact prior catalog and detail merger, with either line ending', () => {
  const start=script.indexOf('  const detailImages = Array.isArray(detail) ? detail : [];');
  const stop=script.indexOf('  for (const item of items) {',start);
  assert.ok(start>=0 && stop>start);
  const previous="  const items = [\n    ...(Array.isArray(catalog) ? catalog : []).map((url) => ({ url, caption: \"\" })),\n    ...(Array.isArray(detail) ? detail : [])\n  ];";
  for(const nl of ['\n','\r\n']) {
    const eol=(s)=>s.replace(/\r\n/g,'\n').replace(/\n/g,nl);
    const head='/* before */\n',tail='function WorkshopDetail(props) {}\n/* after */';
    const current=eol(head+script+tail);
    const old=eol(head+script.slice(0,start)+previous+'\n'+script.slice(stop)+tail);
    for(const upgrade of [upgradeWorkshopMedia,upgradeWorkshopRenderer]){
      assert.equal(upgrade(old,script),current);
      assert.equal(upgrade(current,script),current);
      assert.throws(()=>upgrade(old.replace('function spMergeImages(', 'function spMergeImages(/* unknown */'),script),/Unknown packed/);
    }
  }
});
