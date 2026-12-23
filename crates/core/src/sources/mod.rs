pub mod github;
pub mod hackernews;
pub mod papers;
pub mod rss;

use crate::settings::Settings;
use crate::source::Source;
use crate::{Error, Result};
use std::time::Duration;

/// Đủ rộng cho feed lớn nhất đang dùng, đủ chặt để một địa chỉ lạ không làm đầy bộ nhớ.
const MAX_BODY: usize = 8 * 1024 * 1024;

pub(crate) fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(concat!("daily-news/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
}

pub fn client() -> Result<reqwest::Client> {
    Ok(builder().build()?)
}

/// Các nguồn đang bật. Thêm nguồn mới: implement `Source` rồi thêm vào đây.
pub fn enabled(settings: &Settings) -> Result<Vec<Box<dyn Source>>> {
    let client = client()?;
    let mut out: Vec<Box<dyn Source>> = vec![];
    if settings.hackernews {
        out.push(Box::new(hackernews::HackerNews::new(client.clone())));
    }
    if settings.papers {
        out.push(Box::new(papers::Papers::new(client.clone())));
    }
    if settings.github {
        out.push(Box::new(github::GitHub::new(client.clone())));
    }
    for feed in settings.feeds.iter().filter(|f| f.enabled) {
        out.push(Box::new(rss::Rss::new(client.clone(), feed.clone())));
    }
    Ok(out)
}

pub(crate) async fn body(mut res: reqwest::Response) -> Result<Vec<u8>> {
    let mut out = vec![];
    while let Some(chunk) = res.chunk().await? {
        if out.len() + chunk.len() > MAX_BODY {
            return Err(Error::Other("Nội dung trả về quá lớn".into()));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}
