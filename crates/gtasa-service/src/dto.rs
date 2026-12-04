//! UI-agnostic JSON-serializable DTOs shared by `gtasa-ui-native`, `gtasa-cli`,
//! `gtasa-mcp`, and any future Electron/Web IPC bridge.

use gtasa_core::LintIssue;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EntryFilterKind {
    #[default]
    All,
    Modified,
    ErrorsOnly,
    Untranslated,
    AiPending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryQuery {
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub use_regex: bool,
    #[serde(default)]
    pub filter: EntryFilterKind,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    200
}

impl Default for EntryQuery {
    fn default() -> Self {
        Self {
            table: None,
            search: String::new(),
            use_regex: false,
            filter: EntryFilterKind::All,
            offset: 0,
            limit: default_limit(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadataDto {
    pub path: Option<String>,
    pub reference_path: Option<String>,
    pub version: u16,
    pub bits_per_char: u16,
    pub table_count: usize,
    pub total_entries: usize,
    pub dirty: bool,
    pub modified_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub ai_pending_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableSummaryDto {
    pub name: String,
    pub entry_count: usize,
    pub modified_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub ai_pending_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryRowDto {
    pub table: String,
    pub crc32: u32,
    pub crc32_hex: String,
    pub key: Option<String>,
    pub reference_text: Option<String>,
    pub text: String,
    pub modified: bool,
    pub ai_pending: bool,
    pub issues: Vec<LintIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryPageDto {
    pub total_matched: usize,
    pub entries: Vec<EntryRowDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReportDto {
    pub total_entries: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub items: Vec<ValidationItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationItemDto {
    pub table: String,
    pub crc32: u32,
    pub crc32_hex: String,
    pub key: Option<String>,
    pub issues: Vec<LintIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveOptions {
    #[serde(default = "default_true")]
    pub backup: bool,
    #[serde(default = "default_true")]
    pub strict: bool,
    #[serde(default = "default_source_human")]
    pub source: String,
}

fn default_true() -> bool {
    true
}

fn default_source_human() -> String {
    "human".to_string()
}

impl Default for SaveOptions {
    fn default() -> Self {
        Self {
            backup: true,
            strict: true,
            source: default_source_human(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveResultDto {
    pub path: String,
    pub backup_path: Option<String>,
    pub changes_log_path: Option<String>,
    pub written_bytes: usize,
    pub changed_entries: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditChangeRecord {
    pub timestamp: String,
    pub source: String,
    pub table: String,
    pub crc32: u32,
    pub crc32_hex: String,
    pub old_text: String,
    pub new_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditChangesFile {
    pub source: String,
    pub timestamp: String,
    pub changes: Vec<AuditChangeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchApplyResultDto {
    pub applied: usize,
    pub rejected: usize,
    pub errors: Vec<String>,
}
