use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Every failure a plugin can surface, normalised so the UI layer can decide what
/// to show without matching on provider-specific strings.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail")]
pub enum PluginError {
    /// Transport failed before a response existed (DNS, TLS, connection reset).
    #[error("network error: {0}")]
    Network(String),

    /// Response arrived but with a non-success status code.
    #[error("http status {status} for {url}")]
    HttpStatus { status: u16, url: String },

    /// Provider rate limited us; caller should retry after a delay.
    #[error("rate limited, retry after {retry_after_ms:?} ms")]
    RateLimited { retry_after_ms: Option<u64> },

    /// Request exceeded the configured deadline.
    #[error("request timed out: {0}")]
    Timeout(String),

    /// The page or payload did not have the structure we expect.
    #[error("parse error: {0}")]
    Parse(String),

    /// The source knows about the item but has no playable stream for it.
    #[error("no playable stream: {0}")]
    NoStream(String),

    /// Plugin does not implement the requested operation.
    #[error("unsupported capability: {0}")]
    Unsupported(String),

    /// Anything else, kept for diagnostics.
    #[error("internal error: {0}")]
    Internal(String),

    /// Provider-specific "does not exist" (e.g. post deleted).
    #[error("not found: {0}")]
    NotFound(String),

    /// The source needs an authenticated session before this operation can run.
    #[error("login required: {0}")]
    AuthRequired(String),
}

impl PluginError {
    /// Whether retrying the exact same request could plausibly succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            PluginError::Network(_) | PluginError::Timeout(_) | PluginError::RateLimited { .. }
        )
    }

    /// One-line text the UI can drop straight into an error card. Kept here (not
    /// in the Flutter layer) so every source produces the same wording.
    pub fn user_message(&self) -> String {
        match self {
            PluginError::Network(_) => "Không có kết nối mạng. Kiểm tra Wi-Fi rồi thử lại.".into(),
            PluginError::Timeout(_) => "Máy chủ phản hồi quá lâu. Thử lại nhé.".into(),
            PluginError::RateLimited { .. } => {
                "Bạn thao tác hơi nhanh. Đợi vài giây rồi thử lại.".into()
            }
            PluginError::HttpStatus { status: 404, .. } => {
                "Nội dung này không còn trên nguồn phim.".into()
            }
            PluginError::HttpStatus { status, .. } => {
                format!("Nguồn phim trả về lỗi {status}. Thử lại sau.")
            }
            PluginError::Parse(_) => "Dữ liệu phim không đọc được (nguồn có thể đã đổi).".into(),
            PluginError::NoStream(_) => "Tập này chưa có nguồn phát.".into(),
            PluginError::Unsupported(capability) => {
                format!("Nguồn phim không hỗ trợ {capability}.")
            }
            PluginError::NotFound(what) => {
                format!("Không tìm thấy {what} trên nguồn phim.")
            }
            PluginError::AuthRequired(_) => {
                "Nguồn phim này cần đăng nhập để xem nội dung.".into()
            }
            PluginError::Internal(_) => "Có lỗi nội bộ. Thử lại giúp mình nhé.".into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, PluginError>;
