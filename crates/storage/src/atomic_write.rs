//! 새 파일을 동기화하고, 저장이 확정되기 전까지 경로의 정리를 책임집니다.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Debug)]
pub(crate) struct TempFile {
    path: Option<PathBuf>,
}

impl TempFile {
    pub(crate) fn path(&self) -> &Path {
        match self.path.as_deref() {
            Some(path) => path,
            None => unreachable!("경로는 가드를 소비할 때만 해제됩니다"),
        }
    }

    pub(crate) fn persist_replace(mut self, target: &Path) -> io::Result<()> {
        fs::rename(self.path(), target)?;
        self.path = None;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            let _ = fs::remove_file(path);
        }
    }
}

pub(crate) fn write_temp_file(dir: &Path, prefix: &str, bytes: &[u8]) -> io::Result<TempFile> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    write_temp_file_with_sequence(dir, prefix, bytes, &SEQUENCE)
}

fn write_temp_file_with_sequence(
    dir: &Path,
    prefix: &str,
    bytes: &[u8],
    sequence: &AtomicU64,
) -> io::Result<TempFile> {
    let pid = std::process::id();
    loop {
        let seq = sequence.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{prefix}-{pid}-{seq}.tmp"));
        match File::create_new(&path) {
            Ok(file) => {
                write_created(&path, file, bytes)?;
                return Ok(TempFile { path: Some(path) });
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
}

/// 하드 링크를 지원하지 않는 경우에만 사용하며 기존 경로는 덮어쓰지 않습니다.
pub(crate) fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let file = File::create_new(path)?;
    write_created(path, file, bytes)
}

fn write_created(path: &Path, mut file: File, bytes: &[u8]) -> io::Result<()> {
    if let Err(err) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        // Windows에서는 부분 파일을 삭제하기 전에 핸들을 닫아야 합니다.
        drop(file);
        fs::remove_file(path)?;
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn temporary_file_collision_retries_without_overwriting() {
        let dir = TempDir::new().unwrap();
        let pid = std::process::id();
        let existing = dir.path().join(format!("test-{pid}-0.tmp"));
        fs::write(&existing, b"original").unwrap();

        let sequence = AtomicU64::new(0);
        let temp = write_temp_file_with_sequence(dir.path(), "test", b"draft", &sequence).unwrap();
        assert_eq!(temp.path(), dir.path().join(format!("test-{pid}-1.tmp")));
        assert_eq!(fs::read(temp.path()).unwrap(), b"draft");
        drop(temp);
        assert_eq!(fs::read(existing).unwrap(), b"original");
    }

    #[test]
    fn persist_replace_replaces_target_without_leaving_a_temp_file() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("note");
        fs::write(&target, b"original").unwrap();
        let temp = write_temp_file(dir.path(), "test", b"updated").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"original");

        temp.persist_replace(&target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"updated");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn dropping_an_unpersisted_temp_file_removes_it() {
        let dir = TempDir::new().unwrap();
        let temp = write_temp_file(dir.path(), "test", b"draft").unwrap();
        let path = temp.path().to_path_buf();
        assert_eq!(path.extension().unwrap(), "tmp");
        assert_eq!(fs::read(&path).unwrap(), b"draft");
        drop(temp);
        assert!(!path.try_exists().unwrap());
    }

    #[test]
    fn failed_write_removes_the_partial_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("note.md");
        fs::write(&path, b"partial").unwrap();
        let read_only = File::open(&path).unwrap();
        assert!(write_created(&path, read_only, b"more").is_err());
        assert!(!path.try_exists().unwrap());
    }

    #[test]
    fn failed_write_reports_cleanup_error() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("note.md");
        let source = dir.path().join("source");
        fs::write(&source, b"").unwrap();
        let read_only = File::open(source).unwrap();
        let err = write_created(&path, read_only, b"more").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn write_new_file_preserves_an_existing_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("note.md");
        write_new_file(&path, b"original").unwrap();
        let err = write_new_file(&path, b"replacement").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(path).unwrap(), b"original");
    }
}
