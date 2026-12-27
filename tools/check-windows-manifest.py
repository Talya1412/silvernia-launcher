#!/usr/bin/env python3
"""Check a Windows executable's embedded application manifest without executing it."""
import argparse
import mmap
import pathlib
import struct
import sys
import xml.etree.ElementTree as ET


def check(path):
    with path.open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        check_image(data)


def check_image(data):
    def unpack(fmt, offset):
        size = struct.calcsize(fmt)
        if offset < 0 or offset + size > len(data):
            raise ValueError('truncated PE file')
        return struct.unpack_from(fmt, data, offset)

    if data[:2] != b'MZ':
        raise ValueError('missing DOS signature')
    pe, = unpack('<I', 0x3c)
    if data[pe:pe + 4] != b'PE\0\0':
        raise ValueError('missing PE signature')
    sections, = unpack('<H', pe + 6)
    opt_size, = unpack('<H', pe + 20)
    opt = pe + 24
    magic, = unpack('<H', opt)
    if magic == 0x10b:
        dirs, count_offset = opt + 96, opt + 92
    elif magic == 0x20b:
        dirs, count_offset = opt + 112, opt + 108
    else:
        raise ValueError('unsupported PE optional header')
    count, = unpack('<I', count_offset)
    if count <= 2 or dirs + 24 > opt + opt_size:
        raise ValueError('PE has no resource directory')
    resource_rva, resource_size = unpack('<II', dirs + 16)
    if not resource_rva or not resource_size:
        raise ValueError('PE has no resource directory')
    section_table = opt + opt_size
    mappings = []
    for i in range(sections):
        off = section_table + i * 40
        virtual_size, rva, raw_size, raw = unpack('<IIII', off + 8)
        mappings.append((rva, max(virtual_size, raw_size), raw, raw_size))

    def rva_offset(rva, size):
        for start, extent, raw, raw_size in mappings:
            delta = rva - start
            if 0 <= delta and delta + size <= extent and delta + size <= raw_size:
                offset = raw + delta
                if offset + size <= len(data):
                    return offset
        raise ValueError('resource points outside file-backed sections')

    base = rva_offset(resource_rva, resource_size)

    def relative(offset, size):
        if offset < 0 or size < 0 or offset + size > resource_size:
            raise ValueError('resource directory entry outside resource section')
        return base + offset

    def entries(offset):
        at = relative(offset, 16)
        named, numbered = unpack('<HH', at + 12)
        relative(offset + 16, (named + numbered) * 8)
        return [unpack('<II', at + 16 + i * 8) for i in range(named + numbered)]

    manifests = []
    for name, target in entries(0):
        if name == 24 and target & 0x80000000:
            for ident, id_target in entries(target & 0x7fffffff):
                if not id_target & 0x80000000:
                    raise ValueError('malformed manifest resource ID directory')
                for language, leaf in entries(id_target & 0x7fffffff):
                    if leaf & 0x80000000:
                        raise ValueError('unexpected nested manifest resource directory')
                    payload_rva, size, _, _ = unpack('<IIII', relative(leaf, 16))
                    offset = rva_offset(payload_rva, size)
                    manifests.append((ident, language, data[offset:offset + size]))
    if len(manifests) != 1:
        raise ValueError(f'expected exactly one RT_MANIFEST resource, found {len(manifests)} (ID, language: {[(i, lang) for i, lang, _ in manifests]})')
    ident, _, payload = manifests[0]
    if ident != 1:
        raise ValueError(f'expected RT_MANIFEST ID 1, found {ident}')
    try:
        root = ET.fromstring(payload)
    except ET.ParseError as exc:
        raise ValueError(f'invalid manifest XML: {exc}') from exc
    ns = {'a1': 'urn:schemas-microsoft-com:asm.v1',
          'a3': 'urn:schemas-microsoft-com:asm.v3',
          'ws16': 'http://schemas.microsoft.com/SMI/2016/WindowsSettings'}
    errors = []
    if root.tag != '{urn:schemas-microsoft-com:asm.v1}assembly' or root.get('manifestVersion') != '1.0':
        errors.append('expected an assembly manifest version 1.0')
    levels = root.findall('./a3:trustInfo/a3:security/a3:requestedPrivileges/a3:requestedExecutionLevel', ns)
    if len(levels) != 1 or levels[0].get('level') != 'asInvoker':
        errors.append('requestedExecutionLevel must be asInvoker')
    elif levels[0].get('uiAccess', 'false') != 'false':
        errors.append('uiAccess must be false')
    dpi = root.findall('./a3:application/a3:windowsSettings/ws16:dpiAwareness', ns)
    if len(dpi) != 1 or (dpi[0].text or '').strip() != 'PerMonitorV2':
        errors.append('dpiAwareness must be PerMonitorV2')
    long_path = root.findall('./a3:application/a3:windowsSettings/ws16:longPathAware', ns)
    if len(long_path) != 1 or (long_path[0].text or '').strip().lower() != 'true':
        errors.append('longPathAware must be true')
    identities = root.findall('./a1:dependency/a1:dependentAssembly/a1:assemblyIdentity', ns)
    if not any(i.get('name') == 'Microsoft.Windows.Common-Controls'
               and i.get('version', '').split('.')[0] == '6'
               and i.get('type') == 'win32' for i in identities):
        errors.append('Common-Controls v6 dependency is missing')
    if errors:
        raise ValueError('; '.join(errors))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=pathlib.Path)
    args = parser.parse_args()
    try:
        check(args.executable)
    except (OSError, ValueError, struct.error) as exc:
        print(f'FAIL: {exc}', file=sys.stderr)
        return 1
    print('PASS: one RT_MANIFEST ID 1 with asInvoker, PerMonitorV2, longPathAware, and Common-Controls v6')
    return 0


if __name__ == '__main__':
    sys.exit(main())
