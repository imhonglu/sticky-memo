use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use sticky_memo_domain::Note;

use crate::StorageError;

/// 메모의 메타데이터와 본문을 Markdown 문자열로 변환합니다.
pub fn export_note_markdown(note: &Note) -> String {
    let timestamp = |t: OffsetDateTime| t.format(&Rfc3339).unwrap_or_else(|_| t.to_string());
    format!(
        "---\nid: {}\ncolor: {}\nalways_on_top: {}\ncreated_at: {}\nupdated_at: {}\n---\n\n{}",
        note.id,
        note.color.as_str(),
        note.always_on_top,
        timestamp(note.created_at),
        timestamp(note.updated_at),
        note.body
    )
}

/// 삭제되지 않은 메모를 기존 파일과 이름이 겹치지 않게 저장하고 파일 경로를 반환합니다.
///
/// # Errors
///
/// 디렉터리나 파일을 만들거나 파일에 쓰지 못하면 [`StorageError`]를 반환합니다.
pub fn export_notes_to_dir(notes: &[Note], dir: &Path) -> Result<Vec<PathBuf>, StorageError> {
    fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for note in notes.iter().filter(|note| !note.is_deleted()) {
        let title = note
            .title()
            .replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_");
        let title = title.trim_end_matches([' ', '.']);
        let title = if title.is_empty() { "메모" } else { title };
        let stem = format!("{}-{title}", &note.id.to_string()[..8]);
        // UUID v7의 시간 접두사와 제목이 모두 같아도 기존 파일을 보존합니다.
        let mut path = dir.join(format!("{stem}.md"));
        let mut index = 1;
        loop {
            match fs::File::create_new(&path) {
                Ok(mut file) => {
                    file.write_all(export_note_markdown(note).as_bytes())?;
                    paths.push(path);
                    break;
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    index += 1;
                    path = dir.join(format!("{stem}-{index}.md"));
                }
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use sticky_memo_domain::StickyColor;

    use super::*;

    #[test]
    fn exports_active_notes_without_overwriting_matching_titles() {
        let dir = crate::TestTempDir::new();
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut first = Note::new("# 계획/일정:?\n본문", StickyColor::Rose, now);
        first.id = "01234567-0000-7000-8000-000000000001".parse().unwrap();
        let mut second = first.clone();
        second.id = "01234567-0000-7000-8000-000000000002".parse().unwrap();
        let mut deleted = Note::new("", StickyColor::Sky, now);
        deleted.deleted_at = Some(now);
        let paths = export_notes_to_dir(&[first, second, deleted], dir.path()).unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0], dir.path().join("01234567-계획_일정__.md"));
        assert_ne!(paths[0], paths[1]);
        assert_eq!(
            fs::read_to_string(&paths[0]).unwrap(),
            "---\nid: 01234567-0000-7000-8000-000000000001\ncolor: rose\nalways_on_top: false\ncreated_at: 1970-01-01T00:00:00Z\nupdated_at: 1970-01-01T00:00:00Z\n---\n\n# 계획/일정:?\n본문"
        );
    }
}
