//! JavaScript evaluation inside a wasm plugin using `boa_engine`.
//!
//! Many anime sites compute playback URLs in inline scripts; `JsContext`
//! executes that logic in-process with a bounded loop/recursion budget.

use boa_engine::vm::RuntimeLimits;
use boa_engine::{Context, Source};
use plugin_api::{PluginError, Result};

const DEFAULT_LOOP_LIMIT: u64 = 2_000_000;
const DEFAULT_RECURSION_LIMIT: usize = 96;

/// A reusable JavaScript realm.
pub struct JsContext {
    context: Context,
}

impl Default for JsContext {
    fn default() -> Self {
        Self::new()
    }
}

impl JsContext {
    /// Create a realm with conservative default limits.
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_LOOP_LIMIT, DEFAULT_RECURSION_LIMIT)
            .expect("a fresh Boa context always initializes")
    }

    /// Create a realm with explicit loop/recursion limits.
    pub fn with_limits(loop_limit: u64, recursion_limit: usize) -> Result<Self> {
        let mut context = Context::default();
        let mut limits = RuntimeLimits::default();
        limits.set_loop_iteration_limit(loop_limit);
        limits.set_recursion_limit(recursion_limit);
        context.set_runtime_limits(limits);
        Ok(Self { context })
    }

    /// Evaluate a script and return a JavaScript value as JSON text.
    pub fn eval_json(&mut self, script: &str) -> Result<String> {
        let value = self
            .context
            .eval(Source::from_bytes(script))
            .map_err(|e| PluginError::Parse(format!("javascript error: {e}")))?;
        let json = value
            .to_json(&mut self.context)
            .map_err(|e| PluginError::Parse(format!("javascript json error: {e}")))?;
        match json {
            Some(value) => Ok(value.to_string()),
            None => Ok("null".to_string()),
        }
    }

    /// Evaluate a script and stringify its result.
    pub fn eval_string(&mut self, script: &str) -> Result<String> {
        let value = self
            .context
            .eval(Source::from_bytes(script))
            .map_err(|e| PluginError::Parse(format!("javascript error: {e}")))?;
        let text = value
            .to_string(&mut self.context)
            .map_err(|e| PluginError::Parse(format!("javascript stringify error: {e}")))?;
        Ok(text.to_std_string_escaped())
    }

    /// Evaluate a script after installing a JSON value as `globalThis[name]`.
    pub fn eval_with_json(&mut self, name: &str, json: &str, script: &str) -> Result<String> {
        let install = format!(
            "globalThis[{}] = JSON.parse({});",
            serde_json::to_string(name).unwrap_or_else(|_| "\"__value\"".into()),
            serde_json::to_string(json).unwrap_or_else(|_| "\"null\"".into())
        );
        self.context
            .eval(Source::from_bytes(&install))
            .map_err(|e| PluginError::Parse(format!("javascript bind error: {e}")))?;
        self.eval_json(script)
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
