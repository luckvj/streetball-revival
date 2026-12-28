//! GameCube disc images, read through the `nod` crate: plain `.iso`/`.gcm`
//! and Dolphin's compressed formats (`.rvz`, `.wia`, `.ciso`, `.gcz`, ...).
//!
//! The other Street games come from here: Street V1 (`GNSE69`) only as a
//! GameCube disc, and Street V3 (`G3VE69`), whose GameCube version alone
//! has the Nintendo All-Stars. Paths are matched without regard to case
//! (`/xf/player.viv`).

use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

use crate::{Error, Result};

/// One file on the disc.
#[derive(Clone, Copy, Debug)]
pub struct GcFile {
    node: nod::Node,
    pub size: u64,
}

pub struct GcDisc {
    partition: Box<dyn nod::PartitionBase>,
    /// Lower-cased path ("/xf/player.viv") -> file, plus the paths in disc order.
    files: HashMap<String, GcFile>,
    order: Vec<String>,
    game_id: String,
    title: String,
}

fn nod_error(e: nod::Error) -> Error {
    Error::format(format!("GameCube disc: {e}"))
}

impl GcDisc {
    /// Opens a GameCube disc image in any format `nod` reads.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let disc = nod::Disc::new(path.as_ref()).map_err(nod_error)?;
        let header = disc.header();
        let game_id = String::from_utf8_lossy(&header.game_id).into_owned();
        let title = header.game_title_str().trim().to_owned();
        let mut partition = disc
            .open_partition_kind(nod::PartitionKind::Data)
            .map_err(nod_error)?;
        let meta = partition.meta().map_err(nod_error)?;
        let fst = meta
            .fst()
            .map_err(|e| Error::format(format!("GameCube file table: {e}")))?;
        let mut files = HashMap::new();
        let mut order = Vec::new();
        // Directories end at their `length` index; a stack of (end, prefix)
        // rebuilds each file's full path.
        let mut stack: Vec<(usize, String)> = Vec::new();
        for (index, node, name) in fst.iter() {
            while stack.last().is_some_and(|(end, _)| index >= *end) {
                stack.pop();
            }
            let name = name.map_err(Error::format)?;
            let prefix = stack.last().map_or("", |(_, p)| p.as_str());
            let path = format!("{prefix}/{name}").to_ascii_lowercase();
            if node.is_dir() {
                let end = usize::try_from(node.length())
                    .map_err(|_| Error::format("GameCube directory end index overflow"))?;
                let end = stack
                    .last()
                    .map_or(end, |&(parent_end, _)| end.min(parent_end));
                stack.push((end, path));
            } else if node.is_file() {
                let file = GcFile {
                    node,
                    size: node.length(),
                };
                if files.insert(path.clone(), file).is_none() {
                    order.push(path);
                }
            }
        }
        Ok(Self {
            partition,
            files,
            order,
            game_id,
            title,
        })
    }

    /// The game's executable (`main.dol`), which lives outside the file
    /// table.
    pub fn main_dol(&mut self) -> Result<Vec<u8>> {
        Ok(self.partition.meta().map_err(nod_error)?.raw_dol.into_vec())
    }

    /// The six-character game code, e.g. `G3VE69` for Street V3 (USA).
    pub fn game_id(&self) -> &str {
        &self.game_id
    }

    /// The title in the disc header, e.g. the V3 title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Every file's path and size, in disc order.
    pub fn files(&self) -> impl Iterator<Item = (&str, u64)> {
        self.order.iter().map(|p| (p.as_str(), self.files[p].size))
    }

    pub fn stat(&self, path: &str) -> Option<GcFile> {
        self.files.get(&path.to_ascii_lowercase()).copied()
    }

    /// The whole file at `path`.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let size = self
            .stat(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?
            .size;
        let len = usize::try_from(size).map_err(|_| Error::format("GameCube file too large"))?;
        self.read_range(path, 0, len)
    }

    /// `len` bytes of the file at `path`, starting at `offset`.
    pub fn read_range(&mut self, path: &str, offset: u64, len: usize) -> Result<Vec<u8>> {
        let file = self
            .stat(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?;
        if offset
            .checked_add(len as u64)
            .is_none_or(|end| end > file.size)
        {
            return Err(Error::format(format!("read past the end of {path}")));
        }
        let mut stream = self.partition.open_file(file.node)?;
        stream.seek(SeekFrom::Start(offset))?;
        read_exact_chunked(&mut stream, len)
    }

    /// The entry table of the BIG archive at `path`, read without loading
    /// the whole archive (V3's `/xf/player.viv` is 106 MB).
    pub fn big_index(&mut self, path: &str) -> Result<Vec<crate::big::BigEntry>> {
        let size = self
            .stat(path)
            .ok_or_else(|| Error::NotFound(path.to_owned()))?
            .size;
        let len = usize::try_from(size).map_err(|_| Error::format("BIG archive too large"))?;
        let head = self.read_range(path, 0, 16.min(len))?;
        let header_len = crate::big::header_len(&head, len)?;
        crate::big::parse_table(&self.read_range(path, 0, header_len)?, len)
    }

    /// One BIG archive entry, unpacked if it is RefPack data.
    pub fn big_entry(&mut self, path: &str, entry: &crate::big::BigEntry) -> Result<Vec<u8>> {
        let len = usize::try_from(entry.size).map_err(|_| Error::format("BIG entry too large"))?;
        let raw = self.read_range(path, entry.offset as u64, len)?;
        crate::refpack::unpack(&raw)
    }
}

fn read_exact_chunked(mut r: impl Read, len: usize) -> Result<Vec<u8>> {
    const CHUNK: usize = 64 << 10;
    let mut out = Vec::with_capacity(len.min(CHUNK));
    let mut buf = [0u8; CHUNK];
    let mut remaining = len;
    while remaining > 0 {
        let want = remaining.min(CHUNK);
        let n = r.read(&mut buf[..want])?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "truncated GameCube file read",
            )
            .into());
        }
        out.extend_from_slice(&buf[..n]);
        remaining -= n;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn read_exact_chunked_reads_exact_and_rejects_short_stream() {
        let data = vec![7u8; 70_000];
        let out = read_exact_chunked(Cursor::new(&data), data.len()).unwrap();
        assert_eq!(out, data);
        assert!(read_exact_chunked(Cursor::new(&data[..16]), usize::MAX).is_err());
    }
}
