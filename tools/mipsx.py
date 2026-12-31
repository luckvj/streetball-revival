"""PS2 EE ELF helper: map vaddr<->file offset, find code that builds an address with lui/addiu|ori,
and disassemble ranges with capstone (MIPS III, which covers almost all EE integer code)."""
import struct
import sys

try:
    import capstone
except ImportError:
    capstone = None

SEXT_OPS = (0x09, 0x23, 0x2b, 0x31, 0x39, 0x20, 0x24, 0x21, 0x25, 0x28, 0x29, 0x37, 0x3f)


class Exe:
    def __init__(self, path):
        with open(path, 'rb') as f:
            self.d = f.read()
        if len(self.d) < 0x34 or self.d[:6] != b'\x7fELF\x01\x01':
            raise ValueError('not a little-endian ELF32 executable')
        phoff, = struct.unpack_from('<I', self.d, 0x1c)
        phnum, = struct.unpack_from('<H', self.d, 0x2c)
        if phoff + 32 * phnum > len(self.d):
            raise ValueError('ELF program header table out of bounds')
        self.segs = []
        for i in range(phnum):
            t, off, va, pa, fsz, msz, fl, al = struct.unpack_from('<8I', self.d, phoff + 32 * i)
            if t == 1:
                if off + fsz > len(self.d):
                    raise ValueError(f'ELF PT_LOAD segment {i} out of bounds')
                self.segs.append((va, off, fsz, msz))
        self.md = (
            capstone.Cs(capstone.CS_ARCH_MIPS, capstone.CS_MODE_MIPS64 + capstone.CS_MODE_LITTLE_ENDIAN)
            if capstone is not None
            else None
        )

    def off(self, va):
        for v, o, fs, ms in self.segs:
            if v <= va < v + fs:
                return o + va - v
        return None

    def va(self, off):
        for v, o, fs, ms in self.segs:
            if o <= off < o + fs:
                return v + off - o
        return None

    def word(self, va):
        o = self.off(va)
        if o is None or o + 4 > len(self.d):
            raise ValueError(f'unmapped address {va:#x}')
        return struct.unpack_from('<I', self.d, o)[0]

    def refs(self, target):
        """Code addresses where lui rX,hi ; ... addiu/ori/lw etc rY,rX,lo build `target` (within 64 insns)."""
        hi_sext = (target + 0x8000) >> 16 & 0xffff
        hi_zext = (target >> 16) & 0xffff
        lo = target & 0xffff
        out = []
        for v, o, fs, ms in self.segs:
            seg_end = min(o + fs, len(self.d))
            for k in range(0, max(0, fs - 4), 4):
                if o + k + 4 > seg_end:
                    break
                w, = struct.unpack_from('<I', self.d, o + k)
                if w >> 26 != 0x0f:
                    continue
                imm_hi = w & 0xffff
                if imm_hi != hi_sext and imm_hi != hi_zext:
                    continue
                r = w >> 16 & 31
                for j in range(1, 64):
                    if o + k + 4 * j + 4 > seg_end:
                        break
                    w2, = struct.unpack_from('<I', self.d, o + k + 4 * j)
                    op2 = w2 >> 26
                    if (w2 >> 21 & 31) != r or (w2 & 0xffff) != lo:
                        continue
                    if (op2 == 0x0d and imm_hi == hi_zext) or (op2 in SEXT_OPS and imm_hi == hi_sext):
                        out.append(v + k + 4 * j)
                        break
        return out

    def dis(self, va, n):
        """(address, mnemonic, operands) with the EE-only opcodes capstone gets wrong decoded by hand."""
        if n < 0:
            raise ValueError('count must be non-negative')
        regs = ['zero', 'at', 'v0', 'v1', 'a0', 'a1', 'a2', 'a3', 't0', 't1', 't2', 't3', 't4', 't5', 't6', 't7',
                's0', 's1', 's2', 's3', 's4', 's5', 's6', 's7', 't8', 't9', 'k0', 'k1', 'gp', 'sp', 'fp', 'ra']
        o = self.off(va)
        if o is None or o + 4 * n > len(self.d):
            raise ValueError(f'unmapped range {va:#x} ({n} words)')
        for i in range(n):
            a = va + 4 * i
            w, = struct.unpack_from('<I', self.d, o + 4 * i)
            op, rs, rt, imm = w >> 26, w >> 21 & 31, w >> 16 & 31, w & 0xffff
            simm = imm - 0x10000 if imm & 0x8000 else imm
            if op in (0x1e, 0x1f):
                yield a, 'lq' if op == 0x1e else 'sq', f'${regs[rt]}, {simm:#x}(${regs[rs]})'
                continue
            if op == 0x1c:
                yield a, 'mmi', f'{w:#010x} rs=${regs[rs]} rt=${regs[rt]} rd=${regs[w >> 11 & 31]} f={w & 63:#x}/{w >> 6 & 31:#x}'
                continue
            if op == 0x12:  # COP2 (VU0 macro)
                yield a, 'cop2', f'{w:#010x}'
                continue
            if self.md is None:
                raise RuntimeError('capstone is required to disassemble MIPS instructions')
            ins = next(self.md.disasm(self.d[o + 4 * i:o + 4 * i + 4], a), None)
            if ins is None:
                yield a, '.word', f'{w:#010x}'
            else:
                yield a, ins.mnemonic, ins.op_str


if __name__ == '__main__':
    if len(sys.argv) < 4:
        raise SystemExit('usage: mipsx.py <elf> refs <addr>... | mipsx.py <elf> <va> <count>')
    e = Exe(sys.argv[1])
    if sys.argv[2] == 'refs':
        for a in sys.argv[3:]:
            t = int(a, 0)
            print(hex(t), [hex(x) for x in e.refs(t)])
    else:
        for a, m, ops in e.dis(int(sys.argv[2], 0), int(sys.argv[3], 0)):
            print(f'{a:08x}  {m:8s} {ops}')
