const fs=require('fs'),ac=require('acorn'),s=fs.readFileSync('localized-index-DVYq6viX.js','utf8')
ac.parse(s,{ecmaVersion:'latest',sourceType:'module'})
let expr=s.split('\n').find(x=>x.includes('Bạn đã bật "+String(enabled)')).trim()
for(let n of [1,5])console.log(new Function('enabled','return '+expr)(n))
