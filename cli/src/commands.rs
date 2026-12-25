use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use api::PluginManifest;
use serde_json::json;
use zip::write::SimpleFileOptions;

const CUSTOM_GETRANDOM_CFG: &str = "--cfg getrandom_backend=\"custom\"";

/// Published home of the authoring SDK. `adp init` points generated plugins at
/// this repository so a fresh plugin builds without a local SDK checkout.
pub const SDK_REPO: &str = "https://github.com/anime-vsub/adp_plugin_sdk";

/// Branch the generated crates track. Plugins follow the newest SDK; the ABI
/// version guard in `manifest.json` keeps incompatible packages out of the app.
pub const SDK_BRANCH: &str = "main";

pub struct InitOptions {
    pub path: Option<PathBuf>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub languages: Vec<String>,
    pub homepage: String,
    pub sdk_path: Option<PathBuf>,
    pub force: bool,
}

type CliResult<T> = Result<T, String>;

pub fn init(options: InitOptions) -> CliResult<()> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let dir = options.path.unwrap_or_else(|| cwd.clone());
    let dir_name = dir
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "source".to_string());
    let default_id = sanitize_id(&dir_name);
    let id = options
        .id
        .map(|value| sanitize_id(&value))
        .unwrap_or(default_id);
    let crate_name = format!("adp_{}", id.replace('-', "_"));
    let name = options.name.unwrap_or_else(|| dir_name.clone());
    // Path dependencies are opt-in only; the default is the published repository.
    let sdk_path = match options.sdk_path {
        Some(path) => normalize_sdk_dir(&path).or(Some(path)),
        None => std::env::var("ADP_SDK_PATH")
            .ok()
            .and_then(|value| normalize_sdk_dir(Path::new(&value))),
    };
    let languages = if options.languages.is_empty() {
        vec!["vi".to_string()]
    } else {
        options.languages.clone()
    };
    let languages_toml = languages
        .iter()
        .map(|language| format!("{language:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let description = format!("{name} source for ani_dub");
    let manifest = PluginManifest {
        schema_version: api::PACKAGE_SCHEMA_VERSION,
        id: id.clone(),
        name: name.clone(),
        version: "0.1.0".into(),
        homepage: options.homepage.clone(),
        description: Some(description.clone()),
        languages: languages.clone(),
        nsfw: Some(false),
        abi_version: api::ABI_VERSION,
        author: None,
        license: Some("MIT".into()),
        wasm: Some("plugin.wasm".into()),
    };
    manifest.validate()?;

    fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join(".cargo")).map_err(|e| e.to_string())?;

    // Generated crates depend on the published git repository by default, so a
    // plugin scaffolded anywhere builds without a local SDK checkout. Passing
    // `--sdk-path` (or `ADP_SDK_PATH`) switches to path dependencies for SDK
    // development against an unpublished working copy.
    let sdk_dep = match sdk_path {
        Some(sdk) => {
            let relative = relative_path(&dir, &sdk);
            format!(
                "sdk = {{ path = {:?} }}\napi = {{ path = {:?} }}",
                relative.to_string_lossy(),
                relative
                    .parent()
                    .map(|parent| parent.join("api").to_string_lossy().to_string())
                    .unwrap_or_else(|| "../api".to_string())
            )
        }
        None => {
            let dep = format!("{{ git = \"{SDK_REPO}\", branch = \"{SDK_BRANCH}\" }}");
            format!("sdk = {dep}\napi = {dep}")
        }
    };

    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2021"
description = {description:?}
homepage = {homepage:?}
license = "MIT"

[package.metadata.adp]
id = {id:?}
name = {name:?}
languages = [{languages_toml}]
nsfw = false

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
{sdk_dep}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
strip = true
"#,
        homepage = options.homepage,
    );
    write_file(&dir.join("Cargo.toml"), cargo_toml, options.force)?;
    write_file(
        &dir.join(".cargo/config.toml"),
        "[target.wasm32-unknown-unknown]\nrustflags = [\"--cfg\", 'getrandom_backend=\"custom\"']\n",
        options.force,
    )?;
    write_file(
        &dir.join(".gitignore"),
        "/manifest.json\n/target/\n*.wasm\n*.adp\n",
        false,
    )
    .or_else(|error| {
        if error.contains("already exists") {
            Ok(())
        } else {
            Err(error)
        }
    })?;
    write_file(
        &dir.join("src/lib.rs"),
        starter_source(&id, &name),
        options.force,
    )?;
    // The manifest is generated from Cargo.toml and gitignored; create it now
    // so editors can inspect the effective package metadata.
    write_manifest(&dir, &manifest)?;
    // Package requires an icon. Try the homepage favicon first and fall back to
    // a valid placeholder so offline scaffolding still succeeds.
    if (options.force || !dir.join("icon.png").exists()) && ensure_icon(&dir, &manifest).is_err() {
        fs::write(dir.join("icon.png"), placeholder_png()).map_err(|e| e.to_string())?;
    }
    println!("Initialized plugin `{id}` in {}", dir.display());
    println!("Next: adp package {}", dir.display());
    Ok(())
}

fn starter_source(id: &str, name: &str) -> String {
    format!(
        r#"//! {name} — ani_dub wasm source plugin.

use sdk::prelude::*;

#[derive(Default)]
struct Source;

impl SourcePlugin for Source {{
    fn meta(&self) -> SourceMeta {{
        // The host reads these fields from the generated manifest.json.
        SourceMeta {{
            id: "{id}".into(),
            name: "{name}".into(),
            version: "0.1.0".into(),
            homepage: "https://example.com".into(),
            description: Some("{name} source for ani_dub".into()),
            languages: vec!["vi".into()],
            ..Default::default()
        }}
    }}

    fn get_home(&self) -> Result<HomeFeed> {{
        Ok(HomeFeed::default())
    }}

    fn search(&self, query: SearchQuery) -> Result<SearchPage> {{
        Ok(SearchPage {{
            query: query.text,
            ..Default::default()
        }})
    }}

    fn get_update_detail(
        &self,
        media: MediaRef,
        update_details: bool,
        update_episodes: bool,
    ) -> Result<MediaDetail> {{
        let _ = (media, update_details, update_episodes);
        Err(PluginError::Unsupported("update_detail".into()))
    }}

    fn resolve_stream(&self, request: StreamRequest) -> Result<ResolvedStream> {{
        let _ = request;
        Err(PluginError::Unsupported("resolve_stream".into()))
    }}
}}

register_source!(Source);
"#
    )
}

pub fn build(path: Option<&Path>, debug: bool) -> CliResult<PathBuf> {
    let dir = resolve_plugin_dir(path)?;
    let manifest = manifest_for(&dir)?;
    let crate_name = crate_name(&dir)?;
    let mut command = Command::new("cargo");
    command.args(["build", "--target", "wasm32-unknown-unknown"]);
    if !debug {
        command.arg("--release");
    }
    command.current_dir(&dir);
    let existing = std::env::var("RUSTFLAGS").unwrap_or_default();
    let rustflags = if existing.contains("getrandom_backend") {
        existing
    } else if existing.trim().is_empty() {
        CUSTOM_GETRANDOM_CFG.to_string()
    } else {
        format!("{existing} {CUSTOM_GETRANDOM_CFG}")
    };
    command.env("RUSTFLAGS", rustflags);
    let status = command
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build failed for plugin `{}`", manifest.id));
    }
    let profile = if debug { "debug" } else { "release" };
    let wasm = find_wasm(&dir, &crate_name, profile)
        .ok_or_else(|| format!("no wasm artifact found for crate `{crate_name}`"))?;
    println!("Built {}", wasm.display());
    Ok(wasm)
}

pub struct PackageOptions {
    pub out: Option<PathBuf>,
    pub no_build: bool,
    pub wasm: Option<PathBuf>,
    pub debug: bool,
}

pub fn package(path: Option<&Path>, options: PackageOptions) -> CliResult<PathBuf> {
    let dir = resolve_plugin_dir(path)?;
    let manifest = manifest_for(&dir)?;
    let wasm_path = match options.wasm {
        Some(path) => absolute_from(&dir, &path),
        None if options.no_build => {
            let crate_name = crate_name(&dir)?;
            let profile = if options.debug { "debug" } else { "release" };
            find_wasm(&dir, &crate_name, profile).ok_or_else(|| {
                format!(
                    "no built wasm found for `{}`; run `adp build` first",
                    manifest.id
                )
            })?
        }
        None => build(Some(&dir), options.debug)?,
    };
    let bytes = package_bytes(&dir, &manifest, &wasm_path)?;
    let out = options
        .out
        .map(|path| absolute_from(&dir, &path))
        .unwrap_or_else(|| dir.join(format!("{}.adp", manifest.id)));
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out, bytes).map_err(|e| e.to_string())?;
    println!("Created package {}", out.display());
    Ok(out)
}

fn package_bytes(dir: &Path, manifest: &PluginManifest, wasm_path: &Path) -> CliResult<Vec<u8>> {
    manifest.validate()?;
    let wasm = fs::read(wasm_path).map_err(|e| format!("cannot read wasm: {e}"))?;
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        writer
            .start_file(api::MANIFEST_ENTRY, options)
            .map_err(|e| e.to_string())?;
        writer
            .write_all(
                serde_json::to_string_pretty(manifest)
                    .map_err(|e| e.to_string())?
                    .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        writer
            .start_file(manifest.wasm_entry(), options)
            .map_err(|e| e.to_string())?;
        writer.write_all(&wasm).map_err(|e| e.to_string())?;

        let icon_path = ensure_icon(dir, manifest)?;
        let icon = fs::read(&icon_path).map_err(|e| e.to_string())?;
        writer
            .start_file(api::DEFAULT_ICON_ENTRY, options)
            .map_err(|e| e.to_string())?;
        writer.write_all(&icon).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(buffer.into_inner())
}

pub fn verify(path: Option<&Path>) -> CliResult<()> {
    let (manifest, wasm, label) = resolve_verify_target(path)?;
    let info = inspect_wasm(&wasm)?;
    println!("OK {label}");
    println!("  id:          {}", manifest.id);
    println!("  version:     {}", manifest.version);
    println!("  abi:         v{}", manifest.abi_version);
    println!("  wasm bytes:  {}", wasm.len());
    println!("  imports:     {}", info.imports.len());
    println!("  exports:     {}", info.exports.len());
    for required in REQUIRED_EXPORTS {
        if !info.exports.iter().any(|name| name == required) {
            return Err(format!(
                "wasm module is missing required export `{required}`"
            ));
        }
    }
    if !info.exports.iter().any(|name| name == "memory") {
        return Err("wasm module is missing exported `memory`".into());
    }
    for (module, name) in &info.imports {
        if module != "adp"
            || !matches!(
                name.as_str(),
                "http_request" | "log" | "now_ms" | "cache_get" | "cache_set"
            )
        {
            return Err(format!(
                "wasm module imports disallowed symbol `{module}::{name}`"
            ));
        }
    }
    Ok(())
}

const REQUIRED_EXPORTS: &[&str] = &[
    "adp_abi_version",
    "adp_alloc",
    "adp_free",
    "adp_free_result",
    "adp_call",
];

struct WasmInfo {
    imports: Vec<(String, String)>,
    exports: Vec<String>,
}

fn inspect_wasm(wasm: &[u8]) -> CliResult<WasmInfo> {
    if !wasm.starts_with(b"\0asm") {
        return Err("file is not a wasm module".into());
    }
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    for payload in wasmparser::Parser::new(0).parse_all(wasm) {
        match payload.map_err(|e| format!("invalid wasm module: {e}"))? {
            wasmparser::Payload::ImportSection(reader) => {
                for import in reader {
                    let import = import.map_err(|e| format!("invalid wasm import: {e}"))?;
                    match import {
                        wasmparser::Imports::Single(_, import) => {
                            imports.push((import.module.to_string(), import.name.to_string()));
                        }
                        wasmparser::Imports::Compact1 { module, items } => {
                            for item in items {
                                let item = item.map_err(|e| format!("invalid wasm import: {e}"))?;
                                imports.push((module.to_string(), item.name.to_string()));
                            }
                        }
                        wasmparser::Imports::Compact2 { module, names, .. } => {
                            for name in names {
                                let name = name.map_err(|e| format!("invalid wasm import: {e}"))?;
                                imports.push((module.to_string(), name.to_string()));
                            }
                        }
                    }
                }
            }
            wasmparser::Payload::ExportSection(reader) => {
                for export in reader {
                    let export = export.map_err(|e| format!("invalid wasm export: {e}"))?;
                    exports.push(export.name.to_string());
                }
            }
            _ => {}
        }
    }
    Ok(WasmInfo { imports, exports })
}

fn resolve_verify_target(path: Option<&Path>) -> CliResult<(PluginManifest, Vec<u8>, String)> {
    match path {
        Some(path) if path.is_dir() => verify_target_from_dir(path),
        Some(path) => {
            let package = read_package(path)?;
            Ok((package.0, package.1, path.display().to_string()))
        }
        None => {
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            if let Some(adp) = find_single_adp(&cwd) {
                let (manifest, wasm) = read_package(&adp)?;
                Ok((manifest, wasm, adp.display().to_string()))
            } else {
                verify_target_from_dir(&cwd)
            }
        }
    }
}

fn verify_target_from_dir(dir: &Path) -> CliResult<(PluginManifest, Vec<u8>, String)> {
    let manifest = manifest_for(dir)?;
    let crate_name = crate_name(dir)?;
    let wasm_path = find_wasm(dir, &crate_name, "release")
        .or_else(|| find_wasm(dir, &crate_name, "debug"))
        .ok_or_else(|| {
            format!(
                "no built wasm found in {}; run `adp build` first",
                dir.display()
            )
        })?;
    let wasm = fs::read(&wasm_path).map_err(|e| format!("cannot read wasm: {e}"))?;
    Ok((manifest, wasm, wasm_path.display().to_string()))
}

fn read_package(path: &Path) -> CliResult<(PluginManifest, Vec<u8>)> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("cannot open zip archive: {e}"))?;
    let manifest = {
        let mut file = archive
            .by_name(api::MANIFEST_ENTRY)
            .map_err(|_| "archive is missing manifest.json".to_string())?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        let manifest: PluginManifest =
            serde_json::from_slice(&data).map_err(|e| format!("invalid manifest.json: {e}"))?;
        manifest.validate()?;
        manifest
    };
    let wasm = {
        let mut file = archive
            .by_name(manifest.wasm_entry())
            .map_err(|_| format!("archive is missing `{}`", manifest.wasm_entry()))?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| e.to_string())?;
        data
    };
    Ok((manifest, wasm))
}

pub fn serve(dir: &Path, host: &str, port: u16) -> CliResult<()> {
    let dir = fs::canonicalize(dir).map_err(|e| format!("invalid directory: {e}"))?;
    let listener =
        TcpListener::bind((host, port)).map_err(|e| format!("cannot bind {host}:{port}: {e}"))?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    println!("Serving {} at http://{address}", dir.display());
    println!("  GET /            repository index (JSON)");
    println!("  GET /<name>.adp  package download");
    let base_url = format!("http://{address}");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let _ = handle_request(&mut stream, &dir, &base_url);
    }
    Ok(())
}

fn handle_request(
    stream: &mut std::net::TcpStream,
    dir: &Path,
    base_url: &str,
) -> std::io::Result<()> {
    let mut buffer = [0u8; 4096];
    let read = stream.read(&mut buffer)?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let line = request.lines().next().unwrap_or_default();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or("/");
    if method != "GET" && method != "HEAD" {
        return respond(
            stream,
            405,
            "text/plain; charset=utf-8",
            b"method not allowed",
        );
    }
    let path = target.split('?').next().unwrap_or("/");
    if path == "/" || path == "/index.json" {
        let body = repo_index_json(dir, base_url).unwrap_or_else(|e| e.to_string().into_bytes());
        return respond(stream, 200, "application/json; charset=utf-8", &body);
    }
    let name = path.trim_start_matches('/');
    if name.contains('/') || name.contains("..") || !name.ends_with(".adp") {
        return respond(stream, 404, "text/plain; charset=utf-8", b"not found");
    }
    match fs::read(dir.join(name)) {
        Ok(bytes) => {
            if method == "HEAD" {
                respond(stream, 200, "application/octet-stream", &[])
            } else {
                respond(stream, 200, "application/octet-stream", &bytes)
            }
        }
        Err(_) => respond(stream, 404, "text/plain; charset=utf-8", b"not found"),
    }
}

fn respond(
    stream: &mut std::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.0 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

pub fn repo_index(dir: &Path, out: Option<&Path>, base_url: &str) -> CliResult<()> {
    let json = repo_index_json(dir, base_url)?;
    let out = out
        .map(|path| path.to_path_buf())
        .unwrap_or_else(|| dir.join("index.json"));
    fs::write(&out, &json).map_err(|e| e.to_string())?;
    println!("Wrote {}", out.display());
    Ok(())
}

fn repo_index_json(dir: &Path, base_url: &str) -> CliResult<Vec<u8>> {
    let mut entries = Vec::new();
    let mut adp_files = Vec::new();
    if dir.is_dir() {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("adp") {
                adp_files.push(path);
            }
        }
    }
    adp_files.sort();
    for path in adp_files {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        match read_package(&path).and_then(|(manifest, wasm)| {
            inspect_wasm(&wasm)?;
            Ok(manifest)
        }) {
            Ok(manifest) => {
                entries.push(json!({
                    "id": manifest.id,
                    "name": manifest.name,
                    "version": manifest.version,
                    "description": manifest.description,
                    "languages": manifest.languages,
                    "nsfw": manifest.nsfw,
                    "abi_version": manifest.abi_version,
                    "file": file_name,
                    "size": size,
                    "url": format!("{}/{}", base_url.trim_end_matches('/'), file_name),
                }));
            }
            Err(error) => {
                entries.push(json!({
                    "file": file_name,
                    "size": size,
                    "error": error,
                }));
            }
        }
    }
    let payload = json!({
        "schema_version": api::PACKAGE_SCHEMA_VERSION,
        "plugins": entries,
    });
    let mut body = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    body.push(b'\n');
    Ok(body)
}

fn resolve_plugin_dir(path: Option<&Path>) -> CliResult<PathBuf> {
    let dir = match path {
        Some(path) => {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map_err(|e| e.to_string())?
                    .join(path)
            }
        }
        None => std::env::current_dir().map_err(|e| e.to_string())?,
    };
    if !dir.is_dir() {
        return Err(format!("plugin directory {} does not exist", dir.display()));
    }
    Ok(fs::canonicalize(&dir).unwrap_or(dir))
}

fn manifest_for(dir: &Path) -> CliResult<PluginManifest> {
    let manifest = parse_cargo_manifest(dir)?;
    manifest.validate()?;
    write_manifest(dir, &manifest)?;
    Ok(manifest)
}

fn write_manifest(dir: &Path, manifest: &PluginManifest) -> CliResult<()> {
    let text = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())? + "\n";
    fs::write(dir.join(api::MANIFEST_ENTRY), text).map_err(|e| e.to_string())
}

fn parse_cargo_manifest(dir: &Path) -> CliResult<PluginManifest> {
    let cargo_toml = dir.join("Cargo.toml");
    let text = fs::read_to_string(&cargo_toml)
        .map_err(|e| format!("cannot read {}: {e}", cargo_toml.display()))?;
    let value: toml::Value =
        toml::from_str(&text).map_err(|e| format!("invalid {}: {e}", cargo_toml.display()))?;
    let package = value
        .get("package")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("{} has no [package] table", cargo_toml.display()))?;
    let text_field = |key: &str| {
        package
            .get(key)
            .and_then(toml::Value::as_str)
            .map(str::to_string)
    };
    let crate_name = text_field("name")
        .ok_or_else(|| format!("{} has no package.name", cargo_toml.display()))?;
    let adp = package
        .get("metadata")
        .and_then(|metadata| metadata.get("adp"))
        .and_then(toml::Value::as_table);
    let adp_text = |key: &str| {
        adp.and_then(|table| table.get(key))
            .and_then(toml::Value::as_str)
            .map(str::to_string)
    };
    let version = adp_text("version")
        .or_else(|| text_field("version"))
        .unwrap_or_else(|| "0.1.0".into());
    let id = adp_text("id").unwrap_or_else(|| sanitize_id(&crate_name));
    let name = adp_text("name").unwrap_or_else(|| crate_name.replace('_', " "));
    let homepage = text_field("homepage")
        .or_else(|| adp_text("homepage"))
        .unwrap_or_default();
    let description = text_field("description").or_else(|| adp_text("description"));
    let license = text_field("license").or_else(|| adp_text("license"));
    let author = text_field("authors").or_else(|| adp_text("author"));
    let nsfw = adp
        .and_then(|table| table.get("nsfw"))
        .and_then(toml::Value::as_bool);
    let languages = adp
        .and_then(|table| table.get("languages"))
        .and_then(toml::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|values| !values.is_empty())
        .unwrap_or_else(|| vec!["vi".to_string()]);
    Ok(PluginManifest {
        schema_version: api::PACKAGE_SCHEMA_VERSION,
        id,
        name,
        version,
        homepage,
        description,
        languages,
        nsfw,
        abi_version: api::ABI_VERSION,
        author,
        license,
        wasm: Some("plugin.wasm".into()),
    })
}

/// Resolve the package icon: use an existing `icon.png`, otherwise fetch the
/// homepage favicon and convert it to PNG so every package ships a real icon.
fn ensure_icon(dir: &Path, manifest: &PluginManifest) -> CliResult<PathBuf> {
    let path = dir.join(api::DEFAULT_ICON_ENTRY);
    if path.is_file() {
        let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        if size > 0 {
            return Ok(path);
        }
    }
    let homepage = manifest.homepage.trim();
    if homepage.is_empty() {
        return Err(format!(
            "{} is missing; add an icon.png or set the package homepage to fetch its favicon",
            path.display()
        ));
    }
    let base = homepage.trim_end_matches('/');
    let favicon_url = format!("{base}/favicon.ico");
    let client = reqwest::blocking::Client::builder()
        .user_agent(http_client_agent())
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|error| format!("cannot create HTTP client: {error}"))?;
    let response = client
        .get(&favicon_url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("cannot fetch {favicon_url}: {error}"))?;
    let mut bytes = Vec::new();
    response
        .take(2 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {favicon_url}: {error}"))?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("cannot decode {favicon_url}: {error}"))?;
    let mut png = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| format!("cannot encode {favicon_url} as png: {error}"))?;
    fs::write(&path, &png).map_err(|e| e.to_string())?;
    Ok(path)
}

fn http_client_agent() -> &'static str {
    "adp-cli/0.1 (+https://github.com/anime-vsub/adp_plugin_sdk)"
}

fn crate_name(dir: &Path) -> CliResult<String> {
    let cargo_toml = dir.join("Cargo.toml");
    let text = fs::read_to_string(&cargo_toml)
        .map_err(|e| format!("cannot read {}: {e}", cargo_toml.display()))?;
    let mut in_package = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = trimmed.strip_prefix("name") {
                if let Some((_, value)) = rest.split_once('=') {
                    let value = value.trim().trim_matches('"').trim_matches('\'');
                    if !value.is_empty() {
                        return Ok(value.replace('-', "_"));
                    }
                }
            }
        }
    }
    Err(format!("no [package] name in {}", cargo_toml.display()))
}

fn find_wasm(dir: &Path, crate_name: &str, profile: &str) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(target) = std::env::var("CARGO_TARGET_DIR") {
        roots.push(PathBuf::from(target));
    }
    let mut current = Some(dir);
    while let Some(candidate) = current {
        roots.push(candidate.join("target"));
        current = candidate.parent();
    }
    for root in roots {
        let candidate = root
            .join("wasm32-unknown-unknown")
            .join(profile)
            .join(format!("{crate_name}.wasm"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_single_adp(dir: &Path) -> Option<PathBuf> {
    let mut matches: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("adp"))
        .collect();
    matches.sort();
    if matches.len() == 1 {
        matches.pop()
    } else {
        None
    }
}

fn sanitize_id(value: &str) -> String {
    let mut id = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            id.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_matches('-').to_string();
    if id.is_empty() {
        "source".into()
    } else {
        id
    }
}

fn write_file(path: &Path, content: impl AsRef<[u8]>, force: bool) -> CliResult<()> {
    if path.exists() && !force {
        return Err(format!(
            "{} already exists (use --force to overwrite)",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, content).map_err(|e| e.to_string())
}

fn absolute_from(dir: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    }
}

fn normalize_sdk_dir(path: &Path) -> Option<PathBuf> {
    let candidates = [path.to_path_buf(), path.join("sdk")];
    for candidate in candidates {
        if candidate.join("Cargo.toml").is_file() {
            // The env var may point at the workspace root; prefer the crate dir.
            if candidate.join("src/lib.rs").is_file() {
                return Some(fs::canonicalize(&candidate).unwrap_or(candidate));
            }
        }
    }
    None
}

fn relative_path(from: &Path, to: &Path) -> PathBuf {
    let from = fs::canonicalize(from).unwrap_or_else(|_| from.to_path_buf());
    let to = fs::canonicalize(to).unwrap_or_else(|_| to.to_path_buf());
    let from_parts: Vec<_> = from.components().collect();
    let to_parts: Vec<_> = to.components().collect();
    let common = from_parts
        .iter()
        .zip(to_parts.iter())
        .take_while(|(a, b)| a == b)
        .count();
    if common == 0 {
        return to;
    }
    let mut result = PathBuf::new();
    for _ in common..from_parts.len() {
        result.push("..");
    }
    for part in &to_parts[common..] {
        result.push(part.as_os_str());
    }
    if result.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        result
    }
}

fn placeholder_png() -> Vec<u8> {
    // 1x1 transparent PNG.
    const DATA: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    DATA.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("adp-cli-{label}-{}-{nanos}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn valid_wasm() -> Vec<u8> {
        wat::parse_str(
            r#"(module
  (memory (export "memory") 1)
  (func (export "adp_abi_version") (result i32) i32.const 1)
  (func (export "adp_alloc") (param i32) (result i32) i32.const 0)
  (func (export "adp_free") (param i32 i32))
  (func (export "adp_free_result") (param i32))
  (func (export "adp_call") (param i32 i32) (result i32) i32.const 0)
)"#,
        )
        .unwrap()
    }

    fn fixture_plugin(label: &str) -> (TempDir, PathBuf) {
        let temp = TempDir::new(label);
        let dir = temp.path();
        fs::write(
            dir.join("Cargo.toml"),
            r#"[package]
name = "demo"
version = "0.2.0"
edition = "2021"
description = "fixture source"
homepage = "https://example.test"
license = "MIT"

[package.metadata.adp]
id = "demo"
name = "Demo Source"
languages = ["vi"]
nsfw = false
"#,
        )
        .unwrap();
        fs::write(dir.join("plugin.wasm"), valid_wasm()).unwrap();
        fs::write(dir.join("icon.png"), b"png").unwrap();
        let adp = package(
            Some(dir),
            PackageOptions {
                out: Some(PathBuf::from("demo.adp")),
                no_build: true,
                wasm: Some(PathBuf::from("plugin.wasm")),
                debug: false,
            },
        )
        .unwrap();
        (temp, adp)
    }

    #[test]
    fn init_scaffolds_files_and_requires_force_to_overwrite() {
        let temp = TempDir::new("init");
        let dir = temp.path().join("sample");
        let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk");
        let options = |force| InitOptions {
            path: Some(dir.clone()),
            id: Some("Sample Source".into()),
            name: Some("Sample Source".into()),
            languages: vec!["vi".into()],
            homepage: "https://example.test".into(),
            sdk_path: Some(sdk.clone()),
            force,
        };
        init(options(false)).unwrap();
        assert!(dir.join("manifest.json").is_file());
        assert!(dir.join("src/lib.rs").is_file());
        assert!(!dir.join("locales").exists());
        assert!(dir.join("icon.png").is_file());
        let gitignore = fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gitignore.contains("manifest.json"));
        let config = fs::read_to_string(dir.join(".cargo/config.toml")).unwrap();
        assert!(config.contains("getrandom_backend=\"custom\""));
        let cargo = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(cargo.contains("sdk"));
        let source = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert!(source.contains("register_source!"));
        let manifest: PluginManifest =
            serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap();
        manifest.validate().unwrap();
        assert_eq!(manifest.id, "sample-source");

        let error = init(options(false)).unwrap_err();
        assert!(error.contains("already exists"));
        init(options(true)).unwrap();
    }

    #[test]
    fn init_defaults_to_the_published_sdk_repository() {
        let temp = TempDir::new("init-git");
        let dir = temp.path().join("remote");
        // `ADP_SDK_PATH` is deliberately ignored here: a plugin scaffolded on a
        // machine without a local checkout must still be buildable.
        std::env::remove_var("ADP_SDK_PATH");
        init(InitOptions {
            path: Some(dir.clone()),
            id: Some("remote".into()),
            name: Some("Remote Source".into()),
            languages: vec!["vi".into()],
            homepage: "https://example.test".into(),
            sdk_path: None,
            force: false,
        })
        .unwrap();
        let cargo = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let expected = format!("git = \"{SDK_REPO}\", branch = \"{SDK_BRANCH}\"");
        assert!(
            cargo.contains(&format!("sdk = {{ {expected} }}")),
            "unexpected dependency: {cargo}"
        );
        assert!(cargo.contains(&format!("api = {{ {expected} }}")));
        assert!(SDK_REPO.ends_with("anime-vsub/adp_plugin_sdk"));
    }

    #[test]
    fn package_verify_and_repo_index_round_trip() {
        let (temp, adp) = fixture_plugin("package");
        assert!(adp.is_file());
        verify(Some(&adp)).unwrap();

        let mut archive = zip::ZipArchive::new(fs::File::open(&adp).unwrap()).unwrap();
        let mut names: Vec<_> = (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().unwrap().to_string())
            .collect();
        names.sort();
        assert_eq!(names, vec!["icon.png", "manifest.json", "plugin.wasm"]);

        let index = temp.path().join("index.json");
        repo_index(temp.path(), Some(&index), "https://repo.test/plugins").unwrap();
        let payload: serde_json::Value =
            serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        let plugins = payload["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0]["id"], "demo");
        assert_eq!(plugins[0]["version"], "0.2.0");
        assert_eq!(plugins[0]["url"], "https://repo.test/plugins/demo.adp");
    }

    #[test]
    fn verify_rejects_missing_exports_and_disallowed_imports() {
        let temp = TempDir::new("verify");
        let wasm_path = temp.path().join("bad.wasm");
        let bad = wat::parse_str(r#"(module (memory (export "memory") 1))"#).unwrap();
        fs::write(&wasm_path, bad).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            r#"[package]
name = "demo"
version = "0.2.0"
edition = "2021"
description = "fixture source"
homepage = "https://example.test"

[package.metadata.adp]
id = "demo"
name = "Demo Source"
languages = ["vi"]
"#,
        )
        .unwrap();
        fs::write(temp.path().join("icon.png"), b"png").unwrap();
        let error = package(
            Some(temp.path()),
            PackageOptions {
                out: Some(PathBuf::from("bad.adp")),
                no_build: true,
                wasm: Some(wasm_path),
                debug: false,
            },
        )
        .unwrap();
        let error = verify(Some(&error)).unwrap_err();
        assert!(error.contains("missing required export"));

        let disallowed = wat::parse_str(
            r#"(module
  (import "env" "danger" (func $danger))
  (memory (export "memory") 1)
  (func (export "adp_abi_version") (result i32) i32.const 1)
  (func (export "adp_alloc") (param i32) (result i32) i32.const 0)
  (func (export "adp_free") (param i32 i32))
  (func (export "adp_free_result") (param i32))
  (func (export "adp_call") (param i32 i32) (result i32) i32.const 0)
)"#,
        )
        .unwrap();
        fs::write(temp.path().join("disallowed.wasm"), disallowed).unwrap();
        let adp = package(
            Some(temp.path()),
            PackageOptions {
                out: Some(PathBuf::from("disallowed.adp")),
                no_build: true,
                wasm: Some(PathBuf::from("disallowed.wasm")),
                debug: false,
            },
        )
        .unwrap();
        let error = verify(Some(&adp)).unwrap_err();
        assert!(error.contains("env::danger"));
    }
}
