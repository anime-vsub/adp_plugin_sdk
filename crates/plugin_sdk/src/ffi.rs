//! Low-level `adp` host imports and the response-buffer protocol.
//!
//! Every host import writes a JSON envelope into a caller-provided guest buffer
//! and returns the number of bytes written. A negative return value is
//! `-(required_capacity)` so the guest can grow and retry without the host ever
//! allocating in guest memory.

use plugin_api::{PluginError, WireError};
use serde::de::DeserializeOwned;
use serde::Serialize;

const INITIAL_OUTPUT_CAPACITY: usize = 16 * 1024;
const MAX_OUTPUT_CAPACITY: usize = 8 * 1024 * 1024;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod bindings {
    #[link(wasm_import_module = "adp")]
    unsafe extern "C" {
        pub fn http_request(
            req_ptr: *const u8,
            req_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn log(level: i32, message_ptr: *const u8, message_len: usize);
        pub fn now_ms() -> i64;
        pub fn cache_get(
            key_ptr: *const u8,
            key_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn cache_set(
            key_ptr: *const u8,
            key_len: usize,
            value_ptr: *const u8,
            value_len: usize,
        ) -> i32;
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod bindings {
    // Stubs keep plugins testable on the host target; calling a host capability
    // outside wasm returns an error instead of failing to link.
    pub unsafe fn http_request(
        _req_ptr: *const u8,
        _req_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        i32::MIN + 1
    }
    pub unsafe fn log(_level: i32, _message_ptr: *const u8, _message_len: usize) {}
    pub unsafe fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
    pub unsafe fn cache_get(
        _key_ptr: *const u8,
        _key_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        i32::MIN + 1
    }
    pub unsafe fn cache_set(
        _key_ptr: *const u8,
        _key_len: usize,
        _value_ptr: *const u8,
        _value_len: usize,
    ) -> i32 {
        -1
    }
}

/// Envelope returned by host imports.
#[derive(Debug, serde::Deserialize)]
#[serde(bound(deserialize = "T: serde::de::DeserializeOwned"))]
struct HostReply<T> {
    ok: bool,
    #[serde(default)]
    result: Option<T>,
    #[serde(default)]
    error: Option<WireError>,
}

impl<T> HostReply<T> {
    fn into_result(self) -> Result<T, PluginError> {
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

/// Call a host import that writes JSON into a guest-provided buffer.
#[allow(dead_code)]
pub(crate) fn call_with_buffer<T: DeserializeOwned>(
    mut call: impl FnMut(*const u8, usize, *mut u8, usize) -> i32,
) -> Result<T, PluginError> {
    let mut out = vec![0u8; INITIAL_OUTPUT_CAPACITY];
    loop {
        let written = call(std::ptr::null(), 0, out.as_mut_ptr(), out.len());
        if written >= 0 {
            let written = written as usize;
            if written > out.len() {
                return Err(PluginError::Internal(
                    "host wrote past response buffer".into(),
                ));
            }
            let reply: HostReply<T> = serde_json::from_slice(&out[..written])
                .map_err(|e| PluginError::Internal(format!("invalid host response: {e}")))?;
            return reply.into_result();
        }
        if written == i32::MIN + 1 {
            return Err(PluginError::Internal(
                "host capability is unavailable on this target".into(),
            ));
        }
        let needed = written
            .checked_neg()
            .ok_or_else(|| PluginError::Internal("invalid host buffer reply".into()))?
            as usize;
        if needed == 0 || needed > MAX_OUTPUT_CAPACITY {
            return Err(PluginError::Internal(format!(
                "host response too large ({needed} bytes)"
            )));
        }
        out.resize(needed, 0);
    }
}

/// Call a host import that takes raw input bytes and writes a JSON reply.
pub(crate) fn call_host<T: DeserializeOwned>(
    input: &[u8],
    call: impl FnMut(&[u8], &mut [u8]) -> i32,
) -> Result<T, PluginError> {
    let mut out = vec![0u8; INITIAL_OUTPUT_CAPACITY];
    let mut call = call;
    loop {
        let written = call(input, &mut out);
        if written >= 0 {
            let written = written as usize;
            if written > out.len() {
                return Err(PluginError::Internal(
                    "host wrote past response buffer".into(),
                ));
            }
            let reply: HostReply<T> = serde_json::from_slice(&out[..written])
                .map_err(|e| PluginError::Internal(format!("invalid host response: {e}")))?;
            return reply.into_result();
        }
        if written == i32::MIN + 1 {
            return Err(PluginError::Internal(
                "host capability is unavailable on this target".into(),
            ));
        }
        let needed = written
            .checked_neg()
            .ok_or_else(|| PluginError::Internal("invalid host buffer reply".into()))?
            as usize;
        if needed == 0 || needed > MAX_OUTPUT_CAPACITY {
            return Err(PluginError::Internal(format!(
                "host response too large ({needed} bytes)"
            )));
        }
        out.resize(needed, 0);
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub(crate) fn http_call(request: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::http_request(request.as_ptr(), request.len(), out.as_mut_ptr(), out.len()) }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub(crate) fn http_call(request: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::http_request(request.as_ptr(), request.len(), out.as_mut_ptr(), out.len()) }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub(crate) fn cache_get_call(key: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::cache_get(key.as_ptr(), key.len(), out.as_mut_ptr(), out.len()) }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub(crate) fn cache_get_call(key: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::cache_get(key.as_ptr(), key.len(), out.as_mut_ptr(), out.len()) }
}

pub(crate) fn log_line(level: i32, message: &str) {
    unsafe {
        bindings::log(level, message.as_ptr(), message.len());
    }
}

pub(crate) fn current_time_ms() -> i64 {
    unsafe { bindings::now_ms() }
}

pub(crate) fn cache_set_call(key: &[u8], value: &[u8]) -> i32 {
    unsafe { bindings::cache_set(key.as_ptr(), key.len(), value.as_ptr(), value.len()) }
}

pub(crate) fn serialize_or_error<T: Serialize>(
    value: &T,
    what: &str,
) -> Result<Vec<u8>, PluginError> {
    serde_json::to_vec(value)
        .map_err(|e| PluginError::Internal(format!("failed to encode {what}: {e}")))
}

/// Unused on native; keeps `call_with_buffer` available to SDK helpers.
#[allow(dead_code)]
pub(crate) fn call_time() -> Result<i64, PluginError> {
    Ok(current_time_ms())
}
