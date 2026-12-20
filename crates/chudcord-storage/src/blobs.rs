use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chudcord_core::model::BlobHash;

use crate::{StorageError, StorageResult};

/// Default chunk size for resumable P2P blob transfers and streaming BLAKE3 hashing (256 KiB).
pub const DEFAULT_CHUNK_SIZE: usize = 256 * 1024;

/// Return the number of chunks required to store `total_bytes` at `chunk_size` bytes per chunk.
pub fn chunk_count(total_bytes: u64, chunk_size: usize) -> u32 {
    if total_bytes == 0 || chunk_size == 0 {
        return 0;
    }
    total_bytes.div_ceil(chunk_size as u64) as u32
}

/// Content-addressed BLAKE3 blob store on disk with streaming 256 KiB chunked I/O
/// and LRU eviction for avatars, banners, custom expressions, and 500MB+ attachments.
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

    pub fn partial_path(&self, hash: &BlobHash) -> PathBuf {
        let safe_hex: String = hash
            .0
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        self.dir.join(format!("{safe_hex}.part"))
    }

    pub fn remove_partial(&self, hash: &BlobHash) {
        let _ = fs::remove_file(self.partial_path(hash));
    }

    pub fn exists(&self, hash: &BlobHash) -> bool {
        self.blob_path(hash).is_file()
    }

    pub fn blob_size(&self, hash: &BlobHash) -> StorageResult<u64> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        Ok(fs::metadata(path)?.len())
    }

    pub fn put_bytes(&self, bytes: &[u8]) -> StorageResult<BlobHash> {
        let hash = BlobHash::from_bytes(bytes);
        let path = self.blob_path(&hash);
        if !path.exists() {
            fs::write(&path, bytes)?;
        }
        Ok(hash)
    }

    /// Stream a file into the content-addressed store in 256 KiB chunks without loading it all into RAM.
    pub fn put_file_streaming(&self, source: &Path) -> StorageResult<(BlobHash, u64)> {
        static TEMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut src = File::open(source)?;
        let seq = TEMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temp_path = self.dir.join(format!(
            ".ingest-{}-{seq}.tmp",
            std::process::id()
        ));
        let mut dst = File::create(&temp_path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
        let mut total_bytes = 0u64;

        let write_result = (|| -> StorageResult<()> {
            loop {
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                dst.write_all(&buf[..n])?;
                total_bytes = total_bytes.saturating_add(n as u64);
            }
            dst.flush()?;
            Ok(())
        })();

        drop(dst);
        if let Err(e) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(e);
        }

        let hash = BlobHash(hasher.finalize().to_hex().to_string());
        let final_path = self.blob_path(&hash);
        if final_path.exists() {
            let _ = fs::remove_file(&temp_path);
        } else {
            fs::rename(&temp_path, &final_path)?;
        }
        Ok((hash, total_bytes))
    }

    pub fn put_file(&self, source: &Path) -> StorageResult<(BlobHash, u64)> {
        self.put_file_streaming(source)
    }

    pub fn get_bytes(&self, hash: &BlobHash) -> StorageResult<Vec<u8>> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        Ok(fs::read(path)?)
    }

    /// Read up to `max_bytes` from the start of a finalized blob (for fast MIME & animation sniffing).
    pub fn read_header_bytes(&self, hash: &BlobHash, max_bytes: usize) -> StorageResult<Vec<u8>> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        let mut file = File::open(path)?;
        let len = (file.metadata()?.len() as usize).min(max_bytes);
        let mut buf = vec![0u8; len];
        file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Read an arbitrary byte slice `[start, start + len)` from a finalized blob without loading it all into RAM.
    pub fn read_byte_range(&self, hash: &BlobHash, start: u64, len: usize) -> StorageResult<Vec<u8>> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        let mut file = File::open(path)?;
        let file_len = file.metadata()?.len();
        if start >= file_len || len == 0 {
            return Ok(Vec::new());
        }
        let to_read = ((file_len - start) as usize).min(len);
        file.seek(SeekFrom::Start(start))?;
        let mut buf = vec![0u8; to_read];
        file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Stream a finalized blob to `dest` in 256 KiB chunks without loading the whole file into RAM.
    pub fn export_blob_streaming(&self, hash: &BlobHash, dest: &Path) -> StorageResult<u64> {
        let src_path = self.blob_path(hash);
        if !src_path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut src = File::open(src_path)?;
        let mut dst = File::create(dest)?;
        let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
        let mut total = 0u64;
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n])?;
            total = total.saturating_add(n as u64);
        }
        dst.flush()?;
        Ok(total)
    }

    /// Read a single chunk from a finalized blob without loading the full file into memory.
    pub fn read_chunk(
        &self,
        hash: &BlobHash,
        chunk_index: u32,
        chunk_size: usize,
    ) -> StorageResult<Vec<u8>> {
        let path = self.blob_path(hash);
        if !path.is_file() {
            return Err(StorageError::NotFound(format!("blob {}", hash.0)));
        }
        let mut file = File::open(path)?;
        let offset = (chunk_index as u64)
            .checked_mul(chunk_size as u64)
            .ok_or_else(|| StorageError::Integrity("chunk offset overflow".into()))?;
        let file_len = file.metadata()?.len();
        if offset >= file_len {
            return Ok(Vec::new());
        }
        file.seek(SeekFrom::Start(offset))?;
        let remaining = (file_len - offset) as usize;
        let to_read = remaining.min(chunk_size);
        let mut buf = vec![0u8; to_read];
        file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Write a received chunk at its exact byte offset into the `.part` file for resumable downloads.
    pub fn write_partial_chunk(
        &self,
        expected_hash: &BlobHash,
        chunk_index: u32,
        chunk_size: usize,
        data: &[u8],
    ) -> StorageResult<()> {
        let offset = (chunk_index as u64)
            .checked_mul(chunk_size as u64)
            .ok_or_else(|| StorageError::Integrity("chunk offset overflow".into()))?;
        let part_path = self.partial_path(expected_hash);
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(part_path)?;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(data)?;
        file.flush()?;
        Ok(())
    }

    /// Verify a completed `.part` file's length and streaming BLAKE3 digest, then atomically finalize it.
    /// If verification fails, removes the corrupted `.part` file and returns `StorageError::Integrity`.
    pub fn finalize_partial(
        &self,
        expected_hash: &BlobHash,
        expected_size: u64,
    ) -> StorageResult<PathBuf> {
        let part_path = self.partial_path(expected_hash);
        if !part_path.is_file() {
            return Err(StorageError::NotFound(format!(
                "partial blob {}",
                expected_hash.0
            )));
        }

        let actual_size = fs::metadata(&part_path)?.len();
        if actual_size != expected_size {
            let _ = fs::remove_file(&part_path);
            return Err(StorageError::Integrity(format!(
                "expected {expected_size} bytes, got {actual_size} bytes for {}",
                expected_hash.0
            )));
        }

        let mut file = File::open(&part_path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        drop(file);

        let actual_hash = hasher.finalize().to_hex().to_string();
        if !actual_hash.eq_ignore_ascii_case(&expected_hash.0) {
            let _ = fs::remove_file(&part_path);
            return Err(StorageError::Integrity(format!(
                "expected BLAKE3 {}, got {}",
                expected_hash.0, actual_hash
            )));
        }

        let final_path = self.blob_path(expected_hash);
        if final_path.exists() {
            let _ = fs::remove_file(&part_path);
        } else {
            fs::rename(&part_path, &final_path)?;
        }
        Ok(final_path)
    }

    fn is_in_progress_temp(path: &Path) -> bool {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        ext == "part" || ext == "tmp"
    }

    pub fn total_size_bytes(&self) -> StorageResult<u64> {
        let mut total = 0u64;
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if Self::is_in_progress_temp(&path) {
                continue;
            }
            let meta = entry.metadata()?;
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
        Ok(total)
    }

    /// Evict oldest finalized files until total cache size is at or below `max_bytes`.
    /// Ignores in-progress `.part` and `.tmp` files so active downloads are never corrupted.
    pub fn prune_to_limit(&self, max_bytes: u64) -> StorageResult<u64> {
        let mut entries: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        let mut total = 0u64;

        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if Self::is_in_progress_temp(&path) {
                continue;
            }
            let meta = entry.metadata()?;
            if meta.is_file() {
                let len = meta.len();
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total = total.saturating_add(len);
                entries.push((path, len, modified));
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

/// Sniff MIME type from leading file magic bytes.
pub fn sniff_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        "video/mp4"
    } else if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        "video/webm"
    } else if bytes.starts_with(b"OggS") {
        "audio/ogg"
    } else if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] == 0xFB || bytes[1] == 0xF3))
    {
        "audio/mpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        "audio/wav"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"AVI " {
        "video/x-msvideo"
    } else if bytes.starts_with(b"fLaC") {
        "audio/flac"
    } else if bytes.starts_with(b"%PDF-") {
        "application/pdf"
    } else {
        "application/octet-stream"
    }
}

/// Detect animated GIF, animated WebP (`ANIM` chunk), or APNG (`acTL` chunk) from leading bytes.
pub fn is_animated_image(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return true;
    }
    let slice = &bytes[..bytes.len().min(4096)];
    if slice.len() >= 12 && &slice[0..4] == b"RIFF" && &slice[8..12] == b"WEBP" {
        return slice.windows(4).any(|w| w == b"ANIM");
    }
    if slice.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return slice.windows(4).any(|w| w == b"acTL");
    }
    false
}
