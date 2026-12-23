use crate::summary::Summaries;
use crate::{err, notifications};
use daily_news_core::deck;
use daily_news_core::settings::Settings;
use daily_news_core::store::{Store, Story};
use daily_news_core::{sync, taste};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

const FEED_WINDOW: i64 = 86400;
const FEED_LIMIT: usize = 80;

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Default)]
pub struct Status {
    pub syncing: bool,
    pub last_sync: Option<i64>,
    /// Chỉ có khi không lấy được từ nguồn nào.
    pub error: Option<String>,
    /// Id nguồn → lỗi lần lấy gần nhất.
    pub source_errors: HashMap<String, String>,
}

pub struct AppState {
    pub store: Mutex<Store>,
    pub status: Mutex<Status>,
    /// Đánh thức bộ đồng bộ ngay lập tức.
    pub wake: Notify,
    pub summaries: Summaries,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    stories: Vec<Story>,
    total: usize,
    now: i64,
    last_sync: Option<i64>,
    syncing: bool,
    error: Option<String>,
    /// Số thẻ chưa xem trong Daily Deck hôm nay.
    deck_left: Option<usize>,
    notifications_denied: bool,
}

impl AppState {
    pub fn open(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = app.path().app_data_dir()?;
        std::fs::create_dir_all(&dir)?;
        let store = Store::open(&dir.join("news.db"))?;
        let last_sync = store.meta_i64("last_success")?;
        Ok(Self {
            store: Mutex::new(store),
            status: Mutex::new(Status { last_sync, ..Default::default() }),
            wake: Notify::new(),
            summaries: Summaries::default(),
        })
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        sync::lock(&self.store)
    }

    pub fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn paused(&self) -> bool {
        self.store().meta("paused").ok().flatten().as_deref() == Some("1")
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.store().set_meta("paused", if paused { "1" } else { "0" }).map_err(err)
    }
}

pub fn feed(app: &AppHandle) -> Result<Feed, String> {
    let state = app.state::<AppState>();
    let now = now();
    let (mut stories, deck_left) = {
        let store = state.store();
        let settings = Settings::load(&store).map_err(err)?;
        let left = deck::remaining(&store, chrono::Local::now().naive_local()).map_err(err)?;
        (taste::ranked(&store, &settings, now - FEED_WINDOW, now).map_err(err)?, left)
    };
    let total = stories.len();
    stories.truncate(FEED_LIMIT);
    let status = state.status();
    Ok(Feed {
        stories,
        total,
        now,
        last_sync: status.last_sync,
        syncing: status.syncing,
        error: status.error.clone(),
        deck_left,
        notifications_denied: notifications::denied(),
    })
}

/// Báo cho giao diện tải lại dữ liệu.
pub fn changed(app: &AppHandle) {
    let _ = app.emit("feed-changed", ());
}
