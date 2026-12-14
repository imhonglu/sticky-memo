use std::path::{Path, PathBuf};

use sticky_memo_domain::NoteId;

/// 테스트가 끝나면 임시 디렉터리와 그 내용을 정리합니다.
#[derive(Debug)]
pub(crate) struct TestTempDir(PathBuf);

impl TestTempDir {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sticky-memo-{}", NoteId::new()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
