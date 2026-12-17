//! 앱의 저장 모드에 따라 데이터 디렉터리와 데이터베이스 경로를 결정합니다.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;

use crate::StorageError;

/// 앱 데이터의 저장 위치를 결정하는 방식을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum StorageMode {
    /// `STICKY_MEMO_DATA_DIR`이 지정한 경로나 운영체제의 기본 앱 데이터 디렉터리를 사용합니다.
    #[default]
    Standard,
    /// 실행 파일이 있는 디렉터리 아래의 `data` 디렉터리를 사용합니다.
    Portable,
}

/// [`resolve_data_paths`]로 결정한 저장 모드와 데이터 경로를 제공합니다.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AppDataPaths {
    /// 실행 파일 옆의 `data` 디렉터리를 사용할지 환경 변수나 운영체제 기본 경로를 따를지 나타냅니다.
    pub mode: StorageMode,
    /// [`resolve_data_paths`]는 저장 모드에 따라 이 경로만 계산하고 디렉터리는 생성하지 않습니다.
    pub data_dir: PathBuf,
    /// [`Self::data_dir`] 아래의 `sticky-memo.sqlite` 경로를 나타냅니다.
    /// [`SqliteNoteRepository::open`](crate::SqliteNoteRepository::open)에 이 경로를 전달하면
    /// 누락된 상위 디렉터리를 만들고 데이터베이스 파일이 없으면 새로 생성합니다.
    pub db_path: PathBuf,
}

/// 파일이나 디렉터리를 생성하지 않고 저장 위치를 결정합니다.
///
/// `portable_flag`가 `true`이거나 실행 파일 옆에 `.portable` 파일이 있으면 [`StorageMode::Portable`]을 선택합니다.
/// 그 외에는 [`StorageMode::Standard`]를 선택하고, `STICKY_MEMO_DATA_DIR`이 없거나 비어 있으면
/// 운영체제의 기본 앱 데이터 디렉터리를 사용합니다.
///
/// # Examples
///
/// ```rust
/// use sticky_memo_storage::{StorageError, StorageMode, resolve_data_paths};
///
/// let paths = resolve_data_paths(true)?;
/// assert_eq!(paths.mode, StorageMode::Portable);
/// assert!(paths.db_path.ends_with("sticky-memo.sqlite"));
/// # Ok::<(), StorageError>(())
/// ```
///
/// # Errors
///
/// 실행 파일 경로나 `.portable` 파일 정보 조회에 실패하면 [`StorageError::Io`]를 반환합니다.
/// 실행 파일의 상위 디렉터리나 사용할 데이터 디렉터리를 결정할 수 없으면
/// [`StorageError::DataDirUnavailable`]을 반환합니다.
pub fn resolve_data_paths(portable_flag: bool) -> Result<AppDataPaths, StorageError> {
    let env_dir = env::var_os("STICKY_MEMO_DATA_DIR").map(PathBuf::from);
    let project = ProjectDirs::from("com", "sticky-memo", "sticky-memo");
    resolve_data_paths_with(
        portable_flag,
        env::current_exe(),
        env_dir.as_deref(),
        project.as_ref().map(ProjectDirs::data_local_dir),
    )
}

fn resolve_data_paths_with(
    portable_flag: bool,
    exe: io::Result<PathBuf>,
    env_dir: Option<&Path>,
    standard_dir: Option<&Path>,
) -> Result<AppDataPaths, StorageError> {
    let exe = exe?;
    let exe_dir = exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or(StorageError::DataDirUnavailable)?;
    let (mode, data_dir) = if portable_flag || has_portable_marker(exe_dir)? {
        (StorageMode::Portable, exe_dir.join("data"))
    } else {
        let dir = [env_dir, standard_dir]
            .into_iter()
            .flatten()
            .find(|p| !p.as_os_str().is_empty())
            .ok_or(StorageError::DataDirUnavailable)?;
        (StorageMode::Standard, dir.to_owned())
    };
    Ok(AppDataPaths {
        mode,
        db_path: data_dir.join("sticky-memo.sqlite"),
        data_dir,
    })
}

fn has_portable_marker(dir: &Path) -> io::Result<bool> {
    match fs::metadata(dir.join(".portable")) {
        Ok(meta) => Ok(meta.is_file()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn portable_overrides_environment_and_standard() {
        let dir = TempDir::new().unwrap();
        let exe = dir.path();
        let resolve = |flag, env| {
            resolve_data_paths_with(flag, Ok(exe.join("app")), env, Some(Path::new("standard")))
                .unwrap()
        };
        let custom = Some(Path::new("custom"));
        assert_eq!(
            resolve(false, Some(Path::new(""))).data_dir,
            Path::new("standard")
        );
        let standard = resolve(false, custom);
        assert_eq!(standard.mode, StorageMode::Standard);
        assert_eq!(standard.db_path, Path::new("custom/sticky-memo.sqlite"));
        let portable = resolve(true, custom);
        assert_eq!(portable.mode, StorageMode::Portable);
        assert_eq!(portable.db_path, exe.join("data/sticky-memo.sqlite"));
        fs::write(exe.join(".portable"), "").unwrap();
        assert_eq!(resolve(false, custom), portable);
    }

    #[test]
    fn lookup_errors_never_select_another_database() {
        let custom = Some(Path::new("custom"));
        for flag in [false, true] {
            let err = io::Error::from(io::ErrorKind::PermissionDenied);
            assert!(matches!(
                resolve_data_paths_with(flag, Err(err), custom, None),
                Err(StorageError::Io(e)) if e.kind() == io::ErrorKind::PermissionDenied
            ));
        }
        let file = Path::new("invalid\0dir");
        assert!(matches!(
            resolve_data_paths_with(false, Ok(file.join("app")), custom, None),
            Err(StorageError::Io(_))
        ));
    }

    #[test]
    fn missing_required_directory_is_an_error() {
        for (flag, env) in [(false, None), (true, Some(Path::new("custom")))] {
            assert!(matches!(
                resolve_data_paths_with(flag, Ok(PathBuf::from("app")), env, None),
                Err(StorageError::DataDirUnavailable)
            ));
        }
    }
}
