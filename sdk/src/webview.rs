//! Host-backed WebView API.
//!
//! Plugins never embed a browser engine. They describe a page to load (or an
//! HTML string), optional JavaScript to run after load, and the host renders it
//! using the platform WebView through the Flutter shell.

use api::{PluginError, Result, WebViewRequest, WebViewResponse};

use crate::ffi;

/// Builder for one host WebView task.
#[derive(Debug, Clone, Default)]
pub struct WebView {
    request: WebViewRequest,
}

impl WebView {
    pub fn new(request: WebViewRequest) -> Self {
        Self { request }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self {
            request: WebViewRequest {
                url: Some(url.into()),
                ..Default::default()
            },
        }
    }

    pub fn post(url: impl Into<String>) -> Self {
        Self::get(url).method(api::HttpMethod::Post)
    }

    /// Load an HTML string instead of a network URL.
    pub fn load(html: impl Into<String>) -> Self {
        Self {
            request: WebViewRequest {
                html: Some(html.into()),
                ..Default::default()
            },
        }
    }

    /// Optional base URL used to resolve relative links in [`load`](Self::load).
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.request.url = Some(url.into());
        self
    }

    pub fn method(mut self, method: api::HttpMethod) -> Self {
        self.request.method = method;
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.request.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.request.body = Some(body.into());
        self
    }

    /// JavaScript evaluated once the page has finished loading.
    pub fn script(mut self, script: impl Into<String>) -> Self {
        self.request.script = Some(script.into());
        self
    }

    /// Wait until an element matching the CSS selector exists.
    pub fn wait_for_selector(mut self, selector: impl Into<String>) -> Self {
        self.request.wait_for_selector = Some(selector.into());
        self
    }

    /// Wait until a JavaScript expression evaluates truthy.
    pub fn wait_for_script(mut self, script: impl Into<String>) -> Self {
        self.request.wait_for_script = Some(script.into());
        self
    }

    pub fn timeout(mut self, timeout_ms: u64) -> Self {
        self.request.timeout_ms = Some(timeout_ms);
        self
    }

    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.request.user_agent = Some(user_agent.into());
        self
    }

    pub fn build(self) -> WebViewRequest {
        self.request
    }

    /// Execute the WebView task on the host.
    pub fn send(self) -> Result<WebViewResponse> {
        request(&self.request)
    }
}

impl From<WebViewRequest> for WebView {
    fn from(request: WebViewRequest) -> Self {
        Self::new(request)
    }
}

impl From<WebView> for WebViewRequest {
    fn from(webview: WebView) -> Self {
        webview.request
    }
}

impl From<&str> for WebView {
    fn from(url: &str) -> Self {
        Self::get(url)
    }
}

impl From<String> for WebView {
    fn from(url: String) -> Self {
        Self::get(url)
    }
}

/// Send an explicit [`WebViewRequest`] to the host.
pub fn request(request: &WebViewRequest) -> Result<WebViewResponse> {
    let input = ffi::serialize_or_error(request, "webview request")?;
    ffi::call_host(&input, ffi::webview_call)
}

/// Load a URL in the host WebView and return its rendered HTML.
pub fn get(url: impl Into<String>) -> Result<WebViewResponse> {
    WebView::get(url).send()
}

/// Load a URL and evaluate JavaScript after it finishes loading.
pub fn get_script(url: impl Into<String>, script: impl Into<String>) -> Result<WebViewResponse> {
    WebView::get(url).script(script).send()
}

/// Render an HTML string in the host WebView.
pub fn load(html: impl Into<String>) -> Result<WebViewResponse> {
    WebView::load(html).send()
}

/// Convenience error helper for callers that need an explicit unsupported path.
pub fn unsupported() -> PluginError {
    PluginError::Unsupported("WebView is unavailable on this host".into())
}
