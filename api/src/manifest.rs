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
pub const WASM_ENTRY: &str = "main.wasm";
pub const RHAI_TEXT_ENTRY: &str = "main.rhai";
pub const RHAI_AST_ENTRY: &str = "main.ast";
pub const RHAI_BYTECODE_ENTRY: &str = "main.grain";
pub const LUAU_ENTRY: &str = "main.luau";
pub const DEFAULT_ICON_ENTRY: &str = "icon.png";

/// Runtime representation of a plugin entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginFormat {
    /// WebAssembly module implementing the `adp` ABI.
    #[default]
    Wasm,
    /// Rhai source text.
    RhaiText,
    /// Serialized Rhai AST (JSON bytes).
    RhaiAst,
    /// Rhai Grain bytecode artifact.
    RhaiBytecode,
    /// Luau source text.
    Luau,
}

impl PluginFormat {
    /// Stable manifest value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wasm => "wasm",
            Self::RhaiText => "rhai-text",
            Self::RhaiAst => "rhai-ast",
            Self::RhaiBytecode => "rhai-bytecode",
            Self::Luau => "luau",
        }
    }

    /// Default archive path for this format.
    pub fn default_entry(self) -> &'static str {
        match self {
            Self::Wasm => WASM_ENTRY,
            Self::RhaiText => RHAI_TEXT_ENTRY,
            Self::RhaiAst => RHAI_AST_ENTRY,
            Self::RhaiBytecode => RHAI_BYTECODE_ENTRY,
            Self::Luau => LUAU_ENTRY,
        }
    }

    /// True when the plugin executes a Rhai script instead of wasm.
    pub fn is_rhai(self) -> bool {
        matches!(
            self,
            Self::RhaiText | Self::RhaiAst | Self::RhaiBytecode
        )
    }

    /// True when the plugin executes a Luau script instead of wasm.
    pub fn is_luau(self) -> bool {
        matches!(self, Self::Luau)
    }

    /// True for every interpreted script format (Rhai or Luau).
    pub fn is_script(self) -> bool {
        self.is_rhai() || self.is_luau()
    }

    /// Parse a CLI/manifest format name.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wasm" => Some(Self::Wasm),
            "rhai" | "rhai-text" | "text" => Some(Self::RhaiText),
            "rhai-ast" | "ast" => Some(Self::RhaiAst),
            "rhai-bytecode" | "bytecode" | "grain" | "rhai-grain" => Some(Self::RhaiBytecode),
            "luau" | "luau-text" => Some(Self::Luau),
            _ => None,
        }
    }
}

fn default_schema_version() -> u32 {
    PACKAGE_SCHEMA_VERSION
}

fn default_abi_version() -> u32 {
    ABI_VERSION
}

/// Declarative setting type shown in the host settings UI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSettingKind {
    /// Boolean value stored as `"true"` or `"false"`.
    #[default]
    Toggle,
    /// One value from a fixed list of options.
    Select,
    /// Free-form text value.
    Text,
    /// Masked text value such as an API key or password.
    Secret,
    /// Numeric value bound by `min`/`max`/`step`.
    Stepper,
}

/// One selectable option for a [`PluginSettingKind::Select`] setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSettingOption {
    pub id: String,
    #[serde(default)]
    pub title: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SettingDefaultInput {
    String(String),
    Bool(bool),
    Int(i64),
    Float(f64),
}

fn deserialize_setting_default<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<SettingDefaultInput>::deserialize(deserializer)?.map(|value| match value {
        SettingDefaultInput::String(value) => value,
        SettingDefaultInput::Bool(value) => value.to_string(),
        SettingDefaultInput::Int(value) => value.to_string(),
        SettingDefaultInput::Float(value) => value.to_string(),
    }))
}

/// One declarative plugin setting declared in the package manifest.
///
/// Values live in the plugin's persistent defaults store, so the plugin can
/// read them with `defaults_get`/`settings_get` and the host UI can edit them
/// without loading a separate configuration system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginSetting {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, alias = "subtitle")]
    pub description: Option<String>,
    #[serde(default)]
    pub kind: PluginSettingKind,
    #[serde(
        default,
        deserialize_with = "deserialize_setting_default",
        skip_serializing_if = "Option::is_none"
    )]
    pub default: Option<String>,
    #[serde(default)]
    pub options: Vec<PluginSettingOption>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
}

impl PluginSetting {
    /// Default shown and used when the user has not overridden the setting.
    pub fn default_value(&self) -> String {
        self.default.clone().unwrap_or_else(|| match self.kind {
            PluginSettingKind::Toggle => "false".to_string(),
            PluginSettingKind::Select => self
                .options
                .first()
                .map(|option| option.id.clone())
                .unwrap_or_default(),
            PluginSettingKind::Stepper => self.min.unwrap_or(0.0).to_string(),
            PluginSettingKind::Text | PluginSettingKind::Secret => String::new(),
        })
    }
}

/// Declarative package metadata stored as `manifest.json` inside a `.adp`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Legacy wasm entry path; kept for manifests written before `format`.
    #[serde(default)]
    pub wasm: Option<String>,
    /// Runtime/entry format. Defaults to wasm for older packages.
    #[serde(default)]
    pub format: PluginFormat,
    /// Optional archive entry path overriding the format default.
    #[serde(default)]
    pub entry: Option<String>,
    /// User-configurable settings declared by the source.
    #[serde(default)]
    pub settings: Vec<PluginSetting>,
    /// Optional interactive login page opened in the host browser.
    #[serde(default)]
    pub login_url: Option<String>,
}

impl PluginManifest {
    /// Entry path of the wasm binary inside the archive.
    pub fn wasm_entry(&self) -> &str {
        if self.format == PluginFormat::Wasm {
            self.entry
                .as_deref()
                .or(self.wasm.as_deref())
                .unwrap_or(WASM_ENTRY)
        } else {
            WASM_ENTRY
        }
    }

    /// Entry path of the selected runtime format inside the archive.
    pub fn entry_path(&self) -> &str {
        if self.format == PluginFormat::Wasm {
            return self.wasm_entry();
        }
        self.entry
            .as_deref()
            .filter(|entry| !entry.trim().is_empty())
            .unwrap_or_else(|| self.format.default_entry())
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
        let mut setting_ids = std::collections::HashSet::new();
        for setting in &self.settings {
            let id = setting.id.trim();
            if id.is_empty() {
                return Err("manifest setting id must not be empty".to_string());
            }
            if !setting_ids.insert(id.to_string()) {
                return Err(format!("duplicate manifest setting id `{id}`"));
            }
            if setting.kind == PluginSettingKind::Select && setting.options.is_empty() {
                return Err(format!("select setting `{id}` has no options"));
            }
        }
        let entry = self.entry_path();
        if entry.trim().is_empty()
            || entry.starts_with('/')
            || entry.contains('\\')
            || entry.split('/').any(|part| part == ".." || part.is_empty())
        {
            return Err(format!("manifest entry `{entry}` is not a safe archive path"));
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
