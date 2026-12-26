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
    /// Value of the requested script, if any.
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub cookies: Vec<WebViewCookie>,
}

impl WebViewResponse {
    /// Deserialize the script result as a typed value.
    pub fn value<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        let value = self.value.as_ref()?;
        serde_json::from_value(value.clone()).ok()
    }
}
