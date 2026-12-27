//! `adp` — authoring CLI for ani_dub wasm plugins.
//!
//! Mirrors the everyday workflow of `komorei-cli`: scaffold a source crate,
//! compile it to `wasm32-unknown-unknown`, package a `.adp`, verify the ABI, and
//! serve a local repository directory for testing.

mod commands;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "adp",
    version,
    about = "Authoring CLI for ani_dub wasm, Rhai and Luau plugins"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a new plugin crate from the starter template
    Init {
        /// Directory to create the plugin in (defaults to the current directory)
        path: Option<PathBuf>,
        /// Source id used in manifest.json (defaults to directory name)
        #[arg(long)]
        id: Option<String>,
        /// Human-readable source name
        #[arg(long)]
        name: Option<String>,
        /// Content languages (BCP-47 tags; repeat or comma-separate)
        #[arg(
            long = "language",
            visible_alias = "languages",
            value_delimiter = ',',
            default_value = "en"
        )]
        languages: Vec<String>,
        /// Homepage of the source
        #[arg(long, default_value = "https://example.com")]
        homepage: String,
        /// Use a local sdk checkout instead of the published git repository
        #[arg(long)]
        sdk_path: Option<PathBuf>,
        /// Overwrite existing files
        #[arg(long)]
        force: bool,
        /// Format: wasm (Rust), text (raw .rhai), ast, or bytecode. Rhai is never wasm.
        #[arg(long, default_value = "wasm")]
        format: String,
    },
    /// Compile the plugin crate to wasm32-unknown-unknown
    Build {
        /// Plugin directory (defaults to current directory)
        path: Option<PathBuf>,
        /// Build without optimizations
        #[arg(long)]
        debug: bool,
    },
    /// Check Cargo.toml metadata and source code before building
    Check {
        /// Plugin directory (defaults to current directory)
        path: Option<PathBuf>,
    },
    /// Build and assemble a `.adp` archive
    Package {
        /// Plugin directory (defaults to current directory)
        path: Option<PathBuf>,
        /// Where to write the `.adp` (defaults to `<id>.adp` in the plugin dir)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Skip `cargo build` and use an existing wasm binary
        #[arg(long)]
        no_build: bool,
        /// Explicit wasm binary to package
        #[arg(long)]
        wasm: Option<PathBuf>,
        /// Explicit entry file to package (wasm binary or Rhai source)
        #[arg(long)]
        entry: Option<PathBuf>,
        /// Target format: wasm (Rust), text (raw .rhai), ast, or bytecode
        #[arg(long)]
        format: Option<String>,
        /// Build without optimizations when compiling
        #[arg(long)]
        debug: bool,
    },
    /// Validate a `.adp` package or plugin directory and run its ABI handshake
    Verify {
        /// Path to a `.adp` file or plugin directory (defaults to current directory)
        path: Option<PathBuf>,
    },
    /// Run fixture-driven test cases against a plugin package or source
    Test {
        /// Plugin directory or `.adp` package (defaults to current directory)
        path: Option<PathBuf>,
        /// Fixture cases JSON (defaults to `tests/cases.json` in the plugin)
        #[arg(long)]
        cases: Option<PathBuf>,
    },
    /// Serve a local plugin repository over HTTP
    Serve {
        /// Directory containing `.adp` packages (defaults to current directory)
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Bind address
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// Port to listen on
        #[arg(long, default_value_t = 8787)]
        port: u16,
    },
    /// Repository maintenance commands
    Repo {
        #[command(subcommand)]
        command: RepoCommand,
    },
}

#[derive(Debug, Subcommand)]
enum RepoCommand {
    /// Initialize a plugin repository layout (`sources/`, `public/`, index)
    Init {
        /// Repository directory to create (defaults to current directory)
        path: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Add a new plugin source under `<repo>/sources/<id>`
    Add {
        /// Source id; the plugin is created in `<repo>/sources/<id>`
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// Content languages (BCP-47 tags; repeat or comma-separate)
        #[arg(
            long = "language",
            visible_alias = "languages",
            value_delimiter = ',',
            default_value = "en"
        )]
        languages: Vec<String>,
        #[arg(long, default_value = "https://example.com")]
        homepage: String,
        #[arg(long)]
        sdk_path: Option<PathBuf>,
        #[arg(long)]
        force: bool,
        /// Format: wasm (Rust), text (raw .rhai), ast, or bytecode. Rhai is never wasm.
        #[arg(long, default_value = "wasm")]
        format: String,
        /// Repository root containing `sources/` (defaults to current directory)
        #[arg(long)]
        repo: Option<PathBuf>,
    },
    /// List plugin sources in a repository
    List {
        /// Repository root containing `sources/` (defaults to current directory)
        #[arg(long)]
        repo: Option<PathBuf>,
    },
    /// Check metadata and source for every plugin under `sources/`
    Check {
        /// Repository root containing `sources/` (defaults to current directory)
        #[arg(long)]
        repo: Option<PathBuf>,
    },
    /// Build every plugin under `sources/` into `public/` and regenerate index.json
    Build {
        /// Repository root containing `sources/` (defaults to current directory)
        #[arg(long)]
        repo: Option<PathBuf>,
        /// Output directory for `.adp` files and `index.json` (defaults to `<repo>/public`)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Base URL used for package download links
        #[arg(long, default_value = "http://127.0.0.1:8787")]
        base_url: String,
        /// Build without optimizations
        #[arg(long)]
        debug: bool,
    },
    /// Write an `index.json` describing every `.adp` in a directory
    Index {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Base URL used for package download links
        #[arg(long, default_value = "http://127.0.0.1:8787")]
        base_url: String,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Init {
            path,
            id,
            name,
            languages,
            homepage,
            sdk_path,
            force,
            format,
        } => api::PluginFormat::parse(&format)
            .ok_or_else(|| format!("unknown plugin format `{format}`"))
            .and_then(|format| {
                commands::init(commands::InitOptions {
                    path,
                    id,
                    name,
                    languages,
                    homepage,
                    sdk_path,
                    force,
                    format,
                })
            }),
        Command::Build { path, debug } => commands::build(path.as_deref(), debug).map(|_| ()),
        Command::Check { path } => commands::check(path.as_deref()),
        Command::Package {
            path,
            out,
            no_build,
            wasm,
            entry,
            format,
            debug,
        } => commands::package(
            path.as_deref(),
            commands::PackageOptions {
                out,
                no_build,
                wasm,
                entry,
                format,
                debug,
            },
        )
        .map(|_| ()),
        Command::Verify { path } => commands::verify(path.as_deref()),
        Command::Test { path, cases } => {
            commands::test_plugin(path.as_deref(), cases.as_deref())
        }
        Command::Serve { dir, host, port } => commands::serve(&dir, &host, port),
        Command::Repo { command } => match command {
            RepoCommand::Init { path, force } => {
                commands::repo_init_repository(path.as_deref(), force)
            }
            RepoCommand::Add {
                id,
                name,
                languages,
                homepage,
                sdk_path,
                force,
                format,
                repo,
            } => api::PluginFormat::parse(&format)
                .ok_or_else(|| format!("unknown plugin format `{format}`"))
                .and_then(|format| {
                    commands::repo_add(commands::RepoAddOptions {
                        id,
                        name,
                        languages,
                        homepage,
                        sdk_path,
                        force,
                        format,
                        repo,
                    })
                }),
            RepoCommand::List { repo } => commands::repo_list(repo.as_deref()),
            RepoCommand::Check { repo } => commands::repo_check(repo.as_deref()),
            RepoCommand::Build {
                repo,
                out,
                base_url,
                debug,
            } => commands::repo_build(repo.as_deref(), out, &base_url, debug),
            RepoCommand::Index { dir, out, base_url } => {
                commands::repo_index(&dir, out.as_deref(), &base_url)
            }
        },
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
