use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use api::{PluginFormat, PluginManifest};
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
    pub format: PluginFormat,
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
    // Generated plugins always reference the published GitHub SDK by default.
    // Local path dependencies are opt-in via `--sdk-path` for SDK development.
    let sdk_path = match options.sdk_path {
        Some(path) => normalize_sdk_dir(&path).or(Some(path)),
        None => None,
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
        wasm: (options.format == PluginFormat::Wasm).then(|| api::WASM_ENTRY.into()),
        format: options.format,
        entry: (options.format != PluginFormat::Wasm)
            .then(|| options.format.default_entry().to_string()),
        settings: Vec::new(),
        login_url: None,
    };
    manifest.validate()?;

    fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join(".cargo")).map_err(|e| e.to_string())?;

    // Generated crates depend on the published git repository by default, so a
    // plugin scaffolded anywhere builds without a local SDK checkout. Passing
    // `--sdk-path` (or `ADP_SDK_PATH`) switches to path dependencies for SDK
    // development against an unpublished working copy.
    let (sdk_dep, testkit_dep) = match sdk_path {
        Some(sdk) => {
            let relative = relative_path(&dir, &sdk);
            let sdk_root = relative
                .parent()
                .map(|parent| parent.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(".."));
            (
                format!(
                    "sdk = {{ path = {:?} }}\napi = {{ path = {:?} }}",
                    relative.to_string_lossy(),
                    sdk_root.join("api").to_string_lossy(),
                ),
                format!(
                    "{{ path = {:?} }}",
                    sdk_root.join("testkit").to_string_lossy()
                ),
            )
        }
        None => {
            let dep = format!("{{ git = \"{SDK_REPO}\", branch = \"{SDK_BRANCH}\" }}");
            (format!("sdk = {dep}\napi = {dep}"), dep)
        }
    };

    // Keep `[package.metadata.adp]` terse in plugin Cargo.toml files:
    // `wasm`, `text`, `ast` or `bytecode` (long names remain accepted).
    let cargo_format = match options.format {
        PluginFormat::Wasm => "wasm",
        PluginFormat::RhaiText => "text",
        PluginFormat::RhaiAst => "ast",
        PluginFormat::RhaiBytecode => "bytecode",
        PluginFormat::Luau => "luau",
    };
    let format_line = match options.format {
        PluginFormat::Wasm => String::new(),
        _ => format!("format = {cargo_format:?}\n"),
    };
    let common = format!(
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
{format_line}"#,
        homepage = options.homepage,
    );
    // Rhai sources are interpreted/bundled by the app and never compiled to
    // WebAssembly, so their Cargo manifest only carries package metadata.
    let cargo_toml = if options.format == PluginFormat::Wasm {
        format!(
            r#"{common}
[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
{sdk_dep}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"

[dev-dependencies]
testkit = {testkit_dep}

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
strip = true
"#
        )
    } else {
        common
    };
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_file(&dir.join("Cargo.toml"), cargo_toml, options.force)?;
    if options.format == PluginFormat::Wasm {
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
    } else if options.format.is_luau() {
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
            &dir.join("lib.luau"),
            starter_luau_lib(),
            options.force,
        )?;
        write_file(
            &dir.join("main.luau"),
            starter_luau_source(&id, &name),
            options.force,
        )?;
    } else {
        write_file(
            &dir.join(".gitignore"),
            "/manifest.json\n/target/\n*.wasm\n*.grain\n*.adp\n",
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
            &dir.join("lib.rhai"),
            starter_rhai_lib(),
            options.force,
        )?;
        write_file(
            &dir.join("main.rhai"),
            starter_rhai_source(&id, &name),
            options.force,
        )?;
    }
    fs::create_dir_all(dir.join("tests")).map_err(|e| e.to_string())?;
    let cases = if options.format == PluginFormat::Wasm {
        starter_cases()
    } else {
        starter_script_cases()
    };
    write_file(&dir.join("tests/cases.json"), cases, options.force)?;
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

fn resolve_repo_root(repo: Option<&Path>) -> CliResult<PathBuf> {
    let root = match repo {
        Some(path) => path.to_path_buf(),
        None => std::env::current_dir().map_err(|e| e.to_string())?,
    };
    Ok(fs::canonicalize(&root).unwrap_or(root))
}

/// Initialize the directory layout of a plugin monorepo.
pub fn repo_init_repository(path: Option<&Path>, force: bool) -> CliResult<()> {
    let root = match path {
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
    fs::create_dir_all(root.join("sources")).map_err(|e| e.to_string())?;
    fs::create_dir_all(root.join("public")).map_err(|e| e.to_string())?;
    fs::create_dir_all(root.join(".github/workflows")).map_err(|e| e.to_string())?;

    let gitignore = root.join(".gitignore");
    if force || !gitignore.exists() {
        fs::write(
            &gitignore,
            "target/\n*.wasm\n**/target/\n*.adp\n!public/*.adp\nsources/*/manifest.json\n",
        )
        .map_err(|e| e.to_string())?;
    }

    let title = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "plugin-repo".to_string());
    let readme = root.join("README.md");
    if force || !readme.exists() {
        fs::write(
            &readme,
            format!(
                r#"# {title}

ani_dub plugin repository. Each source lives in `sources/<id>` and every
published package is built into `public/` (served from the `gh-pages` branch).

## Layout

```text
sources/<id>/   Plugin source (Cargo.toml metadata + main.wasm / main.rhai)
public/         Built .adp packages and generated index.json
```

## Add a plugin

```bash
adp repo add my-source --id my-source --name "My Source" --language vi
# Wasm plugin (default): Cargo.toml depends on the published GitHub SDK.
adp repo add my-rhai --id my-rhai --format text
adp repo add my-ast  --id my-ast  --format ast
adp repo add my-grain --id my-grain --format bytecode
```

Rhai formats are configured in `[package.metadata.adp]` in `Cargo.toml`:
`format = "text"`, `format = "ast"` or `format = "bytecode"`. Rhai is never
compiled to WebAssembly; `text` packages `main.rhai`, `ast` packages `main.ast`
and `bytecode` packages `main.grain`.

## Build and publish

```bash
adp repo list
adp repo check
adp repo build --base-url https://raw.githubusercontent.com/<owner>/<repo>/gh-pages
```

GitHub Actions runs the same build on pushes to `main` and force-publishes only
`public/` to the `gh-pages` branch. Generated packages and index files are never
committed to `main`. The app installs this repository from:

```text
https://raw.githubusercontent.com/<owner>/<repo>/gh-pages/index.json
```
"#
            ),
        )
        .map_err(|e| e.to_string())?;
    }

    let agents = root.join("AGENTS.md");
    if force || !agents.exists() {
        fs::write(
            &agents,
            r#"# Agent Guide - ani_dub plugin repository

## Layout

- `sources/<id>/`: one plugin per directory. Metadata lives in
  `[package.metadata.adp]` inside `Cargo.toml`.
- `public/`: generated `.adp` packages and `index.json`. Do not commit generated
  build output to the main branch; CI publishes it to `gh-pages`.

## Conventions

- Wasm plugins depend on the published GitHub SDK:
  `sdk = { git = "https://github.com/anime-vsub/adp_plugin_sdk", branch = "main" }`
  and the matching `api` dependency. Use `--sdk-path` only for local SDK work.
- Use the `serde_json` and `derive` combination to encode/decode JSON via `struct` declarations.
- If the plugin code becomes too long, split it into multiple files rather than keeping everything in a single file.
- `get_filters`, `get_listings` is a dynamic function, meaning it can utilize the Request object to determine the returned list, rather than relying on a static declaration.
- Rust plugins always build to wasm, so they omit `format` in
  `[package.metadata.adp]`. Rhai plugins use `format = "text" | "ast" | "bytecode"`;
  Rhai cannot be compiled to wasm.
- Package metadata lives only in `Cargo.toml`: required keys in
  `[package.metadata.adp]` are `id`, `name`, `languages` and `nsfw`; optional
  keys are `format`, `entry`, `version`, `homepage`, `description`, `license`,
  `author`, `settings` and `login_url`. Unknown keys are rejected.
- Do not implement `meta()` in `lib.rs`; the host reads metadata from the
  generated `manifest.json`, so a guest `meta()` is ignored. Importing and
  declaring `id`/`name`/version twice causes drift and has no effect.
- Entry names are `main.wasm`, `main.rhai`, `main.ast` or `main.grain`.
- Rhai modules are sibling `.rhai` files imported with `import "lib.rhai" as lib;`.

## Commands

```bash
adp repo list
adp repo add <id> --id <id> --name "Display Name" --language vi --format wasm|text|ast|bytecode
adp repo check
adp repo build --base-url <published-public-url>
adp repo index public --out public/index.json --base-url <published-public-url>
```

CI (`.github/workflows/build.yml`) checks formatting, clippy, tests, plugin
sources, builds every source and pushes `public/` to the `gh-pages` branch;
never commit generated output back to `main`.
"#,
        )
        .map_err(|e| e.to_string())?;
    }

    let workflow = root.join(".github/workflows/build.yml");
    if force || !workflow.exists() {
        fs::write(
            &workflow,
            r#"name: Build plugins

on:
  push:
    branches: [main]
  workflow_dispatch:

permissions:
  contents: write

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: wasm32-unknown-unknown
          components: rustfmt, clippy

      - uses: Swatinem/rust-cache@v2

      - name: Install adp CLI
        run: cargo install --git https://github.com/anime-vsub/adp_plugin_sdk cli --force

      - name: Check Cargo.toml and source code
        run: adp repo check

      - name: Format, clippy and tests
        run: |
          set -euo pipefail
          for dir in sources/*; do
            [ -f "$dir/Cargo.toml" ] || continue
            [ -f "$dir/src/lib.rs" ] || continue
            echo "::group::checks in $dir"
            (cd "$dir" && cargo fmt -- --check)
            (cd "$dir" && cargo clippy --target wasm32-unknown-unknown -- -D warnings)
            (cd "$dir" && cargo test)
            echo "::endgroup::"
          done

      - name: Build plugin packages
        run: |
          BASE_URL="https://raw.githubusercontent.com/${{ github.repository }}/gh-pages"
          adp repo build --base-url "$BASE_URL"

      - name: Publish public to gh-pages
        uses: peaceiris/actions-gh-pages@v4
        with:
          github_token: ${{ secrets.GITHUB_TOKEN }}
          publish_dir: ./public
          publish_branch: gh-pages
          force_orphan: true
"#,
        )
        .map_err(|e| e.to_string())?;
    }

    println!("Initialized plugin repository in {}", root.display());
    Ok(())
}

pub struct RepoAddOptions {
    pub id: String,
    pub name: Option<String>,
    pub languages: Vec<String>,
    pub homepage: String,
    pub sdk_path: Option<PathBuf>,
    pub force: bool,
    pub format: PluginFormat,
    pub repo: Option<PathBuf>,
}

/// Add one plugin source under `<repo>/sources/<id>`.
pub fn repo_add(options: RepoAddOptions) -> CliResult<()> {
    let root = resolve_repo_root(options.repo.as_deref())?;
    if !root.join("sources").is_dir() {
        return Err(format!(
            "`{}` is not a plugin repository (missing `sources/`); run `adp repo init` first",
            root.display()
        ));
    }
    let id = sanitize_id(&options.id);
    let dir = root.join("sources").join(&id);
    let name = options.name.unwrap_or_else(|| id.clone());
    init(InitOptions {
        path: Some(dir.clone()),
        id: Some(id.clone()),
        name: Some(name),
        languages: options.languages,
        homepage: options.homepage,
        sdk_path: options.sdk_path,
        force: options.force,
        format: options.format,
    })?;
    println!("Repository plugin `{id}` created in {}", dir.display());
    println!(
        "Next: adp package {} --out public/{id}.adp",
        dir.display()
    );
    println!("Then: adp repo build --base-url <published-public-url>");
    Ok(())
}

/// List the plugin sources in a repository.
pub fn repo_list(repo: Option<&Path>) -> CliResult<()> {
    let root = resolve_repo_root(repo)?;
    let sources = root.join("sources");
    if !sources.is_dir() {
        return Err(format!("`{}` has no `sources/` directory", root.display()));
    }
    let mut dirs = Vec::new();
    for entry in fs::read_dir(&sources).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() && path.join("Cargo.toml").is_file() {
            dirs.push(path);
        }
    }
    dirs.sort();
    for dir in dirs {
        let manifest = parse_cargo_manifest(&dir)?;
        println!(
            "{}  {}  v{}  [{}]  {}",
            manifest.id,
            manifest.name,
            manifest.version,
            manifest.format.as_str(),
            dir.display()
        );
    }
    Ok(())
}

/// Check metadata and source for every plugin source in a repository.
pub fn repo_check(repo: Option<&Path>) -> CliResult<()> {
    let root = resolve_repo_root(repo)?;
    let sources = root.join("sources");
    if !sources.is_dir() {
        return Err(format!(
            "repository `{}` has no `sources/` directory",
            root.display()
        ));
    }
    let mut plugin_dirs: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&sources).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() && path.join("Cargo.toml").is_file() {
            plugin_dirs.push(path);
        }
    }
    plugin_dirs.sort();
    if plugin_dirs.is_empty() {
        return Err(format!(
            "no plugin sources found under `{}`",
            sources.display()
        ));
    }
    let count = plugin_dirs.len();
    for dir in plugin_dirs {
        check(Some(&dir))?;
    }
    println!("Checked {count} plugin source(s)");
    Ok(())
}

/// Validate metadata and source code without producing a `.adp` package.
///
/// Rust crates run `cargo check --target wasm32-unknown-unknown`; Rhai plugins
/// compile every source/module file and validate `[package.metadata.adp]`.
pub fn check(path: Option<&Path>) -> CliResult<()> {
    let dir = resolve_plugin_dir(path)?;
    let manifest = manifest_for(&dir)?;
    if manifest.format.is_rhai() {
        let main_source = dir.join("main.rhai");
        let main_source = if main_source.is_file() {
            main_source
        } else {
            dir.join(manifest.entry_path())
        };
        if !main_source.is_file() {
            return Err(format!(
                "Rhai entry source `{}` is missing",
                main_source.display()
            ));
        }
        let modules = collect_rhai_modules(&dir);
        if modules.is_empty() {
            return Err(format!("no Rhai source files found in {}", dir.display()));
        }
        for (name, bytes) in &modules {
            let source = std::str::from_utf8(bytes)
                .map_err(|_| format!("Rhai source `{name}` is not valid UTF-8"))?;
            rhai_engine()
                .compile(source)
                .map_err(|e| format!("Rhai compile error in `{name}`: {e}"))?;
        }
        println!("OK {} (Rhai source check)", manifest.id);
        println!("  format:      {}", manifest.format.as_str());
        println!("  source:      {}", main_source.display());
        println!("  modules:     {}", modules.len());
        return Ok(());
    }

    if manifest.format.is_luau() {
        let main_source = dir.join("main.luau");
        let main_source = if main_source.is_file() {
            main_source
        } else {
            dir.join(manifest.entry_path())
        };
        if !main_source.is_file() {
            return Err(format!(
                "Luau entry source `{}` is missing",
                main_source.display()
            ));
        }
        let bytes = fs::read(&main_source).map_err(|e| e.to_string())?;
        std::str::from_utf8(&bytes)
            .map_err(|_| format!("Luau source `{}` is not valid UTF-8", main_source.display()))?;
        println!("OK {} (Luau source check)", manifest.id);
        println!("  format:      {}", manifest.format.as_str());
        println!("  source:      {}", main_source.display());
        return Ok(());
    }

    let mut command = Command::new("cargo");
    command.args(["check", "--target", "wasm32-unknown-unknown"]);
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
        return Err(format!("cargo check failed for plugin `{}`", manifest.id));
    }
    println!("OK {} (cargo check wasm32-unknown-unknown)", manifest.id);
    Ok(())
}

/// Build and package every source under `<repo>/sources/` into an output
/// directory (normally `public/`) and regenerate its `index.json`.
pub fn repo_build(
    repo: Option<&Path>,
    out: Option<PathBuf>,
    base_url: &str,
    debug: bool,
) -> CliResult<()> {
    let root = resolve_repo_root(repo)?;
    let sources = root.join("sources");
    if !sources.is_dir() {
        return Err(format!(
            "repository `{}` has no `sources/` directory",
            root.display()
        ));
    }
    let out_dir = out
        .map(|path| {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        })
        .unwrap_or_else(|| root.join("public"));
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let mut plugin_dirs: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&sources).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() && path.join("Cargo.toml").is_file() {
            plugin_dirs.push(path);
        }
    }
    plugin_dirs.sort();
    if plugin_dirs.is_empty() {
        return Err(format!(
            "no plugin sources found under `{}`",
            sources.display()
        ));
    }

    let count = plugin_dirs.len();
    for dir in plugin_dirs {
        let manifest = manifest_for(&dir)?;
        let out_path = out_dir.join(format!("{}.adp", manifest.id));
        package(
            Some(&dir),
            PackageOptions {
                out: Some(out_path),
                no_build: false,
                wasm: None,
                entry: None,
                format: None,
                debug,
            },
        )?;
    }
    repo_index(&out_dir, Some(&out_dir.join("index.json")), base_url)?;
    println!("Built {count} plugin(s) into {}", out_dir.display());
    Ok(())
}

fn starter_source(_id: &str, name: &str) -> String {
    format!(
        r#"//! {name} — ani_dub wasm source plugin.

use sdk::prelude::*;

#[derive(Default)]
struct Source;

impl SourcePlugin for Source {{
    // Metadata comes from Cargo.toml (`[package]` and `[package.metadata.adp]`).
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

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn fixture_cases_pass() {{
        let suite = testkit::FixtureSuite::load(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/cases.json"
        ))
        .expect("load fixture cases");
        testkit::assert_source_cases(&Source, &suite).expect("fixture cases pass");
    }}
}}
"#
    )
}

fn starter_cases() -> String {
    r#"{
  "cases": [
    {
      "name": "home returns a feed",
      "call": "get_home",
      "expect": { "sections": [] }
    },
    {
      "name": "search echoes the query",
      "call": "search",
      "input": {
        "text": "demo",
        "page": { "page": 1, "per_page": 10 },
        "filters": []
      },
      "expect": { "query": "demo", "items": [], "has_more": false }
    }
  ]
}
"#
    .to_string()
}

fn starter_script_cases() -> String {
    r#"{
  "fixtures": [
    {
      "url": "https://example.com/watch/42",
      "status": 200,
      "headers": { "content-type": "text/html" },
      "body": "<html><body><video><source src='https://cdn.example.test/42.m3u8'></video></body></html>"
    }
  ],
  "cases": [
    {
      "name": "home returns a feed",
      "call": "get_home",
      "expect": { "sections": [] }
    },
    {
      "name": "search echoes the query",
      "call": "search",
      "input": {
        "text": "demo",
        "page": { "page": 1, "per_page": 10 },
        "filters": []
      },
      "expect": { "query": "demo", "items": [], "has_more": false }
    },
    {
      "name": "resolve stream reads the fixture page",
      "call": "resolve_stream",
      "input": {
        "media": { "id": "42", "url": "https://example.com/watch/42" },
        "group_index": 0,
        "episode_index": 0
      },
      "expect": {
        "episode_label": "1",
        "group_label": "Server 1",
        "source": { "kind": "Hls", "url": "https://cdn.example.test/42.m3u8" }
      }
    }
  ]
}
"#
    .to_string()
}

fn starter_rhai_lib() -> String {
    r#"// Shared helpers for this Rhai source.
// Imported from main.rhai via `import "lib.rhai" as lib;`.
fn empty_sections() {
    []
}

fn source_name(name) {
    name
}

// Minimal StreamSource map for the resolve_stream entry.
fn stream_source(url) {
    #{
        kind: "Hls",
        url: url,
        name: "Rhai Player",
        quality: (),
        language: "vi",
        video_id: (),
        referer: (),
        user_agent: (),
        headers: [],
        is_content: false,
        subtitles: (),
        intro: (),
        outro: (),
        dub: (),
        dub_fallback_url: (),
        hint: #{ speed_segments: [], default_speed: 1.0 }
    }
}
"#
    .to_string()
}

fn starter_rhai_source(id: &str, name: &str) -> String {
    format!(
        r#"// {name} — ani_dub Rhai source plugin.
// Entry functions receive/return maps matching the adp JSON schema.
// Built-in Rhai SDK methods:
//   http_get(url).html().select("video source").first().attr("src")
//   request(url).header("Referer", ...).timeout(5000).send()
// Raw helpers are also available: html_parse/select/text/attr,
// js_eval/js_context_*, webview_request, cache_get/set, defaults_*, log.
import "lib.rhai" as lib;

fn get_home() {{
    #{{ sections: lib::empty_sections() }}
}}

fn search(query) {{
    #{{ query: query.text, items: [], has_more: false }}
}}

fn get_listings() {{
    [ #{{ id: "latest", name: "Mới nhất", kind: "Default" }} ]
}}

fn get_filters() {{
    []
}}

fn get_update_detail(media, update_details, update_episodes) {{
    throw "unsupported: update_detail for " + media.id;
}}

fn resolve_stream(request) {{
    let url = "https://example.com/watch/" + request.media.id;
    let page = http_get(url).html();

    // Prefer <video><source src=...>; fall back to <video src=...>.
    let src = page.select("video source").first().attr("src");
    if src == () {{
        src = page.select("video").first().attr("src");
    }}
    if src == () {{
        throw "video src not found";
    }}

    log("info", "resolved {id}: " + src);
    #{{
        episode_label: "" + (request.episode_index + 1),
        group_label: "Server 1",
        source: lib::stream_source(src),
        alternatives: []
    }}
}}
"#
    )
}

fn starter_luau_lib() -> String {
    r#"-- Shared helpers for this Luau source.
-- Imported from main.luau via `local lib = require("lib")`.

local lib = {}

function lib.empty_sections()
    return {}
end

-- Minimal StreamSource table for the resolve_stream entry.
function lib.stream_source(url)
    return {
        kind = "Hls",
        url = url,
        name = "Luau Player",
        quality = nil,
        language = "vi",
        video_id = nil,
        referer = nil,
        user_agent = nil,
        headers = {},
        is_content = false,
        subtitles = nil,
        intro = nil,
        outro = nil,
        dub = nil,
        dub_fallback_url = nil,
        hint = { speed_segments = {}, default_speed = 1.0 },
    }
end

return lib
"#
    .to_string()
}

fn starter_luau_source(_id: &str, name: &str) -> String {
    format!(
        r#"-- {name} — ani_dub Luau source plugin.
-- Entry functions receive/return tables matching the adp schema.
-- Built-in Luau SDK methods:
--   http_get(url):html():select("video source"):first():attr("src")
--   request(url):header("Referer", ...):timeout(5000):send()
-- Raw helpers are also available: parse_html/select/text/attr,
-- js_eval/js_context_*, webview_request, cache_get/set, defaults_*, log.
local lib = require("lib")

function get_home()
    return {{ sections = lib.empty_sections() }}
end

function search(query)
    return {{ query = query.text, items = {{}}, has_more = false }}
end

function get_listings()
    return {{ {{ id = "latest", name = "Mới nhất", kind = "Default" }} }}
end

function get_filters()
    return {{}}
end

function get_update_detail(media, update_details, update_episodes)
    error("unsupported: update_detail for " .. media.id)
end

function resolve_stream(request)
    local url = "https://example.com/watch/" .. request.media.id
    local page = http_get(url):html()

    -- Prefer <video><source src=...>; fall back to <video src=...>.
    local src = page:select("video source"):first():attr("src")
    if src == nil or src == "" then
        src = page:select("video"):first():attr("src")
    end
    if src == nil or src == "" then
        error("video src not found")
    end

    log("info", "resolved {{id}}: " .. src)
    return {{
        episode_label = tostring(request.episode_index + 1),
        group_label = "Server 1",
        source = lib.stream_source(src),
        alternatives = {{}},
    }}
end
"#
    )
}

pub fn build(path: Option<&Path>, debug: bool) -> CliResult<PathBuf> {
    let dir = resolve_plugin_dir(path)?;
    let manifest = manifest_for(&dir)?;
    if manifest.format.is_script() {
        return Err(format!(
            "`{}` is a script plugin and cannot be compiled to WebAssembly; package it directly with `adp package`",
            manifest.id,
        ));
    }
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
    let wasm_bytes = fs::read(&wasm).map_err(|e| format!("cannot read wasm: {e}"))?;
    inspect_entry(&manifest, &wasm_bytes)?;
    println!("Built {}", wasm.display());
    Ok(wasm)
}

pub struct PackageOptions {
    pub out: Option<PathBuf>,
    pub no_build: bool,
    pub wasm: Option<PathBuf>,
    pub entry: Option<PathBuf>,
    pub format: Option<String>,
    pub debug: bool,
}

pub fn package(path: Option<&Path>, options: PackageOptions) -> CliResult<PathBuf> {
    let dir = resolve_plugin_dir(path)?;
    let mut manifest = manifest_for(&dir)?;
    let requested_format = match options.format.as_deref() {
        Some(value) => Some(
            PluginFormat::parse(value)
                .ok_or_else(|| format!("unknown plugin format `{value}`"))?,
        ),
        None => None,
    };
    let target_format = requested_format.unwrap_or(manifest.format);
    manifest.format = target_format;
    manifest.wasm = (target_format == PluginFormat::Wasm).then(|| api::WASM_ENTRY.into());
    manifest.entry = (target_format != PluginFormat::Wasm)
        .then(|| target_format.default_entry().to_string());
    manifest.validate()?;
    write_manifest(&dir, &manifest)?;

    let input_path = match options.entry.or(options.wasm) {
        Some(path) => Some(absolute_from(&dir, &path)),
        None => None,
    };
    let entry_bytes = if target_format.is_rhai() {
        let source_path = match input_path {
            Some(path) => path,
            None => {
                let preferred = dir.join("main.rhai");
                if preferred.is_file() {
                    preferred
                } else {
                    dir.join(manifest.entry_path())
                }
            }
        };
        rhai_entry_from_source(&source_path, target_format)?
    } else if target_format.is_luau() {
        let source_path = match input_path {
            Some(path) => path,
            None => {
                let preferred = dir.join("main.luau");
                if preferred.is_file() {
                    preferred
                } else {
                    dir.join(manifest.entry_path())
                }
            }
        };
        let bytes = fs::read(&source_path)
            .map_err(|e| format!("cannot read Luau source {}: {e}", source_path.display()))?;
        std::str::from_utf8(&bytes)
            .map_err(|_| format!("Luau source {} is not valid UTF-8", source_path.display()))?;
        bytes
    } else {
        let wasm_path = match input_path {
            Some(path) => path,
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
        fs::read(&wasm_path).map_err(|e| format!("cannot read wasm: {e}"))?
    };
    verify_entry(&manifest, &entry_bytes, &manifest.id)?;
    let bytes = package_bytes(&dir, &manifest, &entry_bytes)?;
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

fn rhai_engine() -> rhai::Engine {
    let mut engine = rhai::Engine::new();
    engine.set_max_string_size(4 * 1024 * 1024);
    engine.set_max_array_size(65_536);
    engine.set_max_map_size(65_536);
    engine
}

/// Compile a Rhai source file into the bytes stored in the package entry for
/// `format`: raw UTF-8 text, a JSON AST envelope, or Grain bytecode.
fn rhai_entry_from_source(source_path: &Path, format: PluginFormat) -> CliResult<Vec<u8>> {
    let source = fs::read_to_string(source_path)
        .map_err(|e| format!("cannot read Rhai source {}: {e}", source_path.display()))?;
    let ast = rhai_engine()
        .compile(&source)
        .map_err(|e| format!("Rhai compile error: {e}"))?;
    match format {
        PluginFormat::RhaiText => Ok(source.into_bytes()),
        PluginFormat::RhaiAst => {
            let envelope = json!({
                "kind": "rhai-ast",
                "source": source,
            });
            serde_json::to_vec_pretty(&envelope).map_err(|e| e.to_string())
        }
        PluginFormat::RhaiBytecode => {
            let program = rhai::grain::Compiler::new().compile(&ast);
            program
                .write()
                .map_err(|e| format!("cannot encode Rhai Grain bytecode: {e}"))
        }
        PluginFormat::Wasm => Err("wasm is not a Rhai entry format".into()),
        PluginFormat::Luau => Err("luau is not a Rhai entry format".into()),
    }
}

fn validate_rhai_entry(format: PluginFormat, bytes: &[u8]) -> CliResult<()> {
    match format {
        PluginFormat::RhaiText => {
            let source = std::str::from_utf8(bytes)
                .map_err(|_| "Rhai entry is not valid UTF-8".to_string())?;
            rhai_engine()
                .compile(source)
                .map(|_| ())
                .map_err(|e| format!("Rhai compile error: {e}"))
        }
        PluginFormat::RhaiAst => {
            let value: serde_json::Value = serde_json::from_slice(bytes)
                .map_err(|e| format!("invalid Rhai AST envelope: {e}"))?;
            let source = value
                .get("source")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| "Rhai AST envelope is missing `source`".to_string())?;
            rhai_engine()
                .compile(source)
                .map(|_| ())
                .map_err(|e| format!("Rhai compile error: {e}"))
        }
        PluginFormat::RhaiBytecode => {
            rhai::grain::Program::read(bytes)
                .map(|_| ())
                .map_err(|e| format!("invalid Rhai Grain bytecode: {e}"))
        }
        PluginFormat::Wasm => Err("wasm is not a Rhai format".into()),
        PluginFormat::Luau => Err("luau is not a Rhai format".into()),
    }
}

/// Collect sibling `.rhai` files so Rhai `import` statements resolve
/// from the packaged archive.
fn collect_rhai_modules(dir: &Path) -> Vec<(String, Vec<u8>)> {
    collect_script_modules(dir, "rhai")
}

fn collect_script_modules(dir: &Path, extension: &str) -> Vec<(String, Vec<u8>)> {
    fn walk(
        root: &Path,
        current: &Path,
        extension: &str,
        out: &mut Vec<(String, Vec<u8>)>,
    ) {
        let Ok(entries) = fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                if name == "target" || name.starts_with('.') {
                    continue;
                }
                walk(root, &path, extension, out);
                continue;
            }
            let matches = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext == extension);
            if !matches {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let archive_name = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            if let Ok(bytes) = fs::read(&path) {
                out.push((archive_name, bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, extension, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn package_bytes(dir: &Path, manifest: &PluginManifest, entry_bytes: &[u8]) -> CliResult<Vec<u8>> {
    manifest.validate()?;
    if manifest.format == PluginFormat::Wasm && !entry_bytes.starts_with(b"\0asm") {
        return Err("entry is not a wasm module".into());
    }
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
            .start_file(manifest.entry_path(), options)
            .map_err(|e| e.to_string())?;
        writer.write_all(entry_bytes).map_err(|e| e.to_string())?;

        if manifest.format.is_rhai() {
            for (name, bytes) in collect_script_modules(dir, "rhai") {
                if name == manifest.entry_path() {
                    continue;
                }
                writer
                    .start_file(&name, options)
                    .map_err(|e| e.to_string())?;
                writer.write_all(&bytes).map_err(|e| e.to_string())?;
            }
        } else if manifest.format.is_luau() {
            for (name, bytes) in collect_script_modules(dir, "luau") {
                if name == manifest.entry_path() {
                    continue;
                }
                writer
                    .start_file(&name, options)
                    .map_err(|e| e.to_string())?;
                writer.write_all(&bytes).map_err(|e| e.to_string())?;
            }
        }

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

pub fn test_plugin(path: Option<&Path>, cases: Option<&Path>) -> CliResult<()> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut cleanup: Option<PathBuf> = None;
    let (package_path, plugin_dir) = match path {
        Some(path) if path.is_file() => {
            let package_path = absolute_from(&cwd, path);
            let plugin_dir = package_path.parent().map(Path::to_path_buf);
            (package_path, plugin_dir)
        }
        Some(path) => {
            let dir = resolve_plugin_dir(Some(path))?;
            let manifest = manifest_for(&dir)?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let tmp = std::env::temp_dir()
                .join(format!("adp-test-{}-{stamp}", manifest.id));
            fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
            let out = tmp.join(format!("{}.adp", manifest.id));
            package(
                Some(&dir),
                PackageOptions {
                    out: Some(out.clone()),
                    no_build: false,
                    wasm: None,
                    entry: None,
                    format: None,
                    debug: false,
                },
            )?;
            cleanup = Some(tmp);
            (out, Some(dir))
        }
        None => {
            if cwd.join("Cargo.toml").is_file() {
                let dir = resolve_plugin_dir(None)?;
                let manifest = manifest_for(&dir)?;
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_nanos())
                    .unwrap_or(0);
                let tmp = std::env::temp_dir()
                    .join(format!("adp-test-{}-{stamp}", manifest.id));
                fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
                let out = tmp.join(format!("{}.adp", manifest.id));
                package(
                    Some(&dir),
                    PackageOptions {
                        out: Some(out.clone()),
                        no_build: false,
                        wasm: None,
                        entry: None,
                        format: None,
                        debug: false,
                    },
                )?;
                cleanup = Some(tmp);
                (out, Some(dir))
            } else if let Some(adp) = find_single_adp(&cwd) {
                (adp.clone(), None)
            } else {
                return Err(format!(
                    "no plugin directory or .adp package found in {}",
                    cwd.display()
                ));
            }
        }
    };

    let result = (|| -> CliResult<()> {
        let cases_path = if let Some(cases) = cases {
            absolute_from(&cwd, cases)
        } else {
            let mut candidates = Vec::new();
            if let Some(dir) = &plugin_dir {
                candidates.push(dir.join("tests/cases.json"));
                candidates.push(dir.join("cases.json"));
            }
            candidates.push(cwd.join("tests/cases.json"));
            candidates.push(cwd.join("cases.json"));
            candidates
                .into_iter()
                .find(|path| path.is_file())
                .ok_or_else(|| {
                    "no fixture cases found; create tests/cases.json or pass `--cases`".to_string()
                })?
        };
        let suite = testkit::FixtureSuite::load(&cases_path)?;
        let manifest = read_package(&package_path).map(|(manifest, _)| manifest)?;
        let services = Arc::new(plugin_runtime::HostServices {
            source_id: manifest.id.clone(),
            transport: suite.transport(),
            logs: Arc::new(plugin_runtime::NoopLogSink),
            defaults: Arc::new(plugin_runtime::MemoryDefaults::default()),
            webview: Arc::new(plugin_runtime::NoopWebView),
            auth: Arc::new(plugin_runtime::NoopAuth),
        });
        let plugin = plugin_runtime::Plugin::open(
            &package_path,
            services,
            plugin_runtime::PluginLimits::strict(),
        )
        .map_err(|error| error.to_string())?;
        let report = testkit::run_source_cases(&plugin, &suite);
        for case in &report.results {
            if case.passed {
                println!("ok {} [{}]", case.name, case.call);
            } else {
                eprintln!(
                    "FAILED {} [{}]: {}",
                    case.name,
                    case.call,
                    case.error.as_deref().unwrap_or("unknown error")
                );
            }
        }
        println!(
            "{} passed, {} failed",
            report.passed(),
            report.failures()
        );
        if report.is_success() {
            Ok(())
        } else {
            Err(format!("{} test case(s) failed", report.failures()))
        }
    })();

    if let Some(dir) = cleanup {
        let _ = fs::remove_dir_all(dir);
    }
    result
}

pub fn verify(path: Option<&Path>) -> CliResult<()> {
    let (manifest, entry, label) = resolve_verify_target(path)?;
    verify_entry(&manifest, &entry, &label)
}

/// Validate an entry artifact without printing. Shared by `adp build`,
/// `adp package` and `adp repo index` so invalid packages are never published.
fn inspect_entry(manifest: &PluginManifest, entry: &[u8]) -> CliResult<Option<WasmInfo>> {
    if manifest.format.is_rhai() {
        validate_rhai_entry(manifest.format, entry)?;
        return Ok(None);
    }
    if manifest.format.is_luau() {
        std::str::from_utf8(entry)
            .map_err(|_| "Luau entry is not valid UTF-8".to_string())?;
        return Ok(None);
    }
    let info = inspect_wasm(entry)?;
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
        if module != "adp" || !ALLOWED_IMPORTS.contains(&name.as_str()) {
            return Err(format!(
                "wasm module imports disallowed symbol `{module}::{name}`"
            ));
        }
    }
    Ok(Some(info))
}

fn verify_entry(manifest: &PluginManifest, entry: &[u8], label: &str) -> CliResult<()> {
    let info = inspect_entry(manifest, entry)?;
    println!("OK {label}");
    println!("  id:          {}", manifest.id);
    println!("  version:     {}", manifest.version);
    println!("  abi:         v{}", manifest.abi_version);
    if let Some(info) = info {
        println!("  format:      wasm");
        println!("  wasm bytes:  {}", entry.len());
        println!("  imports:     {}", info.imports.len());
        println!("  exports:     {}", info.exports.len());
    } else {
        println!("  format:      {}", manifest.format.as_str());
        println!("  entry:       {}", manifest.entry_path());
        println!("  entry bytes: {}", entry.len());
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

const ALLOWED_IMPORTS: &[&str] = &[
    "http_request",
    "log",
    "now_ms",
    "utc_offset_ms",
    "parse_date",
    "cache_get",
    "cache_set",
    "defaults_get",
    "defaults_set",
    "defaults_delete",
    "html_parse",
    "html_parse_uri",
    "html_select",
    "html_len",
    "html_node",
    "html_text",
    "html_untrimmed_text",
    "html_own_text",
    "html_data",
    "html_attr",
    "html_has_attr",
    "html_outer_html",
    "html_inner_html",
    "html_tag_name",
    "html_id",
    "html_class_name",
    "html_has_class",
    "html_base_uri",
    "html_body",
    "html_first",
    "html_last",
    "html_next",
    "html_previous",
    "html_parent",
    "html_children",
    "html_set_text",
    "html_set_html",
    "html_append",
    "html_prepend",
    "html_remove",
    "html_set_attr",
    "html_remove_attr",
    "html_add_class",
    "html_remove_class",
    "html_escape",
    "html_unescape",
    "js_eval",
    "js_context_new",
    "js_context_eval",
    "js_context_set",
    "js_context_close",
    "webview_request",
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
    if manifest.format.is_script() {
        let entry_path = dir.join(manifest.entry_path());
        let bytes = fs::read(&entry_path)
            .map_err(|e| format!("cannot read script entry {}: {e}", entry_path.display()))?;
        return Ok((manifest, bytes, entry_path.display().to_string()));
    }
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
    let entry_name = manifest.entry_path().to_string();
    let wasm = {
        let mut file = archive
            .by_name(&entry_name)
            .map_err(|_| format!("archive is missing `{entry_name}`"))?;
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
    println!("  POST /logs       receive plugin logs from the app");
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
    let mut data = Vec::new();
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            break None;
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(position) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break Some(position);
        }
        if data.len() > 64 * 1024 {
            break None;
        }
    };
    let Some(header_end) = header_end else {
        return respond(stream, 400, "text/plain; charset=utf-8", b"bad request");
    };
    let headers = String::from_utf8_lossy(&data[..header_end]).to_string();
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0)
        .min(16 * 1024 * 1024);
    let body_start = header_end + 4;
    while data.len() < body_start + content_length {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
    }
    let body = &data[body_start..data.len().min(body_start + content_length)];
    let line = headers.lines().next().unwrap_or_default();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");

    if path == "/logs" {
        if method == "OPTIONS" {
            return respond(stream, 204, "text/plain; charset=utf-8", b"");
        }
        if method == "GET" {
            return respond(
                stream,
                200,
                "text/plain; charset=utf-8",
                b"log endpoint ready; POST entries here\n",
            );
        }
        if method != "POST" {
            return respond(
                stream,
                405,
                "text/plain; charset=utf-8",
                b"method not allowed",
            );
        }
        print_log_body(body);
        return respond(stream, 200, "application/json; charset=utf-8", b"{\"ok\":true}");
    }

    if method != "GET" && method != "HEAD" {
        return respond(
            stream,
            405,
            "text/plain; charset=utf-8",
            b"method not allowed",
        );
    }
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

fn print_log_entry(value: &serde_json::Value) {
    if let Some(entries) = value.get("entries").and_then(serde_json::Value::as_array) {
        for entry in entries {
            print_log_entry(entry);
        }
        return;
    }
    if let Some(entries) = value.as_array() {
        for entry in entries {
            print_log_entry(entry);
        }
        return;
    }
    let level = value
        .get("level")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("info")
        .to_ascii_uppercase();
    let source = value
        .get("source_id")
        .or_else(|| value.get("sourceId"))
        .or_else(|| value.get("source"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("plugin");
    let message = value
        .get("message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    println!("[{level}] {source}: {message}");
}

fn print_log_body(body: &[u8]) {
    let text = String::from_utf8_lossy(body);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        print_log_entry(&value);
        return;
    }
    let mut parsed_any = false;
    for line in trimmed.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            print_log_entry(&value);
            parsed_any = true;
        }
    }
    if !parsed_any {
        for line in trimmed.lines() {
            println!("{line}");
        }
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
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.0 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\nConnection: close\r\n\r\n",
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
        match read_package(&path).and_then(|(manifest, entry)| {
            inspect_entry(&manifest, &entry)?;
            Ok(manifest)
        }) {
            Ok(manifest) => {
                let base = base_url.trim_end_matches('/');
                let icon = extract_package_icon(&path, dir, &manifest.id)
                    .map(|_| format!("{base}/{}.png", manifest.id));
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
                    "url": format!("{base}/{file_name}"),
                    "icon": icon,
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

/// Copy the package's embedded icon into the published directory so repository
/// rows can render the real source artwork without downloading the package.
fn extract_package_icon(path: &Path, out_dir: &Path, id: &str) -> Option<()> {
    let bytes = fs::read(path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut icon = archive.by_name(api::DEFAULT_ICON_ENTRY).ok()?;
    let mut data = Vec::new();
    icon.read_to_end(&mut data).ok()?;
    if data.is_empty() {
        return None;
    }
    fs::write(out_dir.join(format!("{id}.png")), data).ok()?;
    Some(())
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
    const ALLOWED_ADP_KEYS: &[&str] = &[
        "id",
        "name",
        "version",
        "homepage",
        "description",
        "license",
        "author",
        "nsfw",
        "languages",
        "format",
        "entry",
        "settings",
        "login_url",
    ];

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
    text_field("name").ok_or_else(|| format!("{} has no package.name", cargo_toml.display()))?;
    let adp = package
        .get("metadata")
        .and_then(|metadata| metadata.get("adp"))
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("{} is missing [package.metadata.adp]", cargo_toml.display()))?;
    for key in adp.keys() {
        if !ALLOWED_ADP_KEYS.contains(&key.as_str()) {
            return Err(format!(
                "{} has unknown key `{key}` in [package.metadata.adp] (allowed: {})",
                cargo_toml.display(),
                ALLOWED_ADP_KEYS.join(", ")
            ));
        }
    }
    let adp_string = |key: &str| -> CliResult<Option<String>> {
        match adp.get(key) {
            None => Ok(None),
            Some(toml::Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(format!(
                "{}: [package.metadata.adp].{key} must be a string",
                cargo_toml.display()
            )),
        }
    };
    let required_string = |key: &str| -> CliResult<String> {
        let value = adp_string(key)?.ok_or_else(|| {
            format!(
                "{}: [package.metadata.adp].{key} is required",
                cargo_toml.display()
            )
        })?;
        if value.trim().is_empty() {
            return Err(format!(
                "{}: [package.metadata.adp].{key} must not be empty",
                cargo_toml.display()
            ));
        }
        Ok(value)
    };
    let id = required_string("id")?;
    let name = required_string("name")?;
    let languages = match adp.get("languages") {
        None => {
            return Err(format!(
                "{}: [package.metadata.adp].languages is required",
                cargo_toml.display()
            ))
        }
        Some(toml::Value::Array(values)) => {
            if values.is_empty() {
                return Err(format!(
                    "{}: [package.metadata.adp].languages must not be empty",
                    cargo_toml.display()
                ));
            }
            let mut languages = Vec::with_capacity(values.len());
            for value in values {
                match value {
                    toml::Value::String(language) if !language.trim().is_empty() => {
                        languages.push(language.clone());
                    }
                    _ => {
                        return Err(format!(
                            "{}: [package.metadata.adp].languages must be an array of non-empty strings",
                            cargo_toml.display()
                        ))
                    }
                }
            }
            languages
        }
        Some(_) => {
            return Err(format!(
                "{}: [package.metadata.adp].languages must be an array of non-empty strings",
                cargo_toml.display()
            ))
        }
    };
    let nsfw = match adp.get("nsfw") {
        None => {
            return Err(format!(
                "{}: [package.metadata.adp].nsfw is required",
                cargo_toml.display()
            ))
        }
        Some(toml::Value::Boolean(value)) => *value,
        Some(_) => {
            return Err(format!(
                "{}: [package.metadata.adp].nsfw must be a boolean",
                cargo_toml.display()
            ))
        }
    };
    let adp_version = adp_string("version")?;
    let version = adp_version
        .or_else(|| text_field("version"))
        .unwrap_or_else(|| "0.1.0".into());
    let adp_homepage = adp_string("homepage")?;
    let homepage = text_field("homepage").or(adp_homepage).unwrap_or_default();
    let adp_description = adp_string("description")?;
    let description = text_field("description").or(adp_description);
    let adp_license = adp_string("license")?;
    let license = text_field("license").or(adp_license);
    let adp_author = adp_string("author")?;
    let author = text_field("authors").or(adp_author);
    let format = match adp_string("format")? {
        Some(value) => PluginFormat::parse(&value)
            .ok_or_else(|| format!("unknown package format `{value}` in Cargo.toml"))?,
        None => PluginFormat::Wasm,
    };
    let entry = adp_string("entry")?;
    Ok(PluginManifest {
        schema_version: api::PACKAGE_SCHEMA_VERSION,
        id,
        name,
        version,
        homepage,
        description,
        languages,
        nsfw: Some(nsfw),
        abi_version: api::ABI_VERSION,
        author,
        license,
        wasm: (format == PluginFormat::Wasm).then(|| api::WASM_ENTRY.into()),
        format,
        entry: (format != PluginFormat::Wasm)
            .then(|| entry.unwrap_or_else(|| format.default_entry().to_string())),
        settings: adp
            .get("settings")
            .cloned()
            .map(toml::Value::try_into)
            .transpose()
            .map_err(|error| format!("invalid package metadata settings: {error}"))?
            .unwrap_or_default(),
        login_url: adp_string("login_url")?,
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
                entry: None,
                format: None,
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
            format: PluginFormat::Wasm,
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
        assert!(cargo.contains("testkit"));
        assert!(!cargo.contains("format ="));
        assert!(dir.join("tests/cases.json").is_file());
        let source = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert!(source.contains("register_source!"));
        assert!(source.contains("testkit::assert_source_cases"));
        assert!(!source.contains("fn meta("));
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
            format: PluginFormat::Wasm,
        })
        .unwrap();
        let cargo = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let expected = format!("git = \"{SDK_REPO}\", branch = \"{SDK_BRANCH}\"");
        assert!(
            cargo.contains(&format!("sdk = {{ {expected} }}")),
            "unexpected dependency: {cargo}"
        );
        assert!(cargo.contains(&format!("api = {{ {expected} }}")));
        assert!(
            cargo.contains(&format!("testkit = {{ {expected} }}")),
            "missing testkit: {cargo}"
        );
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
        assert_eq!(names, vec!["icon.png", "main.wasm", "manifest.json"]);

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
nsfw = false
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
                entry: None,
                format: None,
                debug: false,
            },
        )
        .unwrap_err();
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
        let error = package(
            Some(temp.path()),
            PackageOptions {
                out: Some(PathBuf::from("disallowed.adp")),
                no_build: true,
                wasm: Some(PathBuf::from("disallowed.wasm")),
                entry: None,
                format: None,
                debug: false,
            },
        )
        .unwrap_err();
        assert!(error.contains("env::danger"));
    }

    fn rhai_fixture(label: &str, format: &str) -> (TempDir, PathBuf) {
        let temp = TempDir::new(label);
        let dir = temp.path();
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                r#"[package]
name = "rhai-demo"
version = "0.3.0"
edition = "2021"
description = "fixture rhai source"
homepage = "https://example.test"

[package.metadata.adp]
id = "rhai-demo"
name = "Rhai Demo"
languages = ["vi"]
nsfw = false
format = {format:?}
"#
            ),
        )
        .unwrap();
        fs::write(
            dir.join("main.rhai"),
            r#"import "lib.rhai" as lib;
fn get_home() { #{ sections: lib::empty_sections() } }
fn search(query) { #{ query: query.text, items: [], has_more: false } }
"#,
        )
        .unwrap();
        fs::write(
            dir.join("lib.rhai"),
            "fn empty_sections() { [] }\n",
        )
        .unwrap();
        fs::write(dir.join("icon.png"), b"png").unwrap();
        let adp = package(
            Some(dir),
            PackageOptions {
                out: Some(PathBuf::from("rhai-demo.adp")),
                no_build: true,
                wasm: None,
                entry: None,
                format: None,
                debug: false,
            },
        )
        .unwrap();
        (temp, adp)
    }

    #[test]
    fn packages_and_verifies_all_rhai_formats() {
        for (label, format, entry) in [
            ("rhai-text", "rhai-text", "main.rhai"),
            ("rhai-ast", "rhai-ast", "main.ast"),
            ("rhai-bytecode", "rhai-bytecode", "main.grain"),
        ] {
            let (_temp, adp) = rhai_fixture(label, format);
            verify(Some(&adp)).unwrap();
            let archive = zip::ZipArchive::new(fs::File::open(&adp).unwrap()).unwrap();
            let names: Vec<_> = archive
                .file_names()
                .filter_map(Result::ok)
                .map(|name| name.to_string())
                .collect();
            assert!(names.iter().any(|name| name == entry), "{names:?}");
            if format == "rhai-text" {
                assert!(
                    names.iter().any(|name| name == "lib.rhai"),
                    "module missing: {names:?}"
                );
            }
            let mut archive = archive;
            let mut manifest_file = archive.by_name("manifest.json").unwrap();
            let mut manifest_text = String::new();
            manifest_file.read_to_string(&mut manifest_text).unwrap();
            let manifest: PluginManifest = serde_json::from_str(&manifest_text).unwrap();
            assert_eq!(manifest.format.as_str(), format);
            assert_eq!(manifest.entry_path(), entry);
        }
    }

    #[test]
    fn test_command_runs_fixture_cases_for_script_plugins() {
        let (temp, adp) = rhai_fixture("test-command", "rhai-text");
        let cases = temp.path().join("cases.json");
        fs::write(
            &cases,
            r#"{
  "cases": [
    {"name": "home feed", "call": "get_home", "expect": {"sections": []}},
    {"name": "search echo", "call": "search",
     "input": {"text": "needle", "page": {"page": 1, "per_page": 10}, "filters": []},
     "expect": {"query": "needle", "items": [], "has_more": false}}
  ]
}"#,
        )
        .unwrap();
        test_plugin(Some(&adp), Some(&cases)).unwrap();

        fs::write(
            &cases,
            r#"{
  "cases": [
    {"name": "fails on bad expectation", "call": "get_home",
     "expect": {"sections": [{"id": "missing"}]}}
  ]
}"#,
        )
        .unwrap();
        let error = test_plugin(Some(&adp), Some(&cases)).unwrap_err();
        assert!(error.contains("1 test case(s) failed"), "{error}");
    }

    #[test]
    fn package_can_convert_rhai_source_between_formats() {
        let temp = TempDir::new("rhai-convert");
        let dir = temp.path();
        fs::write(
            dir.join("Cargo.toml"),
            r#"[package]
name = "rhai-demo"
version = "0.3.0"
edition = "2021"
description = "fixture rhai source"
homepage = "https://example.test"

[package.metadata.adp]
id = "rhai-demo"
name = "Rhai Demo"
languages = ["vi"]
nsfw = false
format = "rhai-text"
"#,
        )
        .unwrap();
        fs::write(
            dir.join("main.rhai"),
            "fn get_home() { #{ sections: [] } }\n",
        )
        .unwrap();
        fs::write(dir.join("icon.png"), b"png").unwrap();
        let adp = package(
            Some(dir),
            PackageOptions {
                out: Some(PathBuf::from("converted.adp")),
                no_build: true,
                wasm: None,
                entry: Some(PathBuf::from("main.rhai")),
                format: Some("rhai-bytecode".into()),
                debug: false,
            },
        )
        .unwrap();
        verify(Some(&adp)).unwrap();
    }

    #[test]
    fn prints_structured_and_plain_log_posts() {
        let payload = serde_json::json!({
            "level": "warn",
            "source_id": "demo",
            "message": "slow page"
        });
        print_log_body(payload.to_string().as_bytes());
        print_log_body(b"plain line\n");
    }
    #[test]
    fn repo_init_add_and_build_package_each_plugin() {
        let temp = TempDir::new("repo-build");
        let repo = temp.path();
        repo_init_repository(Some(repo), false).unwrap();
        assert!(repo.join("sources").is_dir());
        assert!(repo.join("public").is_dir());
        repo_add(RepoAddOptions {
            id: "repo-demo".into(),
            name: Some("Repo Demo".into()),
            languages: vec!["vi".into()],
            homepage: "https://example.test".into(),
            sdk_path: None,
            force: false,
            format: PluginFormat::RhaiText,
            repo: Some(repo.to_path_buf()),
        })
        .unwrap();
        let dir = repo.join("sources/repo-demo");
        assert!(dir.join("main.rhai").is_file());
        assert!(dir.join("lib.rhai").is_file());
        assert!(!dir.join("src/lib.rs").exists());
        assert!(repo.join("README.md").is_file());
        assert!(repo.join("AGENTS.md").is_file());
        repo_check(Some(repo)).unwrap();
        let workflow = fs::read_to_string(repo.join(".github/workflows/build.yml")).unwrap();
        assert!(workflow.contains("publish_branch: gh-pages"));
        assert!(workflow.contains("adp repo build"));
        assert!(workflow.contains("adp repo check"));
        assert!(workflow.contains("cargo fmt -- --check"));
        assert!(workflow.contains("cargo clippy"));
        assert!(workflow.contains("cargo test"));
        let cargo = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(!cargo.contains("path ="));
        assert!(cargo.contains("format = \"text\""));
        repo_build(Some(repo), None, "https://repo.test/plugins", false).unwrap();
        assert!(repo.join("public/repo-demo.adp").is_file());
        let index = fs::read_to_string(repo.join("public/index.json")).unwrap();
        assert!(index.contains("repo-demo.adp"));
        assert!(index.contains("https://repo.test/plugins/repo-demo.adp"));
    }
    #[test]
    fn manifest_validation_requires_core_metadata_and_rejects_unknown_keys() {
        let temp = TempDir::new("manifest-strict");
        let dir = temp.path();
        let write = |metadata: &str| {
            fs::write(
                dir.join("Cargo.toml"),
                format!(
                    r#"[package]
name = "demo"
version = "0.2.0"
edition = "2021"

[package.metadata.adp]
{metadata}
"#
                ),
            )
            .unwrap();
        };

        write(r#"id = "demo"
name = "Demo"
languages = ["vi"]"#);
        let error = parse_cargo_manifest(dir).unwrap_err();
        assert!(error.contains("nsfw is required"), "{error}");

        write(r#"id = "demo"
name = "Demo"
languages = []
nsfw = false"#);
        let error = parse_cargo_manifest(dir).unwrap_err();
        assert!(error.contains("languages must not be empty"), "{error}");

        write(
            r#"id = "demo"
name = "Demo"
languages = ["vi"]
nsfw = false
nswf = true"#,
        );
        let error = parse_cargo_manifest(dir).unwrap_err();
        assert!(error.contains("unknown key `nswf`"), "{error}");

        write(r#"id = "demo"
name = "Demo"
languages = ["vi"]
nsfw = "no""#);
        let error = parse_cargo_manifest(dir).unwrap_err();
        assert!(error.contains("nsfw must be a boolean"), "{error}");

        write(r#"id = "demo"
name = "Demo"
languages = ["vi"]
nsfw = false"#);
        let manifest = parse_cargo_manifest(dir).unwrap();
        assert_eq!(manifest.id, "demo");
        assert_eq!(manifest.nsfw, Some(false));
    }
}
