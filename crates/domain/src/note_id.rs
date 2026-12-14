use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;

/// UUID로 메모를 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteId(Uuid);

impl NoteId {
    /// UUID v7을 사용해 새 메모 식별자를 생성합니다.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// 메모 식별자의 UUID 참조를 반환합니다.
    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }
}

impl Default for NoteId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for NoteId {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(value)
            .map(Self)
            .map_err(|source| DomainError::InvalidNoteId {
                value: value.to_owned(),
                source,
            })
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    #[test]
    fn generated_ids_round_trip_as_v7() {
        let id = NoteId::new();
        assert_eq!(id.as_uuid().get_version_num(), 7);
        assert_eq!(id.to_string().parse(), Ok(id));
    }

    #[test]
    fn invalid_note_id_preserves_input_and_uuid_error() {
        for value in ["", "잘못된 ID"] {
            let error = value.parse::<NoteId>().unwrap_err();
            let source = Uuid::parse_str(value).unwrap_err();
            assert_eq!(
                error.source().and_then(|e| e.downcast_ref::<uuid::Error>()),
                Some(&source)
            );
            assert_eq!(
                error,
                DomainError::InvalidNoteId {
                    value: value.to_owned(),
                    source,
                }
            );
        }
    }
}
