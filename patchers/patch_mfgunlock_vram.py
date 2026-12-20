#!/usr/bin/env python3
"""
Patch renodx-mfgunlock.addon64 (v1.13.0.0) so its slDLSSGSetOptions and
slDLSSGGetState wrappers map Streamline sl::Result::eWarnOutOfVRAM (39 / 0x27)
to sl::Result::eOk (0).

Why:
  NVIDIA Streamline 2.14.16 (sl.dlss_g.dll) returns warning 39 (eWarnOutOfVRAM)
  at the end of slDLSSGSetOptions and slDLSSGGetState whenever DXGI CurrentUsage
  exceeds the soft VRAM budget (common on 8 GB GPUs when combining Ray Tracing,
  DLSS 5 NR, and MFG 6x). Both MFG Unlock and UE5's SL_FAILED macro treat any
  non-zero result as an error, downgrading MFG 6x to 2x and disabling DLSS-G.

How (keeps NVIDIA-signed sl.dlss_g.dll 100% untouched on disk):
  - Places pure RIP-relative (ASLR-safe, GUARD_CF=False) wrapper shims in the
    zero-padded tail of .text (VA 0x1803776e0..0x18037777b) and two 8-byte real
    function pointer slots in .detourd padding (VA 0x18072b020..0x18072b02f).
  - Each shim calls the real NVIDIA sl.dlss_g.dll function, converts eax==0x27
    to 0, and returns cleanly under standard Windows x64 ABI.
"""

import argparse
import hashlib
import pathlib
import shutil
import struct
import sys

ORIG_SET_OPT_VA = 0x1805BC210
ORIG_GET_ST_VA  = 0x1805BC268
REAL_SET_OPT_VA = 0x18072B020
REAL_GET_ST_VA  = 0x18072B028

CAVE_INSTALL_SET  = 0x1803776E0
CAVE_INSTALL_GET  = 0x180377700
CAVE_SHIM_SET     = 0x180377720
CAVE_SHIM_GET     = 0x180377740
CAVE_INSTALL_SET2 = 0x180377760

S1_VA, S1_ORIG = 0x1800A4008, bytes.fromhex("48 8b 07 90 48 89 05 fd 81 51 00")
S2_VA, S2_ORIG = 0x1800A408E, bytes.fromhex("48 8b 07 90 48 89 05 cf 81 51 00")
S3_VA, S3_ORIG = 0x18011CCF9, bytes.fromhex("90 48 89 05 0f f5 49 00")


def va_to_text_off(va: int) -> int:
    return va - 0x180000C00


def rel32(next_va: int, target_va: int) -> bytes:
    d = target_va - next_va
    assert -0x80000000 <= d <= 0x7FFFFFFF, f"rel32 out of range: {hex(d)}"
    return struct.pack("<i", d)


def build_install_rdi(base_va: int, real_slot_va: int, shim_va: int, orig_slot_va: int) -> bytes:
    code = bytearray()
    code += b"\x48\x8b\x07"                                         # mov rax, [rdi]
    code += b"\x48\x89\x05" + rel32(base_va + len(code) + 7, real_slot_va)
    code += b"\x48\x8d\x05" + rel32(base_va + len(code) + 7, shim_va)
    code += b"\x48\x89\x05" + rel32(base_va + len(code) + 7, orig_slot_va)
    code += b"\xc3"                                                 # ret
    return bytes(code)


def build_install_rax(base_va: int, real_slot_va: int, shim_va: int, orig_slot_va: int) -> bytes:
    code = bytearray()
    code += b"\x48\x8d\x0d" + rel32(base_va + len(code) + 7, shim_va)
    code += b"\x48\x39\xc8"                                         # cmp rax, rcx
    code += b"\x74\x0e"                                             # je .ret
    code += b"\x48\x89\x05" + rel32(base_va + len(code) + 7, real_slot_va)
    code += b"\x48\x89\x0d" + rel32(base_va + len(code) + 7, orig_slot_va)
    code += b"\xc3"                                                 # ret
    return bytes(code)


def build_shim(base_va: int, real_slot_va: int) -> bytes:
    code = bytearray()
    code += b"\x48\x83\xec\x28"                                     # sub rsp, 0x28
    code += b"\xff\x15" + rel32(base_va + len(code) + 6, real_slot_va)
    code += b"\x83\xf8\x27"                                         # cmp eax, 0x27 (eWarnOutOfVRAM)
    code += b"\x75\x02"                                             # jne +2
    code += b"\x31\xc0"                                             # xor eax, eax (eOk)
    code += b"\x48\x83\xc4\x28"                                     # add rsp, 0x28
    code += b"\xc3"                                                 # ret
    return bytes(code)


def expected_call_patches():
    p1 = b"\xe8" + rel32(S1_VA + 5, CAVE_INSTALL_SET)  + b"\x90" * (len(S1_ORIG) - 5)
    p2 = b"\xe8" + rel32(S2_VA + 5, CAVE_INSTALL_GET)  + b"\x90" * (len(S2_ORIG) - 5)
    p3 = b"\xe8" + rel32(S3_VA + 5, CAVE_INSTALL_SET2) + b"\x90" * (len(S3_ORIG) - 5)
    return [(S1_VA, S1_ORIG, p1), (S2_VA, S2_ORIG, p2), (S3_VA, S3_ORIG, p3)]


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def set_section_vsizes(buf: bytearray, text_vsize: int, detourd_vsize: int) -> None:
    pe_off = struct.unpack_from("<I", buf, 0x3C)[0]
    num_sec = struct.unpack_from("<H", buf, pe_off + 6)[0]
    opt_size = struct.unpack_from("<H", buf, pe_off + 20)[0]
    sec_off = pe_off + 24 + opt_size
    for i in range(num_sec):
        o = sec_off + i * 40
        name = bytes(buf[o : o + 8]).rstrip(b"\x00").decode(errors="ignore")
        if name == ".text":
            struct.pack_into("<I", buf, o + 8, text_vsize)
        elif name == ".detourd":
            struct.pack_into("<I", buf, o + 8, detourd_vsize)


def main() -> int:
    ap = argparse.ArgumentParser(description="Bypass sl::Result 39 (eWarnOutOfVRAM) in renodx-mfgunlock.addon64 v1.13.0")
    ap.add_argument("target", type=pathlib.Path, help="Path to renodx-mfgunlock.addon64")
    ap.add_argument("--verify", action="store_true", help="Only inspect patch state without modifying")
    ap.add_argument("--restore", action="store_true", help="Restore original bytes (from .orig backup or in-place)")
    args = ap.parse_args()

    target: pathlib.Path = args.target
    if not target.is_file():
        print(f"Error: file not found: {target}", file=sys.stderr)
        return 1

    buf = bytearray(target.read_bytes())
    sites = expected_call_patches()

    is_patched = all(bytes(buf[va_to_text_off(va) : va_to_text_off(va) + len(p)]) == p for va, _, p in sites)
    is_orig = all(bytes(buf[va_to_text_off(va) : va_to_text_off(va) + len(o)]) == o for va, o, _ in sites)

    if args.verify:
        if is_patched:
            print(f"PATCHED (sl::Result 39 -> eOk shim installed) | SHA-256: {sha256_file(target)}")
            return 0
        if is_orig:
            print(f"ORIGINAL (unpatched v1.13.0) | SHA-256: {sha256_file(target)}")
            return 0
        print("UNKNOWN VERSION / bytes mismatch (only MFG Unlock v1.13.0.0 is supported).", file=sys.stderr)
        return 2

    if args.restore:
        bak = target.with_suffix(target.suffix + ".orig")
        if bak.is_file():
            shutil.copy2(bak, target)
        elif is_patched:
            for va, orig, _ in sites:
                off = va_to_text_off(va)
                buf[off : off + len(orig)] = orig
            cave_off = va_to_text_off(CAVE_INSTALL_SET)
            buf[cave_off : cave_off + 0xA0] = b"\x00" * 0xA0
            set_section_vsizes(buf, 0x3766D4, 0x18)
            target.write_bytes(buf)
        elif is_orig:
            print("Already original.")
            return 0
        else:
            print("Error: unrecognized bytes and no .orig backup found.", file=sys.stderr)
            return 2
        print(f"Restored {target} | SHA-256: {sha256_file(target)}")
        return 0

    if is_patched:
        print(f"Already patched | SHA-256: {sha256_file(target)}")
        return 0
    if not is_orig:
        print("Error: unexpected bytes (only MFG Unlock v1.13.0.0 is supported).", file=sys.stderr)
        return 2

    cave_off = va_to_text_off(CAVE_INSTALL_SET)
    if not all(b == 0 for b in buf[cave_off : cave_off + 0x120]):
        print("Error: .text cave is not empty.", file=sys.stderr)
        return 2
    det_off = 0x5C5A00 + 0x20
    if not all(b == 0 for b in buf[det_off : det_off + 0x10]):
        print("Error: .detourd padding slots are not empty.", file=sys.stderr)
        return 2

    bak = target.with_suffix(target.suffix + ".orig")
    if not bak.exists():
        shutil.copy2(target, bak)
        print(f"Backup saved: {bak}")

    buf[cave_off : cave_off + 0xA0] = b"\xcc" * 0xA0
    stubs = [
        (CAVE_INSTALL_SET,  build_install_rdi(CAVE_INSTALL_SET,  REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA)),
        (CAVE_INSTALL_GET,  build_install_rdi(CAVE_INSTALL_GET,  REAL_GET_ST_VA,  CAVE_SHIM_GET, ORIG_GET_ST_VA)),
        (CAVE_SHIM_SET,     build_shim(CAVE_SHIM_SET, REAL_SET_OPT_VA)),
        (CAVE_SHIM_GET,     build_shim(CAVE_SHIM_GET, REAL_GET_ST_VA)),
        (CAVE_INSTALL_SET2, build_install_rax(CAVE_INSTALL_SET2, REAL_SET_OPT_VA, CAVE_SHIM_SET, ORIG_SET_OPT_VA)),
    ]
    for va, blob in stubs:
        assert len(blob) <= 0x20
        off = va_to_text_off(va)
        buf[off : off + len(blob)] = blob

    for va, _, patch in sites:
        off = va_to_text_off(va)
        buf[off : off + len(patch)] = patch

    set_section_vsizes(buf, 0x376800, 0x30)
    target.write_bytes(buf)
    print(f"Patched successfully: {target}")
    print(f"SHA-256: {sha256_file(target)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
