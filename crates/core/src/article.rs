//! Lấy phần chữ của bài viết để tóm tắt.

use crate::store::Story;
use crate::{sources, urls, Error, Result};
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;
use url::{Host, Url};

/// Model trên máy chỉ đọc được chừng này; phần quan trọng của bài tin luôn ở đầu.
const MAX_CHARS: usize = 8000;
/// Ngắn hơn thì không đủ để tóm tắt mà không phải đoán.
const MIN_CHARS: usize = 280;

fn fail<T>(why: &str) -> Result<T> {
    Err(Error::Other(why.into()))
}

/// Trang bài viết do người lạ đăng, và app tự mở chúng: không để link trỏ vào máy này hay mạng nội bộ.
fn is_public(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    match url.host() {
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            d.contains('.') && ![".localhost", ".local", ".internal", ".lan"].iter().any(|s| d.ends_with(s))
        }
        Some(Host::Ipv4(ip)) => !(ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()),
        Some(Host::Ipv6(_)) | None => false,
    }
}

pub fn client() -> Result<reqwest::Client> {
    let follow = reqwest::redirect::Policy::custom(|a| {
        if a.previous().len() > 5 || !is_public(a.url()) {
            a.stop()
        } else {
            a.follow()
        }
    });
    Ok(sources::builder().redirect(follow).build()?)
}

/// Nội dung bài, đã cắt cho vừa model. Lỗi là câu ngắn để hiện cho người dùng.
pub async fn fetch(client: &reqwest::Client, story: &Story) -> Result<String> {
    let text = match story.url.as_deref().and_then(|u| Url::parse(u).ok()) {
        Some(url) if is_public(&url) => page(client, url).await?,
        Some(_) => return fail("Không đọc được địa chỉ này"),
        None if story.source == "hackernews" => post(client, &story.external_id).await?,
        None => return fail("Tin này không có bài viết"),
    };
    if text.chars().count() < MIN_CHARS {
        if story.url.is_none() {
            return fail("Bài quá ngắn để tóm tắt");
        }
        return fail("Không lấy được nội dung bài");
    }
    Ok(format!("{}\n\n{}", story.title, text.chars().take(MAX_CHARS).collect::<String>()))
}

async fn page(client: &reqwest::Client, mut url: Url) -> Result<String> {
    if url.host_str() == Some("arxiv.org") {
        // Trang giới thiệu có tóm tắt gốc của tác giả, dễ đọc hơn PDF.
        let path = url.path().replacen("/pdf/", "/abs/", 1).trim_end_matches(".pdf").to_string();
        url.set_path(&path);
    }
    let res = client.get(url).send().await?;
    match res.status().as_u16() {
        200..=299 => {}
        401 | 402 | 403 | 429 | 451 => return fail("Trang này không cho app đọc bài"),
        404 | 410 => return fail("Bài viết không còn tồn tại"),
        _ => return fail("Không mở được trang"),
    }
    let kind = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("text/html").to_lowercase();
    if kind.contains("pdf") {
        return fail("Bài là file PDF, app chưa đọc được");
    }
    let plain = kind.contains("text/plain") || kind.contains("markdown");
    if !plain && !kind.contains("html") {
        return fail("Bài không phải dạng chữ");
    }
    let url = res.url().to_string();
    let charset = kind.split("charset=").nth(1).unwrap_or("utf-8").trim_matches(['"', ' ', ';']).to_string();
    let bytes = sources::body(res).await?;
    let coder = encoding_rs::Encoding::for_label(charset.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    let raw = coder.decode(&bytes).0.into_owned();
    Ok(if plain { tidy(&raw) } else { extract(&raw, &url) })
}

#[derive(Deserialize)]
struct Post {
    text: Option<String>,
}

/// Bài tự đăng trên Hacker News, như Ask HN.
async fn post(client: &reqwest::Client, id: &str) -> Result<String> {
    let url = format!("https://hn.algolia.com/api/v1/items/{id}");
    let post: Post = client.get(url).send().await?.error_for_status()?.json().await?;
    Ok(strip(&post.text.unwrap_or_default()))
}

static ABSTRACT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<meta\s+name="citation_abstract"\s+content="([^"]+)""#).unwrap());
static BREAKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<(?:p|br|/p|/div|/li)\b[^>]*>").unwrap());
static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[a-zA-Z][^>]*>").unwrap());

fn strip(html: &str) -> String {
    let text = BREAKS.replace_all(html, "\n");
    tidy(&html_escape::decode_html_entities(&TAGS.replace_all(&text, "")))
}

/// Gộp khoảng trắng, bỏ dòng trống.
fn tidy(text: &str) -> String {
    let lines = text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "));
    lines.filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn extract(html: &str, url: &str) -> String {
    if urls::domain(url).as_deref() == Some("arxiv.org") {
        if let Some(c) = ABSTRACT.captures(html) {
            return html_escape::decode_html_entities(&c[1]).split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    let parsed = dom_smoothie::Readability::new(html, Some(url), None).and_then(|mut r| r.parse());
    parsed.map(|a| tidy(&a.text_content)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_pages() {
        let ok = |u: &str| is_public(&Url::parse(u).unwrap());
        assert!(ok("https://mistral.ai/news") && ok("http://93.184.216.34/"));
        for u in [
            "http://localhost:3000/", "http://127.0.0.1/", "http://192.168.1.1/reboot", "http://10.0.0.1/",
            "http://169.254.169.254/", "http://[::1]/", "http://printer.local/", "http://router/", "file:///etc/passwd",
            "http://2130706433/",
        ] {
            assert!(!ok(u), "{u}");
        }
    }

    #[test]
    fn extracts_article_without_menus() {
        let body = "<p>Mistral released a new model today, and it runs on laptops, phones, and servers.</p>".repeat(12);
        let html = format!("<html><head><title>T</title><script>evil()</script></head><body><nav><a href='/'>Pricing</a><a href='/x'>Careers</a></nav><article><h1>T</h1>{body}</article><footer>Cookies</footer></body></html>");
        let text = extract(&html, "https://a.com/x");
        assert!(text.contains("runs on laptops"));
        assert!(!text.contains("Pricing") && !text.contains("evil") && !text.contains('<'));
        assert_eq!(extract("", "https://a.com"), "");
    }

    #[test]
    fn arxiv_uses_the_abstract() {
        let html = r#"<meta name="citation_abstract" content="We study &quot;LLMs&quot;
          at scale." />"#;
        assert_eq!(extract(html, "https://arxiv.org/abs/1"), "We study \"LLMs\" at scale.");
    }

    #[test]
    fn strips_hacker_news_markup() {
        assert_eq!(strip("Hi &amp; bye<p>See <a href=\"x\">link</a> if a &lt; b"), "Hi & bye\nSee link if a < b");
    }
}
