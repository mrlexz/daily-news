use async_trait::async_trait;
use daily_news_core::filter::Filter;
use daily_news_core::sources::hackernews::HackerNews;
use daily_news_core::source::{FetchWindow, RawStory, Source};
use daily_news_core::store::Store;
use daily_news_core::{sync, Error, Result};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const NOW: i64 = 10_000_000;

fn raw(id: &str, title: &str, url: Option<&str>, points: i64) -> RawStory {
    RawStory {
        source: "fake".into(),
        external_id: id.into(),
        title: title.into(),
        url: url.map(Into::into),
        discussion_url: format!("https://hn/{id}"),
        author: "x".into(),
        points,
        comments: 1,
        created_at: NOW - 3600,
        ..Default::default()
    }
}

type Log = Arc<Mutex<Vec<FetchWindow>>>;

struct Fake(Option<Vec<RawStory>>, Log);

#[async_trait]
impl Source for Fake {
    fn id(&self) -> String {
        "fake".into()
    }
    fn interval(&self) -> i64 {
        600
    }
    async fn fetch(&self, w: FetchWindow) -> Result<Vec<RawStory>> {
        self.1.lock().unwrap().push(w);
        self.0.clone().ok_or_else(|| Error::Other("mất mạng".into()))
    }
}

fn fake(s: Option<Vec<RawStory>>) -> (Vec<Box<dyn Source>>, Log) {
    let log = Arc::new(Mutex::new(vec![]));
    (vec![Box::new(Fake(s, log.clone()))], log)
}

#[tokio::test]
async fn filters_dedupes_and_counts_once() {
    let store = Mutex::new(Store::in_memory().unwrap());
    let (src, log) = fake(Some(vec![
        raw("1", "New LLM", Some("https://a.com/x?utm_source=q"), 10),
        raw("2", "New LLM again", Some("https://www.a.com/x/"), 50),
        raw("3", "Postgres 19", Some("https://pg.org"), 900),
    ]));
    let r = sync::run(&store, &src, &Filter::default(), NOW, false).await.unwrap();
    assert_eq!((r.fetched, r.added, r.first_run), (3, 2, true));
    let r = sync::run(&store, &src, &Filter::default(), NOW + 600, false).await.unwrap();
    assert_eq!((r.added, r.first_run), (0, false));

    let ranked = store.lock().unwrap().ranked(&Filter::default(), 0, NOW).unwrap();
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].points, 50);

    let log = log.lock().unwrap();
    assert_eq!(log[0].new_since, NOW - 2 * 86400);
    assert_eq!(log[1].new_since, NOW - 3600);
}

#[tokio::test]
async fn failure_keeps_last_sync_so_nothing_is_missed() {
    let store = Mutex::new(Store::in_memory().unwrap());
    let (down, _) = fake(None);
    assert!(sync::run(&store, &down, &Filter::default(), NOW, false).await.unwrap().all_failed());
    let (up, log) = fake(Some(vec![]));
    assert!(sync::run(&store, &up, &Filter::default(), NOW + 60, false).await.unwrap().first_run);
    assert_eq!(log.lock().unwrap()[0].new_since, NOW + 60 - 2 * 86400);
}

#[test]
fn velocity_and_state_survive_updates() {
    let mut s = Store::in_memory().unwrap();
    let story = |p| [raw("1", "LLM", Some("https://a.com"), p)];
    s.upsert(&story(10), NOW).unwrap();
    s.upsert(&story(70), NOW + 3600).unwrap();
    assert_eq!(s.ranked(&Filter::default(), 0, NOW + 3600).unwrap()[0].velocity, 60.0);
    // Điểm đứng yên lâu thì đà tăng về 0.
    assert_eq!(s.ranked(&Filter::default(), 0, NOW + 9 * 3600).unwrap()[0].velocity, 0.0);

    s.mark_read("a.com", NOW).unwrap();
    s.mark_notified(&["a.com".into()], NOW).unwrap();
    s.upsert(&story(80), NOW + 7200).unwrap();
    let r = &s.ranked(&Filter::default(), 0, NOW + 7200).unwrap()[0];
    assert!(r.read && r.notified);
    assert_eq!(s.links("a.com").unwrap().unwrap().1.unwrap(), "https://hn/1");
    assert!(s.links("nope").unwrap().is_none());
}

#[test]
fn database_reopens() {
    let path = std::env::temp_dir().join(format!("daily-news-test-{}.db", std::process::id()));
    Store::open(&path).unwrap().set_meta("k", "v").unwrap();
    assert_eq!(Store::open(&path).unwrap().meta("k").unwrap().as_deref(), Some("v"));
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
    }
}

/// Máy chủ giả áp dụng giới hạn 1.000 bài như Algolia, với 2.500 bài.
#[tokio::test]
async fn hackernews_pages_past_the_thousand_cap() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let mut conn = conn.unwrap();
            let mut buf = [0u8; 4096];
            let n = conn.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = req.lines().next().unwrap();
            let until: i64 = line
                .split("created_at_i%3C%3D")
                .nth(1)
                .map(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap())
                .unwrap_or(i64::MAX);
            let hits: Vec<_> = if line.contains("points") && line.contains("points%3E%3D") {
                vec![]
            } else {
                (0..2500i64)
                    .rev()
                    .map(|i| (i, i / 2)) // hai bài mỗi giây: ranh giới trang có bài trùng thời điểm
                    .filter(|(_, t)| *t <= until)
                    .take(1000)
                    .map(|(i, t)| serde_json::json!({"objectID": i.to_string(), "title": format!("AI {i}"), "created_at_i": t}))
                    .collect()
            };
            let body = serde_json::json!({ "hits": hits }).to_string();
            let _ = write!(
                conn,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let hn = HackerNews::with_base(reqwest::Client::builder().no_proxy().build().unwrap(), &base);
    let got = hn.fetch(FetchWindow { new_since: 0, refresh_since: 0 }).await.unwrap();
    assert_eq!(got.len(), 2500);
}

#[tokio::test]
async fn refetch_covers_full_window_without_first_run() {
    let store = Mutex::new(Store::in_memory().unwrap());
    let (src, log) = fake(Some(vec![raw("1", "Rust 2", Some("https://r.org"), 9)]));
    let f = Filter::default();
    assert_eq!(sync::run(&store, &src, &f, NOW, false).await.unwrap().added, 0);
    sync::refetch(&store.lock().unwrap(), &["fake".to_string()]).unwrap();
    let f = Filter::new(&["rust".into()], &[]);
    let r = sync::run(&store, &src, &f, NOW + 60, false).await.unwrap();
    assert_eq!((r.added, r.first_run), (1, false));
    assert_eq!(log.lock().unwrap()[1].new_since, NOW + 60 - 2 * 86400);
    // Bỏ từ khóa thì tin biến mất khỏi bảng xếp hạng ngay.
    let s = store.lock().unwrap();
    assert_eq!(s.ranked(&f, 0, NOW).unwrap().len(), 1);
    assert_eq!(s.ranked(&Filter::default(), 0, NOW).unwrap().len(), 0);
}

#[test]
fn search_matches_all_words_literally() {
    let mut s = Store::in_memory().unwrap();
    s.upsert(
        &[
            raw("1", "Claude writes Rust", Some("https://a.com/1"), 5),
            raw("2", "Claude writes Go", Some("https://a.com/2"), 5),
            raw("3", "100% AI", Some("https://b.com/3"), 5),
        ],
        NOW,
    )
    .unwrap();
    let n = |q: &str| s.search(q, NOW).unwrap().len();
    assert_eq!((n("rust CLAUDE"), n("claude"), n("a.com"), n("0%"), n("_")), (1, 2, 2, 1, 0));
    assert_eq!((n("  "), n("'; DROP TABLE stories"), n("claude")), (0, 0, 2));
}

/// Dữ liệu tạo bởi phiên bản đầu tiên phải còn nguyên sau khi nâng cấp.
#[test]
fn migrates_version_one_database() {
    let path = std::env::temp_dir().join(format!("daily-news-v1-{}.db", std::process::id()));
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(include_str!("schema_v1.sql")).unwrap();
    old.execute_batch(
        "INSERT INTO stories VALUES ('hackernews','1','a.com','AI',NULL,'https://hn/1','x',50,1,100,100);
         INSERT INTO story_state VALUES ('a.com', 5, 6);",
    )
    .unwrap();
    drop(old);
    for _ in 0..2 {
        let s = Store::open(&path).unwrap();
        let story = s.story("a.com", 200).unwrap().unwrap();
        assert!(story.read && !story.dismissed && story.saved_at.is_none());
        s.set_saved("a.com", true, 9).unwrap();
        assert_eq!(s.saved(200).unwrap().len(), 1);
        s.set_saved("a.com", false, 9).unwrap();
    }
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
    }
}

#[tokio::test]
async fn each_source_keeps_its_own_pace() {
    let store = Mutex::new(Store::in_memory().unwrap());
    let (src, log) = fake(Some(vec![]));
    let f = Filter::default();
    let calls = |l: &Log| l.lock().unwrap().len();
    assert!(sync::run(&store, &src, &f, NOW, false).await.unwrap().first_run);
    let r = sync::run(&store, &src, &f, NOW + 300, false).await.unwrap();
    assert!(r.ran.is_empty() && !r.first_run && calls(&log) == 1);
    sync::run(&store, &src, &f, NOW + 30, true).await.unwrap();
    assert_eq!(calls(&log), 1, "bấm liên tục không dội vào nguồn");
    sync::run(&store, &src, &f, NOW + 300, true).await.unwrap();
    assert_eq!(calls(&log), 2);
}

#[tokio::test]
async fn one_broken_source_does_not_stop_the_rest() {
    struct Other;
    #[async_trait]
    impl Source for Other {
        fn id(&self) -> String {
            "other".into()
        }
        fn interval(&self) -> i64 {
            600
        }
        async fn fetch(&self, _: FetchWindow) -> Result<Vec<RawStory>> {
            Ok(vec![RawStory { source: "other".into(), trusted: true, ..raw("9", "Quarterly update", None, 1) }])
        }
    }
    let store = Mutex::new(Store::in_memory().unwrap());
    let (mut src, _) = fake(None);
    src.push(Box::new(Other));
    let r = sync::run(&store, &src, &Filter::default(), NOW, false).await.unwrap();
    assert_eq!((r.added, r.new_sources), (1, vec!["other".to_string()]));
    assert_eq!(r.errors, [("fake".to_string(), "mất mạng".to_string())]);
}

#[test]
fn same_link_from_two_sources_becomes_one_story() {
    let mut s = Store::in_memory().unwrap();
    let url = Some("https://mistral.ai/news/x");
    let hn = RawStory { source: "hackernews".into(), origin: "Hacker News".into(), ..raw("1", "Mistral X", url, 5) };
    let rss = RawStory {
        source: "rss:m".into(),
        origin: "Mistral".into(),
        discussion_url: String::new(),
        base: 60,
        trusted: true,
        ..raw("2", "X", Some("https://mistral.ai/news/x/"), 0)
    };
    s.upsert(&[rss, hn], NOW).unwrap();
    let v = s.ranked(&Filter::default(), 0, NOW).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].origin.as_str(), v[0].points, v[0].strength), ("Hacker News", 5, 60));
    assert_eq!(v[0].origins, ["Hacker News", "Mistral"]);
    assert_eq!(s.links("mistral.ai/news/x").unwrap().unwrap().1.as_deref(), Some("https://hn/1"));

    // Tắt Hacker News thì chỉ còn bản RSS.
    let only = Filter::default().from_sources(["rss:m".to_string()].into());
    let v = s.ranked(&only, 0, NOW).unwrap();
    assert_eq!((v[0].origins.len(), v[0].origin.as_str()), (1, "Mistral"));
}
