import json,struct,pathlib
b=pathlib.Path('resources/app.asar').read_bytes()
off=8+struct.unpack_from('<I',b,4)[0]
h=json.loads(b[16:16+struct.unpack_from('<I',b,12)[0]])
def walk(d,p=''):
 for k,v in d['files'].items():
  n=p+k
  if 'files' in v: yield from walk(v,n+'/')
  else: yield n,v
for n,v in walk(h):
 if n.startswith('node_modules'):continue
 if n.endswith(('.js','.html','.json','.css','.jsc','.cjs')):
  print(n,v['size'])
  f=pathlib.Path(n);f.parent.mkdir(exist_ok=True,parents=True)
  i=off+int(v['offset']);f.write_bytes(b[i:i+v['size']])

