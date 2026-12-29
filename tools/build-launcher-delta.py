#!/usr/bin/env python3
"""Build a Silvernia compact launcher delta sidecar using only Python stdlib.

Usage:
  python tools/build-launcher-delta.py BASE_SFX TARGET_SFX OUTPUT.sldelta
      [--from-version X] [--to-version Y] [--force]

The output contains copy instructions for matching base ranges plus literal
bytes for changed regions. It is a build artifact only; this script never
uploads or creates a release.
"""

import argparse
import hashlib
import json
import os
import re
import stat
import struct
import sys
import tempfile

MAGIC = b"SLDLTA1\0"
INDEX_BLOCK = 16 * 1024
SCAN_STEP = 4 * 1024
EXTEND_CHUNK = 64 * 1024
MIN_MATCH = 128
MAX_LITERAL = 1024 * 1024
MAX_INDEX_POSITIONS = 64
MAX_INPUT_SIZE = 500 * 1024 * 1024
VERSION_RE = re.compile(r"^[0-9]+(?:\.[0-9]+){1,3}(?:-preview\.[0-9]+)?$")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def is_reparse(path):
    try:
        st = os.lstat(path)
    except OSError:
        return False
    if stat.S_ISLNK(st.st_mode):
        return True
    reparse = getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
    return bool(reparse and (getattr(st, "st_file_attributes", 0) & reparse))


def reject_reparse_chain(path):
    cur = os.path.abspath(path)
    while True:
        if is_reparse(cur):
            raise ValueError("refusing symlink or junction path: " + cur)
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent


def read_input(path):
    reject_reparse_chain(path)
    try:
        st = os.lstat(path)
    except OSError:
        raise ValueError("not a regular file: " + path)
    if not stat.S_ISREG(st.st_mode):
        raise ValueError("not a regular file: " + path)
    if st.st_size > MAX_INPUT_SIZE:
        raise ValueError("input exceeds 500 MiB: " + path)
    with open(path, "rb") as f:
        data = f.read(MAX_INPUT_SIZE + 1)
    if len(data) > MAX_INPUT_SIZE:
        raise ValueError("input exceeds 500 MiB: " + path)
    return data


def block_key(buf, pos):
    return hashlib.blake2s(buf[pos:pos + INDEX_BLOCK], digest_size=16).digest()


def flush_literal(ops, literal):
    pos = 0
    while pos < len(literal):
        chunk = bytes(literal[pos:pos + MAX_LITERAL])
        ops.append(b"\x00" + struct.pack("<I", len(chunk)) + chunk)
        pos += len(chunk)
    literal.clear()


def emit_copy(ops, offset, length):
    ops.append(b"\x01" + struct.pack("<QQ", offset, length))


def forward_extent(base, target, bp, tp):
    limit = min(len(base) - bp, len(target) - tp)
    matched = 0
    while matched < limit:
        n = min(EXTEND_CHUNK, limit - matched)
        if base[bp + matched:bp + matched + n] == target[tp + matched:tp + matched + n]:
            matched += n
            continue
        partial = 0
        while partial < n and base[bp + matched + partial] == target[tp + matched + partial]:
            partial += 1
        return matched + partial
    return matched


def backward_extent(base, target, bp, tp, stop):
    limit = min(bp, tp - stop)
    matched = 0
    while matched < limit:
        n = min(EXTEND_CHUNK, limit - matched)
        bs = bp - matched - n
        ts = tp - matched - n
        if base[bs:bs + n] == target[ts:ts + n]:
            matched += n
            continue
        partial = 0
        while partial < n and base[bp - matched - partial - 1] == target[tp - matched - partial - 1]:
            partial += 1
        return matched + partial
    return matched


def align_up(value, step):
    return ((value + step - 1) // step) * step


def build_ops(base, target):
    """Greedy fixed-block matcher with sparse target sampling."""
    index = {}
    if len(base) >= INDEX_BLOCK:
        for bp in range(0, len(base) - INDEX_BLOCK + 1, INDEX_BLOCK):
            key = block_key(base, bp)
            bucket = index.setdefault(key, [])
            if len(bucket) < MAX_INDEX_POSITIONS:
                bucket.append(bp)

    ops = []
    literal = bytearray()
    pos = 0
    probe = 0
    n = len(target)
    while pos < n:
        if probe < pos:
            probe = align_up(pos, SCAN_STEP)
        if probe >= n:
            literal.extend(target[pos:])
            break

        best = None  # (target_start, base_start, target_end)
        if n - probe >= INDEX_BLOCK:
            key = block_key(target, probe)
            for bp in index.get(key, ()):
                if base[bp:bp + INDEX_BLOCK] != target[probe:probe + INDEX_BLOCK]:
                    continue
                back = backward_extent(base, target, bp, probe, pos)
                ts = probe - back
                bs = bp - back
                te = probe + INDEX_BLOCK + forward_extent(
                    base, target, bp + INDEX_BLOCK, probe + INDEX_BLOCK
                )
                if best is None or te - ts > best[2] - best[0]:
                    best = (ts, bs, te)

        if best is not None and best[2] - best[0] >= MIN_MATCH:
            ts, bs, te = best
            literal.extend(target[pos:ts])
            flush_literal(ops, literal)
            emit_copy(ops, bs, te - ts)
            pos = te
            probe = align_up(pos, SCAN_STEP)
        else:
            end = min(probe + SCAN_STEP, n)
            literal.extend(target[pos:end])
            pos = end
            probe += SCAN_STEP
            if len(literal) >= MAX_LITERAL:
                flush_literal(ops, literal)
    flush_literal(ops, literal)
    return b"".join(ops)


def iter_ops(stream, base_size):
    pos = 0
    while pos < len(stream):
        op = stream[pos]
        pos += 1
        if op == 0:
            if pos + 4 > len(stream):
                raise ValueError("truncated literal instruction")
            length = struct.unpack_from("<I", stream, pos)[0]
            pos += 4
            if length == 0 or pos + length > len(stream):
                raise ValueError("truncated literal bytes")
            yield op, stream[pos:pos + length]
            pos += length
        elif op == 1:
            if pos + 16 > len(stream):
                raise ValueError("truncated copy instruction")
            offset, length = struct.unpack_from("<QQ", stream, pos)
            pos += 16
            if length == 0 or offset + length > base_size:
                raise ValueError("copy outside base")
            yield op, (offset, length)
        else:
            raise ValueError("unknown instruction")


def ranges_equal(a, aoff, b, boff, length):
    done = 0
    while done < length:
        n = min(EXTEND_CHUNK, length - done)
        if a[aoff + done:aoff + done + n] != b[boff + done:boff + done + n]:
            return False
        done += n
    return True


def verify_ops(base, stream, target):
    pos = 0
    for op, data in iter_ops(stream, len(base)):
        if op == 0:
            length = len(data)
            if length > len(target) - pos or target[pos:pos + length] != data:
                raise ValueError("generated delta failed roundtrip verification")
        else:
            offset, length = data
            if length > len(target) - pos or not ranges_equal(base, offset, target, pos, length):
                raise ValueError("generated delta failed roundtrip verification")
        pos += length
    if pos != len(target):
        raise ValueError("generated delta failed roundtrip verification")


def infer_version(path):
    m = re.match(r"^SilverniaLauncher-(.+)\.exe$", os.path.basename(path), re.I)
    return m.group(1) if m else None


def checked_version(value, label):
    if not value or not VERSION_RE.fullmatch(value):
        raise ValueError("invalid or missing " + label + " version")
    return value


def write_preserving_output(path, payload, force):
    out = os.path.abspath(path)
    reject_reparse_chain(out)
    directory = os.path.dirname(out) or "."
    if os.path.exists(out) and not force:
        raise ValueError("output already exists; pass --force to replace it")
    fd, tmp = tempfile.mkstemp(prefix=os.path.basename(out) + ".tmp-", dir=directory)
    published = False
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(payload)
            f.flush()
            os.fsync(f.fileno())
        if force and os.path.exists(out):
            os.replace(tmp, out)
        else:
            # hard-link publication fails if output appeared or already exists;
            # unlike rename/replace it can never silently overwrite user edits.
            os.link(tmp, out)
            os.unlink(tmp)
        published = True
    finally:
        if not published:
            try:
                os.unlink(tmp)
            except OSError:
                pass


def main(argv):
    ap = argparse.ArgumentParser(description="build a compact Silvernia launcher delta")
    ap.add_argument("base_sfx")
    ap.add_argument("target_sfx")
    ap.add_argument("output")
    ap.add_argument("--from-version")
    ap.add_argument("--to-version")
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args(argv)

    try:
        from_version = checked_version(args.from_version or infer_version(args.base_sfx), "from")
        to_version = checked_version(args.to_version or infer_version(args.target_sfx), "to")
        expected_name = "SilverniaLauncher-%s-to-%s.sldelta" % (from_version, to_version)
        if os.path.basename(args.output) != expected_name:
            raise ValueError("output must be named exactly " + expected_name)

        base = read_input(args.base_sfx)
        target = read_input(args.target_sfx)
        if not base.startswith(b"MZ") or not target.startswith(b"MZ"):
            raise ValueError("inputs must be Windows SFX executables")
        stream = build_ops(base, target)
        verify_ops(base, stream, target)

        header = {
            "format": "silvernia-launcher-delta",
            "version": 1,
            "fromVersion": from_version,
            "toVersion": to_version,
            "baseSize": len(base),
            "baseSha256": sha256_bytes(base),
            "targetSize": len(target),
            "targetSha256": sha256_bytes(target),
        }
        hb = json.dumps(header, sort_keys=True, separators=(",", ":")).encode("utf-8")
        if len(hb) > 16 * 1024:
            raise ValueError("delta header too large")
        payload = MAGIC + struct.pack("<I", len(hb)) + hb + stream
        write_preserving_output(args.output, payload, args.force)
        ratio = (100.0 * len(payload) / len(target)) if target else 0.0
        print("%s: %d bytes (%.2f%% of target), target sha256 %s" % (
            expected_name, len(payload), ratio, header["targetSha256"]
        ))
        return 0
    except (OSError, ValueError) as exc:
        print("build-launcher-delta: " + str(exc), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
