use crate::Result;
use async_trait::async_trait;

/// Một bài viết thô do nguồn trả về, chưa qua bộ lọc AI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawStory {
    /// Khớp với `Source::id`.
    pub source: String,
    /// Tên nguồn để hiển thị.
    pub origin: String,
    pub external_id: String,
    pub title: String,
    /// `None` với bài không có link ngoài (ví dụ Ask HN).
    pub url: Option<String>,
    /// Rỗng nếu nguồn không có nơi thảo luận.
    pub discussion_url: String,
    pub author: String,
    /// Số gốc của nguồn: điểm, lượt thích, sao. Bằng 0 nếu nguồn không có.
    pub points: i64,
    pub comments: i64,
    /// Unix giây.
    pub created_at: i64,
    /// Độ mạnh khởi điểm cho nguồn không có điểm, theo thang Hacker News.
    pub base: i64,
    /// Nguồn vốn chuyên về AI, khỏi cần lọc theo từ khóa.
    pub trusted: bool,
}

/// Khoảng thời gian cần lấy (unix giây).
#[derive(Debug, Clone, Copy)]
pub struct FetchWindow {
    /// Lấy mọi bài đăng từ thời điểm này.
    pub new_since: i64,
    /// Cập nhật điểm và bình luận cho bài đăng từ thời điểm này.
    pub refresh_since: i64,
}

/// Thêm nguồn mới: implement trait này rồi thêm vào `sources::enabled`.
#[async_trait]
pub trait Source: Send + Sync {
    fn id(&self) -> String;
    /// Số giây giữa hai lần lấy.
    fn interval(&self) -> i64;
    /// Trả về bài mới và bản cập nhật của bài cũ. Trùng lặp được phép, tầng lưu trữ sẽ gộp.
    async fn fetch(&self, window: FetchWindow) -> Result<Vec<RawStory>>;
}
