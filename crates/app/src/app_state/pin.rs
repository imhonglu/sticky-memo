//! 창의 실제 고정 상태와 저장된 설정을 동기화합니다.

use sticky_memo_platform::TopmostApplyOutcome;

/// 창 고정 상태를 확인했는지와 화면에 표시할 값을 함께 보존합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EffectivePinState {
    Verified(bool),
    Unverified { display: bool },
}

impl EffectivePinState {
    /// 조회에 실패하면 마지막으로 확인한 값을 표시합니다.
    pub(super) fn display(self) -> bool {
        match self {
            Self::Verified(value) => value,
            Self::Unverified { display } => display,
        }
    }

    /// OS 적용을 생략할 수 있는지 판단할 때 확인된 값만 반환합니다.
    fn verified(self) -> Option<bool> {
        match self {
            Self::Verified(value) => Some(value),
            Self::Unverified { .. } => None,
        }
    }
}

/// 창 고정 요청에서 실패한 단계를 구분합니다.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PinFailure {
    Apply,
    Restore,
    Verify,
    Persist,
    Rollback,
}

impl PinFailure {
    /// 실패한 단계에 따라 메모와 허브에 표시할 문구를 반환합니다.
    pub(super) fn message(&self) -> &'static str {
        match self {
            Self::Apply => "상단 고정을 변경하지 못했습니다.",
            Self::Restore => "상단 고정을 복원하지 못했습니다.",
            Self::Verify => "상단 고정 상태를 확인하지 못했습니다.",
            Self::Persist => "상단 고정 설정을 저장하지 못했습니다.",
            Self::Rollback => "상단 고정 저장과 복구에 실패했습니다.",
        }
    }
}

/// 실패하더라도 창의 고정 상태와 검증 여부를 함께 반환합니다.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PinOutcome {
    pub(super) effective: EffectivePinState,
    pub(super) failure: Option<PinFailure>,
}

impl PinOutcome {
    fn failed(effective: EffectivePinState, failure: PinFailure) -> Self {
        Self {
            effective,
            failure: Some(failure),
        }
    }
}

/// OS 적용 후 저장에 실패하면 이번 요청에서 변경한 창 상태만 되돌립니다.
pub(super) fn apply_pin(
    saved: bool,
    current: EffectivePinState,
    requested: bool,
    mut apply: impl FnMut(bool) -> Result<TopmostApplyOutcome, ()>,
    persist: impl FnOnce(bool) -> bool,
) -> PinOutcome {
    use EffectivePinState::{Unverified, Verified};

    let needs_apply = current.verified() != Some(requested);
    if needs_apply {
        let failure = if saved && requested {
            PinFailure::Restore
        } else {
            PinFailure::Apply
        };
        match apply(requested) {
            Err(()) => return PinOutcome::failed(current, failure),
            Ok(TopmostApplyOutcome::Mismatch { actual, .. }) => {
                return PinOutcome::failed(Verified(actual), failure);
            }
            Ok(TopmostApplyOutcome::Unverified { .. }) => {
                return PinOutcome::failed(
                    Unverified {
                        display: current.display(),
                    },
                    PinFailure::Verify,
                );
            }
            Ok(TopmostApplyOutcome::Applied(_)) => {}
        }
    }
    // 저장된 설정을 복원할 때는 메모 수정 시각을 유지합니다.
    if saved == requested || persist(requested) {
        return PinOutcome {
            effective: Verified(requested),
            failure: None,
        };
    }
    if !needs_apply {
        return PinOutcome::failed(Verified(requested), PinFailure::Persist);
    }
    // 이전 상태를 확인하지 못했다면 표시값 대신 저장값으로 복구합니다.
    let rollback_target = current.verified().unwrap_or(saved);
    match apply(rollback_target) {
        Ok(TopmostApplyOutcome::Applied(actual)) => {
            PinOutcome::failed(Verified(actual), PinFailure::Persist)
        }
        Ok(TopmostApplyOutcome::Mismatch { actual, .. }) => {
            PinOutcome::failed(Verified(actual), PinFailure::Rollback)
        }
        Ok(TopmostApplyOutcome::Unverified { .. }) => {
            PinOutcome::failed(Unverified { display: requested }, PinFailure::Rollback)
        }
        Err(()) => PinOutcome::failed(Verified(requested), PinFailure::Rollback),
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use sticky_memo_domain::{Note, NotePatch, StickyColor};
    use sticky_memo_storage::{NoteRepository, SqliteNoteRepository};

    use super::{
        EffectivePinState::{Unverified, Verified},
        PinFailure, TopmostApplyOutcome, apply_pin,
    };

    fn unverified() -> TopmostApplyOutcome {
        TopmostApplyOutcome::Unverified {
            reason: "재조회 실패".into(),
        }
    }

    #[test]
    fn pin_failure_messages_use_consistent_terminology() {
        use PinFailure::{Apply, Persist, Restore, Rollback, Verify};

        for failure in [Apply, Restore, Verify, Persist, Rollback] {
            assert!(failure.message().starts_with("상단 고정"), "{failure:?}");
        }
    }

    #[test]
    fn pin_failure_and_restore_retry_use_actual_window_state() {
        let mut saved = false;
        let failed = apply_pin(
            saved,
            Verified(false),
            true,
            |_| Err(()),
            |_| unreachable!(),
        );
        assert_eq!(failed.failure, Some(PinFailure::Apply));
        assert_eq!(failed.effective, Verified(false));
        let pinned = apply_pin(
            saved,
            failed.effective,
            true,
            |value| Ok(TopmostApplyOutcome::Applied(value)),
            |value| {
                saved = value;
                true
            },
        );
        assert!(saved);
        assert_eq!(pinned.effective, Verified(true));
        assert_eq!(pinned.failure, None);

        // 새 창은 저장된 설정과 관계없이 비고정 상태에서 복원을 시작합니다.
        let failed = apply_pin(
            saved,
            Verified(false),
            true,
            |_| Err(()),
            |_| unreachable!(),
        );
        assert_eq!(failed.failure, Some(PinFailure::Restore));
        assert_eq!(failed.effective, Verified(false));
        let restored = apply_pin(
            saved,
            failed.effective,
            true,
            |value| Ok(TopmostApplyOutcome::Applied(value)),
            |_| unreachable!(),
        );
        assert_eq!(restored.effective, Verified(true));
        assert_eq!(restored.failure, None);
        let unpinned = apply_pin(
            saved,
            restored.effective,
            false,
            |value| Ok(TopmostApplyOutcome::Applied(value)),
            |value| {
                saved = value;
                true
            },
        );
        assert!(!saved);
        assert_eq!(unpinned.effective, Verified(false));
        assert_eq!(unpinned.failure, None);
    }

    #[test]
    fn failed_rollback_retries_only_the_write() {
        let mut calls = Vec::new();
        let failed = apply_pin(
            false,
            Verified(false),
            true,
            |value| {
                calls.push(value);
                value
                    .then_some(TopmostApplyOutcome::Applied(value))
                    .ok_or(())
            },
            |_| false,
        );
        assert_eq!(calls, [true, false]);
        assert_eq!(failed.failure, Some(PinFailure::Rollback));
        assert_eq!(failed.effective, Verified(true));

        let retry = apply_pin(false, failed.effective, true, |_| unreachable!(), |_| false);
        assert_eq!(retry.failure, Some(PinFailure::Persist));
        assert_eq!(retry.effective, Verified(true));
        let saved = apply_pin(
            false,
            retry.effective,
            true,
            |_| unreachable!(),
            |value| value,
        );
        assert_eq!(saved.effective, Verified(true));
        assert_eq!(saved.failure, None);
    }

    #[test]
    fn unverified_apply_defers_write_until_reapplied() {
        let failed = apply_pin(
            false,
            Verified(false),
            true,
            |_| Ok(unverified()),
            |_| unreachable!(),
        );
        assert_eq!(failed.failure, Some(PinFailure::Verify));
        assert_eq!(failed.effective, Unverified { display: false });
        assert!(!failed.effective.display());
        assert_eq!(failed.effective.verified(), None);

        let mut calls = Vec::new();
        let mut saved = false;
        let retry = apply_pin(
            false,
            failed.effective,
            true,
            |value| {
                calls.push(value);
                Ok(TopmostApplyOutcome::Applied(value))
            },
            |value| {
                saved = value;
                true
            },
        );
        assert_eq!(calls, [true]);
        assert!(saved);
        assert_eq!(retry.effective, Verified(true));
        assert_eq!(retry.failure, None);
    }

    #[test]
    fn mismatch_records_actual_state_without_writing() {
        for (saved, current, failure) in [
            (false, Verified(false), PinFailure::Apply),
            (true, Verified(false), PinFailure::Restore),
            (false, Unverified { display: true }, PinFailure::Apply),
        ] {
            let failed = apply_pin(
                saved,
                current,
                true,
                |requested| {
                    Ok(TopmostApplyOutcome::Mismatch {
                        requested,
                        actual: false,
                    })
                },
                |_| unreachable!(),
            );
            assert_eq!(failed.effective, Verified(false));
            assert_eq!(failed.failure, Some(failure));
        }
    }

    #[test]
    fn unverified_rollback_reapplies_even_when_display_matches_request() {
        let mut calls = Vec::new();
        let mut apply = |value| {
            calls.push(value);
            Ok(if value {
                TopmostApplyOutcome::Applied(value)
            } else {
                unverified()
            })
        };
        let failed = apply_pin(false, Verified(false), true, &mut apply, |_| false);
        assert_eq!(failed.failure, Some(PinFailure::Rollback));
        assert_eq!(failed.effective, Unverified { display: true });
        assert!(failed.effective.display());

        let mut saved = false;
        let retry = apply_pin(false, failed.effective, true, apply, |value| {
            saved = value;
            true
        });
        assert_eq!(calls, [true, false, true]);
        assert!(saved);
        assert_eq!(retry.effective, Verified(true));
        assert_eq!(retry.failure, None);
    }

    #[test]
    fn unverified_restore_reapplies_without_rewriting_saved_pin() {
        let failed = apply_pin(
            true,
            Verified(false),
            true,
            |_| Ok(unverified()),
            |_| unreachable!(),
        );
        assert_eq!(failed.failure, Some(PinFailure::Verify));
        assert_eq!(failed.effective, Unverified { display: false });

        let mut calls = Vec::new();
        let retry = apply_pin(
            true,
            failed.effective,
            true,
            |value| {
                calls.push(value);
                Ok(TopmostApplyOutcome::Applied(value))
            },
            |_| unreachable!(),
        );
        assert_eq!(calls, [true]);
        assert_eq!(retry.effective, Verified(true));
        assert_eq!(retry.failure, None);
    }

    #[test]
    fn unverified_state_rolls_back_to_saved_value_after_persist_failure() {
        for (saved, requested) in [(false, true), (true, false)] {
            for display in [false, true] {
                for (rollback, effective, failure) in [
                    (
                        Ok(TopmostApplyOutcome::Applied(saved)),
                        Verified(saved),
                        PinFailure::Persist,
                    ),
                    (
                        Ok(TopmostApplyOutcome::Mismatch {
                            requested: saved,
                            actual: requested,
                        }),
                        Verified(requested),
                        PinFailure::Rollback,
                    ),
                    (
                        Ok(unverified()),
                        Unverified { display: requested },
                        PinFailure::Rollback,
                    ),
                    (Err(()), Verified(requested), PinFailure::Rollback),
                ] {
                    let mut calls = Vec::new();
                    let mut write = None;
                    let mut results =
                        [Ok(TopmostApplyOutcome::Applied(requested)), rollback].into_iter();
                    let failed = apply_pin(
                        saved,
                        Unverified { display },
                        requested,
                        |value| {
                            calls.push(value);
                            results.next().unwrap()
                        },
                        |value| {
                            write = Some(value);
                            false
                        },
                    );
                    assert_eq!(calls, [requested, saved]);
                    assert_eq!(write, Some(requested));
                    assert_eq!(failed.effective, effective);
                    assert_eq!(failed.failure, Some(failure));
                }
            }
        }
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
            Ok(TopmostApplyOutcome::Applied(value))
        };
        let failed = apply_pin(
            note.always_on_top,
            Verified(false),
            true,
            &mut apply,
            &mut persist,
        );
        assert_eq!(failed.failure, Some(PinFailure::Persist));
        assert_eq!(failed.effective, Verified(false));
        assert_eq!(repo.get(note.id)?.as_ref(), Some(&note));
        let retry = apply_pin(note.always_on_top, failed.effective, true, apply, persist);
        assert_eq!(calls, [true, false, true]);
        assert_eq!(retry.failure, None);
        assert_eq!(retry.effective, Verified(true));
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
