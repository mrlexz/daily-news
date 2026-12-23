//! Tóm tắt tiếng Việt bằng model của Apple trên máy, chạy qua chương trình phụ `summarize`.

use crate::state::{changed, now, AppState};
use crate::{err, CmdResult};
use daily_news_core::settings::Settings;
use daily_news_core::{article, deck, sync, Error};
use serde::Serialize;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

const TIMEOUT: Duration = Duration::from_secs(120);
/// Chặn trên cho phần tự chạy nền, để không hao pin.
const PER_DAY: usize = 30;

#[derive(Default)]
pub struct Summaries {
    /// "ready", "off", "downloading", "low_power" hoặc "unsupported"; rỗng khi chưa kiểm tra.
    status: Mutex<String>,
    /// Model chỉ xử lý từng bài một.
    turn: tokio::sync::Mutex<()>,
    pub wake: Notify,
}

impl Summaries {
    pub fn status(&self) -> String {
        self.status.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
    fn set_status(&self, s: &str) {
        *self.status.lock().unwrap_or_else(|p| p.into_inner()) = s.into();
    }
}

enum Failure {
    /// Lỗi của riêng bài này, đáng ghi nhớ.
    Article(String),
    /// Lỗi chung (mất mạng, model chưa sẵn sàng): thử lại sau.
    Everything(String),
}

async fn helper(args: &[&str], input: &str) -> Result<HashMap<String, String>, String> {
    let exe = std::env::current_exe().map_err(err)?.with_file_name("summarize");
    let work = async {
        let mut child = tokio::process::Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            // Chương trình phụ có thể trả lời mà không cần đọc hết bài.
            let _ = stdin.write_all(input.as_bytes()).await;
        }
        child.wait_with_output().await
    };
    let out = tokio::time::timeout(TIMEOUT, work).await.map_err(|_| "Tóm tắt quá lâu".to_string())?.map_err(err)?;
    serde_json::from_slice(&out.stdout).map_err(|_| "Không chạy được phần tóm tắt".to_string())
}

async fn check(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    // macOS cũ hơn 26 không mở được chương trình phụ.
    let status = helper(&["check"], "").await.ok().and_then(|mut r| r.remove("status")).unwrap_or("unsupported".into());
    if state.summaries.status() != status {
        state.summaries.set_status(&status);
        changed(app);
    }
    status == "ready"
}

async fn summarize(app: &AppHandle, key: &str, background: bool) -> Result<String, Failure> {
    let state = app.state::<AppState>();
    let _turn = state.summaries.turn.lock().await;
    let everything = |e: Error| Failure::Everything(e.to_string());
    let story = state.store().story(key, now()).map_err(everything)?;
    let story = story.ok_or_else(|| Failure::Everything("Không tìm thấy tin này".into()))?;
    if let Some(text) = story.summary {
        return Ok(text);
    }

    let result = produce(&story, background).await;
    match &result {
        Ok(text) => state.store().set_summary(key, Ok(text), now()).map_err(everything)?,
        Err(Failure::Article(why)) => state.store().set_summary(key, Err(why), now()).map_err(everything)?,
        Err(Failure::Everything(why)) => {
            if why == "low_power" {
                state.summaries.set_status("low_power");
            }
            return result;
        }
    }
    changed(app);
    result
}

async fn produce(story: &daily_news_core::store::Story, background: bool) -> Result<String, Failure> {
    let client = article::client().map_err(|e| Failure::Everything(e.to_string()))?;
    let text = article::fetch(&client, story).await.map_err(|e| match &e {
        Error::Http(h) if h.is_connect() || h.is_timeout() => Failure::Everything(sync::describe(&e)),
        _ => Failure::Article(sync::describe(&e)),
    })?;
    let args: &[&str] = if background { &["run", "background"] } else { &["run"] };
    let mut reply = helper(args, &text).await.map_err(Failure::Everything)?;
    if let Some(text) = reply.remove("text") {
        return Ok(text);
    }
    Err(match reply.remove("error").as_deref() {
        Some("low_power") => Failure::Everything("low_power".into()),
        Some("unavailable") => Failure::Everything("Model của Apple chưa sẵn sàng".into()),
        Some("language") => Failure::Article("Model chưa hỗ trợ ngôn ngữ của bài".into()),
        Some("refused") => Failure::Article("Model của Apple từ chối tóm tắt bài này".into()),
        _ => Failure::Article("Model không tóm tắt được bài này".into()),
    })
}

/// Tóm tắt sẵn các thẻ của Daily Deck.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        check(&app).await;
        loop {
            state.summaries.wake.notified().await;
            let keys = pending(&state).unwrap_or_else(|e| {
                eprintln!("tóm tắt lỗi: {e}");
                vec![]
            });
            if keys.is_empty() || !check(&app).await {
                continue;
            }
            let mut offline = 0;
            for key in keys {
                // Người dùng có thể vừa tắt, hoặc vừa xem xong thẻ này.
                if !pending(&state).is_ok_and(|k| k.contains(&key)) {
                    continue;
                }
                if let Err(Failure::Everything(why)) = summarize(&app, &key, true).await {
                    offline += 1;
                    // Một trang không kết nối được chưa chắc là mất mạng.
                    if offline > 2 || why == "low_power" {
                        changed(&app);
                        break;
                    }
                }
            }
        }
    });
}

fn pending(state: &AppState) -> daily_news_core::Result<Vec<String>> {
    let store = state.store();
    let settings = Settings::load(&store)?;
    let at = now();
    if !settings.summaries || store.summaries_since(at - 86400)? >= PER_DAY {
        return Ok(vec![]);
    }
    let mut keys = deck::upcoming(&store, &settings, at, chrono::Local::now().naive_local())?;
    let mut fail = None;
    keys.retain(|k| store.needs_summary(k, at).unwrap_or_else(|e| {
        fail = Some(e);
        false
    }));
    fail.map_or(Ok(keys), Err)
}

#[derive(Serialize)]
pub struct Status {
    /// Tự tóm tắt thẻ Deck.
    auto: bool,
    status: String,
}

#[tauri::command]
pub fn get_summary_status(state: State<AppState>) -> CmdResult<Status> {
    let settings = Settings::load(&state.store()).map_err(err)?;
    Ok(Status { auto: settings.summaries, status: state.summaries.status() })
}

#[tauri::command]
pub async fn summarize_story(app: AppHandle, key: String) -> CmdResult<String> {
    summarize(&app, &key, false).await.map_err(|(Failure::Article(why) | Failure::Everything(why))| why)
}
