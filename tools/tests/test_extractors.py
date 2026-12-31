"""Disc-free tests for ISO9660 and c0fb extraction safety."""
import io
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import c0fb
import iso_extract


def _dir_record(lba, size, flags, name_bytes):
    nlen = len(name_bytes)
    rec = bytearray(33 + nlen + ((33 + nlen) & 1))
    rec[0] = len(rec)
    struct.pack_into('<I', rec, 2, lba)
    struct.pack_into('<I', rec, 10, size)
    rec[25] = flags
    rec[32] = nlen
    rec[33:33 + nlen] = name_bytes
    return bytes(rec)


def _sector(payload):
    return payload.ljust(iso_extract.SECTOR, b'\x00')


class IsoExtractTests(unittest.TestCase):
    def test_walk_stops_on_cyclic_directory_lba_and_skips_traversal_names(self):
        # LBA 1 (root): self-loop subdir LOOP -> LBA 1, traversal entries, and valid GOOD.BIN -> LBA 2.
        root_records = (
            _dir_record(1, iso_extract.SECTOR, 2, b'\x00')
            + _dir_record(1, iso_extract.SECTOR, 2, b'\x01')
            + _dir_record(1, iso_extract.SECTOR, 2, b'LOOP')
            + _dir_record(2, 4, 0, b'..;1')
            + _dir_record(2, 4, 0, b'../EVIL.TXT;1')
            + _dir_record(2, 4, 0, b'..\\EVIL2.TXT;1')
            + _dir_record(2, 4, 0, b'C:DRIVE.TXT;1')
            + _dir_record(2, 4, 0, b'GOOD.BIN;1')
        )
        image = _sector(b'') + _sector(root_records) + _sector(b'DATA')
        files = {}
        iso_extract.walk(io.BytesIO(image), 1, iso_extract.SECTOR, '', files)
        self.assertEqual(files, {'/GOOD.BIN': (2, 4)})

    def test_safe_dest_rejects_traversal_and_accepts_normal_paths(self):
        with tempfile.TemporaryDirectory() as tmp:
            dst = iso_extract.safe_dest(tmp, '/FE/UI.BIN')
            self.assertEqual(
                os.path.commonpath([os.path.realpath(tmp), dst]),
                os.path.realpath(tmp),
            )
            self.assertTrue(dst.endswith(os.path.join('FE', 'UI.BIN')))
            for bad in ('/../outside.txt', '/FE/../../outside.txt', '/C:/evil.txt', '/'):
                with self.assertRaises(ValueError):
                    iso_extract.safe_dest(tmp, bad)


class C0fbTests(unittest.TestCase):
    def test_sanitize_name_and_safe_dest_keep_extraction_inside_outdir(self):
        self.assertEqual(c0fb.sanitize_name('credits.txt'), 'credits.txt')
        self.assertEqual(c0fb.sanitize_name('../../etc/passwd'), 'passwd')
        self.assertEqual(c0fb.sanitize_name('..\\..\\evil.exe'), 'evil.exe')
        self.assertEqual(c0fb.sanitize_name('C:\\Windows\\win.ini'), 'win.ini')
        self.assertEqual(c0fb.sanitize_name('..'), '')
        self.assertEqual(c0fb.sanitize_name('a:b'), 'a_b')

        with tempfile.TemporaryDirectory() as tmp:
            base = os.path.realpath(tmp)
            for idx, name in enumerate([
                '',
                'normal.bin',
                '../../escape.txt',
                '..\\..\\win_escape.txt',
                '/abs/path/name.dat',
                'C:ads.txt',
                '..',
            ]):
                dst = c0fb.safe_dest(tmp, idx, name)
                self.assertEqual(os.path.dirname(dst), base)
                self.assertEqual(os.path.commonpath([base, dst]), base)


if __name__ == '__main__':
    unittest.main()
