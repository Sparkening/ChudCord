use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chudcord_core::model::BlobHash;

use crate::{StorageError, StorageResult};

/// Content-addressed BLAKE3 blob store on disk with LRU eviction for avatars, banners, and attachments.
#[derive(Debug, Clone)]
pub struct BlobStore {
    dir: PathBuf,
}

impl BlobStore {
    pub fn open(dir: PathBuf) -> StorageResult<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn blob_path(&self, hash: &BlobHash) -> PathBuf {
        let safe_hex: String = hash
            .0
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        self.dir.join(safe_hex)
    }

    pub fn exists(&self, hash: &BlobHash) -> bool {
        self.blob_path(hash).is_file()
    }

    pub fn put_bytes(&self, bytes: &[u8]) -> StorageResult<BlobHash> {
        let hash = BlobHash::from_bytes(bytes);
        let path = self.blob_path(&hash);
        if !path.exists() {
            fs::write(&path, bytes)?;
        }
        Ok(hash)
    }

    pub fn put_file(&self, source: &Path) -> StorageResult<(BlobHash, u64)> {
        let bytes = fs::read(source)?;
        let len = bytes.len() as u64;
        let hash = self.put_bytes(&bytes)?;
        Ok((hash, len))
    }

    pub fn get_bytes(&self, hash: &BlobHash) -> StorageResult<Vec<u8>> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        Ok(fs::read(path)?)
    }

    pub fn total_size_bytes(&self) -> StorageResult<u64> {
        let mut total = 0u64;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
        Ok(total)
    }

    /// Evict oldest files until total cache size is at or below `max_bytes`.
    pub fn prune_to_limit(&self, max_bytes: u64) -> StorageResult<u64> {
        let mut entries: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total = 0u64;

        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_file() {
                let len = meta.len();
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total = total.saturating_add(len);
                entries.push((entry.path(), len, modified));
            }
        }

        if total <= max_bytes {
            return Ok(0);
        }

        entries.sort_by_key(|(_, _, mtime)| *mtime);
        let mut freed = 0u64;
        for (path, len, _) in entries {
            if total <= max_bytes {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total = total.saturating_sub(len);
                freed = freed.saturating_add(len);
            }
        }
        Ok(freed)
    }

    pub fn clear(&self) -> StorageResult<u64> {
        let mut freed = 0u64;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_file() {
                let len = meta.len();
                if fs::remove_file(entry.path()).is_ok() {
                    freed = freed.saturating_add(len);
                }
            }
        }
        Ok(freed)
    }
}
