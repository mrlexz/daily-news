use crate::notifications;
use crate::state::{changed, now, AppState};
use daily_news_core::notify::{self, Notice};
use daily_news_core::settings::Settings;
use daily_news_core::store::Story;
use daily_news_core::{sources, sync, taste};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const INTERVAL: i64 = 600;
const RETRY: i64 = 60;
/// Timer dừng khi máy ngủ, nên kiểm tra đồng hồ thật thường xuyên thay vì ngủ một mạch 10 phút.
const TICK: Duration = Duration::from_secs(30);

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut failures = 0u32;
        let mut manual = false;
        loop {
            let ok = sync_once(&app, manual).await;
            failures = if ok { 0 } else { failures + 1 };
            let started = now();
            let due = started + delay(failures);
            manual = false;
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(TICK) => {}
                    _ = state.wake.notified() => {
                        manual = true;
                        break;
                    }
                }
                let t = now();
                if t >= due || t < started {
                    break;
                }
            }
        }
    });
}

fn delay(failures: u32) -> i64 {
    match failures {
        0 => INTERVAL,
        n => (RETRY << (n - 1).min(4)).min(INTERVAL),
    }
}

async fn sync_once(app: &AppHandle, manual: bool) -> bool {
    let state = app.state::<AppState>();
    state.status().syncing = true;
    changed(app);

    let at = now();
    let settings = Settings::load(&state.store());
    let result = match settings.and_then(|s| Ok((sources::enabled(&s)?, s.filter()))) {
        Ok((sources, filter)) => sync::run(&state.store, &sources, &filter, at, manual).await,
        Err(e) => Err(e),
    };
    let ok = result.as_ref().is_ok_and(|r| !r.all_failed());
    {
        let mut status = state.status();
        status.syncing = false;
        match &result {
            Ok(r) => {
                r.ran.iter().for_each(|id| {
                    status.source_errors.remove(id);
                });
                status.source_errors.extend(r.errors.iter().cloned());
                if r.any_ok() {
                    status.last_sync = Some(at);
                    status.error = None;
                } else if r.all_failed() {
                    status.error = Some(r.errors[0].1.clone());
                }
            }
            Err(e) => {
                eprintln!("đồng bộ lỗi: {e}");
                status.error = Some(e.to_string());
            }
        }
    }
    if let Some(report) = result.ok().filter(|_| ok) {
        if let Err(e) = after_sync(app, &report, at).await {
            eprintln!("thông báo lỗi: {e}");
        }
    }
    changed(app);
    state.summaries.wake.notify_one();
    ok
}

async fn after_sync(app: &AppHandle, report: &sync::Report, at: i64) -> Result<(), String> {
    let state = app.state::<AppState>();
    let local = chrono::Local::now().naive_local();
    let notice = {
        let mut store = state.store();
        let e = crate::err;
        if report.any_ok() {
            store.set_meta("last_success", &at.to_string()).map_err(e)?;
        }
        let settings = Settings::load(&store).map_err(e)?;
        let mut stories = taste::ranked(&store, &settings, at - 86400, at).map_err(e)?;
        // Tin có sẵn khi cài đặt hoặc khi bật thêm nguồn đã hiện trong popover, không báo dồn.
        let old = |s: &Story| report.new_sources.contains(&s.source);
        let keys: Vec<String> = stories.iter().filter(|s| old(s)).map(|s| s.key.clone()).collect();
        store.mark_notified(&keys, at).map_err(e)?;
        stories.iter_mut().filter(|s| old(s)).for_each(|s| s.notified = true);
        if report.first_run {
            store.set_meta("digest_day", &local.date().to_string()).map_err(e)?;
            return Ok(());
        }
        let prefs = settings.prefs(store.meta("paused").map_err(e)?.as_deref() == Some("1"));
        let hist = notify::load_history(&store).map_err(e)?;
        notify::plan(&stories, &prefs, &hist, at, local)
    };
    let Some(notice) = notice else { return Ok(()) };
    let (id, title, body) = match &notice {
        Notice::Story { key, title, body } => (format!("story:{key}"), title, body),
        Notice::Digest { title, body, .. } => (format!("digest:{}", local.date()), title, body),
    };
    // Chỉ ghi nhận khi macOS đã nhận, để lần sau còn thử lại.
    notifications::send(&id, title, body).await?;
    let recorded = notify::record(&mut state.store(), &notice, at, local);
    recorded.map_err(crate::err)
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_backs_off_to_interval() {
        let d: Vec<i64> = (0..7).map(super::delay).collect();
        assert_eq!(d, [600, 60, 120, 240, 480, 600, 600]);
    }
}
