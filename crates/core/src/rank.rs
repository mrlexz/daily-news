/// Độ "nóng": điểm + bình luận + đà tăng, giảm dần theo tuổi.
/// Số mũ 0.8 nhẹ hơn trang chủ HN để tin lớn còn trụ được cả ngày.
pub fn heat(points: i64, comments: i64, velocity: f64, age_secs: i64) -> f64 {
    let age_h = age_secs.max(0) as f64 / 3600.0;
    let base = (points - 1).max(0) as f64 + 0.3 * comments.max(0) as f64 + 2.0 * velocity.max(0.0);
    base / (age_h + 2.0).powf(0.8)
}

/// Điểm tăng mỗi giờ. `earlier` là mốc (thời điểm, điểm) cũ nhất trong cửa sổ quan sát.
pub fn velocity(points: i64, now: i64, earlier: Option<(i64, i64)>) -> f64 {
    match earlier {
        // Tối thiểu nửa giờ để vài điểm trong vài phút không thành số khổng lồ.
        Some((at, p)) => (points - p).max(0) as f64 / ((now - at) as f64 / 3600.0).max(0.5),
        None => 0.0,
    }
}

/// Quy số gốc của từng nguồn về thang điểm Hacker News để so sánh được với nhau.
/// Ước lượng theo mức điển hình: bài đầu bảng Papers mỗi ngày khoảng 50 lượt thích,
/// repo mới nổi khoảng 500 sao.
pub fn strength(source: &str, points: i64, base: i64) -> i64 {
    let p = points.max(0);
    base + match source {
        "papers" => p * 3,
        // Căn bậc hai: sao tăng rất nhanh và có thể mua được, nên càng nhiều càng ít giá trị thêm.
        "github" => ((p as f64).sqrt() * 5.0) as i64,
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_orders_sensibly() {
        assert!(heat(200, 50, 0.0, 3600) > heat(20, 5, 0.0, 3600));
        assert!(heat(100, 0, 0.0, 3600) > heat(100, 0, 0.0, 20 * 3600));
        assert!(heat(50, 0, 60.0, 3600) > heat(50, 0, 0.0, 3600));
        assert!(heat(900, 300, 0.0, 20 * 3600) > heat(15, 2, 0.0, 600));
    }

    #[test]
    fn sources_land_on_a_comparable_scale() {
        assert_eq!(strength("hackernews", 120, 0), 120);
        assert_eq!(strength("rss:x", 0, 60), 60);
        for (s, p) in [("papers", 50), ("github", 500)] {
            assert!((100..200).contains(&strength(s, p, 0)), "{s}");
        }
        assert!(strength("github", 20_000, 0) < 1200);
    }

    #[test]
    fn velocity_is_bounded_and_non_negative() {
        assert_eq!(velocity(40, 7200, Some((0, 20))), 10.0);
        assert_eq!(velocity(25, 60, Some((0, 20))), 10.0);
        assert_eq!(velocity(10, 7200, Some((0, 20))), 0.0);
        assert_eq!(velocity(10, 7200, None), 0.0);
    }
}
