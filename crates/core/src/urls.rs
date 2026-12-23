use url::Url;

/// Khóa để gộp các bài cùng trỏ về một link: bỏ scheme, `www.`, tham số theo dõi, dấu `/` cuối.
pub fn canonical_key(url: Option<&str>, source: &str, external_id: &str) -> String {
    url.and_then(canonicalize).unwrap_or_else(|| format!("{source}:{external_id}"))
}

fn canonicalize(raw: &str) -> Option<String> {
    let u = Url::parse(raw).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?.trim_start_matches("www.").to_string();
    let mut path = u.path().trim_end_matches('/').to_string();
    if host == "arxiv.org" {
        path = path.replacen("/pdf/", "/abs/", 1).trim_end_matches(".pdf").to_string();
    }
    let mut query: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| !is_tracking(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    query.sort();

    let mut key = format!("{host}{path}");
    for (i, (k, v)) in query.iter().enumerate() {
        key.push(if i == 0 { '?' } else { '&' });
        key.push_str(&format!("{k}={v}"));
    }
    // Trang kiểu SPA dùng `#/` hoặc `#!` làm đường dẫn thật.
    if let Some(f) = u.fragment().filter(|f| f.starts_with('/') || f.starts_with('!')) {
        key.push_str(&format!("#{f}"));
    }
    Some(key)
}

fn is_tracking(k: &str) -> bool {
    k.starts_with("utm_") || matches!(k, "fbclid" | "gclid" | "igshid" | "mc_cid" | "mc_eid")
}

/// Tên miền để hiển thị, ví dụ `openai.com`.
pub fn domain(url: &str) -> Option<String> {
    Some(Url::parse(url).ok()?.host_str()?.trim_start_matches("www.").to_string())
}

/// Link từ nguồn tin là dữ liệu không tin cậy: chỉ cho mở http/https.
pub fn is_web_url(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(u: &str) -> String {
        canonical_key(Some(u), "hackernews", "1")
    }

    #[test]
    fn merges_equivalent_links() {
        let a = key("https://www.example.com/post/?utm_source=hn&id=3#top");
        assert_eq!(a, "example.com/post?id=3");
        assert_eq!(a, key("http://example.com/post?id=3"));
        assert_eq!(key("https://arxiv.org/pdf/2401.1.pdf"), key("https://arxiv.org/abs/2401.1"));
    }

    #[test]
    fn keeps_distinct_links_apart() {
        assert_ne!(key("https://a.com/?id=1"), key("https://a.com/?id=2"));
        assert_ne!(key("https://a.com/#/x"), key("https://a.com/#/y"));
    }

    #[test]
    fn falls_back_to_id() {
        assert_eq!(canonical_key(None, "hackernews", "42"), "hackernews:42");
        assert_eq!(canonical_key(Some("javascript:x"), "hackernews", "42"), "hackernews:42");
    }

    #[test]
    fn only_web_urls_open() {
        assert!(is_web_url("https://a.com"));
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "x-apple:foo", "nope"] {
            assert!(!is_web_url(bad), "{bad}");
        }
    }
}
