use crate::source::{FetchWindow, RawStory, Source};
use crate::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;

const URL: &str = "https://huggingface.co/api/daily_papers?limit=100";

/// Bài arXiv do cộng đồng Hugging Face chọn mỗi ngày. Lấy thẳng từ arXiv thì có hàng trăm bài
/// một ngày mà không có tín hiệu nào để xếp hạng.
pub struct Papers {
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct Item {
    paper: Paper,
    #[serde(rename = "numComments", default)]
    comments: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paper {
    id: String,
    title: String,
    #[serde(default)]
    upvotes: i64,
    submitted_on_daily_at: DateTime<Utc>,
}

impl Papers {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

fn parse(items: Vec<Item>, since: i64) -> Vec<RawStory> {
    items
        .into_iter()
        .filter(|i| i.paper.submitted_on_daily_at.timestamp() >= since)
        .map(|Item { paper: p, comments }| RawStory {
            source: "papers".into(),
            origin: "Hugging Face Papers".into(),
            title: p.title.split_whitespace().collect::<Vec<_>>().join(" "),
            url: Some(format!("https://arxiv.org/abs/{}", p.id)),
            discussion_url: format!("https://huggingface.co/papers/{}", p.id),
            external_id: p.id,
            points: p.upvotes,
            comments,
            created_at: p.submitted_on_daily_at.timestamp(),
            trusted: true,
            ..Default::default()
        })
        .collect()
}

#[async_trait]
impl Source for Papers {
    fn id(&self) -> String {
        "papers".into()
    }
    fn interval(&self) -> i64 {
        3600
    }
    async fn fetch(&self, w: FetchWindow) -> Result<Vec<RawStory>> {
        let items: Vec<Item> = self.client.get(URL).send().await?.error_for_status()?.json().await?;
        Ok(parse(items, w.refresh_since.min(w.new_since)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_drops_old() {
        let json = r#"[
          {"paper":{"id":"2612.1","title":"A\n  B","upvotes":53,"submittedOnDailyAt":"2026-12-23T00:00:00.000Z","x":1},"numComments":2},
          {"paper":{"id":"2612.2","title":"Old","submittedOnDailyAt":"2026-12-01T00:00:00.000Z"}}]"#;
        let at = 1_797_984_000;
        let v = parse(serde_json::from_str(json).unwrap(), at - 86400);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].points, v[0].comments, v[0].created_at), ("A B", 53, 2, at));
        assert_eq!(v[0].url.as_deref(), Some("https://arxiv.org/abs/2612.1"));
    }
}
