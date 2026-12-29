import hashlib, json, sys, types
from importlib.util import spec_from_loader
data = open(sys.argv[1], 'rb').read()
if hashlib.sha256(data).hexdigest() != sys.argv[2]: raise SystemExit(1)
class Scripts:
    files = json.loads(data)
    def find_spec(self, name, path=None, target=None, make=spec_from_loader):
        return make(name, self) if name in self.files else None
    def create_module(self, spec): return None
    def exec_module(self, module): exec(compile(self.files[module.__name__], module.__name__, 'exec'), vars(module))
sys.meta_path.insert(0, Scripts())
del sys.argv[1:3]
main = sys.modules['__main__'] = types.ModuleType('__main__')
exec(compile(Scripts.files['window_mode'], 'window_mode', 'exec'), vars(main))