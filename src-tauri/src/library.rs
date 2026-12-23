//! Lệnh cho cửa sổ chính.

use crate::state::{changed, now, AppState};
use crate::{err, main_window, CmdResult};
use daily_news_core::deck::{self, Deck};
use daily_news_core::settings::Settings;
use daily_news_core::store::Story;
use daily_news_core::{sources, sync};
use daily_news_core::taste::{Lesson, Taste};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

fn local() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

fn today() -> String {
    deck::day_of(local()).to_string()
}

#[derive(Serialize)]
pub struct DeckView {
    #[serde(flatten)]
    deck: Deck,
    now: i64,
}

#[derive(Serialize)]
pub struct Results {
    stories: Vec<Story>,
    now: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    settings: Settings,
    paused: bool,
    autostart: bool,
    /// Điểm của các tin 24 giờ qua, để giao diện ước lượng ngưỡng.
    points: Vec<i64>,
    lessons: Vec<Lesson>,
    /// Tên nguồn → số tin trong 24 giờ qua.
    counts: HashMap<String, usize>,
    source_errors: HashMap<String, String>,
}

#[tauri::command]
pub fn get_deck(state: State<AppState>) -> CmdResult<DeckView> {
    let mut store = state.store();
    let settings = Settings::load(&store).map_err(err)?;
    let now = now();
    let deck = deck::today(&mut store, &settings, now, local()).map_err(err)?;
    state.summaries.wake.notify_one();
    Ok(DeckView { deck, now })
}

#[tauri::command]
pub fn decide_card(app: AppHandle, key: String, save: bool) -> CmdResult<()> {
    app.state::<AppState>().store().decide(&today(), &key, save, now()).map_err(err)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn undo_card(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().store().undo(&today()).map_err(err)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn set_saved(app: AppHandle, key: String, saved: bool) -> CmdResult<()> {
    app.state::<AppState>().store().set_saved(&key, saved, now()).map_err(err)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn get_saved(state: State<AppState>) -> CmdResult<Results> {
    let now = now();
    Ok(Results { stories: state.store().saved(now).map_err(err)?, now })
}

#[tauri::command]
pub fn search(state: State<AppState>, query: String) -> CmdResult<Results> {
    let now = now();
    Ok(Results { stories: state.store().search(&query, now).map_err(err)?, now })
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> CmdResult<SettingsView> {
    let state = app.state::<AppState>();
    let paused = state.paused();
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let store = state.store();
    let settings = Settings::load(&store).map_err(err)?;
    let at = now();
    let stories = store.ranked(&settings.filter(), at - 86400, at).map_err(err)?;
    let points = stories.iter().map(|s| s.strength).collect();
    let mut counts = HashMap::new();
    for name in stories.into_iter().flat_map(|s| s.origins) {
        *counts.entry(name).or_default() += 1;
    }
    let lessons = Taste::load(&store, &settings, at).map_err(err)?.lessons();
    drop(store);
    let source_errors = state.status().source_errors.clone();
    Ok(SettingsView { settings, paused, autostart, points, lessons, counts, source_errors })
}

#[tauri::command]
pub fn set_settings(app: AppHandle, settings: Settings) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let wake = {
        let store = state.store();
        let old = Settings::load(&store).map_err(err)?;
        let new = settings.save(&store).map_err(err)?;
        let added = new.include.iter().any(|w| !old.include.contains(w));
        if added {
            sync::refetch(&store, &new.source_ids()).map_err(err)?;
        }
        // Bài bị lọc trước đây chưa từng được lưu, nên phải lấy lại.
        let relaxed: Vec<String> = new
            .feeds
            .iter()
            .filter(|f| !f.ai_only && old.feeds.iter().any(|o| o.url == f.url && o.ai_only))
            .map(|f| f.source_id())
            .collect();
        sync::refetch(&store, &relaxed).map_err(err)?;
        added || !relaxed.is_empty() || new.source_ids().difference(&old.source_ids()).next().is_some()
    };
    if wake {
        state.wake.notify_one();
    }
    state.summaries.wake.notify_one();
    changed(&app);
    Ok(())
}

/// Kiểm tra địa chỉ người dùng nhập rồi thêm vào danh sách nguồn. Trả về tên nguồn.
#[tauri::command]
pub async fn add_feed(app: AppHandle, url: String) -> CmdResult<String> {
    let client = sources::client().map_err(err)?;
    let feed = sources::rss::probe(&client, &url).await.map_err(|e| sync::describe(&e))?;
    let state = app.state::<AppState>();
    {
        let store = state.store();
        let mut settings = Settings::load(&store).map_err(err)?;
        if settings.feeds.iter().any(|f| f.url == feed.url) {
            return Err("Nguồn này đã có trong danh sách".into());
        }
        settings.feeds.push(feed.clone());
        let saved = settings.save(&store).map_err(err)?;
        if !saved.feeds.contains(&feed) {
            return Err("Danh sách nguồn đã đầy".into());
        }
    }
    state.wake.notify_one();
    changed(&app);
    Ok(feed.name)
}

#[tauri::command]
pub fn open_main(app: AppHandle, tab: String) -> CmdResult<()> {
    main_window::open(&app, &tab)
}
