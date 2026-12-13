#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_state;
mod hub_view;
mod sticky_view;
mod theme;

use std::{env, time::Duration};

use anyhow::{Context as _, Result};
use gpui_kit::{AppContext as _, QuitMode};
use sticky_memo_platform::{
    DesktopBridge, HotkeyConfig, OsAutoStart, PlatformError, SingleInstanceGuard,
};
use sticky_memo_storage::{SqliteNoteRepository, resolve_data_paths};
use tracing_subscriber::EnvFilter;

use app_state::AppStore;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    run().inspect_err(|error| tracing::error!("{error:#}"))
}

fn run() -> Result<()> {
    let portable = env::args_os().skip(1).any(|arg| arg == "--portable");
    let paths = resolve_data_paths(portable).context("저장 경로 확인 실패")?;
    let guard = match SingleInstanceGuard::acquire("com.sticky-memo.app") {
        Ok(guard) => guard,
        Err(PlatformError::AlreadyRunning) => {
            tracing::info!("Sticky Memo가 이미 실행 중입니다");
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    let repo = SqliteNoteRepository::open(&paths.db_path).context("메모 DB 열기 실패")?;
    let auto_start = OsAutoStart::new("Sticky Memo", env::current_exe()?);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bridge = DesktopBridge::try_start(HotkeyConfig::default());
            // 마지막 창을 닫은 뒤에도 트레이에서 목록을 다시 열 수 있다.
            if bridge.is_tray_active() {
                cx.set_quit_mode(QuitMode::Explicit);
            }
            let store =
                cx.new(|_| AppStore::new(repo, paths.mode, paths.db_path, auto_start, bridge));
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
