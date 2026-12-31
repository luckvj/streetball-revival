"""Disc-free tests for ISO9660, c0fb, locale, ELF, PINE, and save-state tools."""
import argparse
import io
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import attract_patch
import c0fb
import ee_patch
import iso_extract
import iso_list
import locale_dump
import mipsx
import pose_capture
import save_state_sections
import verify_speech_lookup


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


class LocaleDumpTests(unittest.TestCase):
    def _make_locl(self, entries, terminated=True):
        body = bytearray()
        offs = []
        base = 16 + 4 * len(entries)
        for text in entries:
            offs.append(base + len(body))
            body += text.encode('utf-16le')
            if terminated:
                body += b'\x00\x00'
        hdr = b'LOCL' + struct.pack('<III', base + len(body), 0, len(entries))
        tbl = struct.pack(f'<{len(entries)}I', *offs)
        return hdr + tbl + bytes(body)

    def test_files_and_strings_valid_and_bounds_checked(self):
        chunk = self._make_locl([r'Hi\x2c world'])
        name = b'en\x00'
        header_len = 6 + 6 + len(name)
        archive = (
            b'\xc0\xfb'
            + struct.pack('>HH', header_len, 1)
            + header_len.to_bytes(3, 'big')
            + len(chunk).to_bytes(3, 'big')
            + name
            + chunk
        )
        parsed = list(locale_dump.files(archive))
        self.assertEqual(len(parsed), 1)
        self.assertEqual(parsed[0][0], 'en')
        self.assertEqual(list(locale_dump.strings(parsed[0][1])), ['Hi, world'])

        # Unterminated UTF-16LE string raises ValueError instead of looping forever.
        unterminated = self._make_locl(['oops'], terminated=False)
        with self.assertRaises(ValueError):
            list(locale_dump.strings(unterminated))

        # Out-of-bounds directory slice raises ValueError.
        bad_slice = (
            b'\xc0\xfb'
            + struct.pack('>HH', header_len, 1)
            + (9999).to_bytes(3, 'big')
            + (10).to_bytes(3, 'big')
            + name
        )
        with self.assertRaises(ValueError):
            list(locale_dump.files(bad_slice))

        # Truncated directory header raises ValueError.
        with self.assertRaises(ValueError):
            list(locale_dump.files(b'\xc0\xfb\x00\x08\x00\x01\x00\x00'))


class IsoListTests(unittest.TestCase):
    def _make_iso(self, root_records, pvd_magic=b'CD001'):
        pvd = bytearray(iso_list.SECTOR)
        pvd[0] = 1
        pvd[1:6] = pvd_magic
        # Root directory record at offset 156 (LBA 17, size 2048).
        pvd[156] = 34
        struct.pack_into('<I', pvd, 156 + 2, 17)
        struct.pack_into('<I', pvd, 156 + 10, iso_list.SECTOR)
        return (b'\x00' * (16 * iso_list.SECTOR)) + bytes(pvd) + _sector(root_records) + _sector(b'OK')

    def test_list_iso_checks_cd001_guards_cycles_and_truncated_records(self):
        with self.assertRaises(ValueError):
            iso_list.list_iso(io.BytesIO(self._make_iso(b'', pvd_magic=b'BAD00')))

        # Root at LBA 17 with a self-loop dir, a valid file, and a truncated record (ln=10).
        recs = (
            _dir_record(17, iso_list.SECTOR, 2, b'\x00')
            + _dir_record(17, iso_list.SECTOR, 2, b'SELF')
            + _dir_record(18, 2, 0, b'GAME.BIN;1')
            + bytes([10, 0, 0, 0])
        )
        listed = iso_list.list_iso(io.BytesIO(self._make_iso(recs)))
        self.assertEqual(listed, {'/GAME.BIN': (18, 2)})


class MipsxAndToolHardeningTests(unittest.TestCase):
    def _make_elf(self, words, base_va=0x00100000):
        phoff = 0x34
        code_off = phoff + 32
        code = struct.pack(f'<{len(words)}I', *words)
        ehdr = bytearray(0x34)
        ehdr[:7] = b'\x7fELF\x01\x01\x01'
        struct.pack_into('<I', ehdr, 0x1c, phoff)
        struct.pack_into('<H', ehdr, 0x2c, 1)
        phdr = struct.pack('<8I', 1, code_off, base_va, base_va, len(code), len(code), 5, 4)
        return bytes(ehdr) + phdr + code

    def test_mipsx_refs_handles_ori_zero_extension_and_bounds(self):
        # Target 0x00128004:
        #   addiu uses hi_sext = 0x0013, lo = 0x8004
        #   ori   uses hi_zext = 0x0012, lo = 0x8004
        #   wrong ori with hi_sext (0x0013) builds 0x00138004 and must NOT match.
        lui = lambda rt, imm: (0x0f << 26) | (rt << 16) | (imm & 0xffff)
        addiu = lambda rs, rt, imm: (0x09 << 26) | (rs << 21) | (rt << 16) | (imm & 0xffff)
        ori = lambda rs, rt, imm: (0x0d << 26) | (rs << 21) | (rt << 16) | (imm & 0xffff)
        words = [
            lui(4, 0x0013),
            addiu(4, 4, 0x8004),  # va + 4: valid sext match
            lui(5, 0x0012),
            ori(5, 5, 0x8004),    # va + 12: valid zext ori match
            lui(6, 0x0013),
            ori(6, 6, 0x8004),    # va + 20: builds 0x00138004, must NOT match
        ]
        with tempfile.TemporaryDirectory() as tmp:
            elf_path = Path(tmp) / 'test.elf'
            elf_path.write_bytes(self._make_elf(words))
            exe = mipsx.Exe(elf_path)
            self.assertEqual(exe.refs(0x00128004), [0x00100004, 0x0010000c])
            with self.assertRaises(ValueError):
                exe.word(0x00999990)
            with self.assertRaises(ValueError):
                list(exe.dis(0x00999990, 2))

            bad_elf = Path(tmp) / 'bad.elf'
            bad_elf.write_bytes(b'NOT_ELF')
            with self.assertRaises(ValueError):
                mipsx.Exe(bad_elf)

    def test_attract_patch_rpc_and_range_validation(self):
        self.assertEqual(attract_patch.encode_immediate_site(0), 0x24020000)
        self.assertEqual(attract_patch.encode_immediate_site(0xFFFF), 0x2402FFFF)
        for bad in (-1, 0x10000):
            with self.assertRaises(ValueError):
                attract_patch.encode_immediate_site(bad)

        ok_ns = argparse.Namespace(court=1, slot0=2, side0=None, count=10, extra=0)
        attract_patch.validate_args(ok_ns)
        with self.assertRaises(ValueError):
            attract_patch.validate_args(argparse.Namespace(court=1, slot0=2, side0=None, count=10, extra=-1))
        with self.assertRaises(ValueError):
            attract_patch.validate_args(argparse.Namespace(court=70000, slot0=2, side0=None, count=10, extra=0))

        # Test Pine.rpc reply length and status validation without real sockets.
        class FakeSocket:
            def __init__(self, payload):
                self.buf = io.BytesIO(payload)
                self.closed = False

            def sendall(self, _data):
                pass

            def recv(self, n):
                return self.buf.read(n)

            def close(self):
                self.closed = True

        p = attract_patch.Pine.__new__(attract_patch.Pine)
        p.s = FakeSocket(struct.pack('<I', 4))  # n < 5
        with self.assertRaises(ValueError):
            p.rpc(b'\x02')
        p.s = FakeSocket(struct.pack('<I', 70000))  # n > 65536
        with self.assertRaises(ValueError):
            p.rpc(b'\x02')
        p.s = FakeSocket(struct.pack('<I', 5) + b'\x01')  # non-zero status
        with self.assertRaises(RuntimeError):
            p.rpc(b'\x02')
        p.s = FakeSocket(struct.pack('<I', 9) + b'\x00' + struct.pack('<I', 0x12345678))
        self.assertEqual(p.read(0x100000), 0x12345678)
        p.close()
        self.assertTrue(p.s.closed)

    def test_elf_and_save_state_hardening(self):
        with self.assertRaises(ValueError):
            ee_patch.text_section(b'bad')
        with self.assertRaises(ValueError):
            verify_speech_lookup.Executable(b'\x7fELF\x01\x01\x01' + b'\x00' * 0x20)
        with self.assertRaises(ValueError):
            save_state_sections.extract_sections(b'\x00' * 16)
        with tempfile.TemporaryDirectory() as tmp:
            zpath = Path(tmp) / 'empty.p2s'
            with zipfile.ZipFile(zpath, 'w') as z:
                z.writestr('other.bin', b'x')
            with self.assertRaises(ValueError):
                save_state_sections.ram(zpath)
            with self.assertRaises(ValueError):
                pose_capture.state(str(zpath))


if __name__ == '__main__':
    unittest.main()
