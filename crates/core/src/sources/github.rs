use crate::source::{FetchWindow, RawStory, Source};
use crate::Result;
use async_trait::async_trait;
use chrono::Utc;
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;

const URL: &str = "https://api.github.com/search/repositories";
const MAX_AGE_DAYS: i64 = 7;
const MIN_STARS: i64 = 100;

/// Repo mới về LLM đang được gắn sao nhiều. Một truy vấn mỗi giờ vì hạn mức không đăng nhập rất thấp.
pub struct GitHub {
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct Response {
    items: Vec<Repo>,
}

#[derive(Deserialize)]
struct Repo {
    full_name: String,
    html_url: String,
    description: Option<String>,
    stargazers_count: i64,
    #[serde(default)]
    forks_count: i64,
}

/// Sao GitHub mua được, và nhóm từ khóa này gần như luôn là repo rác hoặc nguy hiểm.
static JUNK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)jailbreak|uncensored|nsfw|nude|undress|waifu|hentai|\bfuta\b|crack(ed)?\b|cheat|free[- ]?(api|account)|keygen").unwrap()
});

impl GitHub {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

fn parse(repos: Vec<Repo>, now: i64) -> Vec<RawStory> {
    repos
        .into_iter()
        .filter_map(|r| {
            let about = r.description.as_deref().map(str::trim).filter(|d| !d.is_empty())?;
            // Nhiều sao mà không ai fork là dấu hiệu sao ảo.
            if r.forks_count == 0 || JUNK.is_match(&r.full_name) || JUNK.is_match(about) {
                return None;
            }
            let short: String = about.chars().take(120).collect();
            let more = if short.len() < about.len() { "…" } else { "" };
            Some(RawStory {
                source: "github".into(),
                origin: "GitHub".into(),
                title: format!("{}: {}{more}", r.full_name, short.trim_end()),
                url: Some(r.html_url),
                external_id: r.full_name,
                points: r.stargazers_count,
                // Tin ở đây là "repo đang nổi", nên tính từ lần đầu app thấy, không phải ngày tạo repo.
                created_at: now,
                trusted: true,
                ..Default::default()
            })
        })
        .collect()
}

#[async_trait]
impl Source for GitHub {
    fn id(&self) -> String {
        "github".into()
    }
    fn interval(&self) -> i64 {
        3600
    }
    async fn fetch(&self, _: FetchWindow) -> Result<Vec<RawStory>> {
        let since = (Utc::now() - chrono::Duration::days(MAX_AGE_DAYS)).format("%Y-%m-%d");
        let query = format!("topic:llm created:>{since} stars:>={MIN_STARS}");
        let res: Response = self
            .client
            .get(URL)
            .query(&[("q", query.as_str()), ("sort", "stars"), ("order", "desc"), ("per_page", "30")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(parse(res.items, Utc::now().timestamp()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_real_repos_only() {
        let repo = |name: &str, about: Option<&str>, forks| Repo {
            full_name: name.into(),
            html_url: format!("https://github.com/{name}"),
            description: about.map(Into::into),
            stargazers_count: 300,
            forks_count: forks,
        };
        let long = "é".repeat(200);
        let v = parse(
            vec![
                repo("a/ok", Some("Fast LLM server"), 5),
                repo("a/long", Some(&long), 5),
                repo("a/none", None, 5),
                repo("a/noforks", Some("LLM"), 0),
                repo("a/claude-jailbreak", Some("guide"), 5),
                repo("a/b", Some("Uncensored AI"), 5),
            ],
            7,
        );
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].title.as_str(), v[0].created_at), ("a/ok: Fast LLM server", 7));
        assert!(v[1].title.ends_with("é…"));
    }
}
