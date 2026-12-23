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

pub use dto::*;
pub use error::{PluginError, Result};
pub use http::{HttpMethod, HttpRequest, HttpResponse, HttpTransport};
pub use manifest::{
    parse_capability, PluginManifest, ABI_VERSION, DEFAULT_ICON_ENTRY, MANIFEST_ENTRY,
    PACKAGE_SCHEMA_VERSION, WASM_ENTRY,
};
pub use plugin::SourcePlugin;
pub use protocol::{CallRequest, CallResponse, WireError};
