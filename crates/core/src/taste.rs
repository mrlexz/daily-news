//! Học sở thích từ những tin đã lưu, đọc và bỏ qua.
//!
//! Tính lại từ đầu mỗi lần thay vì lưu mô hình: hoàn tác có tác dụng ngay,
//! và mọi lý do hiển thị đều là số đếm thật.

use crate::settings::Settings;
use crate::store::{Store, Story};
use crate::topic::Topic;
use crate::Result;
use serde::Serialize;
use std::collections::HashMap;

/// Chỉ nhìn lại chừng này, vì sở thích thay đổi.
const MEMORY: i64 = 90 * 86400;
/// Số tín hiệu "ảo" kéo trọng số về 0 khi còn ít dữ liệu.
const CAUTION: f64 = 4.0;
/// Đủ chừng này tin mới bắt đầu ảnh hưởng tới thứ hạng.
const MIN_EVIDENCE: usize = 3;
const NOTICEABLE: f64 = 0.12;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Feature {
    Topic(Topic),
    Name(&'static str),
    Site(String),
}

impl Feature {
    fn of(s: &Story) -> Vec<Feature> {
        let mut out = vec![Feature::Topic(s.topic)];
        out.extend(s.names.iter().map(|n| Feature::Name(n)));
        out.extend(s.domain.clone().map(Feature::Site));
        out
    }

    fn label(&self) -> String {
        match self {
            Feature::Topic(t) => format!("chủ đề {}", t.label()),
            Feature::Name(n) => n.to_string(),
            Feature::Site(d) => d.clone(),
        }
    }

    fn phrase(&self) -> String {
        match self {
            Feature::Topic(_) => format!("tin thuộc {}", self.label()),
            Feature::Name(n) => format!("tin về {n}"),
            Feature::Site(d) => format!("tin từ {d}"),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Stat {
    liked: usize,
    skipped: usize,
    sum: f64,
    weight: f64,
}

/// Một điều đã học được, để hiện trong Cài đặt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lesson {
    pub label: String,
    pub liked: usize,
    pub skipped: usize,
    /// Dương là được đẩy lên, âm là bị hạ xuống.
    pub weight: f64,
}

#[derive(Debug, Default)]
pub struct Taste {
    stats: HashMap<Feature, Stat>,
    follow: Vec<(String, crate::filter::Filter)>,
}

fn signal(s: &Story) -> f64 {
    match (s.saved_at.is_some(), s.read, s.dismissed) {
        (true, _, _) => 1.0,
        // Đọc xong mới bỏ qua: vẫn là có quan tâm.
        (_, true, true) => 0.2,
        (_, true, false) => 0.5,
        (_, _, true) => -1.0,
        _ => 0.0,
    }
}

impl Taste {
    pub fn load(store: &Store, settings: &Settings, now: i64) -> Result<Self> {
        let follow = settings
            .include
            .iter()
            .map(|w| (w.clone(), crate::filter::Filter::only(w)))
            .collect();
        let past = if settings.personalize {
            store.interacted(settings.learn_since.max(now - MEMORY), now)?
        } else {
            vec![]
        };
        Ok(Self { stats: learn(&past), follow })
    }

    /// Hệ số nhân vào độ nóng, từ 0.5 đến 2. Tin thật lớn vẫn lên được dù không hợp gu.
    fn boost(&self, s: &Story) -> f64 {
        let learned: f64 = Feature::of(s).iter().filter_map(|f| self.stats.get(f)).map(|s| s.weight).sum();
        let followed = if self.followed(s).is_some() { 0.6 } else { 0.0 };
        (learned + followed).clamp(-1.0, 1.0).exp2()
    }

    fn followed(&self, s: &Story) -> Option<&str> {
        self.follow.iter().find(|(_, f)| f.follows(&s.title)).map(|(w, _)| w.as_str())
    }

    fn reasons(&self, s: &Story) -> Vec<String> {
        let mut out = vec![];
        if let Some(w) = self.followed(s) {
            out.push(format!("Bạn đang theo dõi từ “{w}”"));
        }
        let mut known: Vec<(Feature, &Stat)> = Feature::of(s)
            .into_iter()
            .filter_map(|f| self.stats.get(&f).map(|st| (f, st)))
            .filter(|(_, st)| st.weight.abs() >= NOTICEABLE)
            .collect();
        known.sort_by(|a, b| b.1.weight.abs().total_cmp(&a.1.weight.abs()).then_with(|| a.0.label().cmp(&b.0.label())));
        for (f, st) in known.into_iter().take(2) {
            let total = st.liked + st.skipped;
            out.push(if st.weight > 0.0 {
                format!("Bạn đã lưu hoặc đọc {} trên {total} {}", st.liked, f.phrase())
            } else {
                format!("Xếp thấp hơn vì bạn đã bỏ qua {} trên {total} {}", st.skipped, f.phrase())
            });
        }
        if let [a, b, ..] = s.origins.as_slice() {
            out.push(format!("Có trên cả {a} và {b}"));
        }
        if s.velocity >= 10.0 {
            let unit = match s.source.as_str() {
                "papers" => "lượt thích",
                "github" => "sao",
                _ => "điểm",
            };
            out.push(format!("Đang tăng {} {unit} mỗi giờ", s.velocity.round() as i64));
        }
        if out.is_empty() {
            out.push(match s.source.as_str() {
                "hackernews" if s.points >= 100 => "Được nhiều người trên Hacker News bình chọn".into(),
                "hackernews" => "Tin AI mới trên Hacker News".into(),
                _ => s.measure(),
            });
        }
        out
    }

    pub fn apply(&self, s: &mut Story) {
        s.score = s.heat * self.boost(s);
        s.reasons = self.reasons(s);
    }

    /// Những điều ảnh hưởng nhiều nhất tới thứ hạng.
    pub fn lessons(&self) -> Vec<Lesson> {
        let mut out: Vec<Lesson> = self
            .stats
            .iter()
            .filter(|(_, s)| s.weight.abs() >= NOTICEABLE)
            .map(|(f, s)| Lesson { label: f.label(), liked: s.liked, skipped: s.skipped, weight: s.weight })
            .collect();
        out.sort_by(|a, b| b.weight.abs().total_cmp(&a.weight.abs()).then_with(|| a.label.cmp(&b.label)));
        out.truncate(8);
        out
    }
}

fn learn(past: &[Story]) -> HashMap<Feature, Stat> {
    // Trừ đi mức trung bình: ai cũng bỏ qua nhiều hơn lưu, điều đáng học là lệch so với thói quen đó.
    let mean = past.iter().map(signal).sum::<f64>() / (past.len() as f64 + CAUTION);
    let mut stats: HashMap<Feature, Stat> = HashMap::new();
    for s in past {
        for f in Feature::of(s) {
            let st = stats.entry(f).or_default();
            let v = signal(s);
            st.sum += v - mean;
            if v > 0.0 {
                st.liked += 1;
            } else {
                st.skipped += 1;
            }
        }
    }
    for st in stats.values_mut() {
        let n = st.liked + st.skipped;
        // Chưa đủ để giải thích thì cũng chưa được ảnh hưởng tới thứ hạng.
        if n >= MIN_EVIDENCE {
            st.weight = st.sum / (n as f64 + CAUTION);
        }
    }
    stats
}

/// Tin đăng từ `since`, xếp theo độ nóng đã cá nhân hóa.
pub fn ranked(store: &Store, settings: &Settings, since: i64, now: i64) -> Result<Vec<Story>> {
    let taste = Taste::load(store, settings, now)?;
    let mut out = store.ranked(&settings.filter(), since, now)?;
    out.iter_mut().for_each(|s| taste.apply(s));
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::RawStory;

    const NOW: i64 = 100_000_000;

    fn raw(id: &str, title: &str) -> RawStory {
        RawStory {
            source: "hackernews".into(),
            external_id: id.into(),
            title: title.into(),
            url: None,
            discussion_url: String::new(),
            author: String::new(),
            points: 100,
            comments: 0,
            created_at: NOW - 3600,
            ..Default::default()
        }
    }

    /// Lưu 4 tin Mistral, bỏ qua 4 tin OpenAI, rồi có hai tin mới giống hệt nhau về độ nóng.
    fn trained() -> Store {
        let mut s = Store::in_memory().unwrap();
        let mut all = vec![raw("m", "Mistral news AI"), raw("o", "OpenAI news AI"), raw("x", "Rust AI")];
        for i in 0..4 {
            all.push(raw(&format!("m{i}"), &format!("Mistral AI {i}x")));
            all.push(raw(&format!("o{i}"), &format!("OpenAI AI {i}x")));
        }
        s.upsert(&all, NOW).unwrap();
        for i in 0..4 {
            s.set_saved(&format!("hackernews:m{i}"), true, NOW).unwrap();
            s.set_dismissed(&format!("hackernews:o{i}"), NOW).unwrap();
        }
        s
    }
    fn find<'a>(v: &'a [Story], key: &str) -> &'a Story {
        v.iter().find(|s| s.key == key).unwrap()
    }

    #[test]
    fn learns_likes_and_dislikes_with_true_counts() {
        let v = ranked(&trained(), &Settings::default(), 0, NOW).unwrap();
        let (m, o, x) = (find(&v, "hackernews:m"), find(&v, "hackernews:o"), find(&v, "hackernews:x"));
        assert!(m.score > x.score && x.score > o.score);
        assert!(m.score <= m.heat * 2.0 && o.score >= o.heat * 0.5);
        assert!(m.reasons.contains(&"Bạn đã lưu hoặc đọc 4 trên 4 tin về Mistral".to_string()), "{:?}", m.reasons);
        assert!(o.reasons.contains(&"Xếp thấp hơn vì bạn đã bỏ qua 4 trên 4 tin về OpenAI".to_string()));
    }

    #[test]
    fn can_be_disabled_and_forgotten() {
        let s = trained();
        for settings in [
            Settings { personalize: false, ..Default::default() },
            Settings { learn_since: NOW, ..Default::default() },
        ] {
            let v = ranked(&s, &settings, 0, NOW).unwrap();
            assert!(v.iter().all(|s| s.score == s.heat));
            assert!(Taste::load(&s, &settings, NOW).unwrap().lessons().is_empty());
        }
    }

    #[test]
    fn one_click_changes_nothing() {
        let mut s = Store::in_memory().unwrap();
        s.upsert(&[raw("1", "Mistral a AI"), raw("2", "Mistral b AI")], NOW).unwrap();
        s.set_saved("hackernews:1", true, NOW).unwrap();
        let v = ranked(&s, &Settings::default(), 0, NOW).unwrap();
        assert_eq!(find(&v, "hackernews:2").reasons, ["Được nhiều người trên Hacker News bình chọn"]);
        assert_eq!(find(&v, "hackernews:2").score, find(&v, "hackernews:2").heat);
    }

    #[test]
    fn followed_words_rise_and_say_so() {
        let settings = Settings { include: vec!["Rust".into()], personalize: false, ..Default::default() };
        let v = ranked(&trained(), &settings, 0, NOW).unwrap();
        assert_eq!(v[0].key, "hackernews:x");
        assert_eq!(v[0].reasons, ["Bạn đang theo dõi từ “Rust”"]);
    }

    #[test]
    fn lessons_list_strongest_first() {
        let l = Taste::load(&trained(), &Settings::default(), NOW).unwrap().lessons();
        assert!(l.iter().any(|l| l.label == "Mistral" && l.weight > 0.0 && (l.liked, l.skipped) == (4, 0)));
        assert!(l.iter().any(|l| l.label == "OpenAI" && l.weight < 0.0 && (l.liked, l.skipped) == (0, 4)));
        assert!(l.windows(2).all(|w| w[0].weight.abs() >= w[1].weight.abs()));
    }
}
