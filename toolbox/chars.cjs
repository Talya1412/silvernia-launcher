let s=require('fs').readFileSync('localized-index-DVYq6viX.js','utf8'),raw=s.split('const rows = /* @__PURE__ */ JSON.parse(`')[1].split('`);')[0],a=JSON.parse(raw.replaceAll('\\\\','\\'))
require('fs').writeFileSync('characters.json',JSON.stringify(a))
console.log(a.length,Object.keys(a[0]))
