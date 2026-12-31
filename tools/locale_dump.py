"""Dump the game's locale text: python tools/locale_dump.py <XLOC_*.EUS> [out.txt]

Each line is `<file>#<index>: <text>`. The archive is `c0 fb`, a big-endian
u16 header length and u16 file count, then per file a big-endian u24 offset,
u24 size and a NUL-terminated name. Each file is a `LOCH` chunk (0x14 bytes)
then a `LOCL` chunk: 'LOCL', u32 size, u32 0, u32 count, count u32 offsets
from the start of the chunk to NUL-terminated UTF-16LE strings. Commas and
other punctuation are stored as literal `\\xNN` text.
"""
import contextlib
import re
import struct
import sys


def files(d):
    if len(d) < 6 or d[:2] != b'\xc0\xfb':
        raise ValueError('not a locale archive')
    count, = struct.unpack_from('>H', d, 4)
    off = 6
    for _ in range(count):
        if off + 6 > len(d):
            raise ValueError(f'truncated locale directory at offset {off}')
        o = int.from_bytes(d[off:off + 3], 'big')
        s = int.from_bytes(d[off + 3:off + 6], 'big')
        off += 6
        e = d.find(b'\0', off)
        if e == -1:
            raise ValueError(f'unterminated locale entry name at offset {off}')
        if o + s > len(d):
            raise ValueError(f'locale entry slice {o}+{s} exceeds archive size {len(d)}')
        yield d[off:e].decode('latin-1'), d[o:o + s]
        off = e + 1


def strings(chunk):
    loc = chunk.find(b'LOCL')
    if loc == -1 or loc + 16 > len(chunk):
        raise ValueError('missing or truncated LOCL chunk')
    n, = struct.unpack_from('<I', chunk, loc + 12)
    table_end = loc + 16 + n * 4
    if table_end > len(chunk):
        raise ValueError(f'LOCL offset table ({n} entries) exceeds chunk size {len(chunk)}')
    offs = struct.unpack_from('<%dI' % n, chunk, loc + 16)
    for x in offs:
        s = e = loc + x
        if s < 0 or s > len(chunk):
            raise ValueError(f'LOCL string offset {s} out of bounds')
        while e + 2 <= len(chunk) and chunk[e:e + 2] != b'\0\0':
            e += 2
        if e + 2 > len(chunk):
            raise ValueError(f'unterminated UTF-16LE string at offset {s}')
        yield unescape(chunk[s:e].decode('utf-16le'))


def unescape(s):
    """Punctuation is stored as literal `\\xNN` text (`\\x2c`, `\\x27`, `\\xae`)."""
    return re.sub(r'\\x([0-9a-fA-F]{2})', lambda m: chr(int(m.group(1), 16)), s)


def main():
    if len(sys.argv) < 2:
        raise SystemExit('usage: python tools/locale_dump.py <XLOC_*.EUS> [out.txt]')
    with open(sys.argv[1], 'rb') as f:
        d = f.read()
    cm = open(sys.argv[2], 'w', encoding='utf-8') if len(sys.argv) > 2 else contextlib.nullcontext(sys.stdout)
    with cm as out:
        for name, chunk in files(d):
            for i, s in enumerate(strings(chunk)):
                out.write('%s#%d: %s\n' % (name, i, s.replace('\n', '\\n')))


if __name__ == '__main__':
    main()
