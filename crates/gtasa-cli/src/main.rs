//! Headless CLI & JSON-RPC stdio bridge for GTA San Andreas `.gxt` files.

mod rpc;

use clap::{Parser, Subcommand};
use gtasa_core::{diff_documents, GxtDocument, PatchItem};
use gtasa_service::{GtasaService, SaveOptions};
use serde::Serialize;
use std::fs;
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
enum Commands {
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

#[derive(Serialize)]
struct ExportedEntry<'a> {
    table: &'a str,
    crc32: u32,
    crc32_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: &'a Option<String>,
    text: &'a str,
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

    match run_command(cmd) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_command(cmd: Commands) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match cmd {
        Commands::Inspect { file, json } => {
            let mut svc = GtasaService::new();
            let meta = svc.open_file(&file)?;
            let tables = svc.list_tables()?;
            if json {
                let payload = serde_json::json!({ "metadata": meta, "tables": tables });
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!(
                    "{}: version={}, bits_per_char={}, tables={}, entries={}, errors={}, warnings={}",
                    meta.path.as_deref().unwrap_or(""),
                    meta.version,
                    meta.bits_per_char,
                    meta.table_count,
                    meta.total_entries,
                    meta.error_count,
                    meta.warning_count
                );
                for t in tables.iter().take(20) {
                    println!(
                        "  {:<8} {:>5} entries (err={}, warn={})",
                        t.name, t.entry_count, t.error_count, t.warning_count
                    );
                }
                if tables.len() > 20 {
                    println!("  ... and {} more tables", tables.len() - 20);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Export {
            file,
            output,
            table,
        } => {
            let doc = GxtDocument::from_file(&file)?;
            let mut exported = Vec::new();
            for t in &doc.tables {
                if let Some(filter) = &table {
                    if &t.name != filter {
                        continue;
                    }
                }
                for e in &t.entries {
                    exported.push(ExportedEntry {
                        table: &t.name,
                        crc32: e.crc32,
                        crc32_hex: format!("0x{:08x}", e.crc32),
                        key: &e.key,
                        text: &e.text,
                    });
                }
            }
            fs::write(&output, serde_json::to_vec_pretty(&exported)?)?;
            println!("Exported {} entries to {}", exported.len(), output.display());
            Ok(ExitCode::SUCCESS)
        }
        Commands::Validate {
            file,
            reference,
            strict,
            json,
        } => {
            let mut svc = GtasaService::new();
            svc.open_file(&file)?;
            if let Some(ref_path) = reference {
                svc.open_reference(ref_path)?;
            }
            let report = svc.validate_all()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Validated {} entries: {} errors, {} warnings",
                    report.total_entries, report.error_count, report.warning_count
                );
                for item in report.items.iter().take(30) {
                    for issue in &item.issues {
                        println!(
                            "  [{:?}] {}@{} ({}): {}",
                            issue.severity, item.table, item.crc32_hex, issue.code, issue.message
                        );
                    }
                }
            }
            if strict && report.error_count > 0 {
                Ok(ExitCode::from(2))
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
        Commands::Diff { base, target, json } => {
            let base_doc = GxtDocument::from_file(&base)?;
            let target_doc = GxtDocument::from_file(&target)?;
            let diff = diff_documents(&base_doc, &target_doc);
            if json {
                println!("{}", serde_json::to_string_pretty(&diff)?);
            } else {
                println!(
                    "Diff: {} total changes (modified={}, added={}, removed={})",
                    diff.total_changes, diff.modified, diff.added, diff.removed
                );
                for d in diff.entries.iter().take(25) {
                    println!(
                        "  [{:?}] {}@0x{:08x}: {:?} -> {:?}",
                        d.kind, d.table, d.crc32, d.old_text, d.new_text
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Patch {
            file,
            patch_file,
            backup,
            strict,
            dry_run,
            source,
        } => {
            let raw = fs::read_to_string(&patch_file)?;
            let items: Vec<PatchItem> = serde_json::from_str(&raw)?;
            let mut svc = GtasaService::new();
            svc.open_file(&file)?;
            let res = svc.apply_patch_batch(&items, strict)?;
            if dry_run {
                println!(
                    "Dry run OK: {} entries would be updated ({} rejected)",
                    res.applied, res.rejected
                );
            } else {
                let save_res = svc.save_atomic(
                    None,
                    &SaveOptions {
                        backup,
                        strict,
                        source,
                    },
                )?;
                println!("{}", serde_json::to_string_pretty(&save_res)?);
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
