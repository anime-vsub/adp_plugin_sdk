//! Low-level `adp` host imports and the response-buffer protocol.
//!
//! Every host import writes a postcard-encoded envelope into a caller-provided
//! guest buffer and returns the number of bytes written. A negative return
//! value is `-(required_capacity)` so the guest can grow and retry without the
//! host ever allocating in guest memory.

use api::{HostReply, PluginError};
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
        pub fn html_parse(
            html_ptr: *const u8,
            html_len: usize,
            fragment: i32,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_select(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_len(in_ptr: *const u8, in_len: usize, out_ptr: *mut u8, out_cap: usize) -> i32;
        pub fn html_node(in_ptr: *const u8, in_len: usize, out_ptr: *mut u8, out_cap: usize)
            -> i32;
        pub fn html_text(in_ptr: *const u8, in_len: usize, out_ptr: *mut u8, out_cap: usize)
            -> i32;
        pub fn html_attr(in_ptr: *const u8, in_len: usize, out_ptr: *mut u8, out_cap: usize)
            -> i32;
        pub fn html_outer_html(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn js_eval(
            script_ptr: *const u8,
            script_len: usize,
            mode: i32,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn js_context_new(
            name_ptr: *const u8,
            name_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn js_context_eval(
            handle: i32,
            script_ptr: *const u8,
            script_len: usize,
            mode: i32,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn js_context_set(
            handle: i32,
            name_ptr: *const u8,
            name_len: usize,
            json_ptr: *const u8,
            json_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn js_context_close(handle: i32);
        pub fn webview_request(
            req_ptr: *const u8,
            req_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn login(
            req_ptr: *const u8,
            req_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn logout(
            domain_ptr: *const u8,
            domain_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_parse_uri(
            html_ptr: *const u8,
            html_len: usize,
            uri_ptr: *const u8,
            uri_len: usize,
            fragment: i32,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_inner_html(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_untrimmed_text(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_own_text(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_data(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_tag_name(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_id(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_class_name(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_has_class(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_has_attr(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_base_uri(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_body(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_first(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_last(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_next(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_previous(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_parent(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_children(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_set_text(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_set_html(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_append(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_prepend(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_remove(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_set_attr(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_remove_attr(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_add_class(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_remove_class(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_escape(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn html_unescape(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn defaults_get(
            key_ptr: *const u8,
            key_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
        ) -> i32;
        pub fn defaults_set(
            key_ptr: *const u8,
            key_len: usize,
            value_ptr: *const u8,
            value_len: usize,
        ) -> i32;
        pub fn defaults_delete(key_ptr: *const u8, key_len: usize) -> i32;
        pub fn utc_offset_ms() -> i64;
        pub fn parse_date(
            in_ptr: *const u8,
            in_len: usize,
            out_ptr: *mut u8,
            out_cap: usize,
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

    const UNAVAILABLE: i32 = i32::MIN + 1;

    pub unsafe fn html_parse(
        _html_ptr: *const u8,
        _html_len: usize,
        _fragment: i32,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_select(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_len(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_node(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_text(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_attr(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn html_outer_html(
        _in_ptr: *const u8,
        _in_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn js_eval(
        _script_ptr: *const u8,
        _script_len: usize,
        _mode: i32,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn js_context_new(
        _name_ptr: *const u8,
        _name_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn js_context_eval(
        _handle: i32,
        _script_ptr: *const u8,
        _script_len: usize,
        _mode: i32,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn js_context_set(
        _handle: i32,
        _name_ptr: *const u8,
        _name_len: usize,
        _json_ptr: *const u8,
        _json_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn js_context_close(_handle: i32) {}

    pub unsafe fn webview_request(
        _req_ptr: *const u8,
        _req_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn login(
        _req_ptr: *const u8,
        _req_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    pub unsafe fn logout(
        _domain_ptr: *const u8,
        _domain_len: usize,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    macro_rules! stub_rpc {
        ($($name:ident),* $(,)?) => {
            $(
                pub unsafe fn $name(
                    _in_ptr: *const u8,
                    _in_len: usize,
                    _out_ptr: *mut u8,
                    _out_cap: usize,
                ) -> i32 {
                    UNAVAILABLE
                }
            )*
        };
    }

    pub unsafe fn html_parse_uri(
        _html_ptr: *const u8,
        _html_len: usize,
        _uri_ptr: *const u8,
        _uri_len: usize,
        _fragment: i32,
        _out_ptr: *mut u8,
        _out_cap: usize,
    ) -> i32 {
        UNAVAILABLE
    }

    stub_rpc!(
        html_inner_html,
        html_untrimmed_text,
        html_own_text,
        html_data,
        html_tag_name,
        html_id,
        html_class_name,
        html_has_class,
        html_has_attr,
        html_base_uri,
        html_body,
        html_first,
        html_last,
        html_next,
        html_previous,
        html_parent,
        html_children,
        html_set_text,
        html_set_html,
        html_append,
        html_prepend,
        html_remove,
        html_set_attr,
        html_remove_attr,
        html_add_class,
        html_remove_class,
        html_escape,
        html_unescape,
        defaults_get,
        parse_date,
    );

    pub unsafe fn defaults_set(
        _key_ptr: *const u8,
        _key_len: usize,
        _value_ptr: *const u8,
        _value_len: usize,
    ) -> i32 {
        -1
    }

    pub unsafe fn defaults_delete(_key_ptr: *const u8, _key_len: usize) -> i32 {
        -1
    }

    pub unsafe fn utc_offset_ms() -> i64 {
        0
    }
}

/// Call a host import that writes a postcard reply into a guest-provided buffer.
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
            let reply: HostReply<T> = postcard::from_bytes(&out[..written])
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

/// Call a host import that takes raw input bytes and writes a postcard reply.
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
            let reply: HostReply<T> = postcard::from_bytes(&out[..written])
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
    postcard::to_allocvec(value)
        .map_err(|e| PluginError::Internal(format!("failed to encode {what}: {e}")))
}

/// Unused on native; keeps `call_with_buffer` available to SDK helpers.
#[allow(dead_code)]
pub(crate) fn call_time() -> Result<i64, PluginError> {
    Ok(current_time_ms())
}

pub(crate) fn html_parse_call(html: &[u8], fragment: i32, out: &mut [u8]) -> i32 {
    unsafe {
        bindings::html_parse(
            html.as_ptr(),
            html.len(),
            fragment,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

macro_rules! html_rpc_call {
    ($name:ident, $binding:ident) => {
        pub(crate) fn $name(input: &[u8], out: &mut [u8]) -> i32 {
            unsafe { bindings::$binding(input.as_ptr(), input.len(), out.as_mut_ptr(), out.len()) }
        }
    };
}

html_rpc_call!(html_select_call, html_select);
html_rpc_call!(html_len_call, html_len);
html_rpc_call!(html_node_call, html_node);
html_rpc_call!(html_text_call, html_text);
html_rpc_call!(html_attr_call, html_attr);
html_rpc_call!(html_outer_html_call, html_outer_html);
html_rpc_call!(html_inner_html_call, html_inner_html);
html_rpc_call!(html_untrimmed_text_call, html_untrimmed_text);
html_rpc_call!(html_own_text_call, html_own_text);
html_rpc_call!(html_data_call, html_data);
html_rpc_call!(html_tag_name_call, html_tag_name);
html_rpc_call!(html_id_call, html_id);
html_rpc_call!(html_class_name_call, html_class_name);
html_rpc_call!(html_has_class_call, html_has_class);
html_rpc_call!(html_has_attr_call, html_has_attr);
html_rpc_call!(html_base_uri_call, html_base_uri);
html_rpc_call!(html_body_call, html_body);
html_rpc_call!(html_first_call, html_first);
html_rpc_call!(html_last_call, html_last);
html_rpc_call!(html_next_call, html_next);
html_rpc_call!(html_previous_call, html_previous);
html_rpc_call!(html_parent_call, html_parent);
html_rpc_call!(html_children_call, html_children);
html_rpc_call!(html_set_text_call, html_set_text);
html_rpc_call!(html_set_html_call, html_set_html);
html_rpc_call!(html_append_call, html_append);
html_rpc_call!(html_prepend_call, html_prepend);
html_rpc_call!(html_remove_call, html_remove);
html_rpc_call!(html_set_attr_call, html_set_attr);
html_rpc_call!(html_remove_attr_call, html_remove_attr);
html_rpc_call!(html_add_class_call, html_add_class);
html_rpc_call!(html_remove_class_call, html_remove_class);
html_rpc_call!(html_escape_call, html_escape);
html_rpc_call!(html_unescape_call, html_unescape);
html_rpc_call!(defaults_get_call, defaults_get);
html_rpc_call!(parse_date_call, parse_date);
html_rpc_call!(login_call, login);
html_rpc_call!(logout_call, logout);

pub(crate) fn html_parse_uri_call(
    html: &[u8],
    uri: &[u8],
    fragment: i32,
    out: &mut [u8],
) -> i32 {
    unsafe {
        bindings::html_parse_uri(
            html.as_ptr(),
            html.len(),
            uri.as_ptr(),
            uri.len(),
            fragment,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

pub(crate) fn defaults_set_call(key: &[u8], value: &[u8]) -> i32 {
    unsafe { bindings::defaults_set(key.as_ptr(), key.len(), value.as_ptr(), value.len()) }
}

pub(crate) fn defaults_delete_call(key: &[u8]) -> i32 {
    unsafe { bindings::defaults_delete(key.as_ptr(), key.len()) }
}

pub(crate) fn utc_offset_ms() -> i64 {
    unsafe { bindings::utc_offset_ms() }
}

pub(crate) fn js_eval_json_call(script: &[u8], out: &mut [u8]) -> i32 {
    unsafe {
        bindings::js_eval(
            script.as_ptr(),
            script.len(),
            0,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

pub(crate) fn js_eval_string_call(script: &[u8], out: &mut [u8]) -> i32 {
    unsafe {
        bindings::js_eval(
            script.as_ptr(),
            script.len(),
            1,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

pub(crate) fn js_context_new_call(name: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::js_context_new(name.as_ptr(), name.len(), out.as_mut_ptr(), out.len()) }
}

pub(crate) fn js_context_eval_call(
    handle: i32,
    script: &[u8],
    mode: i32,
    out: &mut [u8],
) -> i32 {
    unsafe {
        bindings::js_context_eval(
            handle,
            script.as_ptr(),
            script.len(),
            mode,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

pub(crate) fn js_context_set_call(
    handle: i32,
    name: &[u8],
    json: &[u8],
    out: &mut [u8],
) -> i32 {
    unsafe {
        bindings::js_context_set(
            handle,
            name.as_ptr(),
            name.len(),
            json.as_ptr(),
            json.len(),
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

pub(crate) fn js_context_close_call(handle: i32) {
    unsafe { bindings::js_context_close(handle) }
}

pub(crate) fn webview_call(request: &[u8], out: &mut [u8]) -> i32 {
    unsafe { bindings::webview_request(request.as_ptr(), request.len(), out.as_mut_ptr(), out.len()) }
}
