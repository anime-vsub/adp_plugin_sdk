//! Controlled host capabilities available to a guest plugin.

use plugin_api::{HttpRequest, HttpResponse, PluginError, Result};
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

/// Sends an HTTP request through the host transport.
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
    let mut request = HttpRequest::get(url);
    request.method = plugin_api::HttpMethod::Post;
    request.body = Some(body.into());
    send(&request)
}

pub fn post_json<T: Serialize>(url: impl Into<String>, body: &T) -> Result<HttpResponse> {
    let body = serde_json::to_string(body)
        .map_err(|e| PluginError::Internal(format!("failed to encode body: {e}")))?;
    let mut request = HttpRequest::get(url);
    request.method = plugin_api::HttpMethod::Post;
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
