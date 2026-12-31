"""List every file on a PS2 disc image (ISO9660): python tools/iso_list.py <iso>
Prints path, size and LBA."""
import struct
import sys

SECTOR = 2048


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
        if ln < 34 or off + ln > len(data):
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
        name = name.decode('latin-1').split(';')[0].rstrip('.')
        if not name or name in ('.', '..') or '/' in name or '\\' in name or '\x00' in name:
            continue
        path = prefix + '/' + name
        if flags & 2:
            walk(f, elba, esize, path, out, visited)
        else:
            out[path.upper()] = (elba, esize)


def list_iso(f):
    f.seek(16 * SECTOR)
    pvd = f.read(SECTOR)
    if len(pvd) < 190 or pvd[1:6] != b'CD001':
        raise ValueError('not an ISO9660 disc image (missing CD001 volume descriptor)')
    root = pvd[156:190]
    files = {}
    walk(
        f,
        struct.unpack_from('<I', root, 2)[0],
        struct.unpack_from('<I', root, 10)[0],
        '',
        files,
    )
    return files


def main():
    if len(sys.argv) < 2:
        raise SystemExit('usage: python tools/iso_list.py <iso>')
    with open(sys.argv[1], 'rb') as f:
        files = list_iso(f)
    for p, (l, s) in sorted(files.items()):
        print(p, s, l)


if __name__ == '__main__':
    main()
