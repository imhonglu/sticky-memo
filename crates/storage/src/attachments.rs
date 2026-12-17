//! 메모별 이미지 첨부 파일을 저장하고 본문의 첨부 URI를 검증합니다.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

use sticky_memo_domain::NoteId;

/// 메모 본문에서 이미지 첨부 파일을 참조하는 URI 접두사입니다.
pub const ATTACHMENT_URI_PREFIX: &str = "sticky-attachment://";

/// 이미지 한 개에 허용하는 최대 크기(20 MiB)를 바이트로 나타냅니다.
pub const MAX_ATTACHMENT_BYTES: usize = 20 * 1024 * 1024;

/// 메모에 첨부할 수 있는 이미지 형식입니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttachmentFormat {
    /// PNG 이미지입니다.
    Png,
    /// JPEG 이미지입니다.
    Jpeg,
    /// GIF 이미지입니다.
    Gif,
    /// `WebP` 이미지입니다.
    Webp,
    /// BMP 이미지입니다.
    Bmp,
    /// TIFF 이미지입니다.
    Tiff,
}

impl AttachmentFormat {
    /// 저장할 파일의 확장자를 점 없이 반환합니다.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }

    /// 이미지 전체를 디코딩하지 않고 헤더가 이 형식의 시그니처와 일치하는지 확인합니다.
    pub fn matches_signature(self, bytes: &[u8]) -> bool {
        match self {
            Self::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::Jpeg => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
            Self::Gif => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
            Self::Webp => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
            Self::Bmp => bytes.len() >= 14 && bytes.starts_with(b"BM"),
            Self::Tiff => bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*"),
        }
    }

    /// 헤더에서 이미지 형식을 판별하고 지원하는 시그니처가 없으면 `None`을 반환합니다.
    ///
    /// # Examples
    ///
    /// ```
    /// use sticky_memo_storage::AttachmentFormat;
    ///
    /// assert_eq!(AttachmentFormat::detect(b"GIF89a"), Some(AttachmentFormat::Gif));
    /// assert_eq!(AttachmentFormat::detect(b"RIFF"), None);
    /// ```
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        [
            Self::Png,
            Self::Jpeg,
            Self::Gif,
            Self::Webp,
            Self::Bmp,
            Self::Tiff,
        ]
        .into_iter()
        .find(|format| format.matches_signature(bytes))
    }
}

/// 이미지 첨부 파일을 검증하거나 처리할 때 발생하는 오류입니다.
#[derive(Debug, thiserror::Error)]
pub enum AttachmentError {
    /// 입력 데이터가 비어 있습니다.
    #[error("붙여넣을 이미지 데이터가 비어 있습니다.")]
    Empty,
    /// 입력 데이터가 허용 크기를 초과했습니다.
    #[error("이미지 크기가 제한을 초과했습니다.")]
    TooLarge {
        /// 입력 데이터의 바이트 수입니다.
        actual: usize,
        /// 허용하는 최대 바이트 수입니다.
        max: usize,
    },
    /// 지원하는 이미지 시그니처를 찾을 수 없습니다.
    #[error("지원하지 않거나 손상된 이미지 형식입니다.")]
    InvalidImageData,
    /// 메모의 첨부 파일로 해석할 수 없는 참조입니다.
    #[error("올바른 첨부 파일 경로가 아닙니다.")]
    InvalidReference,
    /// 디렉터리 또는 파일 처리 중 입출력 오류가 발생했습니다.
    #[error("첨부 파일을 처리하지 못했습니다.")]
    Io(#[from] io::Error),
}

fn attachment_dir(data_dir: &Path, note_id: NoteId) -> PathBuf {
    data_dir.join("attachments").join(note_id.to_string())
}

#[cfg(target_os = "windows")]
fn is_link(file_type: fs::FileType) -> bool {
    use std::os::windows::fs::FileTypeExt as _;

    file_type.is_symlink() || file_type.is_symlink_dir()
}

#[cfg(not(target_os = "windows"))]
fn is_link(file_type: fs::FileType) -> bool {
    file_type.is_symlink()
}

fn reject_symlink_under(data_dir: &Path, target: &Path) -> Result<(), AttachmentError> {
    let relative = target
        .strip_prefix(data_dir)
        .map_err(|_| AttachmentError::InvalidReference)?;
    let mut path = data_dir.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(AttachmentError::InvalidReference);
        };
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) if is_link(meta.file_type()) => return Err(AttachmentError::InvalidReference),
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => break,
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

fn validate_attachment_size(len: usize) -> Result<(), AttachmentError> {
    if len == 0 {
        return Err(AttachmentError::Empty);
    }
    if len > MAX_ATTACHMENT_BYTES {
        return Err(AttachmentError::TooLarge {
            actual: len,
            max: MAX_ATTACHMENT_BYTES,
        });
    }
    Ok(())
}

/// 이미지를 메모별 디렉터리에 원자적으로 저장하고 본문에 넣을 첨부 URI를 반환합니다.
///
/// 선언한 형식과 헤더가 다르면 실제 시그니처에 맞는 확장자를 사용합니다.
///
/// # Errors
///
/// 빈 데이터는 [`AttachmentError::Empty`], [`MAX_ATTACHMENT_BYTES`]를 넘으면
/// [`AttachmentError::TooLarge`], 형식을 판별할 수 없으면 [`AttachmentError::InvalidImageData`]를
/// 반환합니다. 데이터 디렉터리 아래 첨부 경로에 심볼릭 링크가 있으면
/// [`AttachmentError::InvalidReference`], 경로 확인이나 저장에 실패하면 [`AttachmentError::Io`]를 반환합니다.
pub fn save_note_attachment(
    data_dir: &Path,
    note_id: NoteId,
    format: AttachmentFormat,
    bytes: &[u8],
) -> Result<String, AttachmentError> {
    validate_attachment_size(bytes.len())?;
    let format = if format.matches_signature(bytes) {
        format
    } else {
        AttachmentFormat::detect(bytes).ok_or(AttachmentError::InvalidImageData)?
    };

    let dir = attachment_dir(data_dir, note_id);
    reject_symlink_under(data_dir, &dir)?;
    fs::create_dir_all(&dir)?;
    let filename = format!("{}.{}", NoteId::new().as_uuid(), format.extension());
    let target = dir.join(&filename);
    reject_symlink_under(data_dir, &target)?;
    write_attachment(&target, bytes)?;
    Ok(format!("{ATTACHMENT_URI_PREFIX}{filename}"))
}

fn write_attachment(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = File::create_new(&tmp)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// 첨부 URI가 허용된 파일명 하나를 가리키면 해당 메모의 첨부 경로를 반환합니다.
///
/// 파일명은 최대 128바이트이며 확장자 앞에는 ASCII 영숫자와 `-`, `_`만 허용합니다.
/// 파일의 존재 여부나 심볼릭 링크는 확인하지 않습니다.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use sticky_memo_domain::NoteId;
/// use sticky_memo_storage::resolve_note_attachment_path;
///
/// let data = Path::new("data");
/// let id = NoteId::new();
/// let path = resolve_note_attachment_path(data, id, "sticky-attachment://photo.jpg");
/// assert_eq!(path, Some(data.join("attachments").join(id.to_string()).join("photo.jpg")));
/// assert_eq!(resolve_note_attachment_path(data, id, "sticky-attachment://../photo.jpg"), None);
/// ```
pub fn resolve_note_attachment_path(
    data_dir: &Path,
    note_id: NoteId,
    src: &str,
) -> Option<PathBuf> {
    let filename = src.strip_prefix(ATTACHMENT_URI_PREFIX)?;
    if filename.len() > 128 {
        return None;
    }
    let (stem, ext) = filename.split_once('.')?;
    if stem.is_empty()
        || !stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || !matches!(
            ext,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff"
        )
    {
        return None;
    }
    let mut components = Path::new(filename).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return None;
    }
    Some(attachment_dir(data_dir, note_id).join(filename))
}

/// 메모의 첨부 URI가 실제로 존재하는 일반 파일을 가리킬 때만 로컬 경로를 반환합니다.
///
/// [`resolve_note_attachment_path`]로 URI를 검증한 뒤 데이터 디렉터리 아래부터 파일까지
/// 각 경로를 확인합니다. 심볼릭 링크가 있거나 파일 정보를 읽을 수 없으면 `None`을 반환합니다.
pub fn resolve_local_note_attachment_path(
    data_dir: &Path,
    note_id: NoteId,
    src: &str,
) -> Option<PathBuf> {
    let path = resolve_note_attachment_path(data_dir, note_id, src)?;
    reject_symlink_under(data_dir, &path).ok()?;
    fs::symlink_metadata(&path)
        .is_ok_and(|meta| meta.is_file())
        .then_some(path)
}

/// 첨부 파일을 삭제하고 메모별 디렉터리가 비면 함께 정리합니다.
///
/// 파일을 삭제하면 `true`, 이미 없으면 `false`를 반환합니다.
///
/// # Errors
///
/// URI가 유효하지 않거나 데이터 디렉터리 아래 첨부 경로에 심볼릭 링크가 있으면
/// [`AttachmentError::InvalidReference`]를 반환합니다. 파일이 없을 때를 제외하고
/// 경로 확인이나 삭제에 실패하면 [`AttachmentError::Io`]를 반환합니다.
pub fn delete_note_attachment(
    data_dir: &Path,
    note_id: NoteId,
    src: &str,
) -> Result<bool, AttachmentError> {
    let path = resolve_note_attachment_path(data_dir, note_id, src)
        .ok_or(AttachmentError::InvalidReference)?;
    reject_symlink_under(data_dir, &path)?;
    match fs::remove_file(&path) {
        Ok(()) => {
            if let Some(dir) = path.parent() {
                let _ = fs::remove_dir(dir);
            }
            Ok(true)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// 메모의 첨부 디렉터리와 그 안의 모든 파일을 삭제하며 이미 없어도 성공합니다.
///
/// # Errors
///
/// 데이터 디렉터리 아래 첨부 디렉터리 경로에 심볼릭 링크가 있으면 [`AttachmentError::InvalidReference`]를
/// 반환합니다. 경로가 없을 때를 제외하고 경로 확인이나 삭제에 실패하면 [`AttachmentError::Io`]를 반환합니다.
pub fn purge_note_attachments(data_dir: &Path, note_id: NoteId) -> Result<(), AttachmentError> {
    let dir = attachment_dir(data_dir, note_id);
    reject_symlink_under(data_dir, &dir)?;
    match fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\npayload";
    const JPEG: &[u8] = b"\xff\xd8\xffpayload";

    #[test]
    fn signatures_identify_formats_and_extensions() {
        let cases: &[(AttachmentFormat, &[u8], &str)] = &[
            (AttachmentFormat::Png, PNG, "png"),
            (AttachmentFormat::Jpeg, JPEG, "jpg"),
            (AttachmentFormat::Gif, b"GIF87a", "gif"),
            (AttachmentFormat::Gif, b"GIF89a", "gif"),
            (AttachmentFormat::Webp, b"RIFF1234WEBP", "webp"),
            (AttachmentFormat::Bmp, b"BM123456789012", "bmp"),
            (AttachmentFormat::Tiff, b"II*\0", "tiff"),
            (AttachmentFormat::Tiff, b"MM\0*", "tiff"),
        ];
        let id = NoteId::new();
        let dir = Path::new("data").join("attachments").join(id.to_string());
        for &(format, bytes, extension) in cases {
            assert_eq!(format.extension(), extension);
            assert!(format.matches_signature(bytes));
            assert_eq!(AttachmentFormat::detect(bytes), Some(format));
            let src = format!("{ATTACHMENT_URI_PREFIX}sample.{extension}");
            assert_eq!(
                resolve_note_attachment_path(Path::new("data"), id, &src),
                Some(dir.join(format!("sample.{extension}")))
            );
        }
    }

    #[test]
    fn png_and_jpeg_round_trip_in_the_note_directory() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let dir = data.path().join("attachments").join(id.to_string());
        let cases = [
            (AttachmentFormat::Png, PNG, "png"),
            (AttachmentFormat::Jpeg, JPEG, "jpg"),
        ];
        for (format, bytes, extension) in cases {
            let src = save_note_attachment(data.path(), id, format, bytes).unwrap();
            let filename = src.strip_prefix("sticky-attachment://").unwrap();
            let (stem, ext) = filename.split_once('.').unwrap();
            assert_eq!(
                stem.parse::<NoteId>().unwrap().as_uuid().get_version_num(),
                7
            );
            assert_eq!(ext, extension);
            let path = resolve_note_attachment_path(data.path(), id, &src).unwrap();
            assert_eq!(path, dir.join(filename));
            assert_eq!(
                resolve_local_note_attachment_path(data.path(), id, &src).as_ref(),
                Some(&path)
            );
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
        assert_eq!(fs::read_dir(dir).unwrap().count(), cases.len());
    }

    #[test]
    fn signature_overrides_incorrect_clipboard_format() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let src = save_note_attachment(data.path(), id, AttachmentFormat::Png, JPEG).unwrap();
        let path = resolve_note_attachment_path(data.path(), id, &src).unwrap();
        assert_eq!(path.extension().unwrap(), "jpg");
        assert_eq!(fs::read(path).unwrap(), JPEG);
    }

    #[test]
    fn rejects_unrecognized_or_truncated_headers_before_creating_directories() {
        let data = tempfile::TempDir::new().unwrap();
        let invalid: &[&[u8]] = &[
            b"not an image",
            b"\x89PNG\r\n\x1a",
            b"\xff\xd8",
            b"GIF88a",
            b"RIFF1234WEB",
            b"RIFF1234WAVE",
            b"xxxx1234WEBP",
            b"BM12345678901",
            b"II*",
        ];
        for bytes in invalid {
            assert!(
                matches!(
                    save_note_attachment(data.path(), NoteId::new(), AttachmentFormat::Png, bytes),
                    Err(AttachmentError::InvalidImageData)
                ),
                "{bytes:?}"
            );
        }
        assert!(!data.path().join("attachments").exists());
    }

    #[test]
    fn rejects_empty_input_before_signature_detection() {
        let data = tempfile::TempDir::new().unwrap();
        assert!(matches!(
            save_note_attachment(data.path(), NoteId::new(), AttachmentFormat::Png, &[]),
            Err(AttachmentError::Empty)
        ));
        assert!(!data.path().join("attachments").exists());
    }

    #[test]
    fn size_limit_is_inclusive_and_reports_the_first_excess_byte() {
        assert_eq!(MAX_ATTACHMENT_BYTES, 20 * 1024 * 1024);
        assert!(matches!(
            validate_attachment_size(0),
            Err(AttachmentError::Empty)
        ));
        validate_attachment_size(1).unwrap();
        validate_attachment_size(MAX_ATTACHMENT_BYTES).unwrap();
        assert!(matches!(
            validate_attachment_size(MAX_ATTACHMENT_BYTES + 1),
            Err(AttachmentError::TooLarge { actual, max: MAX_ATTACHMENT_BYTES })
                if actual == MAX_ATTACHMENT_BYTES + 1
        ));
    }

    #[test]
    fn rejects_oversized_input_before_creating_directories() {
        let data = tempfile::TempDir::new().unwrap();
        let bytes = vec![0; MAX_ATTACHMENT_BYTES + 1];
        assert!(matches!(
            save_note_attachment(data.path(), NoteId::new(), AttachmentFormat::Png, &bytes),
            Err(AttachmentError::TooLarge { actual, max: MAX_ATTACHMENT_BYTES })
                if actual == bytes.len()
        ));
        assert!(!data.path().join("attachments").try_exists().unwrap());
    }

    #[test]
    fn rejects_external_and_nested_paths_with_or_without_the_prefix() {
        let data = Path::new("data");
        let id = NoteId::new();
        assert_eq!(resolve_note_attachment_path(data, id, "a.png"), None);
        for name in [
            "../a.png",
            "a/b.png",
            r"a\b.png",
            "/etc/passwd",
            "/a.png",
            r"C:\a.png",
            "https://example.com/a.png",
            "../x.png",
            "a.exe",
        ] {
            assert_eq!(resolve_note_attachment_path(data, id, name), None, "{name}");
            let src = format!("{ATTACHMENT_URI_PREFIX}{name}");
            assert_eq!(resolve_note_attachment_path(data, id, &src), None, "{src}");
        }
    }

    #[test]
    fn rejects_invalid_stems_and_extensions() {
        for name in [
            "",
            ".png",
            "a",
            "a.",
            "a..png",
            "a.b.png",
            "a\0.png",
            "a b.png",
            "a\tb.png",
            "a:b.png",
            "한글.png",
            "%2e%2e.png",
            "a.PNG",
            "a.png?x",
        ] {
            let src = format!("{ATTACHMENT_URI_PREFIX}{name}");
            assert_eq!(
                resolve_note_attachment_path(Path::new("data"), NoteId::new(), &src),
                None,
                "{src:?}"
            );
        }
    }

    #[test]
    fn accepts_jpeg_alias_and_up_to_128_filename_bytes() {
        let data = Path::new("data");
        let id = NoteId::new();
        let name = format!("A_9-{}.jpeg", "x".repeat(119));
        let src = format!("{ATTACHMENT_URI_PREFIX}{name}");
        assert_eq!(
            resolve_note_attachment_path(data, id, &src),
            Some(data.join("attachments").join(id.to_string()).join(&name))
        );
        let too_long = format!("{ATTACHMENT_URI_PREFIX}x{name}");
        assert_eq!(resolve_note_attachment_path(data, id, &too_long), None);
    }

    #[test]
    fn invalid_reference_cannot_delete_a_file_outside_the_note_directory() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        fs::create_dir_all(attachment_dir(data.path(), id)).unwrap();
        let protected = data.path().join("attachments/a.png");
        fs::write(&protected, PNG).unwrap();
        assert!(matches!(
            delete_note_attachment(data.path(), id, "sticky-attachment://../a.png"),
            Err(AttachmentError::InvalidReference)
        ));
        assert_eq!(fs::read(protected).unwrap(), PNG);
    }

    #[test]
    fn local_attachment_requires_an_existing_regular_file() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let src = "sticky-attachment://photo.png";
        let path = resolve_note_attachment_path(data.path(), id, src).unwrap();
        assert_eq!(
            resolve_local_note_attachment_path(data.path(), id, src),
            None
        );
        fs::create_dir_all(path).unwrap();
        assert_eq!(
            resolve_local_note_attachment_path(data.path(), id, src),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_attachment_directories_cannot_access_external_files() {
        check_linked_directories(|link, target| symlink(target, link).unwrap());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn junction_attachment_directories_cannot_access_external_files() {
        use std::process::Command;

        struct Junction(PathBuf);

        impl Drop for Junction {
            fn drop(&mut self) {
                let _ = fs::remove_dir(&self.0);
            }
        }

        check_linked_directories(|link, target| {
            // 임시 경로에 공백이나 셸 특수 문자가 있어도 cmd에는 생성한 상대 경로만 전달합니다.
            let parent = target.parent().unwrap();
            // /D로 사용자별 AutoRun 명령이 정션 생성에 개입하지 않도록 합니다.
            // https://learn.microsoft.com/windows-server/administration/windows-commands/cmd
            let output = Command::new("cmd")
                .current_dir(parent)
                .args(["/D", "/C", "mklink", "/J"])
                .arg(link.strip_prefix(parent).unwrap())
                .arg(target.file_name().unwrap())
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            Junction(link.to_path_buf())
        });
    }

    #[cfg(any(unix, target_os = "windows"))]
    fn check_linked_directories<G>(create_link: impl Fn(&Path, &Path) -> G) {
        for link_root in [true, false] {
            let data = tempfile::TempDir::new().unwrap();
            let outside = tempfile::TempDir::new().unwrap();
            let id = NoteId::new();
            let root = data.path().join("attachments");
            let (link, external_dir) = if link_root {
                (root, outside.path().join(id.to_string()))
            } else {
                fs::create_dir(&root).unwrap();
                (root.join(id.to_string()), outside.path().to_path_buf())
            };
            let _guard = create_link(&link, outside.path());
            assert_eq!(
                fs::canonicalize(&link).unwrap(),
                fs::canonicalize(outside.path()).unwrap()
            );
            assert!(matches!(
                save_note_attachment(data.path(), id, AttachmentFormat::Png, PNG),
                Err(AttachmentError::InvalidReference)
            ));
            assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);

            fs::create_dir_all(&external_dir).unwrap();
            let original = external_dir.join("photo.png");
            fs::write(&original, PNG).unwrap();
            let src = "sticky-attachment://photo.png";
            assert_eq!(
                resolve_local_note_attachment_path(data.path(), id, src),
                None
            );
            assert!(matches!(
                delete_note_attachment(data.path(), id, src),
                Err(AttachmentError::InvalidReference)
            ));
            assert_eq!(fs::read(&original).unwrap(), PNG);
            assert!(matches!(
                purge_note_attachments(data.path(), id),
                Err(AttachmentError::InvalidReference)
            ));
            assert!(external_dir.is_dir());
            assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
            assert_eq!(fs::read_dir(external_dir).unwrap().count(), 1);
            assert_eq!(fs::read(original).unwrap(), PNG);
        }
    }

    #[cfg(unix)]
    #[test]
    fn linked_attachment_file_cannot_be_displayed_or_deleted() {
        let data = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let src = "sticky-attachment://photo.png";
        let original = outside.path().join("original.png");
        fs::write(&original, PNG).unwrap();
        fs::create_dir_all(attachment_dir(data.path(), id)).unwrap();
        let link = resolve_note_attachment_path(data.path(), id, src).unwrap();
        symlink(&original, &link).unwrap();
        assert_eq!(
            resolve_local_note_attachment_path(data.path(), id, src),
            None
        );
        assert!(matches!(
            delete_note_attachment(data.path(), id, src),
            Err(AttachmentError::InvalidReference)
        ));
        assert!(link.is_symlink());
        assert_eq!(fs::read(original).unwrap(), PNG);
    }

    #[cfg(unix)]
    #[test]
    fn metadata_errors_other_than_not_found_stop_path_validation() {
        let data = tempfile::TempDir::new().unwrap();
        fs::write(data.path().join("attachments"), PNG).unwrap();
        let dir = attachment_dir(data.path(), NoteId::new());
        assert!(matches!(
            reject_symlink_under(data.path(), &dir),
            Err(AttachmentError::Io(err)) if err.kind() == io::ErrorKind::NotADirectory
        ));
    }

    #[test]
    fn deleting_the_last_attachment_removes_only_the_empty_note_directory() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let first = save_note_attachment(data.path(), id, AttachmentFormat::Png, PNG).unwrap();
        let second = save_note_attachment(data.path(), id, AttachmentFormat::Png, PNG).unwrap();
        assert_ne!(first, second);
        assert!(delete_note_attachment(data.path(), id, &first).unwrap());
        assert!(!delete_note_attachment(data.path(), id, &first).unwrap());
        let remaining = resolve_note_attachment_path(data.path(), id, &second).unwrap();
        assert_eq!(fs::read(remaining).unwrap(), PNG);
        assert!(delete_note_attachment(data.path(), id, &second).unwrap());
        assert!(!attachment_dir(data.path(), id).exists());
        assert!(!delete_note_attachment(data.path(), id, &second).unwrap());
        assert!(data.path().join("attachments").is_dir());
    }

    #[test]
    fn purge_is_idempotent_and_isolated_to_one_note() {
        let data = tempfile::TempDir::new().unwrap();
        let id = NoteId::new();
        let other = NoteId::new();
        save_note_attachment(data.path(), id, AttachmentFormat::Png, PNG).unwrap();
        save_note_attachment(data.path(), id, AttachmentFormat::Jpeg, JPEG).unwrap();
        let src = save_note_attachment(data.path(), other, AttachmentFormat::Png, PNG).unwrap();
        purge_note_attachments(data.path(), id).unwrap();
        assert!(!attachment_dir(data.path(), id).exists());
        purge_note_attachments(data.path(), id).unwrap();
        let path = resolve_note_attachment_path(data.path(), other, &src).unwrap();
        assert_eq!(fs::read(path).unwrap(), PNG);
    }

    #[test]
    fn failed_rename_cleans_up_the_temporary_file() {
        let data = tempfile::TempDir::new().unwrap();
        let target = data.path().join("image.png");
        fs::create_dir(&target).unwrap();
        assert!(write_attachment(&target, PNG).is_err());
        assert!(target.is_dir());
        assert_eq!(fs::read_dir(data.path()).unwrap().count(), 1);
    }

    #[test]
    fn temporary_file_collision_preserves_the_existing_file() {
        let data = tempfile::TempDir::new().unwrap();
        let tmp = data.path().join("image.tmp");
        fs::write(&tmp, JPEG).unwrap();
        let target = data.path().join("image.png");
        assert_eq!(
            write_attachment(&target, PNG).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(tmp).unwrap(), JPEG);
        assert!(!target.exists());
    }
}
