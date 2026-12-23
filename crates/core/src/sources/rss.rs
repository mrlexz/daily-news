use super::body;
use crate::settings::Feed;
use crate::source::{FetchWindow, RawStory, Source};
use crate::{urls, Error, Result};
use async_trait::async_trait;
use chrono::Utc;
use feed_rs::model;
use regex::Regex;
use std::sync::LazyLock;
use url::Url;

/// Feed không ghi ngày: chỉ lấy vài bài đầu, coi như vừa đăng.
const MAX_UNDATED: usize = 5;

pub struct Rss {
    client: reqwest::Client,
    feed: Feed,
}

impl Rss {
    pub fn new(client: reqwest::Client, feed: Feed) -> Self {
        Self { client, feed }
    }
}

static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[a-zA-Z][^>]*>").unwrap());

fn clean(title: &str) -> String {
    let text = html_escape::decode_html_entities(title);
    TAGS.replace_all(&text, "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn link(entry: &model::Entry) -> Option<String> {
    let web = |l: &&model::Link| urls::is_web_url(&l.href);
    let alternate = entry.links.iter().filter(web).find(|l| matches!(l.rel.as_deref(), None | Some("alternate")));
    alternate.or_else(|| entry.links.iter().find(web)).map(|l| l.href.clone())
}

fn parse(bytes: &[u8], feed: &Feed, since: i64, now: i64) -> Result<Vec<RawStory>> {
    let parsed = feed_rs::parser::parse(bytes).map_err(|_| Error::Other("Địa chỉ này không phải RSS hoặc Atom".into()))?;
    let mut undated = 0;
    Ok(parsed
        .entries
        .into_iter()
        .filter_map(|e| {
            let title = clean(&e.title.as_ref()?.content);
            let url = link(&e)?;
            let created_at = match e.published.or(e.updated) {
                Some(d) => d.timestamp().as_second().min(now),
                None => {
                    undated += 1;
                    if undated > MAX_UNDATED {
                        return None;
                    }
                    now
                }
            };
            (created_at >= since && !title.is_empty()).then(|| RawStory {
                source: feed.source_id(),
                origin: feed.name.clone(),
                external_id: if e.id.is_empty() { url.clone() } else { e.id },
                title,
                url: Some(url),
                created_at,
                base: if feed.official { 60 } else { 40 },
                trusted: !feed.ai_only,
                ..Default::default()
            })
        })
        .collect())
}

#[async_trait]
impl Source for Rss {
    fn id(&self) -> String {
        self.feed.source_id()
    }
    fn interval(&self) -> i64 {
        1800
    }
    async fn fetch(&self, w: FetchWindow) -> Result<Vec<RawStory>> {
        let res = self.client.get(&self.feed.url).send().await?.error_for_status()?;
        parse(&body(res).await?, &self.feed, w.refresh_since.min(w.new_since), Utc::now().timestamp())
    }
}

static FEED_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<link\b[^>]*type=["']application/(?:rss|atom)\+xml["'][^>]*>"#).unwrap());
static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)\bhref=["']([^"']+)["']"#).unwrap());

/// Trang chủ thường khai báo feed của nó trong thẻ `<link>`.
fn discover(html: &str, page: &Url) -> Option<Url> {
    let tag = FEED_LINK.find(html)?;
    let href = HREF.captures(tag.as_str())?;
    let url = page.join(&html_escape::decode_html_entities(&href[1])).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

/// Kiểm tra địa chỉ người dùng nhập, chấp nhận cả trang chủ. Trả về feed sẵn sàng để lưu.
pub async fn probe(client: &reqwest::Client, input: &str) -> Result<Feed> {
    let input = input.trim();
    let text = if input.contains("://") { input.to_string() } else { format!("https://{input}") };
    let bad = || Error::Other("Địa chỉ không hợp lệ".into());
    let mut url = Url::parse(&text).map_err(|_| bad())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(bad());
    }
    for attempt in 0..2 {
        let res = client.get(url.clone()).send().await?.error_for_status()?;
        let page = res.url().clone();
        let bytes = body(res).await?;
        if let Ok(parsed) = feed_rs::parser::parse(bytes.as_slice()) {
            let host = urls::domain(url.as_str()).unwrap_or_default();
            let name = parsed.title.map(|t| clean(&t.content)).filter(|t| !t.is_empty()).unwrap_or(host);
            return Ok(Feed::custom(url.as_str(), &name));
        }
        match discover(&String::from_utf8_lossy(&bytes), &page) {
            Some(found) if attempt == 0 => url = found,
            _ => break,
        }
    }
    Err(Error::Other("Không tìm thấy RSS hoặc Atom ở địa chỉ này".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000; // 23/12/2026

    #[test]
    fn parses_rss_and_atom() {
        let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>T</title>
          <item><title><![CDATA[AI &amp; <b>you</b>]]></title><link>https://a.com/1</link><guid>g1</guid><pubDate>Tue, 22 Dec 2026 19:00:00 GMT</pubDate></item>
          <item><title>Old</title><link>https://a.com/2</link><pubDate>Tue, 01 Dec 2026 19:00:00 GMT</pubDate></item>
          <item><title>Bad link</title><link>javascript:alert(1)</link><pubDate>Tue, 22 Dec 2026 19:00:00 GMT</pubDate></item>
          <item><title>Future</title><link>https://a.com/4</link><pubDate>Fri, 22 Dec 2028 19:00:00 GMT</pubDate></item>
        </channel></rss>"#;
        let feed = Feed::custom("https://a.com/rss", "A");
        let v = parse(rss.as_bytes(), &feed, NOW - 2 * 86400, NOW).unwrap();
        assert_eq!(v.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["AI & you", "Future"]);
        assert_eq!((v[0].source.as_str(), v[0].origin.as_str(), v[0].points), ("rss:https://a.com/rss", "A", 0));
        assert_eq!(v[1].created_at, NOW);
        assert!(!v[0].trusted);

        let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>S</title><id>x</id><updated>2026-12-22T23:58:27Z</updated>
          <entry><title>Post</title><link href="https://b.com/self" rel="self"/><link href="https://b.com/p" rel="alternate"/><id>1</id><updated>2026-12-22T23:58:27Z</updated></entry></feed>"#;
        let v = parse(atom.as_bytes(), &feed, NOW - 2 * 86400, NOW).unwrap();
        assert_eq!(v[0].url.as_deref(), Some("https://b.com/p"));
        assert!(parse(b"<html></html>", &feed, 0, NOW).is_err());
    }

    #[test]
    fn undated_feeds_do_not_flood() {
        let items: String = (0..50).map(|i| format!("<item><title>AI {i}</title><link>https://a.com/{i}</link></item>")).collect();
        let xml = format!("<rss version=\"2.0\"><channel><title>T</title>{items}</channel></rss>");
        let v = parse(xml.as_bytes(), &Feed::custom("https://a.com", "A"), NOW - 9, NOW).unwrap();
        assert_eq!(v.len(), MAX_UNDATED);
    }

    #[test]
    fn discovers_feed_from_homepage() {
        let page = Url::parse("https://a.com/blog/").unwrap();
        let find = |h: &str| discover(h, &page).map(|u| u.to_string());
        assert_eq!(find(r#"<link rel="alternate" type="application/rss+xml" href="../feed.xml?a=1&amp;b=2">"#).unwrap(), "https://a.com/feed.xml?a=1&b=2");
        assert_eq!(find("<link rel='alternate' href='https://x.com/atom' type='application/atom+xml'/>").unwrap(), "https://x.com/atom");
        assert_eq!(find(r#"<link rel="stylesheet" href="a.css">"#), None);
        assert_eq!(find(r#"<link type="application/rss+xml" href="file:///etc/passwd">"#), None);
    }
}
