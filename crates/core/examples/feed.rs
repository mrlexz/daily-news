//! Xem nhanh tin thật từ mọi nguồn mặc định: `cargo run -p daily-news-core --example feed`
use daily_news_core::{settings::Settings, sources, store::Store, sync, taste};
use std::sync::Mutex;

#[tokio::main]
async fn main() -> daily_news_core::Result<()> {
    let now = chrono::Utc::now().timestamp();
    let settings = Settings::default();
    let store = Mutex::new(Store::in_memory()?);
    let r = sync::run(&store, &sources::enabled(&settings)?, &settings.filter(), now, false).await?;
    println!("{} nguồn, lấy {}, giữ {}, lỗi: {:?}", r.ran.len(), r.fetched, r.added, r.errors);
    let ranked = taste::ranked(&sync::lock(&store), &settings, now - 86400, now)?;
    let mut by: std::collections::BTreeMap<&str, usize> = Default::default();
    ranked.iter().for_each(|s| *by.entry(&s.origin).or_default() += 1);
    println!("{} tin trong 24 giờ: {by:?}", ranked.len());
    for s in ranked.iter().take(45) {
        println!("{:5.0} {:5} {:>14}  {}  {:?}", s.score, s.strength, s.origins.join("+"), s.title.chars().take(80).collect::<String>(), s.reasons);
    }
    Ok(())
}
