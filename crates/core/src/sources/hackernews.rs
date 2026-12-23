use crate::source::{FetchWindow, RawStory, Source};
use crate::Result;
use async_trait::async_trait;
use serde::Deserialize;
use std::collections::HashSet;

const DEFAULT_BASE: &str = "https://hn.algolia.com/api/v1";
/// Giới hạn cứng của Algolia cho mỗi truy vấn.
const PAGE_SIZE: usize = 1000;
const MAX_PAGES: usize = 8;
/// Bài cũ dưới mức này không đáng để cập nhật điểm.
const REFRESH_MIN_POINTS: i64 = 3;

pub struct HackerNews {
    client: reqwest::Client,
    base: String,
}

#[derive(Deserialize)]
struct Response {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    author: Option<String>,
    points: Option<i64>,
    num_comments: Option<i64>,
    created_at_i: i64,
}

impl HackerNews {
    pub fn new(client: reqwest::Client) -> Self {
        Self::with_base(client, DEFAULT_BASE)
    }

    pub fn with_base(client: reqwest::Client, base: &str) -> Self {
        Self { client, base: base.to_string() }
    }

    /// Algolia chỉ trả 1.000 bài mỗi truy vấn, nên lùi dần mốc thời gian cho đến khi hết.
    async fn query(&self, since: i64, min_points: Option<i64>) -> Result<Vec<RawStory>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut until: Option<i64> = None;

        for _ in 0..MAX_PAGES {
            let mut filters = format!("created_at_i>={since}");
            if let Some(p) = min_points {
                filters.push_str(&format!(",points>={p}"));
            }
            if let Some(u) = until {
                filters.push_str(&format!(",created_at_i<={u}"));
            }
            let size = PAGE_SIZE.to_string();
            let page: Response = self
                .client
                .get(format!("{}/search_by_date", self.base))
                .query(&[
                    ("tags", "story"),
                    ("hitsPerPage", size.as_str()),
                    ("numericFilters", filters.as_str()),
                    ("attributesToRetrieve", "title,url,author,points,num_comments,created_at_i"),
                    ("attributesToHighlight", ""),
                ])
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;

            let full = page.hits.len() >= PAGE_SIZE;
            let oldest = page.hits.iter().map(|h| h.created_at_i).min();
            let before = out.len();
            for hit in page.hits {
                if seen.insert(hit.object_id.clone()) {
                    out.extend(hit.into_story());
                }
            }
            if !full || out.len() == before {
                break;
            }
            until = oldest;
        }
        Ok(out)
    }
}

impl Hit {
    fn into_story(self) -> Option<RawStory> {
        let title = self.title.filter(|t| !t.trim().is_empty())?;
        Some(RawStory {
            source: "hackernews".into(),
            origin: "Hacker News".into(),
            discussion_url: format!("https://news.ycombinator.com/item?id={}", self.object_id),
            external_id: self.object_id,
            title,
            url: self.url.filter(|u| !u.is_empty()),
            author: self.author.unwrap_or_default(),
            points: self.points.unwrap_or(0),
            comments: self.num_comments.unwrap_or(0),
            created_at: self.created_at_i,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Source for HackerNews {
    fn id(&self) -> String {
        "hackernews".into()
    }
    fn interval(&self) -> i64 {
        600
    }

    async fn fetch(&self, w: FetchWindow) -> Result<Vec<RawStory>> {
        let (new, active) = futures::future::try_join(
            self.query(w.new_since, None),
            self.query(w.refresh_since, Some(REFRESH_MIN_POINTS)),
        )
        .await?;
        Ok(new.into_iter().chain(active).collect())
    }
}
