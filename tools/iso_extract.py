"""Minimal ISO9660 extractor: python tools/iso_extract.py <iso> <outdir> <path-prefix>...

In Git Bash set MSYS_NO_PATHCONV=1, or prefixes like /FE become Windows paths."""
import os
import struct
import sys

SECTOR = 2048


def _safe_component(raw_bytes):
    raw_name = raw_bytes.decode('latin-1').split(';')[0]
    name = raw_name.rstrip('.')
    if (
        not name
        or raw_name in ('.', '..')
        or name in ('.', '..')
        or '/' in name
        or '\\' in name
        or '\x00' in name
        or ':' in name
    ):
        return None
    return name


def safe_dest(outdir, rel_path):
    parts = [part for part in rel_path.replace('\\', '/').split('/') if part]
    if not parts or any(
        part in ('.', '..') or ':' in part or '\x00' in part
        for part in parts
    ):
        raise ValueError(f'unsafe ISO path: {rel_path!r}')
    base = os.path.realpath(outdir)
    dst = os.path.realpath(os.path.join(base, *parts))
    if os.path.commonpath([base, dst]) != base or dst == base:
        raise ValueError(f'path escapes output directory: {rel_path!r}')
    return dst


def walk(f, lba, size, prefix, out, visited=None):
    if visited is None:
        visited = set()
    if lba in visited:
        return
    visited.add(lba)
    f.seek(lba * SECTOR)
    data = f.read(size)
    off = 0
    while off < len(data):
        ln = data[off]
        if ln == 0:
            off = (off // SECTOR + 1) * SECTOR
            continue
        if ln < 33 or off + ln > len(data):
            break
        rec = data[off:off + ln]
        elba = struct.unpack_from('<I', rec, 2)[0]
        esize = struct.unpack_from('<I', rec, 10)[0]
        flags = rec[25]
        nlen = rec[32]
        off += ln
        if 33 + nlen > len(rec):
            continue
        name = rec[33:33 + nlen]
        if name in (b'\x00', b'\x01'):
            continue
        clean = _safe_component(name)
        if clean is None:
            continue
        path = prefix + '/' + clean
        if flags & 2:
            walk(f, elba, esize, path, out, visited)
        else:
            out[path.upper()] = (elba, esize)


def main():
    iso, outdir, *prefixes = sys.argv[1:]
    with open(iso, 'rb') as f:
        f.seek(16 * SECTOR)
        pvd = f.read(SECTOR)
        root = pvd[156:190]
        lba, size = struct.unpack_from('<I', root, 2)[0], struct.unpack_from('<I', root, 10)[0]
        files = {}
        walk(f, lba, size, '', files)
        for p, (l, s) in sorted(files.items()):
            if any(p.startswith(x.upper()) for x in prefixes):
                f.seek(l * SECTOR)
                d = f.read(s)
                dst = safe_dest(outdir, p)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                with open(dst, 'wb') as o:
                    o.write(d)
                print(p, s)


if __name__ == '__main__':
    main()
