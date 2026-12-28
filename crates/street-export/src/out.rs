//! The export folder: writes files under it and counts what it wrote.

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use street_assets::ssh;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn target_path(root: &Path, rel: &str) -> std::io::Result<PathBuf> {
    if rel.is_empty() || rel.contains('\\') || rel.contains('\0') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid output path: {rel:?}"),
        ));
    }
    let mut out = root.to_path_buf();
    let mut saw_component = false;
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(part) => {
                out.push(part);
                saw_component = true;
            }
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("invalid output path: {rel:?}"),
                ));
            }
        }
    }
    if !saw_component {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid output path: {rel:?}"),
        ));
    }
    Ok(out)
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "output path has no parent",
        )
    })?;
    std::fs::create_dir_all(dir)?;
    let file_name = path.file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "output path has no file name",
        )
    })?;
    let seq = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let mut tmp_name = file_name.to_os_string();
    tmp_name.push(format!(".{}.{seq}.tmp", std::process::id()));
    let tmp = dir.join(tmp_name);
    let res = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

pub struct Out {
    root: PathBuf,
    bytes: AtomicU64,
    files: AtomicU64,
}

impl Out {
    pub fn new(root: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(root)?;
        Ok(Self {
            root: root.to_path_buf(),
            bytes: AtomicU64::new(0),
            files: AtomicU64::new(0),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Write `data` at `rel` (forward slashes), making its folders.
    pub fn bytes(&self, rel: &str, data: &[u8]) -> std::io::Result<()> {
        let path = target_path(&self.root, rel)?;
        write_atomic(&path, data)?;
        self.bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        self.files.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    pub fn png(&self, rel: &str, t: &ssh::Texture) -> std::io::Result<()> {
        let bytes = crate::picture::encode(t.width, t.height, &t.rgba)?;
        self.bytes(rel, &bytes)
    }

    pub fn json(&self, rel: &str, value: &serde_json::Value) -> std::io::Result<()> {
        let mut text = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
        text.push(b'\n');
        self.bytes(rel, &text)
    }

    /// Bytes and files written so far.
    pub fn written(&self) -> (u64, u64) {
        (
            self.bytes.load(Ordering::Relaxed),
            self.files.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_rel_paths_and_writes_atomically() {
        let dir =
            std::env::temp_dir().join(format!("street-export-out-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let out = Out::new(&dir).unwrap();

        for bad in [
            "",
            "../escape",
            "a/../b",
            "./a",
            ".",
            "/abs",
            "a\\b",
            "a\0b",
            "C:/abs",
        ] {
            assert!(out.bytes(bad, b"x").is_err(), "expected error for {bad:?}");
        }
        assert_eq!(out.written(), (0, 0));

        out.bytes("sub/file.bin", b"first").unwrap();
        out.bytes("sub/file.bin", b"second").unwrap();
        assert_eq!(std::fs::read(dir.join("sub/file.bin")).unwrap(), b"second");
        assert_eq!(out.written(), (11, 2));
        // No temp files left behind.
        let names: Vec<_> = std::fs::read_dir(dir.join("sub"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1);

        // Failing rename (target is an existing directory) cleans up its temp file.
        std::fs::create_dir_all(dir.join("sub/dir")).unwrap();
        assert!(out.bytes("sub/dir", b"nope").is_err());
        let names: Vec<_> = std::fs::read_dir(dir.join("sub"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
