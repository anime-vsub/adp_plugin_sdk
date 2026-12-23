//! Authoring SDK for ani_dub `.adp` media source plugins.
//!
//! A plugin implements [`SourcePlugin`] from [`plugin_api`], registers it with
//! [`register_plugin!`], and gets HTML parsing (`dom_query`) and JavaScript
//! execution (`boa_engine`) linked directly into its wasm module.

pub mod abi;
mod ffi;
pub mod host;
pub mod html;
pub mod js;
mod macros;

pub use dom_query::{Document, Selection};
pub use host::LogLevel;
pub use html::{parse, parse_fragment, resolve_url, strip_tags, SelectionExt};
pub use js::JsContext;
pub use plugin_api;
pub use plugin_api::*;
pub use serde_json::json;

/// Convenience imports for source crates.
pub mod prelude {
    pub use crate::host;
    pub use crate::html;
    pub use crate::html::{parse, parse_fragment, resolve_url, strip_tags, SelectionExt};
    pub use crate::js::{self, JsContext};
    pub use crate::plugin_api::*;
    pub use crate::{
        log_debug, log_error, log_info, log_warn, println, register_plugin, register_source,
    };
    pub use serde_json::json;
}

/// Deterministic bytes for `getrandom` when `boa_engine` runs inside wasm
/// without a JS host. Plugins compile with `--cfg getrandom_backend="custom"`
/// (the CLI sets this automatically and `init` writes `.cargo/config.toml`).
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[unsafe(no_mangle)]
pub unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> std::result::Result<(), getrandom::Error> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut state = STATE.load(Ordering::Relaxed) ^ (len as u64).rotate_left(17);
    for index in 0..len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        unsafe {
            *dest.add(index) = (state & 0xFF) as u8;
        }
    }
    STATE.store(state, Ordering::Relaxed);
    Ok(())
}
