//! Quyết định báo tin gì, khi nào. Hàm thuần: không đọc đồng hồ, không chạm hệ thống.

use crate::store::{Store, Story};
use crate::Result;
use chrono::{NaiveDateTime, Timelike};

#[derive(Debug, Clone)]
pub struct Prefs {
    pub paused: bool,
    pub max_per_day: i64,
    /// Khoảng cách tối thiểu giữa hai thông báo (giây), để không dùng hết hạn mức trong buổi sáng.
    pub min_gap: i64,
    /// Yên lặng từ giờ `.0` tới giờ `.1` (giờ địa phương).
    pub quiet: (u32, u32),
    pub min_points: i64,
    /// Bài mới đang tăng nhanh được báo sớm hơn, trước khi đạt `min_points`.
    pub rising_points: i64,
    pub rising_velocity: f64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            paused: false,
            max_per_day: 5,
            min_gap: 3600,
            quiet: (22, 8),
            min_points: 100,
            rising_points: 40,
            rising_velocity: 30.0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    /// Ngày địa phương (YYYY-MM-DD) mà `sent_today` thuộc về.
    pub day: String,
    pub sent_today: i64,
    pub last_sent_at: i64,
    pub digest_day: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    Story { key: String, title: String, body: String },
    Digest { keys: Vec<String>, title: String, body: String },
}

pub fn is_quiet(hour: u32, (from, to): (u32, u32)) -> bool {
    if from <= to {
        (from..to).contains(&hour)
    } else {
        hour >= from || hour < to
    }
}

/// `stories` phải được xếp nóng nhất trước. Trả về tối đa một thông báo mỗi lần gọi.
pub fn plan(stories: &[Story], prefs: &Prefs, hist: &History, now: i64, local: NaiveDateTime) -> Option<Notice> {
    if prefs.paused || is_quiet(local.hour(), prefs.quiet) {
        return None;
    }
    let today = local.date().to_string();
    let mut fresh = stories.iter().filter(|s| !s.read && !s.notified && !s.dismissed && s.saved_at.is_none());

    if hist.digest_day != today {
        let top: Vec<&Story> = fresh.by_ref().take(3).collect();
        if !top.is_empty() {
            return Some(Notice::Digest {
                keys: top.iter().map(|s| s.key.clone()).collect(),
                title: "Bản tin AI hôm nay".into(),
                body: top.iter().map(|s| format!("• {}", s.title)).collect::<Vec<_>>().join("\n"),
            });
        }
    }

    let sent = if hist.day == today { hist.sent_today } else { 0 };
    if sent >= prefs.max_per_day || now - hist.last_sent_at < prefs.min_gap {
        return None;
    }
    fresh
        .find(|s| {
            s.strength >= prefs.min_points || (s.strength >= prefs.rising_points && s.velocity >= prefs.rising_velocity)
        })
        .map(|s| Notice::Story {
            key: s.key.clone(),
            title: s.title.clone(),
            body: s.measure(),
        })
}

pub fn load_history(store: &Store) -> Result<History> {
    Ok(History {
        day: store.meta("notify_day")?.unwrap_or_default(),
        sent_today: store.meta_i64("notify_sent")?.unwrap_or(0),
        last_sent_at: store.meta_i64("notify_last")?.unwrap_or(0),
        digest_day: store.meta("digest_day")?.unwrap_or_default(),
    })
}

/// Ghi nhận thông báo đã gửi thành công.
pub fn record(store: &mut Store, notice: &Notice, now: i64, local: NaiveDateTime) -> Result<()> {
    let today = local.date().to_string();
    match notice {
        Notice::Digest { keys, .. } => {
            store.mark_notified(keys, now)?;
            store.set_meta("digest_day", &today)?;
        }
        Notice::Story { key, .. } => {
            let hist = load_history(store)?;
            let sent = if hist.day == today { hist.sent_today } else { 0 };
            store.mark_notified(std::slice::from_ref(key), now)?;
            store.set_meta("notify_day", &today)?;
            store.set_meta("notify_sent", &(sent + 1).to_string())?;
        }
    }
    // Bản tin cũng tính vào khoảng cách, để không có hai thông báo liền nhau.
    store.set_meta("notify_last", &now.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn story(key: &str, points: i64, velocity: f64) -> Story {
        Story { key: key.into(), title: key.into(), points, strength: points, velocity, ..Default::default() }
    }
    fn at(h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(h, 0, 0).unwrap()
    }
    fn digested() -> History {
        History { digest_day: "2026-12-23".into(), ..Default::default() }
    }
    const NOW: i64 = 1_000_000;

    #[test]
    fn quiet_hours_wrap_midnight() {
        for (h, q) in [(21, false), (22, true), (3, true), (7, true), (8, false)] {
            assert_eq!(is_quiet(h, (22, 8)), q, "{h}h");
        }
        assert!(is_quiet(13, (12, 14)) && !is_quiet(14, (12, 14)));
        assert!(!is_quiet(5, (0, 0)));
    }

    #[test]
    fn silent_when_paused_or_quiet() {
        let s = [story("a", 500, 0.0)];
        let p = Prefs { paused: true, ..Default::default() };
        assert_eq!(plan(&s, &p, &digested(), NOW, at(12)), None);
        assert_eq!(plan(&s, &Prefs::default(), &digested(), NOW, at(23)), None);
    }

    #[test]
    fn digest_comes_first_once_a_day() {
        let s = [story("a", 9, 0.0), story("b", 8, 0.0), story("c", 7, 0.0), story("d", 6, 0.0)];
        match plan(&s, &Prefs::default(), &History::default(), NOW, at(8)) {
            Some(Notice::Digest { keys, .. }) => assert_eq!(keys, ["a", "b", "c"]),
            other => panic!("{other:?}"),
        }
        assert_eq!(plan(&s, &Prefs::default(), &digested(), NOW, at(9)), None);
    }

    #[test]
    fn only_notable_unseen_stories() {
        let mut read = story("read", 900, 0.0);
        read.read = true;
        let mut told = story("told", 900, 0.0);
        told.notified = true;
        let s = [read, told, story("slow", 60, 5.0), story("rising", 45, 40.0), story("big", 150, 0.0)];
        match plan(&s, &Prefs::default(), &digested(), NOW, at(12)) {
            Some(Notice::Story { key, .. }) => assert_eq!(key, "rising"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn respects_cap_and_gap_then_resets() {
        let s = [story("a", 500, 0.0)];
        let p = Prefs::default();
        let full = History { day: "2026-12-23".into(), sent_today: 5, ..digested() };
        assert_eq!(plan(&s, &p, &full, NOW, at(12)), None);
        let yesterday = History { day: "2026-12-22".into(), ..full };
        assert!(plan(&s, &p, &yesterday, NOW, at(12)).is_some());
        let recent = History { last_sent_at: NOW - 60, ..digested() };
        assert_eq!(plan(&s, &p, &recent, NOW, at(12)), None);
    }

    #[test]
    fn record_persists_and_stops_repeats() {
        let mut store = Store::in_memory().unwrap();
        let n = Notice::Story { key: "a".into(), title: String::new(), body: String::new() };
        record(&mut store, &n, NOW, at(12)).unwrap();
        record(&mut store, &n, NOW + 9, at(13)).unwrap();
        let h = load_history(&store).unwrap();
        assert_eq!((h.sent_today, h.last_sent_at), (2, NOW + 9));
    }
}
