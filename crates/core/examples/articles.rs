//! Lấy nội dung bài của các tin đứng đầu, để thử phần tóm tắt: `articles <bản sao news.db> <số tin> <thư mục>`
use daily_news_core::{article, settings::Settings, store::Store, sync, taste};

#[tokio::main]
async fn main() -> daily_news_core::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let store = Store::open(a[0].as_ref())?;
    let now = chrono::Utc::now().timestamp();
    let mut stories = taste::ranked(&store, &Settings::load(&store)?, now - 2 * 86400, now)?;
    stories.truncate(a[1].parse().unwrap());
    let client = article::client()?;
    let texts = futures::future::join_all(stories.iter().map(|s| article::fetch(&client, s))).await;
    for (i, (s, t)) in stories.iter().zip(texts).enumerate() {
        match t {
            Ok(t) => {
                println!("{i:2} {:5} chữ  {}", t.len(), s.title);
                std::fs::write(format!("{}/{i:02}.txt", a[2]), t).unwrap();
            }
            Err(e) => println!("{i:2} LỖI {} | {} | {:?}", sync::describe(&e), s.title, s.url),
        }
    }
    Ok(())
}
