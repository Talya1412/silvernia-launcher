#!/usr/bin/env python3
"""
Patch dlss5-nr.addon64 (v15.2.0.3000) to disable the hardcoded 512 MiB DXGI
VRAM budget guard that holds NRPasses at 1 and auto-downgrades VRAM mode.

Target (ImageBase 0x180000000, .text VA 0x1000 / file offset 0x400):
  RVA 0xeed65 (file offset 0xee165):
    mov qword ptr [rbp+0x38], 0x200  -> 0x0      (margin_mb = 0)
    mov byte  ptr [rbp+0x40], 1      -> 0        (budget_guard = off)
    lea rax, [rip+0xb08b28] ("on")   -> +0xb08b25 ("off")
    mov qword ptr [rbp+0xc0], 2      -> 3        (len("off") = 3)
"""

import argparse
import hashlib
import json
import pathlib
import shutil
import sys

FILE_OFF = 0xEE165
ORIG_BYTES = bytes.fromhex(
    "48 c7 45 38 00 02 00 00"  # mov qword ptr [rbp+0x38], 0x200
    "c6 45 40 01"              # mov byte  ptr [rbp+0x40], 1
    "48 8d 05 28 8b b0 00"     # lea rax, [rip+0xb08b28] -> "on"
    "48 89 45 b8"              # mov [rbp+0xb8], rax
    "48 c7 45 c0 02 00 00 00"  # mov qword ptr [rbp+0xc0], 2
)
PATCHED_BYTES = bytes.fromhex(
    "48 c7 45 38 00 00 00 00"  # mov qword ptr [rbp+0x38], 0
    "c6 45 40 00"              # mov byte  ptr [rbp+0x40], 0
    "48 8d 05 25 8b b0 00"     # lea rax, [rip+0xb08b25] -> "off"
    "48 89 45 b8"              # mov [rbp+0xb8], rax
    "48 c7 45 c0 03 00 00 00"  # mov qword ptr [rbp+0xc0], 3
)


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sync_install_json(addon_path: pathlib.Path, digest: str) -> None:
    meta = addon_path.parent / "sp-dlss5-install.json"
    if not meta.exists():
        return
    try:
        data = json.loads(meta.read_text(encoding="utf-8"))
        changed = False
        if isinstance(data, dict):
            for key, val in list(data.items()):
                if isinstance(val, dict) and key.lower().endswith("dlss5-nr.addon64"):
                    val["sha256"] = digest
                    changed = True
            if isinstance(data.get("files"), list):
                for entry in data["files"]:
                    if isinstance(entry, dict) and str(entry.get("path", "")).lower().endswith("dlss5-nr.addon64"):
                        entry["sha256"] = digest
                        changed = True
            elif isinstance(data.get("hashes"), dict):
                for k in list(data["hashes"].keys()):
                    if k.lower().endswith("dlss5-nr.addon64"):
                        data["hashes"][k] = digest
                        changed = True
        if changed:
            meta.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            print(f"Updated SHA-256 in {meta.name}: {digest}")
    except Exception as exc:
        print(f"Warning: could not update {meta.name}: {exc}", file=sys.stderr)


def main() -> int:
    ap = argparse.ArgumentParser(description="Disable hardcoded VRAM budget guard in dlss5-nr.addon64 v15.2.0")
    ap.add_argument("target", type=pathlib.Path, help="Path to dlss5-nr.addon64")
    ap.add_argument("--verify", action="store_true", help="Only inspect patch state without modifying")
    ap.add_argument("--restore", action="store_true", help="Restore original bytes (from .orig backup or in-place)")
    args = ap.parse_args()

    target: pathlib.Path = args.target
    if not target.is_file():
        print(f"Error: file not found: {target}", file=sys.stderr)
        return 1

    buf = bytearray(target.read_bytes())
    if len(buf) < FILE_OFF + len(ORIG_BYTES):
        print("Error: file is smaller than expected for dlss5-nr.addon64 v15.2.0.", file=sys.stderr)
        return 1

    actual = bytes(buf[FILE_OFF : FILE_OFF + len(ORIG_BYTES)])

    if args.verify:
        if actual == PATCHED_BYTES:
            print(f"PATCHED (budget_guard=off, margin_mb=0) | SHA-256: {sha256_file(target)}")
            return 0
        if actual == ORIG_BYTES:
            print(f"ORIGINAL (budget_guard=on, margin_mb=512) | SHA-256: {sha256_file(target)}")
            return 0
        print(f"UNKNOWN VERSION at {hex(FILE_OFF)}: {actual.hex(' ')}", file=sys.stderr)
        return 2

    if args.restore:
        bak = target.with_suffix(target.suffix + ".orig")
        if bak.is_file():
            shutil.copy2(bak, target)
        elif actual == PATCHED_BYTES:
            buf[FILE_OFF : FILE_OFF + len(ORIG_BYTES)] = ORIG_BYTES
            target.write_bytes(buf)
        elif actual == ORIG_BYTES:
            print("Already original.")
            return 0
        else:
            print("Error: unrecognized bytes and no .orig backup found.", file=sys.stderr)
            return 2
        digest = sha256_file(target)
        sync_install_json(target, digest)
        print(f"Restored {target} | SHA-256: {digest}")
        return 0

    if actual == PATCHED_BYTES:
        print(f"Already patched | SHA-256: {sha256_file(target)}")
        return 0
    if actual != ORIG_BYTES:
        print(f"Error: unexpected bytes at {hex(FILE_OFF)} (only v15.2.0.3000 is supported).", file=sys.stderr)
        return 2

    bak = target.with_suffix(target.suffix + ".orig")
    if not bak.exists():
        shutil.copy2(target, bak)
        print(f"Backup saved: {bak}")

    buf[FILE_OFF : FILE_OFF + len(PATCHED_BYTES)] = PATCHED_BYTES
    target.write_bytes(buf)
    digest = sha256_file(target)
    sync_install_json(target, digest)
    print(f"Patched successfully: {target}")
    print(f"SHA-256: {digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
