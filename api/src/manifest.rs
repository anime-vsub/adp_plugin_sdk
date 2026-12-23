//! `.adp` package manifest shared by the runtime, author CLI and guest SDK.
//!
//! The manifest is plain JSON so a package can be inspected without running
//! any wasm code. Capabilities use the lowercase names authors write by hand
//! (`"home"`, `"resolve_stream"`, ...) while accepting the enum spellings too.

use serde::{Deserialize, Serialize};

use crate::{Capability, SourceMeta};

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
    /// BCP-47 primary content language, e.g. `"vi"`.
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub nsfw: Option<bool>,
    /// Optional path in the archive to a square icon (defaults to `icon.png`).
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default = "default_abi_version")]
    pub abi_version: u32,
    /// Optional author/credit string shown in the settings screen.
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// Capabilities advertised by the package, e.g. `["home", "search"]`.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Optional path to the entry wasm; defaults to `plugin.wasm`.
    #[serde(default)]
    pub wasm: Option<String>,
}

impl PluginManifest {
    /// Entry path of the wasm binary inside the archive.
    pub fn wasm_entry(&self) -> &str {
        self.wasm.as_deref().unwrap_or(WASM_ENTRY)
    }

    /// Entry path of the icon inside the archive, when declared.
    pub fn icon_entry(&self) -> Option<&str> {
        self.icon.as_deref()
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
        for capability in &self.capabilities {
            parse_capability(capability)?;
        }
        Ok(())
    }

    /// Convert the manifest into the runtime [`SourceMeta`].
    pub fn source_meta(&self) -> Result<SourceMeta, String> {
        self.validate()?;
        let mut capabilities = self.capabilities.clone();
        capabilities.sort();
        capabilities.dedup();
        let capabilities = capabilities
            .iter()
            .map(|cap| parse_capability(cap))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SourceMeta {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            homepage: self.homepage.clone(),
            icon: self.icon.clone(),
            description: self.description.clone(),
            language: self.language.clone(),
            nsfw: self.nsfw,
            capabilities,
        })
    }
}

/// Parse a capability written in kebab/snake/lowercase or enum spelling.
pub fn parse_capability(value: &str) -> Result<Capability, String> {
    let normalized: String = value
        .chars()
        .filter(|c| *c != '_' && *c != '-' && *c != ' ')
        .flat_map(char::to_lowercase)
        .collect();
    match normalized.as_str() {
        "home" => Ok(Capability::Home),
        "search" => Ok(Capability::Search),
        "detail" => Ok(Capability::Detail),
        "episodes" => Ok(Capability::Episodes),
        "seasons" => Ok(Capability::Seasons),
        "resolvestream" => Ok(Capability::ResolveStream),
        "dubtrack" => Ok(Capability::DubTrack),
        "recommendations" => Ok(Capability::Recommendations),
        "listings" | "listing" => Ok(Capability::Listings),
        "filters" | "filter" => Ok(Capability::Filters),
        other => Err(format!("unknown capability `{value}` (`{other}`)")),
    }
}
