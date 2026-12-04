//! Read-only metadata, table listing, and entry querying.

use super::{GtasaService, ServiceError};
use crate::dto::*;
use gtasa_core::LintSeverity;
use regex::Regex;

impl GtasaService {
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
            if q.table.as_ref().is_some_and(|ft| ft != &table.name) {
                continue;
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
                    EntryFilterKind::Untranslated => {
                        ref_text.as_deref().is_some_and(|r| r == entry.text)
                    }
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
        Ok(EntryPageDto {
            total_matched,
            entries: matched[start..end].to_vec(),
        })
    }
}

fn parse_crc_query(q: &str) -> Option<u32> {
    let trimmed = q.trim();
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else if trimmed.len() == 8 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        u32::from_str_radix(trimmed, 16).ok()
    } else {
        None
    }
}
