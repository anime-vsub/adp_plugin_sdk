//! Host-backed persistent JavaScript contexts.
//!
//! `JsContext` opens a realm in the host's bounded Boa runtime through
//! `adp::js_context_*` imports. State assigned on `globalThis` survives across
//! subsequent evaluations, mirroring a browser page/JS engine. The older
//! stateless `js_eval` import is kept for one-shot helpers.

use api::{PluginError, Result};

use crate::ffi;

const DEFAULT_LOOP_LIMIT: u64 = 2_000_000;
const DEFAULT_RECURSION_LIMIT: usize = 96;

/// A persistent JavaScript realm owned by the host.
#[derive(Debug)]
pub struct JsContext {
    handle: Option<u32>,
    loop_limit: u64,
    recursion_limit: usize,
}

impl Default for JsContext {
    fn default() -> Self {
        Self::new()
    }
}

impl JsContext {
    /// Create a fresh persistent realm with conservative default limits.
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_LOOP_LIMIT, DEFAULT_RECURSION_LIMIT)
            .expect("default JS limits are valid")
    }

    /// Open (or reuse) a named realm. The same name shares state within one
    /// plugin instance across wasm invocations.
    pub fn named(name: &str) -> Result<Self> {
        Self::with_name_and_limits(name, DEFAULT_LOOP_LIMIT, DEFAULT_RECURSION_LIMIT)
    }

    /// Create a realm with explicit loop/recursion limits.
    pub fn with_limits(loop_limit: u64, recursion_limit: usize) -> Result<Self> {
        Self::with_name_and_limits("", loop_limit, recursion_limit)
    }

    fn with_name_and_limits(name: &str, loop_limit: u64, recursion_limit: usize) -> Result<Self> {
        if loop_limit == 0 || recursion_limit == 0 {
            return Err(PluginError::Parse(
                "JavaScript limits must be positive".into(),
            ));
        }
        let handle = ffi::call_host::<u32>(name.as_bytes(), ffi::js_context_new_call).ok();
        Ok(Self {
            handle,
            loop_limit,
            recursion_limit,
        })
    }

    /// Install a JSON value as `globalThis[name]`.
    pub fn set_json(&mut self, name: &str, json: &str) -> Result<()> {
        if let Some(handle) = self.handle {
            let handle = handle as i32;
            let name_bytes = name.as_bytes();
            let json_bytes = json.as_bytes();
            return ffi::call_host::<()>(b"", |_, out| {
                ffi::js_context_set_call(handle, name_bytes, json_bytes, out)
            });
        }
        self.eval_json(&format!(
            "globalThis[{}] = JSON.parse({});",
            serde_json::to_string(name).unwrap_or_else(|_| "\"__value\"".into()),
            serde_json::to_string(json).unwrap_or_else(|_| "\"null\"".into())
        ))
        .map(|_| ())
    }

    /// Evaluate a script and return a JavaScript value as JSON text.
    pub fn eval_json(&mut self, script: &str) -> Result<String> {
        if let Some(handle) = self.handle {
            let handle = handle as i32;
            ffi::call_host(script.as_bytes(), |input, out| {
                ffi::js_context_eval_call(handle, input, 0, out)
            })
        } else {
            ffi::call_host(script.as_bytes(), ffi::js_eval_json_call)
        }
    }

    /// Evaluate a script and stringify its result.
    pub fn eval_string(&mut self, script: &str) -> Result<String> {
        if let Some(handle) = self.handle {
            let handle = handle as i32;
            ffi::call_host(script.as_bytes(), |input, out| {
                ffi::js_context_eval_call(handle, input, 1, out)
            })
        } else {
            ffi::call_host(script.as_bytes(), ffi::js_eval_string_call)
        }
    }

    /// Evaluate a script after installing a JSON value as `globalThis[name]`.
    pub fn eval_with_json(&mut self, name: &str, json: &str, script: &str) -> Result<String> {
        self.set_json(name, json)?;
        self.eval_json(script)
    }

    /// Configured loop limit for documentation/debugging.
    pub fn loop_limit(&self) -> u64 {
        self.loop_limit
    }

    /// Configured recursion limit for documentation/debugging.
    pub fn recursion_limit(&self) -> usize {
        self.recursion_limit
    }
}

impl Drop for JsContext {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            ffi::js_context_close_call(handle as i32);
        }
    }
}

/// One-shot evaluation returning JSON text.
pub fn eval_json(script: &str) -> Result<String> {
    JsContext::new().eval_json(script)
}

/// One-shot evaluation returning the string representation.
pub fn eval_string(script: &str) -> Result<String> {
    JsContext::new().eval_string(script)
}
