//! Stateful, UI-agnostic session controller for GTA SA GXT editing.

pub mod patch;
pub mod query;
pub mod storage;
pub mod tools;
pub mod validate;

#[cfg(test)]
mod tests;

use crate::dto::*;
use gtasa_core::{lint_entry, GxtDocument, GxtError, KeyDictionary, LintIssue};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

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
pub(crate) struct UndoOp {
    pub(crate) table: String,
    pub(crate) crc32: u32,
    pub(crate) old_text: String,
    pub(crate) new_text: String,
}

pub struct GtasaService {
    pub(crate) file_path: Option<PathBuf>,
    pub(crate) reference_path: Option<PathBuf>,
    pub(crate) doc: Option<GxtDocument>,
    pub(crate) original_texts: HashMap<(String, u32), String>,
    pub(crate) reference_texts: HashMap<(String, u32), String>,
    pub(crate) ai_pending: HashSet<(String, u32)>,
    pub(crate) cached_issues: HashMap<(String, u32), Vec<LintIssue>>,
    pub(crate) undo_stack: Vec<UndoOp>,
    pub(crate) redo_stack: Vec<UndoOp>,
    pub(crate) dict: KeyDictionary,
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

    pub fn reload_from_disk(&mut self) -> Result<FileMetadataDto, ServiceError> {
        let path = self.file_path.clone().ok_or(ServiceError::NoDocumentLoaded)?;
        self.open_file(path)
    }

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

    pub(crate) fn set_entry_text_inner(
        &mut self,
        table_name: &str,
        crc32: u32,
        new_text: String,
        mark_ai_pending: bool,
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
        if mark_ai_pending {
            self.ai_pending.insert(k.clone());
        } else {
            self.ai_pending.remove(&k);
        }
        let ref_text = self.reference_texts.get(&k).map(String::as_str);
        let issues = lint_entry(&new_text, ref_text);
        self.cached_issues.insert(k, issues.clone());
        Ok(issues)
    }
}
