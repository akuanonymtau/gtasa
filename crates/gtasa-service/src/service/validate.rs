//! Full-document lint validation and cached lint recomputation.

use super::{GtasaService, ServiceError};
use crate::dto::{ValidationItemDto, ValidationReportDto};
use gtasa_core::{lint_entry, LintSeverity};

impl GtasaService {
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

    pub(crate) fn recompute_all_lints(&mut self) {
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
}
