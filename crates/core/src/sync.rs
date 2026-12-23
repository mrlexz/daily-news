use crate::filter::Filter;
use crate::source::{FetchWindow, RawStory, Source};
use crate::store::Store;
use crate::{Error, Result};
use std::sync::Mutex;

const DAY: i64 = 86400;
/// Lần đầu chạy hoặc sau khi tắt máy lâu: lấy lại tối đa chừng này.
const MAX_BACKFILL: i64 = 2 * DAY;
/// Algolia lập chỉ mục trễ, nên luôn lấy chồng lên lần trước.
const OVERLAP: i64 = 3600;
const REFRESH: i64 = DAY + DAY / 2;
/// Vòng lặp thức dậy không chính xác tới từng giây.
const SLACK: i64 = 60;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Id các nguồn tới lượt lấy lần này.
    pub ran: Vec<String>,
    pub fetched: usize,
    pub added: usize,
    /// Nguồn vừa đồng bộ lần đầu: tin có sẵn của chúng không nên báo dồn.
    pub new_sources: Vec<String>,
    /// App chưa từng đồng bộ nguồn nào trước đó.
    pub first_run: bool,
    /// (id nguồn, lỗi). Nguồn lỗi không chặn các nguồn khác.
    pub errors: Vec<(String, String)>,
}

impl Report {
    /// Có nguồn tới lượt nhưng không nguồn nào lấy được.
    pub fn all_failed(&self) -> bool {
        !self.ran.is_empty() && self.errors.len() == self.ran.len()
    }

    pub fn any_ok(&self) -> bool {
        self.errors.len() < self.ran.len()
    }
}

pub fn last_sync(store: &Store, id: &str) -> Result<Option<i64>> {
    store.meta_i64(&format!("last_sync:{id}"))
}

fn set_last_sync(store: &Store, id: &str, at: i64) -> Result<()> {
    store.set_meta(&format!("last_sync:{id}"), &at.to_string())
}

/// Đồng bộ các nguồn tới lượt. `manual` là người dùng bấm cập nhật: lấy sớm hơn,
/// nhưng vẫn chừa khoảng cách để không vượt hạn mức của nguồn.
/// Lỗi của từng nguồn nằm trong `Report`; chỉ trả `Err` khi lỗi cơ sở dữ liệu.
pub async fn run(
    store: &Mutex<Store>,
    sources: &[Box<dyn Source>],
    filter: &Filter,
    now: i64,
    manual: bool,
) -> Result<Report> {
    let mut due = vec![];
    let mut report = Report { first_run: true, ..Default::default() };
    {
        let store = lock(store);
        for s in sources {
            let last = last_sync(&store, &s.id())?;
            report.first_run &= last.is_none();
            let wait = if manual { s.interval() / 10 } else { s.interval() - SLACK };
            // Đồng hồ máy bị chỉnh lùi thì cũng lấy lại.
            if last.is_none_or(|l| now - l >= wait || l > now) {
                due.push((s, last));
            }
        }
    }
    report.first_run &= !due.is_empty();

    let results = futures::future::join_all(due.iter().map(|(s, last)| {
        s.fetch(FetchWindow {
            new_since: last.map_or(now - MAX_BACKFILL, |l| (l - OVERLAP).max(now - MAX_BACKFILL)),
            refresh_since: now - REFRESH,
        })
    }))
    .await;

    let mut store = lock(store);
    for ((source, last), result) in due.iter().zip(results) {
        let id = source.id();
        report.ran.push(id.clone());
        let raw = match result {
            Ok(raw) => raw,
            Err(e) => {
                report.errors.push((id, describe(&e)));
                continue;
            }
        };
        report.fetched += raw.len();
        let ai: Vec<RawStory> =
            raw.into_iter().filter(|s| filter.accepts(&s.title, s.url.as_deref(), s.trusted)).collect();
        report.added += store.upsert(&ai, now)?;
        set_last_sync(&store, &id, now)?;
        if last.is_none() {
            report.new_sources.push(id);
        }
    }
    Ok(report)
}

/// Lỗi ngắn gọn để hiện cho người dùng.
pub fn describe(e: &Error) -> String {
    match e {
        Error::Http(e) if e.is_timeout() => "Nguồn phản hồi quá chậm".into(),
        Error::Http(e) if e.is_connect() => "Không kết nối được".into(),
        Error::Http(e) if e.is_decode() => "Nguồn trả về dữ liệu lạ".into(),
        Error::Http(e) => match e.status().map(|s| s.as_u16()) {
            Some(403 | 429) => "Nguồn đang giới hạn truy cập".into(),
            Some(404 | 410) => "Địa chỉ không còn tồn tại".into(),
            Some(code) => format!("Nguồn báo lỗi {code}"),
            None => "Không kết nối được".into(),
        },
        other => other.to_string(),
    }
}

/// Lần đồng bộ tới sẽ lấy lại trọn cửa sổ, dùng khi từ khóa hoặc cách lọc thay đổi.
/// Ghi 0 thay vì xóa để không bị coi là lần chạy đầu tiên.
pub fn refetch<'a>(store: &Store, ids: impl IntoIterator<Item = &'a String>) -> Result<()> {
    for id in ids {
        if last_sync(store, id)?.is_some() {
            set_last_sync(store, id, 0)?;
        }
    }
    Ok(())
}

/// Panic ở luồng khác không làm hỏng dữ liệu SQLite (transaction tự rollback), nên bỏ qua poison.
pub fn lock(store: &Mutex<Store>) -> std::sync::MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(|p| p.into_inner())
}
