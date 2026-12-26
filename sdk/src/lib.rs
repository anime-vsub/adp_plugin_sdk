//! Authoring SDK for ani_dub `.adp` media source plugins.
//!
//! A plugin implements [`SourcePlugin`] from [`api`], registers it with
//! [`register_plugin!`], and uses host-provided HTML parsing and JavaScript
//! execution through the `adp::html_*` and `adp::js_eval` imports. The wasm
//! module no longer embeds an HTML parser or a JavaScript engine.

pub mod abi;
mod ffi;
pub mod host;
pub mod html;
pub mod js;
pub mod webview;
mod macros;

pub use api;
pub use api::*;
pub use host::{LogLevel, Request};
pub use html::{
    escape, parse, parse_fragment, parse_fragment_with_uri, parse_with_uri, resolve_url,
    strip_tags, unescape, Document, Element, Elements, HttpResponseExt, Selection, SelectionExt,
    WebViewResponseExt,
};
pub use js::JsContext;
pub use webview::WebView;
pub use serde_json::json;

/// Convenience imports for source crates.
pub mod prelude {
    pub use crate::api::*;
    pub use crate::host::{self, Request};
    pub use crate::html;
    pub use crate::html::{
        escape, parse, parse_fragment, parse_fragment_with_uri, parse_with_uri, resolve_url,
        strip_tags, unescape, Element, Elements, HttpResponseExt, SelectionExt, WebViewResponseExt,
    };
    pub use crate::js::{self, JsContext};
    pub use crate::webview::{self, WebView};
    pub use crate::{
        log_debug, log_error, log_info, log_warn, println, register_plugin, register_source,
    };
    pub use serde_json::json;
}
