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
    about = "Authoring CLI for ani_dub wasm plugins"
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
            default_value = "vi"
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
    },
    /// Compile the plugin crate to wasm32-unknown-unknown
    Build {
        /// Plugin directory (defaults to current directory)
        path: Option<PathBuf>,
        /// Build without optimizations
        #[arg(long)]
        debug: bool,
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
        /// Build without optimizations when compiling
        #[arg(long)]
        debug: bool,
    },
    /// Validate a `.adp` package or plugin directory and run its ABI handshake
    Verify {
        /// Path to a `.adp` file or plugin directory (defaults to current directory)
        path: Option<PathBuf>,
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
        } => commands::init(commands::InitOptions {
            path,
            id,
            name,
            languages,
            homepage,
            sdk_path,
            force,
        }),
        Command::Build { path, debug } => commands::build(path.as_deref(), debug).map(|_| ()),
        Command::Package {
            path,
            out,
            no_build,
            wasm,
            debug,
        } => commands::package(
            path.as_deref(),
            commands::PackageOptions {
                out,
                no_build,
                wasm,
                debug,
            },
        )
        .map(|_| ()),
        Command::Verify { path } => commands::verify(path.as_deref()),
        Command::Serve { dir, host, port } => commands::serve(&dir, &host, port),
        Command::Repo { command } => match command {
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
