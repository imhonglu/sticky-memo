//! 창의 실제 고정 상태와 저장된 설정을 동기화합니다.

/// 창 고정 요청에서 실패한 단계를 구분합니다.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PinFailure {
    Apply,
    Restore,
    Persist,
    Rollback,
}

impl PinFailure {
    /// 실패한 단계에 따라 메모와 허브에 표시할 문구를 반환합니다.
    pub(super) fn message(&self) -> &'static str {
        match self {
            Self::Apply => "창 고정을 변경하지 못했습니다.",
            Self::Restore => "창 고정을 복원하지 못했습니다.",
            Self::Persist => "창 고정 설정을 저장하지 못했습니다.",
            Self::Rollback => "창 고정 저장과 복구에 실패했습니다.",
        }
    }
}

/// 실패하더라도 마지막으로 OS에 적용된 상태를 함께 반환합니다.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PinOutcome {
    pub(super) effective: bool,
    pub(super) failure: Option<PinFailure>,
}

/// OS 적용 후 저장에 실패하면 이번 요청에서 변경한 창 상태만 되돌립니다.
pub(super) fn apply_pin(
    saved: bool,
    effective: bool,
    requested: bool,
    mut apply: impl FnMut(bool) -> bool,
    persist: impl FnOnce(bool) -> bool,
) -> PinOutcome {
    let changed = effective != requested;
    if changed && !apply(requested) {
        return PinOutcome {
            effective,
            failure: Some(if saved && requested {
                PinFailure::Restore
            } else {
                PinFailure::Apply
            }),
        };
    }
    // 저장된 설정을 복원할 때는 메모 수정 시각을 유지합니다.
    if saved == requested || persist(requested) {
        return PinOutcome {
            effective: requested,
            failure: None,
        };
    }
    if changed && !apply(effective) {
        return PinOutcome {
            effective: requested,
            failure: Some(PinFailure::Rollback),
        };
    }
    PinOutcome {
        effective,
        failure: Some(PinFailure::Persist),
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use sticky_memo_domain::{Note, NotePatch, StickyColor};
    use sticky_memo_storage::{NoteRepository, SqliteNoteRepository};

    use super::*;

    #[test]
    fn pin_failure_and_restore_retry_use_actual_window_state() {
        let mut saved = false;
        let failed = apply_pin(saved, false, true, |_| false, |_| unreachable!());
        assert_eq!(failed.failure, Some(PinFailure::Apply));
        assert!(!failed.effective);
        let pinned = apply_pin(
            saved,
            failed.effective,
            true,
            |_| true,
            |value| {
                saved = value;
                true
            },
        );
        assert!(saved && pinned.effective);
        assert_eq!(pinned.failure, None);

        // 새 창은 저장된 설정과 관계없이 비고정 상태에서 복원을 시작합니다.
        let failed = apply_pin(saved, false, true, |_| false, |_| unreachable!());
        assert_eq!(failed.failure, Some(PinFailure::Restore));
        assert!(!failed.effective);
        let restored = apply_pin(saved, failed.effective, true, |_| true, |_| unreachable!());
        assert!(restored.effective);
        assert_eq!(restored.failure, None);
        let unpinned = apply_pin(
            saved,
            restored.effective,
            false,
            |_| true,
            |value| {
                saved = value;
                true
            },
        );
        assert!(!saved && !unpinned.effective);
        assert_eq!(unpinned.failure, None);
    }

    #[test]
    fn failed_rollback_retries_only_the_write() {
        let mut calls = Vec::new();
        let failed = apply_pin(
            false,
            false,
            true,
            |value| {
                calls.push(value);
                value
            },
            |_| false,
        );
        assert_eq!(calls, [true, false]);
        assert_eq!(failed.failure, Some(PinFailure::Rollback));
        assert!(failed.effective);

        let retry = apply_pin(false, failed.effective, true, |_| unreachable!(), |_| false);
        assert_eq!(retry.failure, Some(PinFailure::Persist));
        assert!(retry.effective);
        let saved = apply_pin(
            false,
            retry.effective,
            true,
            |_| unreachable!(),
            |value| value,
        );
        assert!(saved.effective);
        assert_eq!(saved.failure, None);
    }

    #[test]
    fn transient_save_failure_rolls_back_and_retries_without_removing_note() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = repo.create(&Note::new(
            "본문",
            StickyColor::Mint,
            OffsetDateTime::UNIX_EPOCH,
        ))?;
        let mut fail_once = true;
        let mut persist = |value| {
            if std::mem::take(&mut fail_once) {
                return false;
            }
            let patch = NotePatch {
                always_on_top: Some(value),
                ..Default::default()
            };
            repo.update(note.id, &patch, OffsetDateTime::UNIX_EPOCH)
                .is_ok()
        };
        let mut calls = Vec::new();
        let mut apply = |value| {
            calls.push(value);
            true
        };
        let failed = apply_pin(note.always_on_top, false, true, &mut apply, &mut persist);
        assert_eq!(failed.failure, Some(PinFailure::Persist));
        assert!(!failed.effective);
        assert_eq!(repo.get(note.id)?.as_ref(), Some(&note));
        let retry = apply_pin(note.always_on_top, failed.effective, true, apply, persist);
        assert_eq!(calls, [true, false, true]);
        assert_eq!(retry.failure, None);
        assert!(retry.effective);
        assert_eq!(
            repo.get(note.id)?,
            Some(Note {
                always_on_top: true,
                ..note
            })
        );
        Ok(())
    }
}
