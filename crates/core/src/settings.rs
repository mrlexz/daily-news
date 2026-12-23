use crate::filter::Filter;
use crate::notify::Prefs;
use crate::store::Store;
use crate::{urls, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const KEY: &str = "settings";
const MAX_FEEDS: usize = 50;
const MAX_KEYWORDS: usize = 50;

/// Một địa chỉ RSS hoặc Atom.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub url: String,
    pub name: String,
    pub enabled: bool,
    /// Nguồn đăng nhiều chuyện khác: chỉ giữ tin AI.
    pub ai_only: bool,
    /// Blog của chính hãng làm AI, được ưu tiên hơn báo chí.
    #[serde(default)]
    pub official: bool,
    #[serde(default)]
    pub custom: bool,
}

impl Feed {
    pub fn source_id(&self) -> String {
        format!("rss:{}", self.url)
    }

    pub fn custom(url: &str, name: &str) -> Self {
        let name = name.chars().take(60).collect();
        Self { url: url.into(), name, enabled: true, ai_only: true, official: false, custom: true }
    }
}

fn default_feeds() -> Vec<Feed> {
    [
        ("OpenAI", "https://openai.com/news/rss.xml", true, false),
        ("Google DeepMind", "https://deepmind.google/blog/rss.xml", true, false),
        ("Google AI", "https://blog.google/technology/ai/rss/", true, false),
        ("Mistral", "https://mistral.ai/rss.xml", true, false),
        ("Hugging Face", "https://huggingface.co/blog/feed.xml", true, false),
        ("Simon Willison", "https://simonwillison.net/atom/everything/", false, true),
        ("The Verge", "https://www.theverge.com/rss/ai-artificial-intelligence/index.xml", false, false),
        ("Ars Technica", "https://arstechnica.com/ai/feed/", false, true),
        ("MIT Technology Review", "https://www.technologyreview.com/topic/artificial-intelligence/feed", false, false),
    ]
    .into_iter()
    .map(|(name, url, official, ai_only)| Feed {
        url: url.into(),
        name: name.into(),
        enabled: true,
        ai_only,
        official,
        custom: false,
    })
    .collect()
}

/// Tùy chọn của người dùng. `default` ở từng trường giúp bản cũ đọc được khi thêm trường mới.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub min_points: i64,
    pub max_per_day: i64,
    /// Bằng nhau nghĩa là không có giờ yên lặng.
    pub quiet_from: u32,
    pub quiet_to: u32,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// Xếp hạng theo những tin đã lưu, đọc và bỏ qua.
    pub personalize: bool,
    /// Chỉ học từ sau thời điểm này (unix giây); đặt lại để quên.
    pub learn_since: i64,
    /// Tự tóm tắt thẻ Daily Deck bằng model trên máy.
    pub summaries: bool,
    pub hackernews: bool,
    pub papers: bool,
    pub github: bool,
    pub feeds: Vec<Feed>,
}

impl Default for Settings {
    fn default() -> Self {
        let p = Prefs::default();
        Self {
            min_points: p.min_points,
            max_per_day: p.max_per_day,
            quiet_from: p.quiet.0,
            quiet_to: p.quiet.1,
            include: vec![],
            exclude: vec![],
            personalize: true,
            learn_since: 0,
            summaries: true,
            hackernews: true,
            papers: true,
            github: true,
            feeds: default_feeds(),
        }
    }
}

impl Settings {
    /// Cài đặt hỏng thì quay về mặc định thay vì làm app không chạy được.
    pub fn load(store: &Store) -> Result<Self> {
        Ok(store.meta(KEY)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub fn save(self, store: &Store) -> Result<Self> {
        let clean = self.sanitized();
        let json = serde_json::to_string(&clean).map_err(|e| Error::Other(e.to_string()))?;
        store.set_meta(KEY, &json)?;
        Ok(clean)
    }

    fn sanitized(mut self) -> Self {
        self.min_points = self.min_points.clamp(10, 2000);
        self.max_per_day = self.max_per_day.clamp(0, 20);
        self.quiet_from %= 24;
        self.quiet_to %= 24;
        self.include = clean_words(self.include);
        self.exclude = clean_words(self.exclude);
        let mut seen = HashSet::new();
        self.feeds.retain(|f| urls::is_web_url(&f.url) && seen.insert(f.url.clone()));
        self.feeds.truncate(MAX_FEEDS);
        self
    }

    pub fn filter(&self) -> Filter {
        Filter::new(&self.include, &self.exclude).from_sources(self.source_ids())
    }

    /// Các nguồn đang bật, khớp với `Source::id`.
    pub fn source_ids(&self) -> HashSet<String> {
        let fixed = [("hackernews", self.hackernews), ("papers", self.papers), ("github", self.github)];
        let fixed = fixed.into_iter().filter(|(_, on)| *on).map(|(id, _)| id.to_string());
        fixed.chain(self.feeds.iter().filter(|f| f.enabled).map(Feed::source_id)).collect()
    }

    pub fn prefs(&self, paused: bool) -> Prefs {
        Prefs {
            paused,
            max_per_day: self.max_per_day,
            quiet: (self.quiet_from, self.quiet_to),
            min_points: self.min_points,
            rising_points: self.min_points * 2 / 5,
            ..Prefs::default()
        }
    }
}

fn clean_words(words: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in words {
        let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
        if !w.is_empty() && w.chars().count() <= 60 && !out.iter().any(|o| o.to_lowercase() == w.to_lowercase()) {
            out.push(w);
        }
    }
    out.truncate(MAX_KEYWORDS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_cleans() {
        let store = Store::in_memory().unwrap();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
        let s = Settings {
            min_points: 1,
            max_per_day: 99,
            quiet_from: 25,
            include: vec!["  Rust  lang ".into(), "rust lang".into(), " ".into()],
            ..Default::default()
        };
        let saved = s.save(&store).unwrap();
        assert_eq!((saved.min_points, saved.max_per_day, saved.quiet_from), (10, 20, 1));
        assert_eq!(saved.include, ["Rust lang"]);
        assert_eq!(Settings::load(&store).unwrap(), saved);
    }

    #[test]
    fn survives_partial_or_broken_json() {
        let store = Store::in_memory().unwrap();
        store.set_meta(KEY, r#"{"minPoints":200}"#).unwrap();
        let s = Settings::load(&store).unwrap();
        assert_eq!((s.min_points, s.max_per_day), (200, 5));
        store.set_meta(KEY, "{").unwrap();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
    }

    #[test]
    fn source_ids_match_real_sources() {
        let mut s = Settings::default();
        s.feeds[0].enabled = false;
        s.github = false;
        let real: HashSet<String> = crate::sources::enabled(&s).unwrap().iter().map(|x| x.id()).collect();
        assert_eq!(real, s.source_ids());
        assert_eq!(real.len(), 2 + s.feeds.len() - 1);
    }

    #[test]
    fn rejects_bad_and_duplicate_feeds() {
        let store = Store::in_memory().unwrap();
        let feeds = ["https://a.com/f", "https://a.com/f", "file:///etc/passwd"].map(|u| Feed::custom(u, "x")).to_vec();
        assert_eq!(Settings { feeds, ..Default::default() }.save(&store).unwrap().feeds.len(), 1);
    }

    #[test]
    fn defaults_match_notification_defaults() {
        assert_eq!(Settings::default().prefs(false).rising_points, Prefs::default().rising_points);
    }
}
