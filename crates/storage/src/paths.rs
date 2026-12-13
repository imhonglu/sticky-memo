use std::{
    env,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;

use crate::StorageError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageMode {
    Standard,
    Portable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDataPaths {
    pub mode: StorageMode,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
}

pub fn resolve_data_paths(portable_flag: bool) -> Result<AppDataPaths, StorageError> {
    let exe = env::current_exe().ok();
    let env_dir = env::var_os("STICKY_MEMO_DATA_DIR").map(PathBuf::from);
    let project = ProjectDirs::from("com", "sticky-memo", "sticky-memo");
    resolve_data_paths_with(
        portable_flag,
        exe.as_deref().and_then(Path::parent),
        env_dir.as_deref(),
        project.as_ref().map(ProjectDirs::data_local_dir),
    )
}

pub fn resolve_data_paths_with(
    portable_flag: bool,
    exe_dir: Option<&Path>,
    env_dir: Option<&Path>,
    standard_dir: Option<&Path>,
) -> Result<AppDataPaths, StorageError> {
    let exe_dir = exe_dir.filter(|p| !p.as_os_str().is_empty());
    let (mode, data_dir) =
        if portable_flag || exe_dir.is_some_and(|dir| dir.join(".portable").is_file()) {
            (
                StorageMode::Portable,
                exe_dir
                    .ok_or(StorageError::DataDirUnavailable)?
                    .join("data"),
            )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_overrides_environment_and_standard() {
        let exe = crate::temp_dir();
        let resolve = |flag, env| {
            resolve_data_paths_with(flag, Some(&exe), env, Some(Path::new("standard"))).unwrap()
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
        std::fs::remove_dir_all(exe).unwrap();
    }

    #[test]
    fn missing_required_directory_is_an_error() {
        for (flag, env) in [(false, None), (true, Some(Path::new("custom")))] {
            assert!(matches!(
                resolve_data_paths_with(flag, None, env, None),
                Err(StorageError::DataDirUnavailable)
            ));
        }
    }
}
