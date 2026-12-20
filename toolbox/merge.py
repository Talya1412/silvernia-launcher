from pathlib import Path as P
import json
rd=lambda p:json.loads(P(p).read_text('utf8'))
d=rd('../vi.json');k=rd('new.json');seen=set()
for l in P('newvi').read_text('utf8').splitlines():
 n,v=l.split(' ',1)
 for i,x in enumerate(v.split('|'),int(n)):
  assert i not in seen,i
  seen.add(i);d[k[i]]=x
assert len(seen)==len(k),set(range(len(k)))-seen
P('vi.json').write_text(json.dumps(d,ensure_ascii=False,indent=2),'utf8')
