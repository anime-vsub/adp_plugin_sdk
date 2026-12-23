//! `.adp` package manifest shared by the runtime, author CLI and guest SDK.
//!
//! The manifest is plain JSON so a package can be inspected without running
//! any wasm code. The CLI generates it from `Cargo.toml` metadata and it is
//! gitignored in plugin repositories.

use serde::{Deserialize, Serialize};

use crate::SourceMeta;

pub const PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const ABI_VERSION: u32 = 1;
pub const MANIFEST_ENTRY: &str = "manifest.json";
pub const WASM_ENTRY: &str = "plugin.wasm";
pub const DEFAULT_ICON_ENTRY: &str = "icon.png";

fn default_schema_version() -> u32 {
    PACKAGE_SCHEMA_VERSION
}

fn default_abi_version() -> u32 {
    ABI_VERSION
}

/// Declarative package metadata stored as `manifest.json` inside a `.adp`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Stable source id, e.g. `"sample"`. Must be unique once loaded.
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub description: Option<String>,
    /// BCP-47 content languages offered by the source, e.g. `["vi"]`.
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    #[serde(default = "default_abi_version")]
    pub abi_version: u32,
    /// Optional author/credit string shown in the settings screen.
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// Optional path to the entry wasm; defaults to `plugin.wasm`.
    #[serde(default)]
    pub wasm: Option<String>,
}

impl PluginManifest {
    /// Entry path of the wasm binary inside the archive.
    pub fn wasm_entry(&self) -> &str {
        self.wasm.as_deref().unwrap_or(WASM_ENTRY)
    }

    /// Validate names/versions and the ABI/schema envelope.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != PACKAGE_SCHEMA_VERSION {
            return Err(format!(
                "unsupported manifest schema_version {} (expected {})",
                self.schema_version, PACKAGE_SCHEMA_VERSION
            ));
        }
        if self.abi_version != ABI_VERSION {
            return Err(format!(
                "unsupported plugin ABI version {} (expected {})",
                self.abi_version, ABI_VERSION
            ));
        }
        let id = self.id.trim();
        if id.is_empty() {
            return Err("manifest id must not be empty".to_string());
        }
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(format!(
                "manifest id `{id}` may only contain ascii letters, digits, `-` and `_`"
            ));
        }
        if self.name.trim().is_empty() {
            return Err("manifest name must not be empty".to_string());
        }
        if self.version.trim().is_empty() {
            return Err("manifest version must not be empty".to_string());
        }
        Ok(())
    }

    /// Convert the manifest into the runtime [`SourceMeta`].
    pub fn source_meta(&self) -> Result<SourceMeta, String> {
        self.validate()?;
        let mut languages = self.languages.clone();
        languages.sort();
        languages.dedup();
        Ok(SourceMeta {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            homepage: self.homepage.clone(),
            description: self.description.clone(),
            languages,
            nsfw: self.nsfw,
        })
    }
}
