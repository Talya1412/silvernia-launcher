from pathlib import Path as P
import json,re
read=lambda p:json.loads(P(p).read_text('utf8'))
d=read('../vi.json')
a=list(dict.fromkeys(t.strip() for row in read('rows.json') for y in row[3] for t in y.split('\n') if t.strip() and re.search('[a-zA-Z]',t) and t.strip() not in d))
P('new.json').write_text(json.dumps(a,ensure_ascii=False),'utf8')
print(len(a))
for i,v in enumerate(a):print(i,v)
