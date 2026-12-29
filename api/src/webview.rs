//! Host-backed WebView requests shared by the application and guest SDK.
//!
//! A plugin never embeds a browser engine. It sends a [`WebViewRequest`] to the
//! host, which renders the page in a real platform WebView (provided by the
//! Flutter shell), optionally runs a script in that page, and returns the final
//! URL, HTML and script result.

use serde::{Deserialize, Serialize};

use crate::http::HttpMethod;

/// A request to load a page in the host's WebView.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebViewRequest {
    /// URL to load. Ignored when [`html`](Self::html) is set.
    #[serde(default)]
    pub url: Option<String>,
    /// Optional HTML document to load instead of a network URL.
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub method: HttpMethod,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub body: Option<String>,
    /// JavaScript evaluated after the page finishes loading.
    #[serde(default)]
    pub script: Option<String>,
    /// Optional CSS selector to wait for before evaluating scripts.
    #[serde(default)]
    pub wait_for_selector: Option<String>,
    /// Optional JavaScript expression to wait for (until truthy).
    #[serde(default)]
    pub wait_for_script: Option<String>,
    /// Per-request timeout in milliseconds.
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    /// Optional user agent override.
    #[serde(default)]
    pub user_agent: Option<String>,
}

impl Default for WebViewRequest {
    fn default() -> Self {
        Self {
            url: None,
            html: None,
            method: HttpMethod::Get,
            headers: Vec::new(),
            body: None,
            script: None,
            wait_for_selector: None,
            wait_for_script: None,
            timeout_ms: None,
            user_agent: None,
        }
    }
}

/// One browser cookie returned by a WebView request.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebViewCookie {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub secure: bool,
    #[serde(default)]
    pub http_only: bool,
}

/// Result of loading a page in the host WebView.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebViewResponse {
    /// Final URL after redirects.
    pub url: String,
    #[serde(default)]
    pub status: Option<u16>,
    /// Serialized `document.documentElement.outerHTML`.
    pub html: String,
    /// JSON text of the requested script result, if any.
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub cookies: Vec<WebViewCookie>,
}

/// Request an interactive login page in a visible host WebView.
///
/// Unlike [`WebViewRequest`], the user can type into the page and the task
/// completes when the user closes the login UI (or the optional success URL
/// is reached).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginRequest {
    pub url: String,
    /// Optional URL prefix that marks a successful login and closes the page.
    #[serde(default)]
    pub success_url_prefix: Option<String>,
    /// Optional CSS selector that marks a successful login.
    #[serde(default)]
    pub success_selector: Option<String>,
    /// Overall timeout in milliseconds.
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

/// Result of an interactive login attempt.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    #[serde(default)]
    pub cancelled: bool,
    /// Final URL of the login page.
    #[serde(default)]
    pub url: String,
}
