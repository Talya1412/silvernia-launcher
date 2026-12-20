const fs=require('fs'),acorn=require('acorn'),walk=require('acorn-walk')
let files=['out/renderer/assets/index-DVYq6viX.js','out/main/index.cjs','out/renderer/index.html'],rows=[],misc={}
for(let f of files.slice(0,2)){
let s=fs.readFileSync(f,'utf8'),tree=acorn.parse(s,{ecmaVersion:'latest',sourceType:f.endsWith('cjs')?'script':'module'}),seen=new Set()
let cn=x=>x&&/[一-龥]/.test(s.slice(x.start,x.end))
function add(x,type){
 if(!x||seen.has(x.start))return
 let a=x.type==='Literal'&&typeof x.value==='string'?[x.value]:x.type==='TemplateLiteral'?x.quasis.map(q=>q.value.cooked):null
 if(!a||!/[a-zA-Z]/.test(a.join(''))||cn(x)&&a.join('').match(/[一-龥]/))return
 seen.add(x.start);rows.push([f,x.start,x.end,a,x.expressions?.map(e=>s.slice(e.start,e.end))||[],type])
}
walk.simple(tree,{
CallExpression(x){let [a,b]=x.arguments;if(x.arguments.length===2&&cn(a)&&['Literal','TemplateLiteral'].includes(a.type)){add(b,'call:'+s.slice(x.callee.start,x.callee.end))}},
ObjectExpression(x){let p=k=>x.properties.find(y=>(y.key?.name||y.key?.value)===k)?.value;if(p('zh'))add(p('en'),'obj');if(p('zh-CN'))add(p('en-US'),'locale')},
ConditionalExpression(x){if(cn(x.consequent))add(x.alternate,'cond');if(cn(x.alternate))add(x.consequent,'cond')},
})
}
fs.writeFileSync('rows.json',JSON.stringify(rows))
for(let r of rows)misc[r[5]]=(misc[r[5]]||0)+1
console.log(misc,new Set(rows.map(r=>r[3].join('@'))).size)
