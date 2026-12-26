//! Host <-> guest wire protocol shared by the wasm runtime and guest SDK.
//!
//! Requests and results are JSON because both sides already depend on `serde`
//! and the format makes CLI verification/debugging straightforward.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Filter, HomeFeed, Listing, ListingRequest, MediaCard, MediaDetail, RecommendationsRequest,
    ResolvedStream, SearchPage, SearchQuery, SourceMeta, StreamRequest, UpdateDetailRequest,
    PluginError,
};

/// One `adp_call` request: operation name plus JSON payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallRequest {
    pub op: String,
    #[serde(default)]
    pub payload: Value,
}

/// Envelope returned by the guest `adp_call` export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallResponse {
    pub ok: bool,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub error: Option<WireError>,
}

impl CallResponse {
    pub fn ok<T: Serialize>(value: T) -> Result<Self, PluginError> {
        let data = serde_json::to_value(value)
            .map_err(|e| PluginError::Internal(format!("failed to encode response: {e}")))?;
        Ok(Self {
            ok: true,
            data: Some(data),
            error: None,
        })
    }

    pub fn err(error: &PluginError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(WireError::from(error)),
        }
    }
}

/// JSON-friendly error representation that survives the wasm boundary and can
/// also travel through host imports (HTTP, cache, ...).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireError {
    /// Stable machine-readable kind (`network`, `timeout`, `http_status`, ...).
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub retryable: bool,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub retry_after_ms: Option<u64>,
}

impl From<&PluginError> for WireError {
    fn from(error: &PluginError) -> Self {
        match error {
            PluginError::Network(message) => Self::new("network", message, true),
            PluginError::HttpStatus { status, url } => Self {
                kind: "http_status".into(),
                message: format!("http status {status} for {url}"),
                retryable: false,
                status: Some(*status),
                retry_after_ms: None,
            },
            PluginError::RateLimited { retry_after_ms } => Self {
                kind: "rate_limited".into(),
                message: "rate limited".into(),
                retryable: true,
                status: None,
                retry_after_ms: *retry_after_ms,
            },
            PluginError::Timeout(message) => Self::new("timeout", message, true),
            PluginError::Parse(message) => Self::new("parse", message, false),
            PluginError::NoStream(message) => Self::new("no_stream", message, false),
            PluginError::Unsupported(message) => Self::new("unsupported", message, false),
            PluginError::NotFound(message) => Self::new("not_found", message, false),
            PluginError::Internal(message) => Self::new("internal", message, false),
        }
    }
}

impl WireError {
    fn new(kind: &str, message: &str, retryable: bool) -> Self {
        Self {
            kind: kind.to_string(),
            message: message.to_string(),
            retryable,
            status: None,
            retry_after_ms: None,
        }
    }

    /// Rebuild a typed plugin error from the wire error.
    pub fn into_plugin_error(self) -> PluginError {
        match self.kind.as_str() {
            "network" => PluginError::Network(self.message),
            "http_status" => PluginError::HttpStatus {
                status: self.status.unwrap_or(0),
                url: self.message,
            },
            "rate_limited" => PluginError::RateLimited {
                retry_after_ms: self.retry_after_ms,
            },
            "timeout" => PluginError::Timeout(self.message),
            "parse" => PluginError::Parse(self.message),
            "no_stream" => PluginError::NoStream(self.message),
            "unsupported" => PluginError::Unsupported(self.message),
            "not_found" => PluginError::NotFound(self.message),
            _ => PluginError::Internal(self.message),
        }
    }
}


/// Binary (postcard) call envelope used by the wasm ABI and SDK.
///
/// Compared with the legacy JSON envelope this carries typed DTOs directly and
/// keeps only the encoded result payload as bytes, avoiding intermediate
/// `serde_json::Value` trees inside the wasm fuel budget.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PluginCall {
    Meta,
    GetHome,
    Search(SearchQuery),
    GetUpdateDetail(UpdateDetailRequest),
    ResolveStream(StreamRequest),
    GetRecommendations(RecommendationsRequest),
    GetListings,
    GetListing(ListingRequest),
    GetFilters,
}

impl PluginCall {
    pub fn op_name(&self) -> &'static str {
        match self {
            Self::Meta => "meta",
            Self::GetHome => "get_home",
            Self::Search(_) => "search",
            Self::GetUpdateDetail(_) => "get_update_detail",
            Self::ResolveStream(_) => "resolve_stream",
            Self::GetRecommendations(_) => "get_recommendations",
            Self::GetListings => "get_listings",
            Self::GetListing(_) => "get_listing",
            Self::GetFilters => "get_filters",
        }
    }
}

/// Binary response returned by the guest `adp_call` export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryResponse {
    pub ok: bool,
    #[serde(default)]
    pub data: Option<Vec<u8>>,
    #[serde(default)]
    pub error: Option<WireError>,
}

impl BinaryResponse {
    pub fn ok<T: Serialize>(value: T) -> std::result::Result<Self, PluginError> {
        let data = postcard::to_allocvec(&value)
            .map_err(|e| PluginError::Internal(format!("failed to encode response: {e}")))?;
        Ok(Self {
            ok: true,
            data: Some(data),
            error: None,
        })
    }

    pub fn err(error: &PluginError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(WireError::from(error)),
        }
    }
}

// Ensure every DTO accepted/produced by the binary ABI keeps its serialization
// contract even when only imported for protocol type checking.
#[allow(dead_code)]
fn _protocol_types(_: Option<(SourceMeta, HomeFeed, SearchPage, MediaDetail, ResolvedStream, Vec<MediaCard>, Vec<Listing>, Vec<Filter>)>) {}
