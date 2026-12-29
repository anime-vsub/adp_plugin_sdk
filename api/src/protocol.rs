//! Host <-> guest wire protocol shared by the wasm runtime and guest SDK.
//!
//! Every message crossing the plugin boundary is encoded with `postcard`, a
//! compact non-self-describing binary format. Keeping the wire schema derived
//! from the shared DTOs avoids JSON envelopes and intermediate value trees
//! inside the wasm fuel budget.

use serde::{Deserialize, Serialize};

use crate::{
    Filter, HomeFeed, Listing, ListingRequest, MediaCard, MediaDetail, PermissionRequest,
    RecommendationsRequest, ResolvedStream, SearchPage, SearchQuery, SourceMeta, StreamRequest,
    UpdateDetailRequest, PluginError,
};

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
            PluginError::AuthRequired(message) => Self::new("auth_required", message, false),
            PluginError::PermissionDenied { action, message } => Self {
                kind: "permission_denied".into(),
                message: if message.trim().is_empty() {
                    format!("permission denied for {action}")
                } else {
                    message.clone()
                },
                retryable: false,
                status: None,
                retry_after_ms: None,
            },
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
            "auth_required" => PluginError::AuthRequired(self.message),
            "permission_denied" => PluginError::PermissionDenied {
                action: String::new(),
                message: self.message,
            },
            _ => PluginError::Internal(self.message),
        }
    }
}

/// Call envelope used by the wasm ABI and SDK.
///
/// Carries typed DTOs directly and keeps only the encoded result payload as
/// bytes, avoiding intermediate JSON `Value` trees inside the wasm fuel budget.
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
    GetUser,
    CheckPermission(PermissionRequest),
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
            Self::GetUser => "get_user",
            Self::CheckPermission(_) => "check_permission",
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

/// Envelope returned by host imports (`adp::*`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostReply<T> {
    pub ok: bool,
    pub result: Option<T>,
    pub error: Option<WireError>,
}

impl<T> HostReply<T> {
    pub fn ok(result: T) -> Self {
        Self {
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(error: &PluginError) -> Self {
        Self {
            ok: false,
            result: None,
            error: Some(WireError::from(error)),
        }
    }

    pub fn into_result(self) -> Result<T, PluginError> {
        if self.ok {
            self.result
                .ok_or_else(|| PluginError::Internal("host response missing result".into()))
        } else {
            Err(self
                .error
                .map(WireError::into_plugin_error)
                .unwrap_or_else(|| PluginError::Internal("host call failed".into())))
        }
    }
}

/// Arguments for HTML RPCs that only carry a handle.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HtmlHandleArgs {
    pub handle: u32,
}

/// Arguments for `html_select`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlSelectArgs {
    pub handle: u32,
    pub selector: String,
}

/// Arguments for `html_node`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HtmlNodeArgs {
    pub handle: u32,
    pub index: u32,
}

/// Arguments for attribute lookups.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlAttrArgs {
    pub handle: u32,
    pub name: String,
}

/// Arguments for setting an attribute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlAttrSetArgs {
    pub handle: u32,
    pub name: String,
    pub value: String,
}

/// Arguments for class operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlClassArgs {
    pub handle: u32,
    pub class: String,
}

/// Arguments for text mutations / escaping.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlTextArgs {
    pub handle: u32,
    pub text: String,
}

/// Arguments for HTML mutations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlHtmlArgs {
    pub handle: u32,
    pub html: String,
}

/// Arguments for escaping / unescaping standalone HTML text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HtmlValueArgs {
    pub text: String,
}

/// Arguments for `parse_date`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParseDateArgs {
    pub input: String,
    pub format: Option<String>,
}

// Ensure every DTO accepted/produced by the binary ABI keeps its serialization
// contract even when only imported for protocol type checking.
#[allow(dead_code)]
fn _protocol_types(_: Option<(SourceMeta, HomeFeed, SearchPage, MediaDetail, ResolvedStream, Vec<MediaCard>, Vec<Listing>, Vec<Filter>)>) {}
