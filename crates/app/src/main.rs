//! Sticky Memo의 저장소와 플랫폼 연동을 초기화하고 GPUI 앱을 실행합니다.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_state;
mod assets;
mod hub_view;
mod sticky_view;
mod theme;

use std::{env, time::Duration};

use anyhow::{Context as _, Result};
use gpui_kit::{AppContext as _, KeyBinding, QuitMode};
use time::UtcOffset;
use tracing_subscriber::EnvFilter;

use sticky_memo_platform::{
    DesktopBridge, HotkeyConfig, OsAutoStart, PlatformError, SingleInstanceGuard,
};
use sticky_memo_storage::{SqliteNoteRepository, resolve_data_paths};

use crate::app_state::AppStore;

gpui_kit::actions!(
    sticky_memo,
    [NewStickyNote, TogglePreview, ToggleAlwaysOnTop, FocusSearch]
);

fn shortcuts() -> [(&'static str, Box<dyn gpui_kit::Action>); 4] {
    [
        ("secondary-n", Box::new(NewStickyNote)),
        ("secondary-e", Box::new(TogglePreview)),
        ("secondary-p", Box::new(ToggleAlwaysOnTop)),
        ("secondary-f", Box::new(FocusSearch)),
    ]
}

fn main() -> Result<()> {
    let local_offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    run(local_offset).inspect_err(|error| tracing::error!("{error:#}"))
}

fn run(local_offset: UtcOffset) -> Result<()> {
    let portable = env::args_os().skip(1).any(|arg| arg == "--portable");
    let paths = resolve_data_paths(portable).context("저장 경로 확인 실패")?;
    let guard = match SingleInstanceGuard::acquire("com.sticky-memo.app") {
        Ok(guard) => guard,
        Err(PlatformError::AlreadyRunning) => {
            tracing::info!("Sticky Memo가 이미 실행 중입니다");
            return Ok(());
        }
        Err(error) => return Err(error).context("단일 인스턴스 잠금 획득 실패"),
    };
    let repo = SqliteNoteRepository::open(&paths.db_path).context("메모 DB 열기 실패")?;
    let exe = env::current_exe().context("현재 실행 파일 경로 확인 실패")?;
    let auto_start = if portable && !exe.with_file_name(".portable").is_file() {
        OsAutoStart::with_args("Sticky Memo", vec!["--portable".into()])
    } else {
        OsAutoStart::new("Sticky Memo", exe)
    };
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // secondary는 호스트 OS 정보가 필요한 별칭이므로 KeyBinding::load로 해석합니다.
            let bindings = shortcuts()
                .into_iter()
                .filter_map(|(key, action)| {
                    KeyBinding::load(key, action, None, false, None, cx)
                        .inspect_err(|error| tracing::error!(key, ?error, "단축키 등록 실패"))
                        .ok()
                })
                .collect::<Vec<_>>();
            cx.bind_keys(bindings);
            let bridge = DesktopBridge::try_start(HotkeyConfig::default());
            // 마지막 창을 닫은 뒤에도 트레이에서 목록을 다시 열 수 있도록 앱을 유지합니다.
            if bridge.is_tray_active() {
                cx.set_quit_mode(QuitMode::Explicit);
            }
            let store = cx.new(|_| {
                AppStore::new(
                    repo,
                    paths.mode,
                    paths.db_path,
                    auto_start,
                    bridge,
                    local_offset,
                )
            });
            let windows = store.clone();
            cx.on_window_closed(move |cx, id| {
                // 허브 토글 중에는 저장소를 이미 갱신하고 있으므로 창 정리를 다음 차례로 미룹니다.
                let windows = windows.clone();
                cx.defer(move |cx| windows.update(cx, |store, cx| store.forget_window(id, cx)));
            })
            .detach();
            let quitting = store.clone();
            cx.on_app_quit(move |cx| {
                // GPUI가 창을 해제하기 전에 동기 저장합니다. 이 단계에서는 종료를 취소할 수 없습니다.
                quitting.update(cx, |store, cx| {
                    store.flush_all(cx);
                });
                std::future::ready(())
            })
            .detach();
            store.update(cx, |store, cx| {
                store.seed_welcome_note_if_empty(cx);
                store.open_or_focus_hub(cx);
                store.open_all_restored_notes(cx);
            });
            cx.spawn(async move |cx| {
                let _guard = guard;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                    store.update(cx, AppStore::poll_platform_events);
                }
            })
            .detach();
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Keystroke, OperatingSystem};

    #[test]
    fn shortcuts_use_command_on_mac_and_control_on_windows() {
        for (key, _) in super::shortcuts() {
            let mac = Keystroke::parse_with_os(key, OperatingSystem::Mac).unwrap();
            let windows = Keystroke::parse_with_os(key, OperatingSystem::Windows).unwrap();
            assert!(mac.modifiers.platform && !mac.modifiers.control);
            assert!(windows.modifiers.control && !windows.modifiers.platform);
            assert_eq!(mac.key, windows.key);
        }
    }
}
