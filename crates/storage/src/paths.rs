use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;

use crate::StorageError;

/// 앱 데이터의 저장 위치를 결정하는 방식을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum StorageMode {
    #[default]
    Standard,
    Portable,
}

/// 저장 모드와 데이터 디렉터리, 데이터베이스 파일 경로를 제공합니다.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AppDataPaths {
    pub mode: StorageMode,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
}

/// 포터블 설정, 환경 변수, 운영체제 기본 경로 순으로 저장 위치를 결정합니다.
///
/// # Errors
///
/// 실행 파일이나 마커 조회에 실패하거나 데이터 디렉터리를 결정할 수 없으면 [`StorageError`]를 반환합니다.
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
    use super::*;

    #[test]
    fn portable_overrides_environment_and_standard() {
        let dir = crate::test_temp_dir::TestTempDir::new();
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
        std::fs::write(exe.join(".portable"), "").unwrap();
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
