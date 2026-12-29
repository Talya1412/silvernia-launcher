#!/usr/bin/env python3
"""Validate an explicitly supplied Windows release folder without executing it."""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
REQUIRED = ("SilverniaLauncher.exe", "silvernia-cli.exe", "silvernia-mods.exe",
            "WebView2Loader.dll", "resources/silver/bin/sp-helper.exe")
OPTISCALER = {'resources/licenses/optiscaler/README.txt',
              *(f'resources/licenses/optiscaler/azur{v}-source.patch' for v in (11, 12, 13, 14, 15, 18))}
NOTICES = ("LICENSE", "resources/silver/HotReload/Aurora-LICENSE.txt",
           "resources/silver/freecam-dither/ue4ss/LICENSE",
           "resources/licenses/7-zip/License.txt", "resources/licenses/7-zip/README.txt",
           "resources/licenses/reshade/README.txt")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="staged release folder")
    parser.add_argument("--mode", choices=("debug", "release"), default="debug")
    args = parser.parse_args()
    root = args.folder.absolute()
    errors, warnings = [], []
    if not root.is_dir() or root.is_symlink() or getattr(root, 'is_junction', lambda: False)():
        print(f"FAIL: stage must be a real directory: {root}", file=sys.stderr)
        return 1

    manifest = {}
    try:
        for line in (HERE / 'silver-manifest.sha256').read_text(encoding='utf-8').splitlines():
            match = re.fullmatch(r'([0-9a-f]{64})  ([^\r\n]+)', line)
            if not match:
                raise ValueError('invalid manifest line')
            digest, name = match.groups()
            parts = name.split('/')
            if any(part in ('', '.', '..') or '\\' in part for part in parts) or name in manifest:
                raise ValueError(f'invalid or duplicate manifest path: {name}')
            manifest[name] = digest
        if not manifest:
            raise ValueError('empty manifest')
    except (OSError, ValueError) as exc:
        print(f'FAIL: manifest: {exc}', file=sys.stderr)
        return 1

    links = set()
    actual = set()
    for base, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            p = Path(base) / name
            rel = p.relative_to(root).as_posix()
            if p.is_symlink() or getattr(p, 'is_junction', lambda: False)():
                links.add(rel)
                errors.append(f'link forbidden: {rel}')
                if name in dirs:
                    dirs.remove(name)
            elif name in files:
                actual.add(rel)
            if re.search(r'(^|/)(?:apmi[^/]*|azur-[^/]*|core\.azp)$', rel, re.I):
                errors.append(f'Azur payload forbidden: {rel}')

    for name in REQUIRED:
        p = root / name
        if name not in actual or p.stat().st_size == 0:
            errors.append(f'missing or empty required file: {name}')
    for name in NOTICES:
        if name not in actual or (root / name).stat().st_size == 0:
            (errors if args.mode == 'release' else warnings).append(f'missing or empty notice: {name}')

    for rel, expected in manifest.items():
        name = 'resources/silver/' + rel
        if name not in actual:
            if name not in NOTICES or args.mode == 'release':
                errors.append(f'missing manifest payload: {name}')
            continue
        try:
            with (root / name).open('rb') as stream:
                digest = hashlib.file_digest(stream, 'sha256').hexdigest()
            if digest != expected:
                errors.append(f'hash mismatch: {name}')
        except OSError as exc:
            errors.append(f'cannot read {name}: {exc}')

    allowed = set(REQUIRED) | set(NOTICES) | OPTISCALER | {'resources/silver/' + name for name in manifest}
    for name in sorted(actual - allowed):
        errors.append(f'unexpected staged file: {name}')

    executable = root / 'SilverniaLauncher.exe'
    if 'SilverniaLauncher.exe' in actual and executable.stat().st_size:
        spec = importlib.util.spec_from_file_location('windows_manifest', HERE / 'check-windows-manifest.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        try:
            module.check(executable)
        except (OSError, ValueError, module.struct.error) as exc:
            errors.append(f'Windows manifest: {exc}')
    for message in warnings:
        print(f'WARNING: {message}')
    for message in errors:
        print(f'FAIL: {message}', file=sys.stderr)
    if errors:
        return 1
    print(f'PASS: staged layout, payload hashes and Windows manifest ({args.mode}); notice presence is not a legal assessment')
    return 0


if __name__ == '__main__':
    sys.exit(main())
