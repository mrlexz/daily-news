//! Lõi của Daily News: lấy tin, lọc AI, lưu trữ, xếp hạng, quyết định thông báo.
//! Không phụ thuộc Tauri để test được độc lập.

pub mod article;
pub mod deck;
pub mod filter;
pub mod notify;
pub mod rank;
pub mod settings;
pub mod source;
pub mod sources;
pub mod store;
pub mod sync;
pub mod taste;
pub mod topic;
pub mod urls;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("lỗi mạng: {0}")]
    Http(#[from] reqwest::Error),
    #[error("lỗi cơ sở dữ liệu: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
