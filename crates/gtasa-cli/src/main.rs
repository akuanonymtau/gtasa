//! Headless CLI & JSON-RPC stdio bridge for GTA San Andreas `.gxt` files.

mod commands;
mod rpc;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "gtasa-cli",
    version,
    about = "Headless CLI and JSON-RPC bridge for GTA San Andreas GXT subtitle files"
)]
struct Cli {
    /// Run as a long-lived JSON-RPC 2.0 server over stdin/stdout (Electron/external UI bridge)
    #[arg(long = "json-rpc")]
    json_rpc: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Inspect GXT header metadata and table summary
    Inspect {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Export GXT entries to structured JSON
    Export {
        file: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        table: Option<String>,
    },
    /// Validate tags and GTA SA 8-bit charset across all entries
    Validate {
        file: PathBuf,
        #[arg(long)]
        reference: Option<PathBuf>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    /// Diff two GXT files entry-by-entry
    Diff {
        base: PathBuf,
        target: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Apply a JSON patch batch to a GXT file safely
    Patch {
        file: PathBuf,
        #[arg(long = "from")]
        patch_file: PathBuf,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        backup: bool,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        strict: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long, default_value = "cli")]
        source: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.json_rpc {
        if let Err(e) = rpc::run_stdio_rpc() {
            eprintln!("JSON-RPC I/O error: {e}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let Some(cmd) = cli.command else {
        eprintln!("No subcommand given. Use --help or --json-rpc.");
        return ExitCode::FAILURE;
    };

    match commands::run_command(cmd) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}
