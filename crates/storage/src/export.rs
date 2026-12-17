//! 메모를 마크다운 문자열로 변환하거나 디렉터리에 `.md` 파일로 저장합니다.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use sticky_memo_domain::Note;

use crate::StorageError;

/// [`Note`]의 본문 앞에 메타데이터를 붙여 마크다운 문자열을 반환합니다.
///
/// 생성·수정 시각은 `RFC 3339` 형식으로 기록하고, 변환할 수 없으면 기본 문자열 표현을 사용합니다.
///
/// # Examples
///
/// ```rust
/// use time::OffsetDateTime;
///
/// use sticky_memo_domain::{Note, StickyColor};
/// use sticky_memo_storage::export_note_markdown;
///
/// let note = Note::new("# 장보기\n- [ ] 우유", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
/// let markdown = export_note_markdown(&note);
/// assert!(markdown.starts_with(&format!("---\nid: {}\n", note.id)));
/// assert!(markdown.ends_with("---\n\n# 장보기\n- [ ] 우유"));
/// ```
pub fn export_note_markdown(note: &Note) -> String {
    let timestamp = |t: OffsetDateTime| t.format(&Rfc3339).unwrap_or_else(|_| t.to_string());
    format!(
        "---\nid: {}\ncolor: {}\nalways_on_top: {}\ncreated_at: {}\nupdated_at: {}\n---\n\n{}",
        note.id,
        note.color,
        note.always_on_top,
        timestamp(note.created_at),
        timestamp(note.updated_at),
        note.body
    )
}

/// 휴지통의 메모를 제외하고 각 메모를 `.md` 파일로 저장한 뒤 입력 순서대로 파일 경로를 반환합니다.
///
/// 대상 디렉터리가 없으면 생성하고, 파일 이름이 겹치면 숫자 접미사를 붙여 기존 파일을 보존합니다.
/// 하드 링크 생성 시 [`std::io::ErrorKind::Unsupported`]가 발생한 경우에만 대상 파일을 새로 만들어
/// 직접 작성합니다. 이때는 쓰기가 끝나기 전에 일부 내용이 보일 수 있습니다.
///
/// # Examples
///
/// ```rust,no_run
/// use std::path::Path;
///
/// use time::OffsetDateTime;
///
/// use sticky_memo_domain::{Note, StickyColor};
/// use sticky_memo_storage::{StorageError, export_notes_to_dir};
///
/// let note = Note::new("장보기", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
/// let paths = export_notes_to_dir(&[note], Path::new("exports"))?;
/// assert_eq!(paths.len(), 1);
/// # Ok::<(), StorageError>(())
/// ```
///
/// # Errors
///
/// 디렉터리나 파일 생성, 쓰기, 동기화에 실패하거나 하드 링크 생성 중 처리할 수 없는 오류가 발생하면
/// [`StorageError::Io`]를 반환합니다. 이때 내보내기를 중단하고 이미 내보낸 파일은 유지합니다.
pub fn export_notes_to_dir(notes: &[Note], dir: &Path) -> Result<Vec<PathBuf>, StorageError> {
    fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for note in notes.iter().filter(|note| !note.is_deleted()) {
        let markdown = export_note_markdown(note);
        let temp = write_temp(dir, markdown.as_bytes())?;
        for suffix in 1..=u32::MAX {
            let candidate = dir.join(build_export_filename(note, suffix));
            let result = match fs::hard_link(&temp.0, &candidate) {
                Err(err) if err.kind() == io::ErrorKind::Unsupported => {
                    write_fallback(&candidate, |file| file.write_all(markdown.as_bytes()))
                }
                result => result,
            };
            match result {
                Ok(()) => {
                    paths.push(candidate);
                    break;
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists && suffix < u32::MAX => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(paths)
}

fn build_export_filename(note: &Note, suffix: u32) -> String {
    let title = note
        .title()
        .replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_");
    let title = title.trim_end_matches([' ', '.']);
    let title = if title.is_empty() { "메모" } else { title };
    // ID 접두사로 Windows 예약 장치 이름과의 충돌을 방지합니다.
    let id = &note.id.to_string()[..8];
    if suffix > 1 {
        format!("{id}-{title}-{suffix}.md")
    } else {
        format!("{id}-{title}.md")
    }
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn write_temp(dir: &Path, bytes: &[u8]) -> io::Result<TempFile> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    loop {
        let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".sticky-memo-export-{pid}-{seq}.tmp"));
        match File::create_new(&path) {
            Ok(file) => {
                let temp = TempFile(path);
                write_and_sync(file, |file| file.write_all(bytes))?;
                return Ok(temp);
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
}

fn write_and_sync(
    mut file: File,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    write(&mut file)?;
    file.sync_all()
}

fn write_fallback(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let file = File::create_new(path)?;
    if let Err(err) = write_and_sync(file, write) {
        fs::remove_file(path)?;
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use sticky_memo_domain::StickyColor;

    use super::*;

    #[test]
    fn filenames_are_single_safe_components() {
        let mut note = Note::new("", StickyColor::Sky, OffsetDateTime::UNIX_EPOCH);
        note.id = "01234567-0000-7000-8000-000000000001".parse().unwrap();
        for title in ["CON", "NUL", "AUX", "PRN", "COM1", "LPT1"] {
            note.body = title.into();
            assert_eq!(
                build_export_filename(&note, 1),
                format!("01234567-{title}.md")
            );
        }
        for (title, slug) in [
            ("..", "메모"),
            ("../", ".._"),
            ("..\\", ".._"),
            ("   ", "제목 없는 메모"),
            (" . . ", "메모"),
            ("a\0b\u{1}c", "a_b_c"),
        ] {
            note.body = title.into();
            assert_eq!(
                build_export_filename(&note, 1),
                format!("01234567-{slug}.md")
            );
        }
        for ch in ["한", "😀"] {
            note.body = ch.repeat(49);
            assert_eq!(
                build_export_filename(&note, 1),
                format!("01234567-{}.md", ch.repeat(48))
            );
        }
    }

    #[test]
    fn failed_fallback_removes_only_its_own_partial_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("note.md");
        let result = write_fallback(&path, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("write failed"))
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Other);
        assert!(!path.try_exists().unwrap());
        fs::write(&path, "original").unwrap();
        let err = write_fallback(&path, |_| Ok(())).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(path).unwrap(), "original");
    }

    #[test]
    fn exports_active_notes_without_overwriting_matching_titles() {
        let dir = TempDir::new().unwrap();
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut first = Note::new("# 계획/일정:?\n본문", StickyColor::Rose, now);
        first.id = "01234567-0000-7000-8000-000000000001".parse().unwrap();
        let mut second = first.clone();
        second.id = "01234567-0000-7000-8000-000000000002".parse().unwrap();
        second.body = "# 계획/일정:?\n두 번째 본문".into();
        let mut third = second.clone();
        third.body = "# 계획/일정:?\n세 번째 본문".into();
        let mut deleted = Note::new("deleted", StickyColor::Sky, now);
        deleted.id = "89abcdef-0000-7000-8000-000000000003".parse().unwrap();
        deleted.deleted_at = Some(now);
        let paths = export_notes_to_dir(&[first, second, third, deleted], dir.path()).unwrap();
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[0], dir.path().join("01234567-계획_일정__.md"));
        assert_eq!(paths[1], dir.path().join("01234567-계획_일정__-2.md"));
        assert_eq!(paths[2], dir.path().join("01234567-계획_일정__-3.md"));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
        assert!(!dir.path().join("89abcdef-deleted.md").try_exists().unwrap());

        for (path, id, body) in [
            (&paths[0], "01234567-0000-7000-8000-000000000001", "본문"),
            (
                &paths[1],
                "01234567-0000-7000-8000-000000000002",
                "두 번째 본문",
            ),
            (
                &paths[2],
                "01234567-0000-7000-8000-000000000002",
                "세 번째 본문",
            ),
        ] {
            let expected = format!(
                "---\nid: {id}\ncolor: rose\nalways_on_top: false\n\
                 created_at: 1970-01-01T00:00:00Z\nupdated_at: 1970-01-01T00:00:00Z\n\
                 ---\n\n# 계획/일정:?\n{body}"
            );
            assert_eq!(fs::read_to_string(path).unwrap(), expected, "{path:?}");
        }
    }
}
