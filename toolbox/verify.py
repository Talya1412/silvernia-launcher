import json,struct,hashlib,pathlib
def files(path):
 b=pathlib.Path(path).read_bytes()
 off=8+struct.unpack_from('<I',b,4)[0]
 h=json.loads(b[16:16+struct.unpack_from('<I',b,12)[0]])
 def read(d,p=''):
  for k,v in d['files'].items():
   n=p+k
   if 'files' in v:yield from read(v,n+'/')
   elif 'offset' in v:
    i=off+int(v['offset'])
    yield n,hashlib.sha256(b[i:i+v['size']]).hexdigest()
 return dict(read(h))
a=files('resources/app.asar');b=files('../../outputs/SilverPalace-VI-1.7.4/resources/app.asar')
assert a.keys()==b.keys()
diff={k for k in a if a[k]!=b[k]}
print(len(a),diff)
assert diff=={'out/main/index.cjs','out/preload/index.cjs','out/renderer/index.html','out/renderer/assets/index-DVYq6viX.js','out/renderer/assets/index-BWApG9Tp.css'}
