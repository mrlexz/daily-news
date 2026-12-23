//! In dữ liệu giao diện ra JSON từ một bản sao cơ sở dữ liệu: `dump <news.db> [sync]`.
//! Thêm `sync` để lấy tin mới vào bản sao đó trước.
use daily_news_core::{deck, settings::Settings, sources, store::Store, sync, taste};
use std::sync::Mutex;

#[tokio::main]
async fn main() -> daily_news_core::Result<()> {
    let path = std::env::args().nth(1).expect("thiếu đường dẫn tới bản sao news.db");
    let store = Store::open(path.as_ref())?;
    let settings = Settings::load(&store)?;
    let now = chrono::Utc::now().timestamp();
    let store = Mutex::new(store);
    if std::env::args().nth(2).as_deref() == Some("sync") {
        let r = sync::run(&store, &sources::enabled(&settings)?, &settings.filter(), now, false).await?;
        eprintln!("{r:?}");
    }
    let mut store = sync::lock(&store);
    let deck = deck::today(&mut store, &settings, now, chrono::Local::now().naive_local())?;
    let mut stories = taste::ranked(&store, &settings, now - 86400, now)?;
    let total = stories.len();
    stories.truncate(80);
    let lessons = taste::Taste::load(&store, &settings, now)?.lessons();
    println!(
        "{}",
        serde_json::json!({ "now": now, "stories": stories, "total": total, "deck": deck, "lessons": lessons, "settings": settings })
    );
    Ok(())
}
