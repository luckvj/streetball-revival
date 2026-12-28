//! Read-only ISO9660 access to a disc image.
//!
//! Paths are stored upper-case with a leading `/`, the version suffix (`;1`)
//! removed, and a trailing `.` removed for names without an extension
//! (`/XF/XF000001.` on disc becomes `/XF/XF000001`). Lookups are case-insensitive.

use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

use crate::{Error, Result, bytes};

const SECTOR: u64 = 2048;
/// Deeper than any real disc; stops a corrupt image from recursing forever.
const MAX_DEPTH: usize = 16;
/// Larger than any real disc directory; stops a corrupt image from OOMing on open.
const MAX_DIR_SIZE: usize = 16 << 20;
/// Cumulative cap across all directories visited while opening an image.
const MAX_TOTAL_DIR_SIZE: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsoFile {
    pub lba: u32,
    pub size: u32,
}

pub struct Iso<R> {
    reader: R,
    disc_len: u64,
    files: BTreeMap<String, IsoFile>,
}

impl Iso<BufReader<File>> {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::new(BufReader::new(File::open(path)?))
    }
}

impl<R: Read + Seek> Iso<R> {
    pub fn new(mut reader: R) -> Result<Self> {
        let disc_len = reader.seek(SeekFrom::End(0))?;
        let pvd = read_at(&mut reader, disc_len, 16 * SECTOR, SECTOR as usize)?;
        if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
            return Err(Error::format(
                "no ISO9660 primary volume descriptor at sector 16",
            ));
        }
        let root = bytes::range(&pvd, 156, 34)?;
        let (lba, size) = (bytes::u32_le(root, 2)?, bytes::u32_le(root, 10)?);
        let mut files = BTreeMap::new();
        let mut visited = HashSet::new();
        let mut total_dir_bytes = 0usize;
        walk(
            &mut reader,
            disc_len,
            lba,
            size,
            "",
            0,
            &mut visited,
            &mut total_dir_bytes,
            &mut files,
        )?;
        Ok(Self {
            reader,
            disc_len,
            files,
        })
    }

    /// Every file on the disc, in path order.
    pub fn files(&self) -> impl Iterator<Item = (&str, IsoFile)> {
        self.files.iter().map(|(k, v)| (k.as_str(), *v))
    }

    pub fn stat(&self, path: &str) -> Option<IsoFile> {
        self.files.get(&normalise(path)).copied()
    }

    /// The whole file at `path`.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let f = self
            .stat(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?;
        read_at(
            &mut self.reader,
            self.disc_len,
            f.lba as u64 * SECTOR,
            f.size as usize,
        )
    }

    /// `len` bytes at `offset` inside the file at `path`.
    pub fn read_range(&mut self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let f = self
            .stat(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?;
        let end = offset
            .checked_add(len as u64)
            .ok_or_else(|| Error::format(format!("{path}: range overflow")))?;
        if end > f.size as u64 {
            return Err(Error::format(format!(
                "{path}: range {offset:#x}+{len:#x} past end of file"
            )));
        }
        let pos = (f.lba as u64 * SECTOR)
            .checked_add(offset)
            .ok_or_else(|| Error::format(format!("{path}: position overflow")))?;
        read_at(&mut self.reader, self.disc_len, pos, len)
    }
}

fn normalise(path: &str) -> String {
    let p = path.trim_start_matches('/').to_ascii_uppercase();
    format!("/{p}")
}

fn read_at<R: Read + Seek>(r: &mut R, disc_len: u64, pos: u64, len: usize) -> Result<Vec<u8>> {
    let end = pos
        .checked_add(len as u64)
        .ok_or_else(|| Error::format("ISO read offset overflow"))?;
    if end > disc_len {
        return Err(Error::format("ISO read past end of image"));
    }
    r.seek(SeekFrom::Start(pos))?;
    let mut buf = vec![0; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

#[allow(clippy::too_many_arguments)]
fn walk<R: Read + Seek>(
    r: &mut R,
    disc_len: u64,
    lba: u32,
    size: u32,
    prefix: &str,
    depth: usize,
    visited: &mut HashSet<u32>,
    total_dir_bytes: &mut usize,
    out: &mut BTreeMap<String, IsoFile>,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::format("directory tree too deep"));
    }
    if !visited.insert(lba) {
        return Err(Error::format("directory loop in ISO"));
    }
    let dir_size = size as usize;
    if dir_size > MAX_DIR_SIZE {
        return Err(Error::format("ISO directory size too large"));
    }
    let next_total = total_dir_bytes
        .checked_add(dir_size)
        .ok_or_else(|| Error::format("ISO total directory size overflow"))?;
    if next_total > MAX_TOTAL_DIR_SIZE {
        return Err(Error::format("ISO total directory size too large"));
    }
    *total_dir_bytes = next_total;
    let dir = read_at(r, disc_len, lba as u64 * SECTOR, dir_size)?;
    let mut i = 0;
    while i < dir.len() {
        let len = dir[i] as usize;
        if len == 0 {
            // Records never straddle a sector; skip the padding to the next one.
            i = (i / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let rec = bytes::range(&dir, i, len)?;
        i += len;
        let name_len =
            *rec.get(32)
                .ok_or_else(|| Error::format("short directory record"))? as usize;
        let raw = bytes::range(rec, 33, name_len)?;
        if raw == [0] || raw == [1] {
            continue; // "." and ".."
        }
        let name: String = raw.iter().map(|&c| c as char).collect();
        let name = name
            .split(';')
            .next()
            .unwrap_or_default()
            .trim_end_matches('.');
        let path = format!("{prefix}/{}", name.to_ascii_uppercase());
        let (child_lba, child_size) = (bytes::u32_le(rec, 2)?, bytes::u32_le(rec, 10)?);
        if rec[25] & 2 != 0 {
            walk(
                r,
                disc_len,
                child_lba,
                child_size,
                &path,
                depth + 1,
                visited,
                total_dir_bytes,
                out,
            )?;
        } else {
            out.insert(
                path,
                IsoFile {
                    lba: child_lba,
                    size: child_size,
                },
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A minimal image: PVD at sector 16, root directory at sector 18 with one file.
    fn tiny_iso() -> Vec<u8> {
        let mut img = vec![0u8; 20 * SECTOR as usize];
        let pvd = 16 * SECTOR as usize;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        let root = pvd + 156;
        img[root] = 34;
        img[root + 2..root + 6].copy_from_slice(&18u32.to_le_bytes());
        img[root + 10..root + 14].copy_from_slice(&(SECTOR as u32).to_le_bytes());
        img[root + 25] = 2;

        let dir = 18 * SECTOR as usize;
        let name = b"HELLO.TXT;1";
        let rec_len = 33 + name.len() + 1;
        img[dir] = rec_len as u8;
        img[dir + 2..dir + 6].copy_from_slice(&19u32.to_le_bytes());
        img[dir + 10..dir + 14].copy_from_slice(&5u32.to_le_bytes());
        img[dir + 32] = name.len() as u8;
        img[dir + 33..dir + 33 + name.len()].copy_from_slice(name);
        let data = 19 * SECTOR as usize;
        img[data..data + 5].copy_from_slice(b"hello");
        img
    }

    #[test]
    fn lists_and_reads_files_case_insensitively() {
        let mut iso = Iso::new(Cursor::new(tiny_iso())).unwrap();
        assert_eq!(
            iso.files().map(|(p, _)| p).collect::<Vec<_>>(),
            ["/HELLO.TXT"]
        );
        assert_eq!(iso.read("hello.txt").unwrap(), b"hello");
        assert_eq!(iso.read_range("/HELLO.TXT", 1, 3).unwrap(), b"ell");
        assert!(matches!(iso.read("/MISSING"), Err(Error::NotFound(_))));
    }

    #[test]
    fn rejects_non_iso_data() {
        assert!(Iso::new(Cursor::new(vec![0u8; 40 * 1024])).is_err());
    }

    #[test]
    fn rejects_huge_sizes_offset_overflow_and_directory_cycles() {
        // Huge root directory size.
        let mut huge_root = tiny_iso();
        let root = 16 * SECTOR as usize + 156;
        huge_root[root + 10..root + 14].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Iso::new(Cursor::new(huge_root)).is_err());

        // Huge file size rejected before allocation + read_range overflow rejected.
        let mut huge_file = tiny_iso();
        let dir = 18 * SECTOR as usize;
        huge_file[dir + 10..dir + 14].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut iso = Iso::new(Cursor::new(huge_file)).unwrap();
        assert!(iso.read("/HELLO.TXT").is_err());
        assert!(iso.read_range("/HELLO.TXT", u64::MAX, 1).is_err());

        // Directory self-loop back to root LBA 18.
        let mut cycle = tiny_iso();
        cycle[dir + 2..dir + 6].copy_from_slice(&18u32.to_le_bytes());
        cycle[dir + 10..dir + 14].copy_from_slice(&(SECTOR as u32).to_le_bytes());
        cycle[dir + 25] = 2;
        assert!(Iso::new(Cursor::new(cycle)).is_err());

        // Two sibling directories pointing to the same subdirectory LBA (DAG).
        let mut dag = vec![0u8; 21 * SECTOR as usize];
        dag[..20 * SECTOR as usize].copy_from_slice(&tiny_iso());
        let rec_len = 33 + 1;
        dag[dir] = rec_len as u8;
        dag[dir + 2..dir + 6].copy_from_slice(&20u32.to_le_bytes());
        dag[dir + 10..dir + 14].copy_from_slice(&(SECTOR as u32).to_le_bytes());
        dag[dir + 25] = 2;
        dag[dir + 32] = 1;
        dag[dir + 33] = b'A';
        let d2 = dir + rec_len;
        dag[d2] = rec_len as u8;
        dag[d2 + 2..d2 + 6].copy_from_slice(&20u32.to_le_bytes());
        dag[d2 + 10..d2 + 14].copy_from_slice(&(SECTOR as u32).to_le_bytes());
        dag[d2 + 25] = 2;
        dag[d2 + 32] = 1;
        dag[d2 + 33] = b'B';
        assert!(Iso::new(Cursor::new(dag)).is_err());

        // Cumulative directory-byte cap rejects walks past MAX_TOTAL_DIR_SIZE.
        let img = tiny_iso();
        let disc_len = img.len() as u64;
        let mut cursor = Cursor::new(img);
        let mut visited = HashSet::new();
        let mut total_dir_bytes = MAX_TOTAL_DIR_SIZE - 1;
        let mut files = BTreeMap::new();
        assert!(
            walk(
                &mut cursor,
                disc_len,
                18,
                SECTOR as u32,
                "",
                0,
                &mut visited,
                &mut total_dir_bytes,
                &mut files,
            )
            .is_err()
        );
    }
}
