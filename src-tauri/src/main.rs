#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod library;
mod main_window;
mod notifications;
mod popover;
mod state;
mod summary;
mod tray;
mod worker;

use state::{now, AppState, Feed};
use tauri::{AppHandle, Manager, RunEvent, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

pub type CmdResult<T> = Result<T, String>;

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
fn get_feed(app: AppHandle) -> CmdResult<Feed> {
    state::feed(&app)
}

#[tauri::command]
fn sync_now(state: State<AppState>) {
    state.wake.notify_one();
}

#[tauri::command]
fn open_story(app: AppHandle, key: String, discussion: bool) -> CmdResult<()> {
    open_by_key(&app, &key, discussion)?;
    popover::hide(&app);
    Ok(())
}

#[tauri::command]
fn set_paused(app: AppHandle, paused: bool) -> CmdResult<()> {
    app.state::<AppState>().set_paused(paused)?;
    tray::refresh(&app);
    state::changed(&app);
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> CmdResult<()> {
    let auto = app.autolaunch();
    if enabled { auto.enable() } else { auto.disable() }.map_err(err)?;
    tray::refresh(&app);
    state::changed(&app);
    Ok(())
}

#[tauri::command]
fn open_notification_settings(app: AppHandle) -> CmdResult<()> {
    app.opener()
        .open_url("x-apple.systempreferences:com.apple.Notifications-Settings.extension", None::<&str>)
        .map_err(err)
}

#[tauri::command]
fn hide_popover(app: AppHandle) {
    popover::hide(&app);
}

/// Mở bài và đánh dấu đã đọc. Link lấy từ cơ sở dữ liệu, không nhận trực tiếp từ giao diện.
pub fn open_by_key(app: &AppHandle, key: &str, discussion: bool) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let (url, thread) = state.store().links(key).map_err(err)?.ok_or("Không tìm thấy tin này")?;
    let target = if discussion { thread } else { url.or(thread) }.ok_or("Tin này không có link")?;
    if !daily_news_core::urls::is_web_url(&target) {
        return Err("Link không hợp lệ".into());
    }
    app.opener().open_url(target, None::<&str>).map_err(err)?;
    state.store().mark_read(key, now()).map_err(err)?;
    state::changed(app);
    Ok(())
}

/// `daily-news --open deck` mở thẳng một mục của app đang chạy.
fn open_arg(args: &[String]) -> Option<&str> {
    let i = args.iter().position(|a| a == "--open")?;
    args.get(i + 1).map(String::as_str)
}

/// Có khi macOS tự mở app lúc đăng nhập: chỉ chạy nền, không bật cửa sổ.
const BACKGROUND: &str = "--background";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let background = args.iter().any(|a| a == BACKGROUND);
    tauri::Builder::default()
        .activate_ignoring_other_apps(!background)
        .plugin(tauri_plugin_single_instance::init(|app, args, _| match open_arg(&args) {
            Some(tab) => {
                let _ = main_window::open(app, tab);
            }
            None => main_window::open_home(app),
        }))
        .plugin(tauri_plugin_autostart::Builder::new().args([BACKGROUND]).build())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            app.manage(AppState::open(&handle)?);
            tray::create(&handle)?;
            popover::init(&handle);
            notifications::init(&handle);
            summary::spawn(handle.clone());
            worker::spawn(handle.clone());
            match open_arg(&args) {
                Some(tab) => main_window::open(&handle, tab)?,
                None if background => {
                    #[cfg(target_os = "macos")]
                    main_window::open_on_first_activation(&handle);
                }
                None => main_window::open_home(&handle),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_feed,
            sync_now,
            open_story,
            set_paused,
            set_autostart,
            open_notification_settings,
            hide_popover,
            library::get_deck,
            library::decide_card,
            library::undo_card,
            library::set_saved,
            library::get_saved,
            library::search,
            library::get_settings,
            library::set_settings,
            summary::get_summary_status,
            summary::summarize_story,
            library::add_feed,
            library::open_main
        ])
        .build(tauri::generate_context!())
        .expect("không khởi động được Daily News")
        .run(|app, event| {
            // Mở lại app từ Finder khi nó đang chạy nền.
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { .. } = event {
                main_window::open_home(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
