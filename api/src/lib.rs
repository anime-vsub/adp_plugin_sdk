//! Stable, host-agnostic contract between the application and media source plugins.
//!
//! Everything in this crate must stay free of OS-specific APIs (no filesystem, no
//! network sockets, no threads). A plugin gets an [`HttpTransport`] injected and
//! returns plain data, so the same parser can later be compiled to a WASM module
//! and driven by a different transport without touching the parsing logic.

pub mod dto;
pub mod error;
pub mod http;
pub mod manifest;
pub mod plugin;
pub mod protocol;
pub mod webview;

pub use dto::*;
pub use error::{PluginError, Result};
pub use http::{HttpMethod, HttpRequest, HttpResponse, HttpTransport};
pub use manifest::{
    PluginFormat, PluginManifest, PluginSetting, PluginSettingKind, PluginSettingOption,
    ABI_VERSION, DEFAULT_ICON_ENTRY, MANIFEST_ENTRY, PACKAGE_SCHEMA_VERSION, RHAI_AST_ENTRY,
    RHAI_BYTECODE_ENTRY, RHAI_TEXT_ENTRY, WASM_ENTRY,
};
pub use plugin::SourcePlugin;
pub use protocol::{BinaryResponse, HostReply, PluginCall, WireError};
pub use webview::{LoginRequest, LoginResponse, WebViewCookie, WebViewRequest, WebViewResponse};
