use crate::source::RawStory;
use crate::filter::Filter;
use crate::topic::{self, Topic};
use crate::{rank, urls, Error, Result};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, ToSql};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Cửa sổ dùng để tính đà tăng điểm.
const VELOCITY_WINDOW: i64 = 3 * 3600;
const SNAPSHOT_TTL: i64 = 3 * 86400;

const SCHEMA_V1: &str = "
CREATE TABLE stories (
  source TEXT NOT NULL,
  external_id TEXT NOT NULL,
  story_key TEXT NOT NULL,
  title TEXT NOT NULL,
  url TEXT,
  discussion_url TEXT NOT NULL,
  author TEXT NOT NULL,
  points INTEGER NOT NULL,
  comments INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  first_seen_at INTEGER NOT NULL,
  PRIMARY KEY (source, external_id)
);
CREATE INDEX stories_created ON stories(created_at);
CREATE INDEX stories_key ON stories(story_key);
CREATE TABLE snapshots (
  source TEXT NOT NULL,
  external_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  points INTEGER NOT NULL,
  PRIMARY KEY (source, external_id, at)
);
CREATE INDEX snapshots_at ON snapshots(at);
CREATE TABLE story_state (
  story_key TEXT PRIMARY KEY,
  read_at INTEGER,
  notified_at INTEGER
);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
PRAGMA user_version = 1;
";

const SCHEMA_V2: &str = "
ALTER TABLE story_state ADD COLUMN saved_at INTEGER;
ALTER TABLE story_state ADD COLUMN dismissed_at INTEGER;
CREATE TABLE deck (
  day TEXT NOT NULL,
  story_key TEXT NOT NULL,
  position INTEGER NOT NULL,
  saved INTEGER,
  decided_seq INTEGER,
  PRIMARY KEY (day, story_key)
);
PRAGMA user_version = 2;
";

const SCHEMA_V3: &str = "
ALTER TABLE stories ADD COLUMN origin TEXT NOT NULL DEFAULT 'Hacker News';
ALTER TABLE stories ADD COLUMN base INTEGER NOT NULL DEFAULT 0;
ALTER TABLE stories ADD COLUMN trusted INTEGER NOT NULL DEFAULT 0;
PRAGMA user_version = 3;
";

/// `text` hoặc `error` có giá trị, không bao giờ cả hai.
const SCHEMA_V4: &str = "
CREATE TABLE summaries (
  story_key TEXT PRIMARY KEY,
  text TEXT,
  error TEXT,
  at INTEGER NOT NULL
);
PRAGMA user_version = 4;
";

const MIGRATIONS: &[&str] = &[SCHEMA_V1, SCHEMA_V2, SCHEMA_V3, SCHEMA_V4];
/// Bài lỗi được tự thử lại sau chừng này.
const SUMMARY_RETRY: i64 = 6 * 3600;
const SEARCH_LIMIT: usize = 100;

/// Một tin đã gộp trùng, sẵn sàng để hiển thị.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    pub key: String,
    pub source: String,
    /// Tên nguồn đang hiển thị, và mọi nguồn cùng đăng tin này.
    pub origin: String,
    pub origins: Vec<String>,
    pub title: String,
    pub url: Option<String>,
    pub domain: Option<String>,
    pub discussion_url: String,
    /// Số gốc của nguồn: điểm, lượt thích hoặc sao.
    pub points: i64,
    /// Quy về thang điểm Hacker News, dùng để so giữa các nguồn.
    pub strength: i64,
    pub comments: i64,
    pub created_at: i64,
    pub velocity: f64,
    pub heat: f64,
    /// `heat` nhân với sở thích; bằng 0 cho tới khi `Taste::apply` chạy.
    pub score: f64,
    /// Vì sao tin này ở đây, quan trọng nhất trước.
    pub reasons: Vec<String>,
    pub topic: Topic,
    pub names: Vec<&'static str>,
    pub read: bool,
    pub dismissed: bool,
    pub saved_at: Option<i64>,
    #[serde(skip)]
    pub notified: bool,
    /// Tóm tắt tiếng Việt, hoặc lý do không tóm tắt được.
    pub summary: Option<String>,
    pub summary_error: Option<String>,
    #[serde(skip)]
    pub trusted: bool,
    #[serde(skip)]
    pub external_id: String,
}

/// Gộp hai bản của cùng một tin. Bản có điểm thật đứng trước, vì nó cho biết nhiều hơn RSS.
fn merge(a: Story, b: Story) -> Story {
    let rank = |s: &Story| (s.points > 0, s.strength);
    let (mut main, other) = if rank(&b) > rank(&a) { (b, a) } else { (a, b) };
    if other.strength > main.strength {
        // Giữ độ nóng của bản mạnh hơn, chỉ mượn phần hiển thị.
        main.strength = other.strength;
        main.heat = main.heat.max(other.heat);
    }
    if main.discussion_url.is_empty() {
        main.discussion_url = other.discussion_url;
        main.comments = other.comments;
    }
    for o in other.origins {
        if !main.origins.contains(&o) {
            main.origins.push(o);
        }
    }
    main
}

impl Story {
    /// Mức độ chú ý, nói bằng đơn vị của chính nguồn đó.
    pub fn measure(&self) -> String {
        match self.source.as_str() {
            "hackernews" => format!("{} điểm, {} bình luận trên Hacker News", self.points, self.comments),
            "papers" => format!("{} lượt thích trên Hugging Face Papers", self.points),
            "github" => format!("{} sao trên GitHub", self.points),
            _ => format!("Bài mới từ {}", self.origin),
        }
    }
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for sql in MIGRATIONS.iter().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    /// Ghi các bài (đã qua bộ lọc). Trả về số bài lần đầu thấy.
    pub fn upsert(&mut self, stories: &[RawStory], now: i64) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut added = 0;
        {
            let mut old = tx.prepare("SELECT points FROM stories WHERE source = ?1 AND external_id = ?2")?;
            let mut put = tx.prepare(
                "INSERT INTO stories (source, external_id, story_key, title, url, discussion_url, author, points,
                   comments, created_at, first_seen_at, origin, base, trusted)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
                 ON CONFLICT(source, external_id) DO UPDATE SET
                   story_key = excluded.story_key, title = excluded.title, url = excluded.url,
                   points = excluded.points, comments = excluded.comments,
                   origin = excluded.origin, base = excluded.base, trusted = excluded.trusted",
            )?;
            let mut snap = tx.prepare("INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3,?4)")?;
            for s in stories {
                let prev: Option<i64> = old.query_row([&s.source, &s.external_id], |r| r.get(0)).optional()?;
                let key = urls::canonical_key(s.url.as_deref(), &s.source, &s.external_id);
                put.execute(params![
                    s.source, s.external_id, key, s.title, s.url, s.discussion_url, s.author,
                    s.points, s.comments, s.created_at, now, s.origin, s.base, s.trusted
                ])?;
                added += prev.is_none() as usize;
                if prev != Some(s.points) {
                    snap.execute(params![s.source, s.external_id, now, s.points])?;
                }
            }
        }
        tx.execute("DELETE FROM snapshots WHERE at < ?1", [now - SNAPSHOT_TTL])?;
        tx.commit()?;
        Ok(added)
    }

    /// Các tin đăng từ `since` hợp bộ lọc, đã gộp trùng, nóng nhất trước.
    pub fn ranked(&self, filter: &Filter, since: i64, now: i64) -> Result<Vec<Story>> {
        // Lọc trước khi gộp, để nguồn đã tắt không lọt vào qua bản trùng.
        let keep = |s: &Story| filter.allows_source(&s.source) && filter.accepts(&s.title, s.url.as_deref(), s.trusted);
        let mut out = self.select_where("s.created_at >= ?2", &[&since], now, &keep)?;
        out.sort_by(|a, b| b.heat.total_cmp(&a.heat).then_with(|| a.key.cmp(&b.key)));
        Ok(out)
    }

    pub fn story(&self, key: &str, now: i64) -> Result<Option<Story>> {
        Ok(self.select("s.story_key = ?2", &[&key], now)?.pop())
    }

    /// Tin người dùng đã lưu, đọc hoặc bỏ qua sau `since`.
    pub fn interacted(&self, since: i64, now: i64) -> Result<Vec<Story>> {
        self.select("st.saved_at > ?2 OR st.read_at > ?2 OR st.dismissed_at > ?2", &[&since], now)
    }

    /// Tin đã lưu, mới lưu trước.
    pub fn saved(&self, now: i64) -> Result<Vec<Story>> {
        let mut out = self.select("st.saved_at IS NOT NULL", &[], now)?;
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| a.key.cmp(&b.key)));
        Ok(out)
    }

    /// Tìm trong mọi tin từng lấy về: tiêu đề hoặc link phải chứa đủ các từ. Mới nhất trước.
    pub fn search(&self, query: &str, now: i64) -> Result<Vec<Story>> {
        let words: Vec<String> = query
            .split_whitespace()
            .take(8)
            .map(|w| format!("%{}%", w.replace('\\', r"\\").replace('%', r"\%").replace('_', r"\_")))
            .collect();
        if words.is_empty() {
            return Ok(vec![]);
        }
        let clause = (0..words.len())
            .map(|i| format!(r"(s.title LIKE ?{0} ESCAPE '\' OR s.story_key LIKE ?{0} ESCAPE '\')", i + 2))
            .collect::<Vec<_>>()
            .join(" AND ");
        let params: Vec<&dyn ToSql> = words.iter().map(|w| w as &dyn ToSql).collect();
        let mut out = self.select(&clause, &params, now)?;
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.key.cmp(&b.key)));
        out.truncate(SEARCH_LIMIT);
        Ok(out)
    }

    fn select(&self, clause: &str, params: &[&dyn ToSql], now: i64) -> Result<Vec<Story>> {
        self.select_where(clause, params, now, &|_| true)
    }

    /// `clause` là SQL nội bộ, không bao giờ chứa dữ liệu người dùng; tham số bắt đầu từ `?2`.
    /// Bài cùng khóa được gộp. Thứ tự trả về không xác định.
    fn select_where(&self, clause: &str, params: &[&dyn ToSql], now: i64, keep: &dyn Fn(&Story) -> bool) -> Result<Vec<Story>> {
        // Mốc so sánh: snapshot mới nhất nằm trước cửa sổ, nếu không có thì snapshot đầu tiên.
        let mut stmt = self.conn.prepare(&format!(
            "SELECT s.story_key, s.source, s.title, s.url, s.discussion_url, s.points, s.comments, s.created_at,
                    st.read_at IS NOT NULL, st.notified_at IS NOT NULL,
                    (SELECT at FROM snapshots p WHERE p.source = s.source AND p.external_id = s.external_id
                       ORDER BY (p.at <= ?1) DESC, CASE WHEN p.at <= ?1 THEN -p.at ELSE p.at END LIMIT 1) AS base_at,
                    (SELECT points FROM snapshots p WHERE p.source = s.source AND p.external_id = s.external_id
                       ORDER BY (p.at <= ?1) DESC, CASE WHEN p.at <= ?1 THEN -p.at ELSE p.at END LIMIT 1),
                    st.dismissed_at IS NOT NULL, st.saved_at, s.external_id,
                    s.origin, s.base, s.trusted, su.text, su.error
             FROM stories s LEFT JOIN story_state st ON st.story_key = s.story_key
                  LEFT JOIN summaries su ON su.story_key = s.story_key
             WHERE {clause}"
        ))?;
        let window_start = now - VELOCITY_WINDOW;
        let first: &dyn ToSql = &window_start;
        let all = std::iter::once(first).chain(params.iter().copied());
        let rows = stmt.query_map(params_from_iter(all), |r| {
            let url: Option<String> = r.get(3)?;
            let (points, comments, created_at) = (r.get(5)?, r.get(6)?, r.get(7)?);
            let base: Option<(i64, i64)> = match (r.get::<_, Option<i64>>(10)?, r.get::<_, Option<i64>>(11)?) {
                // Điểm đứng yên từ trước cửa sổ thì tính như được ghi ngay đầu cửa sổ.
                (Some(at), Some(p)) => Some((at.max(window_start), p)),
                _ => None,
            };
            let source: String = r.get(1)?;
            let floor: i64 = r.get(16)?;
            let strength = rank::strength(&source, points, floor);
            let velocity = rank::velocity(points, now, base);
            let pace = rank::velocity(strength, now, base.map(|(at, p)| (at, rank::strength(&source, p, floor))));
            let origin: String = r.get(15)?;
            let title: String = r.get(2)?;
            Ok(Story {
                key: r.get(0)?,
                source,
                origins: vec![origin.clone()],
                origin,
                strength,
                trusted: r.get(17)?,
                topic: topic::classify(&title, url.as_deref()),
                names: topic::names(&title),
                title,
                score: 0.0,
                reasons: vec![],
                domain: url.as_deref().and_then(urls::domain),
                url,
                discussion_url: r.get(4)?,
                points,
                comments,
                created_at,
                velocity,
                heat: rank::heat(strength, comments, pace, now - created_at),
                read: r.get(8)?,
                notified: r.get(9)?,
                dismissed: r.get(12)?,
                saved_at: r.get(13)?,
                external_id: r.get(14)?,
                summary: r.get(18)?,
                summary_error: r.get(19)?,
            })
        })?;

        let mut best: HashMap<String, Story> = HashMap::new();
        for story in rows {
            let story = story?;
            if !keep(&story) {
                continue;
            }
            let merged = match best.remove(&story.key) {
                Some(other) => merge(other, story),
                None => story,
            };
            best.insert(merged.key.clone(), merged);
        }
        Ok(best.into_values().collect())
    }

    /// Link bài viết và link thảo luận (nếu có) của bản nhiều điểm nhất.
    pub fn links(&self, key: &str) -> Result<Option<(Option<String>, Option<String>)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT url, NULLIF(discussion_url, '') FROM stories WHERE story_key = ?1 ORDER BY points DESC")?;
        let rows: Vec<(Option<String>, Option<String>)> =
            stmt.query_map([key], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        if rows.is_empty() {
            return Ok(None);
        }
        let url = rows.iter().find_map(|r| r.0.clone());
        let thread = rows.iter().find_map(|r| r.1.clone());
        Ok(Some((url, thread)))
    }

    pub fn set_summary(&self, key: &str, result: std::result::Result<&str, &str>, now: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO summaries (story_key, text, error, at) VALUES (?1, ?2, ?3, ?4)",
            params![key, result.ok(), result.err(), now],
        )?;
        Ok(())
    }

    /// Chưa tóm tắt, hoặc lần trước lỗi đã lâu.
    pub fn needs_summary(&self, key: &str, now: i64) -> Result<bool> {
        let settled: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM summaries WHERE story_key = ?1 AND (text IS NOT NULL OR at > ?2))",
            params![key, now - SUMMARY_RETRY],
            |r| r.get(0),
        )?;
        Ok(!settled)
    }

    pub fn summaries_since(&self, at: i64) -> Result<usize> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM summaries WHERE at > ?1", [at], |r| r.get::<_, i64>(0))? as usize)
    }

    pub fn mark_read(&self, key: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO story_state (story_key, read_at) VALUES (?1, ?2)
             ON CONFLICT(story_key) DO UPDATE SET read_at = COALESCE(read_at, excluded.read_at)",
            params![key, now],
        )?;
        Ok(())
    }

    pub fn set_saved(&self, key: &str, saved: bool, now: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO story_state (story_key, saved_at) VALUES (?1, ?2)
             ON CONFLICT(story_key) DO UPDATE SET saved_at = excluded.saved_at",
            params![key, saved.then_some(now)],
        )?;
        Ok(())
    }

    #[cfg(test)]
    pub fn set_dismissed(&self, key: &str, now: i64) -> Result<()> {
        self.conn.execute("INSERT INTO story_state (story_key, dismissed_at) VALUES (?1, ?2)", params![key, now])?;
        Ok(())
    }

    /// Đường tăng điểm: từ lúc đăng (HN luôn bắt đầu ở 1 điểm) hoặc lần đầu thấy, tới hiện tại.
    pub fn history(&self, story: &Story, now: i64) -> Result<Vec<(i64, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT at, points FROM snapshots WHERE source = ?1 AND external_id = ?2 ORDER BY at")?;
        let mut out = vec![];
        if story.source == "hackernews" {
            out.push((story.created_at, 1));
        }
        for row in stmt.query_map([&story.source, &story.external_id], |r| Ok((r.get(0)?, r.get(1)?)))? {
            out.push(row?);
        }
        out.push((now, story.points));
        Ok(out)
    }

    /// Bỏ thẻ chưa xem mà tin không còn, để ngày đó vẫn hoàn thành được.
    pub fn prune_deck(&self, day: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM deck WHERE day = ?1 AND saved IS NULL
             AND NOT EXISTS (SELECT 1 FROM stories s WHERE s.story_key = deck.story_key)",
            [day],
        )?;
        Ok(())
    }

    pub fn deck_entries(&self, day: &str) -> Result<Vec<(String, Option<bool>)>> {
        let mut stmt = self.conn.prepare("SELECT story_key, saved FROM deck WHERE day = ?1 ORDER BY position")?;
        let rows = stmt.query_map([day], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Mọi tin từng nằm trong một xấp thẻ.
    pub fn deck_keys(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT story_key FROM deck")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_to_deck(&mut self, day: &str, keys: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for key in keys {
            tx.execute(
                "INSERT INTO deck (day, story_key, position)
                 VALUES (?1, ?2, (SELECT COALESCE(MAX(position), 0) + 1 FROM deck WHERE day = ?1))",
                [day, key],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Những ngày đã xem hết thẻ.
    pub fn finished_days(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT day FROM deck GROUP BY day HAVING COUNT(saved) = COUNT(*)")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn decide(&mut self, day: &str, key: &str, save: bool, now: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE deck SET saved = ?3,
               decided_seq = (SELECT COALESCE(MAX(decided_seq), 0) + 1 FROM deck WHERE day = ?1)
             WHERE day = ?1 AND story_key = ?2",
            params![day, key, save],
        )?;
        if changed == 0 {
            return Err(Error::Other("Thẻ này không còn trong xấp hôm nay".into()));
        }
        tx.execute(
            "INSERT INTO story_state (story_key, saved_at, dismissed_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(story_key) DO UPDATE SET saved_at = excluded.saved_at, dismissed_at = excluded.dismissed_at",
            params![key, save.then_some(now), (!save).then_some(now)],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Hoàn tác thẻ vừa quyết định gần nhất. Trả về khóa của thẻ đó.
    pub fn undo(&mut self, day: &str) -> Result<Option<String>> {
        let tx = self.conn.transaction()?;
        let key: Option<String> = tx
            .query_row(
                "SELECT story_key FROM deck WHERE day = ?1 AND decided_seq IS NOT NULL ORDER BY decided_seq DESC LIMIT 1",
                [day],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(key) = &key {
            tx.execute(
                "UPDATE deck SET saved = NULL, decided_seq = NULL WHERE day = ?1 AND story_key = ?2",
                [day, key],
            )?;
            tx.execute("UPDATE story_state SET saved_at = NULL, dismissed_at = NULL WHERE story_key = ?1", [key])?;
        }
        tx.commit()?;
        Ok(key)
    }

    pub fn mark_notified(&mut self, keys: &[String], now: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        for key in keys {
            tx.execute(
                "INSERT INTO story_state (story_key, notified_at) VALUES (?1, ?2)
                 ON CONFLICT(story_key) DO UPDATE SET notified_at = COALESCE(notified_at, excluded.notified_at)",
                params![key, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO meta VALUES (?1, ?2)", [key, value])?;
        Ok(())
    }

    pub fn meta_i64(&self, key: &str) -> Result<Option<i64>> {
        Ok(self.meta(key)?.and_then(|v| v.parse().ok()))
    }
}
