//! Core UI-agnostic application service managing GXT sessions, undo/redo,
//! linting cache, search/filtering, and atomic saves with backup & audit logs.

use crate::dto::*;
use gtasa_core::{
    gxt_key_crc32, lint_entry, GxtDocument, GxtError, KeyDictionary, LintIssue, LintSeverity,
    PatchItem,
};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("no GXT file is currently loaded")]
    NoDocumentLoaded,
    #[error("GXT binary error: {0}")]
    Gxt(#[from] GxtError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid regex: {0}")]
    Regex(#[from] regex::Error),
    #[error("entry not found: table='{table}' crc32=0x{crc32:08x}")]
    EntryNotFound { table: String, crc32: u32 },
    #[error("strict validation failed with {0} error(s): {1}")]
    StrictValidationFailed(usize, String),
}

#[derive(Debug, Clone)]
struct UndoOp {
    table: String,
    crc32: u32,
    old_text: String,
    new_text: String,
}

/// Stateful, UI-agnostic session controller for GTA SA GXT editing.
pub struct GtasaService {
    file_path: Option<PathBuf>,
    reference_path: Option<PathBuf>,
    doc: Option<GxtDocument>,
    original_texts: HashMap<(String, u32), String>,
    reference_texts: HashMap<(String, u32), String>,
    ai_pending: HashSet<(String, u32)>,
    cached_issues: HashMap<(String, u32), Vec<LintIssue>>,
    undo_stack: Vec<UndoOp>,
    redo_stack: Vec<UndoOp>,
    dict: KeyDictionary,
}

impl Default for GtasaService {
    fn default() -> Self {
        Self::new()
    }
}

impl GtasaService {
    pub fn new() -> Self {
        Self {
            file_path: None,
            reference_path: None,
            doc: None,
            original_texts: HashMap::new(),
            reference_texts: HashMap::new(),
            ai_pending: HashSet::new(),
            cached_issues: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dict: KeyDictionary::with_builtin_defaults(),
        }
    }

    pub fn document(&self) -> Option<&GxtDocument> {
        self.doc.as_ref()
    }

    pub fn file_path(&self) -> Option<&Path> {
        self.file_path.as_deref()
    }

    pub fn dictionary_mut(&mut self) -> &mut KeyDictionary {
        &mut self.dict
    }

    /// Open a `.gxt` file as the active editable document.
    pub fn open_file(&mut self, path: impl AsRef<Path>) -> Result<FileMetadataDto, ServiceError> {
        let path = path.as_ref().to_path_buf();
        let mut doc = GxtDocument::from_file(&path)?;
        self.dict.annotate_document(&mut doc);

        self.original_texts.clear();
        for table in &doc.tables {
            for entry in &table.entries {
                self.original_texts
                    .insert((table.name.clone(), entry.crc32), entry.text.clone());
            }
        }

        self.file_path = Some(path.clone());
        self.doc = Some(doc);
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.ai_pending.clear();
        self.load_ai_pending_from_changes_log(&path);
        self.recompute_all_lints();

        self.metadata()
    }

    /// Reload the current file from disk (e.g., when modified externally by an AI agent).
    pub fn reload_from_disk(&mut self) -> Result<FileMetadataDto, ServiceError> {
        let path = self
            .file_path
            .clone()
            .ok_or(ServiceError::NoDocumentLoaded)?;
        self.open_file(path)
    }

    /// Open a secondary `.gxt` file for side-by-side reference comparison.
    pub fn open_reference(&mut self, path: impl AsRef<Path>) -> Result<FileMetadataDto, ServiceError> {
        let path = path.as_ref().to_path_buf();
        let ref_doc = GxtDocument::from_file(&path)?;
        self.reference_texts.clear();
        for table in &ref_doc.tables {
            for entry in &table.entries {
                self.reference_texts
                    .insert((table.name.clone(), entry.crc32), entry.text.clone());
            }
        }
        self.reference_path = Some(path);
        self.recompute_all_lints();
        self.metadata()
    }

    pub fn clear_reference(&mut self) {
        self.reference_path = None;
        self.reference_texts.clear();
        self.recompute_all_lints();
    }

    pub fn metadata(&self) -> Result<FileMetadataDto, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let mut modified_count = 0;
        let mut error_count = 0;
        let mut warning_count = 0;

        for table in &doc.tables {
            for entry in &table.entries {
                let key = (table.name.clone(), entry.crc32);
                if self.original_texts.get(&key) != Some(&entry.text) {
                    modified_count += 1;
                }
                if let Some(issues) = self.cached_issues.get(&key) {
                    for issue in issues {
                        match issue.severity {
                            LintSeverity::Error => error_count += 1,
                            LintSeverity::Warning => warning_count += 1,
                        }
                    }
                }
            }
        }

        Ok(FileMetadataDto {
            path: self.file_path.as_ref().map(|p| p.display().to_string()),
            reference_path: self.reference_path.as_ref().map(|p| p.display().to_string()),
            version: doc.version,
            bits_per_char: doc.bits_per_char,
            table_count: doc.tables.len(),
            total_entries: doc.total_entries(),
            dirty: modified_count > 0,
            modified_count,
            error_count,
            warning_count,
            ai_pending_count: self.ai_pending.len(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
        })
    }

    pub fn list_tables(&self) -> Result<Vec<TableSummaryDto>, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let mut out = Vec::with_capacity(doc.tables.len());
        for table in &doc.tables {
            let mut modified_count = 0;
            let mut error_count = 0;
            let mut warning_count = 0;
            let mut ai_pending_count = 0;

            for entry in &table.entries {
                let k = (table.name.clone(), entry.crc32);
                if self.original_texts.get(&k) != Some(&entry.text) {
                    modified_count += 1;
                }
                if self.ai_pending.contains(&k) {
                    ai_pending_count += 1;
                }
                if let Some(issues) = self.cached_issues.get(&k) {
                    for issue in issues {
                        match issue.severity {
                            LintSeverity::Error => error_count += 1,
                            LintSeverity::Warning => warning_count += 1,
                        }
                    }
                }
            }

            out.push(TableSummaryDto {
                name: table.name.clone(),
                entry_count: table.entries.len(),
                modified_count,
                error_count,
                warning_count,
                ai_pending_count,
            });
        }
        Ok(out)
    }

    pub fn query_entries(&self, q: &EntryQuery) -> Result<EntryPageDto, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let compiled_regex = if q.use_regex && !q.search.trim().is_empty() {
            Some(Regex::new(q.search.trim())?)
        } else {
            None
        };
        let search_lower = q.search.trim().to_ascii_lowercase();
        let search_crc = parse_crc_query(q.search.trim());

        let mut matched = Vec::new();
        for table in &doc.tables {
            if let Some(filter_table) = &q.table {
                if &table.name != filter_table {
                    continue;
                }
            }
            for entry in &table.entries {
                let k = (table.name.clone(), entry.crc32);
                let is_modified = self.original_texts.get(&k) != Some(&entry.text);
                let is_ai_pending = self.ai_pending.contains(&k);
                let ref_text = self.reference_texts.get(&k).cloned();
                let issues = self.cached_issues.get(&k).cloned().unwrap_or_default();

                let filter_pass = match q.filter {
                    EntryFilterKind::All => true,
                    EntryFilterKind::Modified => is_modified,
                    EntryFilterKind::ErrorsOnly => !issues.is_empty(),
                    EntryFilterKind::Untranslated => ref_text
                        .as_deref()
                        .map(|r| r == entry.text)
                        .unwrap_or(false),
                    EntryFilterKind::AiPending => is_ai_pending,
                };
                if !filter_pass {
                    continue;
                }

                let search_pass = if search_lower.is_empty() {
                    true
                } else if let Some(re) = &compiled_regex {
                    re.is_match(&entry.text)
                        || ref_text.as_deref().is_some_and(|r| re.is_match(r))
                        || entry.key.as_deref().is_some_and(|kn| re.is_match(kn))
                } else {
                    search_crc == Some(entry.crc32)
                        || format!("0x{:08x}", entry.crc32).contains(&search_lower)
                        || entry
                            .key
                            .as_deref()
                            .is_some_and(|kn| kn.to_ascii_lowercase().contains(&search_lower))
                        || entry.text.to_ascii_lowercase().contains(&search_lower)
                        || ref_text
                            .as_deref()
                            .is_some_and(|r| r.to_ascii_lowercase().contains(&search_lower))
                };
                if !search_pass {
                    continue;
                }

                matched.push(EntryRowDto {
                    table: table.name.clone(),
                    crc32: entry.crc32,
                    crc32_hex: format!("0x{:08x}", entry.crc32),
                    key: entry.key.clone(),
                    reference_text: ref_text,
                    text: entry.text.clone(),
                    modified: is_modified,
                    ai_pending: is_ai_pending,
                    issues,
                });
            }
        }

        let total_matched = matched.len();
        let start = q.offset.min(total_matched);
        let end = start.saturating_add(q.limit).min(total_matched);
        let entries = matched[start..end].to_vec();

        Ok(EntryPageDto {
            total_matched,
            entries,
        })
    }

    /// Update a single entry's text and push an undo record.
    pub fn update_entry(
        &mut self,
        table_name: &str,
        crc32: u32,
        new_text: String,
    ) -> Result<Vec<LintIssue>, ServiceError> {
        let doc = self.doc.as_mut().ok_or(ServiceError::NoDocumentLoaded)?;
        let table = doc
            .table_mut(table_name)
            .ok_or_else(|| ServiceError::EntryNotFound {
                table: table_name.to_string(),
                crc32,
            })?;
        let entry = table
            .entries
            .iter_mut()
            .find(|e| e.crc32 == crc32)
            .ok_or_else(|| ServiceError::EntryNotFound {
                table: table_name.to_string(),
                crc32,
            })?;

        if entry.text != new_text {
            let old_text = entry.text.clone();
            entry.text = new_text.clone();
            self.undo_stack.push(UndoOp {
                table: table_name.to_string(),
                crc32,
                old_text,
                new_text: new_text.clone(),
            });
            self.redo_stack.clear();
        }

        let k = (table_name.to_string(), crc32);
        self.ai_pending.remove(&k);
        let ref_text = self.reference_texts.get(&k).map(String::as_str);
        let issues = lint_entry(&new_text, ref_text);
        self.cached_issues.insert(k, issues.clone());
        Ok(issues)
    }

    pub fn accept_ai_change(&mut self, table_name: &str, crc32: u32) {
        self.ai_pending.remove(&(table_name.to_string(), crc32));
    }

    pub fn accept_all_ai_changes(&mut self) {
        self.ai_pending.clear();
    }

    pub fn revert_entry(&mut self, table_name: &str, crc32: u32) -> Result<(), ServiceError> {
        let k = (table_name.to_string(), crc32);
        if let Some(orig) = self.original_texts.get(&k).cloned() {
            self.update_entry(table_name, crc32, orig)?;
        }
        Ok(())
    }

    pub fn undo(&mut self) -> Result<Option<(String, u32)>, ServiceError> {
        let Some(op) = self.undo_stack.pop() else {
            return Ok(None);
        };
        let doc = self.doc.as_mut().ok_or(ServiceError::NoDocumentLoaded)?;
        if let Some(entry) = doc
            .table_mut(&op.table)
            .and_then(|t| t.entries.iter_mut().find(|e| e.crc32 == op.crc32))
        {
            entry.text = op.old_text.clone();
            let k = (op.table.clone(), op.crc32);
            let issues = lint_entry(&entry.text, self.reference_texts.get(&k).map(String::as_str));
            self.cached_issues.insert(k, issues);
        }
        let target = (op.table.clone(), op.crc32);
        self.redo_stack.push(op);
        Ok(Some(target))
    }

    pub fn redo(&mut self) -> Result<Option<(String, u32)>, ServiceError> {
        let Some(op) = self.redo_stack.pop() else {
            return Ok(None);
        };
        let doc = self.doc.as_mut().ok_or(ServiceError::NoDocumentLoaded)?;
        if let Some(entry) = doc
            .table_mut(&op.table)
            .and_then(|t| t.entries.iter_mut().find(|e| e.crc32 == op.crc32))
        {
            entry.text = op.new_text.clone();
            let k = (op.table.clone(), op.crc32);
            let issues = lint_entry(&entry.text, self.reference_texts.get(&k).map(String::as_str));
            self.cached_issues.insert(k, issues);
        }
        let target = (op.table.clone(), op.crc32);
        self.undo_stack.push(op);
        Ok(Some(target))
    }

    /// Apply a batch of patches (typically from CLI or MCP AI agent).
    pub fn apply_patch_batch(
        &mut self,
        items: &[PatchItem],
        strict: bool,
    ) -> Result<PatchApplyResultDto, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let mut resolved_updates: Vec<(String, u32, String)> = Vec::new();
        let mut errors = Vec::new();

        for item in items {
            let crc = match (item.crc32, item.key.as_deref()) {
                (Some(c), _) => c,
                (None, Some(k)) => gxt_key_crc32(k),
                (None, None) => {
                    errors.push(format!(
                        "Patch item for table '{}' missing both 'crc32' and 'key'",
                        item.table
                    ));
                    continue;
                }
            };

            let existing = doc
                .table(&item.table)
                .and_then(|t| t.entries.iter().find(|e| e.crc32 == crc));
            let Some(entry) = existing else {
                errors.push(format!(
                    "Entry not found: table='{}' crc32=0x{crc:08x}",
                    item.table
                ));
                continue;
            };

            let ref_text = self
                .reference_texts
                .get(&(item.table.clone(), crc))
                .map(String::as_str)
                .or(Some(entry.text.as_str()));
            let issues = lint_entry(&item.new_text, ref_text);
            let fatal: Vec<&LintIssue> = issues
                .iter()
                .filter(|i| i.severity == LintSeverity::Error)
                .collect();

            if strict && !fatal.is_empty() {
                let msgs: Vec<String> = fatal.iter().map(|i| i.message.clone()).collect();
                errors.push(format!(
                    "Validation failed for {}@0x{:08x}: {}",
                    item.table,
                    crc,
                    msgs.join("; ")
                ));
                continue;
            }

            resolved_updates.push((item.table.clone(), crc, item.new_text.clone()));
        }

        if strict && !errors.is_empty() {
            return Err(ServiceError::StrictValidationFailed(
                errors.len(),
                errors.join(" | "),
            ));
        }

        let mut applied = 0;
        for (table, crc, new_text) in resolved_updates {
            self.update_entry(&table, crc, new_text)?;
            applied += 1;
        }

        Ok(PatchApplyResultDto {
            applied,
            rejected: errors.len(),
            errors,
        })
    }

    pub fn validate_all(&self) -> Result<ValidationReportDto, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let mut items = Vec::new();
        let mut error_count = 0;
        let mut warning_count = 0;

        for table in &doc.tables {
            for entry in &table.entries {
                let k = (table.name.clone(), entry.crc32);
                if let Some(issues) = self.cached_issues.get(&k) {
                    if !issues.is_empty() {
                        for issue in issues {
                            match issue.severity {
                                LintSeverity::Error => error_count += 1,
                                LintSeverity::Warning => warning_count += 1,
                            }
                        }
                        items.push(ValidationItemDto {
                            table: table.name.clone(),
                            crc32: entry.crc32,
                            crc32_hex: format!("0x{:08x}", entry.crc32),
                            key: entry.key.clone(),
                            issues: issues.clone(),
                        });
                    }
                }
            }
        }

        Ok(ValidationReportDto {
            total_entries: doc.total_entries(),
            error_count,
            warning_count,
            items,
        })
    }

    /// Save document atomically, optionally writing `.bak` and `.changes.json`.
    pub fn save_atomic(
        &mut self,
        target_path: Option<&Path>,
        opts: &SaveOptions,
    ) -> Result<SaveResultDto, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        let out_path = target_path
            .map(Path::to_path_buf)
            .or_else(|| self.file_path.clone())
            .ok_or(ServiceError::NoDocumentLoaded)?;

        if opts.strict {
            let report = self.validate_all()?;
            if report.error_count > 0 {
                let first_msg = report
                    .items
                    .first()
                    .and_then(|it| it.issues.first())
                    .map(|i| i.message.clone())
                    .unwrap_or_default();
                return Err(ServiceError::StrictValidationFailed(
                    report.error_count,
                    first_msg,
                ));
            }
        }

        let bytes = doc.serialize_bytes()?;
        let timestamp = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_else(|_| "unknown".to_string());

        let mut changes = Vec::new();
        for table in &doc.tables {
            for entry in &table.entries {
                let k = (table.name.clone(), entry.crc32);
                let orig = self.original_texts.get(&k).cloned().unwrap_or_default();
                if orig != entry.text {
                    changes.push(AuditChangeRecord {
                        timestamp: timestamp.clone(),
                        source: opts.source.clone(),
                        table: table.name.clone(),
                        crc32: entry.crc32,
                        crc32_hex: format!("0x{:08x}", entry.crc32),
                        old_text: orig,
                        new_text: entry.text.clone(),
                    });
                }
            }
        }

        let backup_path = if opts.backup && out_path.exists() {
            let bak = PathBuf::from(format!("{}.bak", out_path.display()));
            if !bak.exists() {
                fs::copy(&out_path, &bak)?;
            }
            Some(bak.display().to_string())
        } else {
            None
        };

        // Atomic write via sibling temporary file.
        let tmp_path = PathBuf::from(format!("{}.tmp", out_path.display()));
        {
            let mut f = fs::File::create(&tmp_path)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp_path, &out_path)?;

        let changes_log_path = if !changes.is_empty() {
            let log_path = PathBuf::from(format!("{}.changes.json", out_path.display()));
            let payload = AuditChangesFile {
                source: opts.source.clone(),
                timestamp,
                changes: changes.clone(),
            };
            fs::write(&log_path, serde_json::to_vec_pretty(&payload)?)?;
            Some(log_path.display().to_string())
        } else {
            None
        };

        // Update baseline after successful save.
        self.file_path = Some(out_path.clone());
        self.original_texts.clear();
        if let Some(doc) = &self.doc {
            for table in &doc.tables {
                for entry in &table.entries {
                    self.original_texts
                        .insert((table.name.clone(), entry.crc32), entry.text.clone());
                }
            }
        }

        Ok(SaveResultDto {
            path: out_path.display().to_string(),
            backup_path,
            changes_log_path,
            written_bytes: bytes.len(),
            changed_entries: changes.len(),
        })
    }

    fn recompute_all_lints(&mut self) {
        self.cached_issues.clear();
        let Some(doc) = &self.doc else {
            return;
        };
        for table in &doc.tables {
            for entry in &table.entries {
                let k = (table.name.clone(), entry.crc32);
                let ref_text = self.reference_texts.get(&k).map(String::as_str);
                let issues = lint_entry(&entry.text, ref_text);
                self.cached_issues.insert(k, issues);
            }
        }
    }

    fn load_ai_pending_from_changes_log(&mut self, gxt_path: &Path) {
        let log_path = PathBuf::from(format!("{}.changes.json", gxt_path.display()));
        if let Ok(raw) = fs::read_to_string(log_path) {
            if let Ok(parsed) = serde_json::from_str::<AuditChangesFile>(&raw) {
                if parsed.source != "human" {
                    for ch in parsed.changes {
                        self.ai_pending.insert((ch.table, ch.crc32));
                    }
                }
            }
        }
    }
}

fn parse_crc_query(q: &str) -> Option<u32> {
    let trimmed = q.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else if trimmed.len() == 8 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        u32::from_str_radix(trimmed, 16).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_copy_of_american() -> Option<(PathBuf, PathBuf)> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../text/american.gxt");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("gtasa_svc_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let dst = dir.join("american.gxt");
        fs::copy(&src, &dst).ok()?;
        Some((dir, dst))
    }

    #[test]
    fn service_query_undo_redo_and_strict_patch_work() {
        let Some((dir, path)) = temp_copy_of_american() else {
            return;
        };

        let mut svc = GtasaService::new();
        let meta = svc.open_file(&path).expect("open temp american.gxt");
        assert_eq!(meta.table_count, 127);
        assert_eq!(meta.total_entries, 16588);

        let page = svc
            .query_entries(&EntryQuery {
                table: Some("MAIN".to_string()),
                search: "FET_LG".to_string(),
                limit: 10,
                ..Default::default()
            })
            .expect("query FET_LG");
        assert_eq!(page.total_matched, 1);
        assert_eq!(page.entries[0].text, "Load Game");

        svc.update_entry("MAIN", 0x90d4_4556, "Muat Permainan".to_string())
            .expect("update entry");
        assert_eq!(svc.metadata().unwrap().modified_count, 1);

        svc.undo().expect("undo");
        assert_eq!(svc.metadata().unwrap().modified_count, 0);

        svc.redo().expect("redo");
        assert_eq!(svc.metadata().unwrap().modified_count, 1);

        // Strict patch should reject broken ~ tag.
        let bad_patch = vec![PatchItem {
            table: "MAIN".to_string(),
            crc32: Some(0x90d4_4556),
            key: None,
            new_text: "~rBroken tag".to_string(),
        }];
        assert!(svc.apply_patch_batch(&bad_patch, true).is_err());

        // Valid atomic save creates .bak and .changes.json.
        let save_res = svc
            .save_atomic(
                None,
                &SaveOptions {
                    backup: true,
                    strict: true,
                    source: "ai_mcp".to_string(),
                },
            )
            .expect("save atomic");
        assert!(save_res.backup_path.is_some());
        assert!(save_res.changes_log_path.is_some());
        assert!(Path::new(save_res.backup_path.as_ref().unwrap()).exists());
        assert!(Path::new(save_res.changes_log_path.as_ref().unwrap()).exists());

        // Reloading picks up AI pending items from .changes.json.
        let reloaded = svc.reload_from_disk().expect("reload");
        assert_eq!(reloaded.ai_pending_count, 1);

        let _ = fs::remove_dir_all(dir);
    }
}
