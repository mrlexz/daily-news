//! Daily Deck: mỗi ngày một xấp thẻ cố định, xem hết là xong.

use crate::settings::Settings;
use crate::store::{Store, Story};
use crate::taste::{self, Taste};
use crate::Result;
use chrono::{Days, Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;
use std::collections::HashSet;

pub const SIZE: usize = 12;
/// Rộng hơn một ngày để tin lớn chiều hôm trước không bị lọt.
const WINDOW: i64 = 2 * 86400;
const MIN_STRENGTH: i64 = 10;
/// Thức khuya tới 4h sáng vẫn tính là ngày hôm trước.
const DAY_STARTS_AT: i64 = 4;

#[derive(Debug, Clone, Serialize)]
pub struct Card {
    #[serde(flatten)]
    pub story: Story,
    /// `None` là chưa xem, `true` là đã lưu, `false` là bỏ qua.
    pub decision: Option<bool>,
    /// Các mốc (thời điểm, điểm) để vẽ đường tăng điểm.
    pub history: Vec<(i64, i64)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayMark {
    pub day: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Deck {
    pub cards: Vec<Card>,
    pub streak: usize,
    /// Bảy ngày gần nhất, hôm nay ở cuối.
    pub week: Vec<DayMark>,
}

pub fn day_of(local: NaiveDateTime) -> NaiveDate {
    (local - Duration::hours(DAY_STARTS_AT)).date()
}

/// Số thẻ chưa xem hôm nay, `None` nếu chưa mở deck. Không tạo thẻ: xấp thẻ chỉ được chốt
/// khi người dùng thật sự mở, để có cả tin buổi sáng.
pub fn remaining(store: &Store, local: NaiveDateTime) -> Result<Option<usize>> {
    let entries = store.deck_entries(&day_of(local).to_string())?;
    Ok((!entries.is_empty()).then(|| entries.iter().filter(|(_, d)| d.is_none()).count()))
}

fn candidates(store: &Store, settings: &Settings, now: i64, n: usize) -> Result<Vec<String>> {
    let used: HashSet<String> = store.deck_keys()?;
    let fresh = taste::ranked(store, settings, now - WINDOW, now)?
        .into_iter()
        .filter(|s| s.strength >= MIN_STRENGTH && !s.read && !s.dismissed && s.saved_at.is_none())
        .filter(|s| !used.contains(&s.key))
        .collect();
    Ok(pick(fresh, n))
}

/// Các thẻ người dùng sắp xem: thẻ còn lại hôm nay, hoặc những tin sẽ vào xấp nếu mở ngay bây giờ.
/// Không chốt xấp thẻ.
pub fn upcoming(store: &Store, settings: &Settings, now: i64, local: NaiveDateTime) -> Result<Vec<String>> {
    let entries = store.deck_entries(&day_of(local).to_string())?;
    if entries.is_empty() {
        return candidates(store, settings, now, SIZE);
    }
    Ok(entries.into_iter().filter(|(_, d)| d.is_none()).map(|(k, _)| k).collect())
}

/// Lấy xấp thẻ hôm nay, bổ sung cho đủ nếu chưa xem hết.
pub fn today(store: &mut Store, settings: &Settings, now: i64, local: NaiveDateTime) -> Result<Deck> {
    let date = day_of(local);
    let day = date.to_string();
    store.prune_deck(&day)?;
    let entries = store.deck_entries(&day)?;
    let complete = !entries.is_empty() && entries.iter().all(|(_, d)| d.is_some());
    if entries.len() < SIZE && !complete {
        let fresh = candidates(store, settings, now, SIZE - entries.len())?;
        store.add_to_deck(&day, &fresh)?;
    }

    let taste = Taste::load(store, settings, now)?;
    let mut cards = vec![];
    for (key, decision) in store.deck_entries(&day)? {
        if let Some(mut story) = store.story(&key, now)? {
            taste.apply(&mut story);
            let history = store.history(&story, now)?;
            cards.push(Card { story, decision, history });
        }
    }
    let done = store.finished_days()?;
    let week = (0..7)
        .rev()
        .filter_map(|n| date.checked_sub_days(Days::new(n)))
        .map(|d| DayMark { done: done.contains(&d.to_string()), day: d.to_string() })
        .collect();
    Ok(Deck { cards, streak: streak(&done, date), week })
}

/// Phần lớn thẻ theo sở thích, vài thẻ cuối theo độ nóng thuần túy để không bị nhốt trong gu cũ.
/// `stories` đã xếp theo sở thích.
fn pick(mut stories: Vec<Story>, n: usize) -> Vec<String> {
    let personal = (n - n / 6).min(stories.len());
    let mut rest = stories.split_off(personal);
    rest.sort_by(|a, b| b.heat.total_cmp(&a.heat));
    stories.into_iter().chain(rest).take(n).map(|s| s.key).collect()
}

/// Số ngày liên tiếp đã xem hết. Hôm nay chưa xong thì chưa làm đứt chuỗi.
fn streak(done: &HashSet<String>, today: NaiveDate) -> usize {
    let has = |d: NaiveDate| done.contains(&d.to_string());
    let mut day = if has(today) { Some(today) } else { today.pred_opt() };
    let mut n = 0;
    while let Some(d) = day.filter(|d| has(*d)) {
        n += 1;
        day = d.pred_opt();
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::RawStory;

    const NOW: i64 = 1_000_000;

    fn at(day: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, 0, 0).unwrap()
    }
    fn raw(i: i64) -> RawStory {
        RawStory {
            source: "hackernews".into(),
            external_id: i.to_string(),
            title: format!("LLM {i}"),
            url: Some(format!("https://a.com/{i}")),
            discussion_url: String::new(),
            author: String::new(),
            points: 100 + i,
            comments: 0,
            created_at: NOW - 3600,
            ..Default::default()
        }
    }
    fn store(n: i64) -> Store {
        let mut s = Store::in_memory().unwrap();
        s.upsert(&(0..n).map(raw).collect::<Vec<_>>(), NOW).unwrap();
        s
    }
    fn keys(d: &Deck) -> Vec<String> {
        d.cards.iter().map(|c| c.story.key.clone()).collect()
    }

    #[test]
    fn deck_is_fixed_for_the_day_and_never_repeats() {
        let mut s = store(20);
        let f = Settings::default();
        assert_eq!(remaining(&s, at(23, 9)).unwrap(), None);
        let first = today(&mut s, &f, NOW, at(23, 9)).unwrap();
        assert_eq!(first.cards.len(), SIZE);
        assert_eq!(remaining(&s, at(23, 9)).unwrap(), Some(SIZE));
        s.upsert(&[RawStory { points: 9999, ..raw(99) }], NOW + 60).unwrap();
        assert_eq!(keys(&today(&mut s, &f, NOW + 60, at(23, 20)).unwrap()), keys(&first));
        // 2h sáng vẫn là xấp cũ, 5h sáng là xấp mới không trùng thẻ.
        assert_eq!(keys(&today(&mut s, &f, NOW + 60, at(24, 2)).unwrap()), keys(&first));
        let next = today(&mut s, &f, NOW + 60, at(24, 5)).unwrap();
        assert_eq!(next.cards.len(), 9);
        assert!(keys(&next).iter().all(|k| !keys(&first).contains(k)));
    }

    #[test]
    fn upcoming_does_not_fix_the_deck() {
        let mut s = store(20);
        let f = Settings::default();
        let next = upcoming(&s, &f, NOW, at(23, 9)).unwrap();
        assert_eq!(next.len(), SIZE);
        assert_eq!(remaining(&s, at(23, 9)).unwrap(), None);
        assert_eq!(keys(&today(&mut s, &f, NOW, at(23, 9)).unwrap()), next);
        s.decide("2026-12-23", &next[0], true, NOW).unwrap();
        assert_eq!(upcoming(&s, &f, NOW, at(23, 9)).unwrap(), next[1..]);
    }

    #[test]
    fn summaries_are_kept_and_errors_retried_later() {
        let s = store(1);
        let key = "a.com/0";
        assert!(s.needs_summary(key, NOW).unwrap());
        s.set_summary(key, Err("lỗi"), NOW).unwrap();
        assert!(!s.needs_summary(key, NOW + 3600).unwrap());
        assert!(s.needs_summary(key, NOW + 7 * 3600).unwrap());
        assert_eq!(s.story(key, NOW).unwrap().unwrap().summary_error.as_deref(), Some("lỗi"));
        s.set_summary(key, Ok("tóm tắt"), NOW).unwrap();
        let story = s.story(key, NOW).unwrap().unwrap();
        assert_eq!((story.summary.as_deref(), story.summary_error), (Some("tóm tắt"), None));
        assert!(!s.needs_summary(key, NOW + 90 * 86400).unwrap());
        assert_eq!(s.summaries_since(NOW - 1).unwrap(), 1);
    }

    #[test]
    fn keeps_room_for_big_news_outside_taste() {
        let s = |k: &str, heat, score| Story { key: k.into(), heat, score, ..Default::default() };
        let mut v: Vec<Story> = (0..14).map(|i| s(&format!("a{i}"), 1.0, 50.0 - i as f64)).collect();
        v.push(s("big", 90.0, 2.0));
        let got = pick(v, 12);
        assert_eq!((got.len(), got[10].as_str()), (12, "big"));
        assert_eq!(pick(vec![s("x", 1.0, 1.0)], 12), ["x"]);
    }

    #[test]
    fn tops_up_until_finished() {
        let mut s = store(2);
        let f = Settings::default();
        assert_eq!(today(&mut s, &f, NOW, at(23, 9)).unwrap().cards.len(), 2);
        s.upsert(&[raw(5)], NOW).unwrap();
        let d = today(&mut s, &f, NOW, at(23, 9)).unwrap();
        assert_eq!(d.cards.len(), 3);
        for k in keys(&d) {
            s.decide("2026-12-23", &k, true, NOW).unwrap();
        }
        s.upsert(&[raw(6)], NOW).unwrap();
        let d = today(&mut s, &f, NOW, at(23, 9)).unwrap();
        assert_eq!((d.cards.len(), d.streak), (3, 1));
        assert!(d.week[6].done && !d.week[5].done);
    }

    #[test]
    fn empty_day_is_not_finished() {
        let mut s = store(0);
        let d = today(&mut s, &Settings::default(), NOW, at(23, 9)).unwrap();
        assert_eq!((d.cards.len(), d.streak, d.week.len()), (0, 0, 7));
    }

    #[test]
    fn decisions_save_dismiss_and_undo() {
        let mut s = store(3);
        let day = "2026-12-23";
        let d = today(&mut s, &Settings::default(), NOW, at(23, 9)).unwrap();
        let k = keys(&d);
        s.decide(day, &k[0], true, NOW).unwrap();
        s.decide(day, &k[1], false, NOW).unwrap();
        assert_eq!(s.saved(NOW).unwrap().len(), 1);
        assert!(s.story(&k[1], NOW).unwrap().unwrap().dismissed);

        assert_eq!(s.undo(day).unwrap().as_deref(), Some(k[1].as_str()));
        assert!(!s.story(&k[1], NOW).unwrap().unwrap().dismissed);
        assert_eq!(s.undo(day).unwrap().as_deref(), Some(k[0].as_str()));
        assert!(s.saved(NOW).unwrap().is_empty());
        assert_eq!(s.undo(day).unwrap(), None);
        // Thẻ không thuộc xấp hôm nay thì không ghi gì.
        assert!(s.decide(day, "nope", true, NOW).is_err());
    }

    #[test]
    fn card_whose_story_vanished_does_not_block_finishing() {
        let mut s = store(1);
        let f = Settings::default();
        today(&mut s, &f, NOW, at(23, 9)).unwrap();
        // HN sửa link: story_key đổi theo.
        s.upsert(&[RawStory { url: Some("https://b.com/new".into()), ..raw(0) }], NOW).unwrap();
        assert_eq!(keys(&today(&mut s, &f, NOW, at(23, 9)).unwrap()), ["b.com/new"]);
    }

    #[test]
    fn streak_counts_back_from_today_or_yesterday() {
        let done = |d: &[&str]| d.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        let t = at(23, 9).date();
        assert_eq!(streak(&done(&["2026-12-23", "2026-12-22", "2026-12-20"]), t), 2);
        assert_eq!(streak(&done(&["2026-12-22", "2026-12-21"]), t), 2);
        assert_eq!(streak(&done(&["2026-12-21"]), t), 0);
    }

    #[test]
    fn history_starts_at_posting_and_ends_now() {
        let mut s = store(1);
        s.upsert(&[RawStory { points: 150, ..raw(0) }], NOW + 600).unwrap();
        let d = today(&mut s, &Settings::default(), NOW + 900, at(23, 9)).unwrap();
        assert_eq!(d.cards[0].history, [(NOW - 3600, 1), (NOW, 100), (NOW + 600, 150), (NOW + 900, 150)]);
    }
}
