const fs=require('fs'),a=require('acorn'),w=require('acorn-walk'),s=fs.readFileSync('out/renderer/assets/index-DVYq6viX.js','utf8'),r=new Set(require('./rows.json').map(x=>x[1]))
w.simple(a.parse(s,{sourceType:'module',ecmaVersion:'latest'}),{CallExpression(x){let [m,n]=x.arguments;if(n&&['t2','tr','tr$1','t','_t'].includes(s.slice(x.callee.start,x.callee.end))&&!r.has(n.start)&&/[a-zA-Z]{3}/.test(s.slice(n.start,n.end))) console.log(s.slice(n.start,n.end))}})


