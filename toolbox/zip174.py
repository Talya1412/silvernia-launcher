from pathlib import Path as P
import json, hashlib, zipfile

root = P('../../outputs/SilverPalace-VI-1.7.4')
pkg_name = 'SilverPalace-Toolbox-1.7.4'
items = json.loads(json.loads(P('check.json').read_bytes())['manifest'])['files']

# Include base manifest files, vi.pak, English README.txt, and all bundled MFG 6x payload files
mfg_dir = root / 'resources/silver/mfg6x'
assert mfg_dir.is_dir(), f'Missing bundled payload directory: {mfg_dir}'
mfg_files = sorted(f.relative_to(root).as_posix() for f in mfg_dir.rglob('*') if f.is_file())
assert len(mfg_files) == 14, f'Expected 14 bundled MFG 6x payload files, found {len(mfg_files)}'

fast_launch = 'resources/silver/scripts/FastLaunch-SilverPalace.ps1'
assert (root / fast_launch).is_file(), f'Missing FastLaunch script: {root / fast_launch}'

files = [x['path'] for x in items] + ['locales/vi.pak', 'README.txt', fast_launch] + mfg_files

assert all(
    hashlib.sha256((root / x['path']).read_bytes()).hexdigest() == x['sha256']
    for x in items
    if x['path'] not in ['SilverPalaceToolbox.exe', 'resources/app.asar']
)
assert (root / 'SilverPalaceToolbox.exe').read_bytes() == P('../runtime/electron.exe').read_bytes()

out = root.parent / (pkg_name + '.zip')
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=4) as z:
    for f in files:
        z.write(root / f, pkg_name + '/' + f)

with zipfile.ZipFile(out) as z:
    assert len(z.namelist()) == len(files)
    for f in files:
        assert z.read(pkg_name + '/' + f) == (root / f).read_bytes()

sha = hashlib.sha256(out.read_bytes()).hexdigest()
print(f'{pkg_name}.zip: {len(files)} files ({len(mfg_files)} bundled MFG 6x), {out.stat().st_size:,} bytes, SHA-256: {sha}')
