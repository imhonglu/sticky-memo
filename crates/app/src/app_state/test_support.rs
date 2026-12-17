//! OS 자동 실행 설정에 접근하지 않는 메모 저장소 테스트 도구입니다.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use time::UtcOffset;

use sticky_memo_platform::{AutoStart, DesktopBridge, PlatformError};
use sticky_memo_storage::{SqliteNoteRepository, StorageMode};

use super::AppStore;

/// 자동 실행 상태를 메모리에 보관하고 조회와 변경 실패를 독립적으로 설정합니다.
#[derive(Debug, Default)]
pub(crate) struct FakeAutoStart {
    enabled: Arc<AtomicBool>,
    fail_query: bool,
    fail_update: bool,
}

impl FakeAutoStart {
    pub(crate) fn enabled(enabled: bool) -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(enabled)),
            ..Self::default()
        }
    }

    pub(crate) fn state_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.enabled)
    }

    pub(crate) fn failing_query() -> Self {
        Self {
            fail_query: true,
            ..Self::default()
        }
    }

    pub(crate) fn failing_update() -> Self {
        Self {
            fail_update: true,
            ..Self::default()
        }
    }
}

impl AutoStart for FakeAutoStart {
    fn is_enabled(&self) -> Result<bool, PlatformError> {
        if self.fail_query {
            return Err(PlatformError::AutoStart("자동 실행 조회 실패".into()));
        }
        Ok(self.enabled.load(Ordering::Relaxed))
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
        if self.fail_update {
            return Err(PlatformError::AutoStart("자동 실행 변경 실패".into()));
        }
        self.enabled.store(enabled, Ordering::Relaxed);
        Ok(())
    }
}

/// 자동 실행이 꺼진 테스트 저장소를 만듭니다.
pub(crate) fn test_store(repo: SqliteNoteRepository, db_path: PathBuf) -> AppStore {
    test_store_with_auto_start(repo, db_path, FakeAutoStart::default())
}

/// 지정한 자동 실행 대역으로 테스트 저장소를 만듭니다.
pub(crate) fn test_store_with_auto_start(
    repo: SqliteNoteRepository,
    db_path: PathBuf,
    auto_start: FakeAutoStart,
) -> AppStore {
    AppStore::new(
        repo,
        StorageMode::Standard,
        db_path,
        auto_start,
        DesktopBridge::inactive(),
        UtcOffset::UTC,
    )
}
