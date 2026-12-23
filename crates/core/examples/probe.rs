//! Thử tìm RSS từ địa chỉ: `probe <địa chỉ>...`
use daily_news_core::{sources, sync};

#[tokio::main]
async fn main() -> daily_news_core::Result<()> {
    let client = sources::client()?;
    for url in std::env::args().skip(1) {
        match sources::rss::probe(&client, &url).await {
            Ok(f) => println!("{url} → {} ({})", f.name, f.url),
            Err(e) => println!("{url} → {}", sync::describe(&e)),
        }
    }
    Ok(())
}
