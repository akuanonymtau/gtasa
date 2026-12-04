//! Atomic disk saves, `.bak` backup creation, and `.changes.json` audit logs.

use super::{GtasaService, ServiceError};
use crate::dto::{AuditChangeRecord, AuditChangesFile, SaveOptions, SaveResultDto};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

impl GtasaService {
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

    pub(crate) fn load_ai_pending_from_changes_log(&mut self, gxt_path: &Path) {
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
