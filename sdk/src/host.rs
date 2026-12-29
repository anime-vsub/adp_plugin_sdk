//! Controlled host capabilities available to a guest plugin.

use api::{HttpMethod, HttpRequest, HttpResponse, LoginRequest, LoginResponse, PluginError, Result};
use serde::{Deserialize, Serialize};

use crate::ffi;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
}

/// Logs one line to the app's Logs tab, tagged with the plugin id.
pub fn log(level: LogLevel, message: impl AsRef<str>) {
    ffi::log_line(level as i32, message.as_ref());
}

pub fn debug(message: impl AsRef<str>) {
    log(LogLevel::Debug, message);
}

pub fn info(message: impl AsRef<str>) {
    log(LogLevel::Info, message);
}

pub fn warn(message: impl AsRef<str>) {
    log(LogLevel::Warn, message);
}

pub fn error(message: impl AsRef<str>) {
    log(LogLevel::Error, message);
}

/// Milliseconds since the Unix epoch, supplied by the host clock.
pub fn now_ms() -> i64 {
    ffi::current_time_ms()
}

/// Seconds since the Unix epoch, supplied by the host clock.
pub fn now_secs() -> i64 {
    now_ms() / 1000
}

/// Local UTC offset in milliseconds, supplied by the host.
pub fn utc_offset_ms() -> i64 {
    ffi::utc_offset_ms()
}

/// Parse a date string into Unix milliseconds using an optional pattern.
///
/// Supports RFC3339, numeric Unix timestamps and common date formats. The
/// format string accepts NSDateFormatter-style tokens such as `yyyy-MM-dd`.
pub fn parse_date(input: &str, format: Option<&str>) -> Option<i64> {
    let args = api::protocol::ParseDateArgs {
        input: input.to_string(),
        format: format.map(str::to_string),
    };
    let bytes = postcard::to_allocvec(&args).ok()?;
    ffi::call_host::<Option<i64>>(&bytes, ffi::parse_date_call)
        .ok()
        .flatten()
}

/// Read a raw defaults value stored by this plugin.
pub fn defaults_get(key: &str) -> Result<Option<String>> {
    ffi::call_host(key.as_bytes(), ffi::defaults_get_call)
}

/// Write a raw defaults value. Returns an error when rejected.
pub fn defaults_set(key: &str, value: &str) -> Result<()> {
    let status = ffi::defaults_set_call(key.as_bytes(), value.as_bytes());
    if status == 0 {
        Ok(())
    } else {
        Err(PluginError::Internal(format!(
            "defaults_set rejected with status {status}"
        )))
    }
}

/// Delete a defaults value.
pub fn defaults_delete(key: &str) -> Result<()> {
    let status = ffi::defaults_delete_call(key.as_bytes());
    if status == 0 {
        Ok(())
    } else {
        Err(PluginError::Internal(format!(
            "defaults_delete rejected with status {status}"
        )))
    }
}

/// Read a typed JSON defaults value.
pub fn get_default<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    let raw = defaults_get(key).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

/// Store a typed defaults value as JSON.
pub fn set_default<T: Serialize>(key: &str, value: &T) -> Result<()> {
    let raw = serde_json::to_string(value)
        .map_err(|e| PluginError::Internal(format!("failed to encode default: {e}")))?;
    defaults_set(key, &raw)
}

/// Opens an interactive login page in the host WebView.
///
/// The returned response reports whether the user completed login and the
/// final URL. Cookies remain in the shared host cookie jar and are attached to
/// subsequent HTTP requests automatically.
pub fn login(url: &str) -> Result<LoginResponse> {
    login_with(LoginRequest {
        url: url.to_string(),
        ..LoginRequest::default()
    })
}

/// Opens a login page and waits for a success URL prefix or selector.
pub fn login_with(request: LoginRequest) -> Result<LoginResponse> {
    let input = ffi::serialize_or_error(&request, "login request")?;
    ffi::call_host(&input, ffi::login_call)
}

/// Clears saved browser cookies for `domain`.
pub fn logout(domain: &str) -> Result<()> {
    ffi::call_host(domain.as_bytes(), ffi::logout_call)
}

/// Sends an HTTP request through the host transport.
/// Chainable HTTP request builder exposed to plugin authors.
///
/// ```ignore
/// let response = Request::get("https://example.test/search")
///     .header("User-Agent", "anidub")
///     .timeout(15_000)
///     .send()?;
/// let page = response.html();
/// ```
#[derive(Debug, Clone)]
pub struct Request {
    inner: HttpRequest,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Self::from_http(HttpRequest::get(url))
    }

    pub fn post(url: impl Into<String>) -> Self {
        Self::with_method(url, HttpMethod::Post)
    }

    pub fn head(url: impl Into<String>) -> Self {
        Self::with_method(url, HttpMethod::Head)
    }

    pub fn put(url: impl Into<String>) -> Self {
        Self::with_method(url, HttpMethod::Put)
    }

    pub fn delete(url: impl Into<String>) -> Self {
        Self::with_method(url, HttpMethod::Delete)
    }

    pub fn patch(url: impl Into<String>) -> Self {
        Self::with_method(url, HttpMethod::Patch)
    }

    pub fn with_method(url: impl Into<String>, method: HttpMethod) -> Self {
        Self::from_http(HttpRequest::with_method(url, method))
    }

    pub fn from_http(inner: HttpRequest) -> Self {
        Self { inner }
    }

    pub fn method(mut self, method: HttpMethod) -> Self {
        self.inner.method = method;
        self
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.inner.headers.push((name.into(), value.into()));
        self
    }

    pub fn headers<I, K, V>(mut self, headers: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        for (name, value) in headers {
            self.inner.headers.push((name.into(), value.into()));
        }
        self
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.inner.body = Some(body.into());
        self
    }

    pub fn json<T: Serialize>(mut self, value: &T) -> Result<Self> {
        let body = serde_json::to_string(value)
            .map_err(|e| PluginError::Internal(format!("failed to encode body: {e}")))?;
        self.inner.headers.push((
            "Content-Type".to_string(),
            "application/json".to_string(),
        ));
        self.inner.body = Some(body);
        Ok(self)
    }

    pub fn timeout(mut self, timeout_ms: u64) -> Self {
        self.inner.timeout_ms = Some(timeout_ms);
        self
    }

    pub fn build(self) -> HttpRequest {
        self.inner
    }

    /// Execute the request through the host transport.
    pub fn send(self) -> Result<HttpResponse> {
        send(&self.inner)
    }
}

impl From<HttpRequest> for Request {
    fn from(inner: HttpRequest) -> Self {
        Self::from_http(inner)
    }
}

impl From<Request> for HttpRequest {
    fn from(request: Request) -> Self {
        request.inner
    }
}

impl From<&str> for Request {
    fn from(url: &str) -> Self {
        Self::get(url)
    }
}

impl From<String> for Request {
    fn from(url: String) -> Self {
        Self::get(url)
    }
}

pub fn send(request: &HttpRequest) -> Result<HttpResponse> {
    let input = ffi::serialize_or_error(request, "http request")?;
    ffi::call_host(&input, ffi::http_call)
}

pub fn get(url: impl Into<String>) -> Result<HttpResponse> {
    send(&HttpRequest::get(url))
}

pub fn get_with_headers(
    url: impl Into<String>,
    headers: impl IntoIterator<Item = (String, String)>,
) -> Result<HttpResponse> {
    let mut request = HttpRequest::get(url);
    request.headers = headers.into_iter().collect();
    send(&request)
}

pub fn post(url: impl Into<String>, body: impl Into<String>) -> Result<HttpResponse> {
    let mut request = HttpRequest::with_method(url, api::HttpMethod::Post);
    request.body = Some(body.into());
    send(&request)
}

pub fn head(url: impl Into<String>) -> Result<HttpResponse> {
    send(&HttpRequest::with_method(url, api::HttpMethod::Head))
}

pub fn put(url: impl Into<String>, body: impl Into<String>) -> Result<HttpResponse> {
    let mut request = HttpRequest::with_method(url, api::HttpMethod::Put);
    request.body = Some(body.into());
    send(&request)
}

pub fn delete(url: impl Into<String>) -> Result<HttpResponse> {
    send(&HttpRequest::with_method(url, api::HttpMethod::Delete))
}

pub fn patch(url: impl Into<String>, body: impl Into<String>) -> Result<HttpResponse> {
    let mut request = HttpRequest::with_method(url, api::HttpMethod::Patch);
    request.body = Some(body.into());
    send(&request)
}

pub fn post_json<T: Serialize>(url: impl Into<String>, body: &T) -> Result<HttpResponse> {
    let body = serde_json::to_string(body)
        .map_err(|e| PluginError::Internal(format!("failed to encode body: {e}")))?;
    let mut request = HttpRequest::get(url);
    request.method = api::HttpMethod::Post;
    request
        .headers
        .push(("Content-Type".to_string(), "application/json".to_string()));
    request.body = Some(body);
    send(&request)
}

/// Reads a cached string stored by this plugin (in-memory per app session).
pub fn cache_get(key: &str) -> Result<Option<String>> {
    ffi::call_host(key.as_bytes(), ffi::cache_get_call)
}

/// Stores a small string in the host cache. Returns an error when rejected.
pub fn cache_set(key: &str, value: &str) -> Result<()> {
    let status = ffi::cache_set_call(key.as_bytes(), value.as_bytes());
    if status == 0 {
        Ok(())
    } else {
        Err(PluginError::Internal(format!(
            "cache_set rejected with status {status}"
        )))
    }
}

/// Serialize helper used by plugin code that wants to cache JSON values.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct _CacheEnvelope {
    pub value: String,
}
