//! Entry editing, undo/redo, AI review staging, and batch patch application.

use super::{GtasaService, ServiceError};
use crate::dto::PatchApplyResultDto;
use gtasa_core::{gxt_key_crc32, lint_entry, LintIssue, LintSeverity, PatchItem};

impl GtasaService {
    /// Update a single entry's text (human edit) and push an undo record.
    pub fn update_entry(
        &mut self,
        table_name: &str,
        crc32: u32,
        new_text: String,
    ) -> Result<Vec<LintIssue>, ServiceError> {
        self.set_entry_text_inner(table_name, crc32, new_text, false)
    }

    /// Apply an AI-translated string and stage it in `ai_pending` for review.
    pub fn apply_ai_translation(
        &mut self,
        table_name: &str,
        crc32: u32,
        new_text: String,
    ) -> Result<Vec<LintIssue>, ServiceError> {
        self.set_entry_text_inner(table_name, crc32, new_text, true)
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
}
