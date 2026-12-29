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

    /// Signed in, but this action is not allowed for the current account.
    #[error("permission denied for {action}: {message}")]
    PermissionDenied { action: String, message: String },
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
            PluginError::Network(_) => "No network connection. Check your Wi-Fi and try again.".into(),
            PluginError::Timeout(_) => "The server took too long to respond. Try again.".into(),
            PluginError::RateLimited { .. } => {
                "You're going too fast. Wait a few seconds and try again.".into()
            }
            PluginError::HttpStatus { status: 404, .. } => {
                "This title is no longer available on the source.".into()
            }
            PluginError::HttpStatus { status, .. } => {
                format!("The source returned error {status}. Try again later.")
            }
            PluginError::Parse(_) => {
                "The source returned data we could not read (the site may have changed).".into()
            }
            PluginError::NoStream(_) => "This episode has no playable stream yet.".into(),
            PluginError::Unsupported(capability) => {
                format!("The source does not support {capability}.")
            }
            PluginError::NotFound(what) => {
                format!("Could not find {what} on the source.")
            }
            PluginError::AuthRequired(_) => {
                "This source needs you to sign in first.".into()
            }
            PluginError::PermissionDenied { message, .. } if !message.trim().is_empty() => {
                message.clone()
            }
            PluginError::PermissionDenied { .. } => {
                "You do not have permission to do this on the source.".into()
            }
            PluginError::Internal(_) => "Something went wrong internally. Please try again.".into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, PluginError>;
