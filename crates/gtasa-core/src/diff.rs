//! Diff and batch-patch structures for GTA San Andreas GXT documents.

use crate::gxt::GxtDocument;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Kind of change between a base and target GXT document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Modified,
    Added,
    Removed,
}

/// Single entry difference between two GXT documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub table: String,
    pub crc32: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub kind: DiffKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_text: Option<String>,
}

/// Full diff summary between two GXT documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentDiff {
    pub total_changes: usize,
    pub modified: usize,
    pub added: usize,
    pub removed: usize,
    pub entries: Vec<DiffEntry>,
}

/// Single patch instruction targeting an entry by CRC32 hex/u32 or dictionary key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchItem {
    #[serde(default = "default_table_main")]
    pub table: String,
    /// Either `"0x90d44556"`, decimal string, or key name if dictionary is loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crc32: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub new_text: String,
}

fn default_table_main() -> String {
    "MAIN".to_string()
}

/// Compute a deterministic entry-level diff between `base` and `target`.
pub fn diff_documents(base: &GxtDocument, target: &GxtDocument) -> DocumentDiff {
    let mut base_map: BTreeMap<(&str, u32), (&str, Option<&str>)> = BTreeMap::new();
    for table in &base.tables {
        for entry in &table.entries {
            base_map.insert(
                (table.name.as_str(), entry.crc32),
                (entry.text.as_str(), entry.key.as_deref()),
            );
        }
    }

    let mut target_map: BTreeMap<(&str, u32), (&str, Option<&str>)> = BTreeMap::new();
    for table in &target.tables {
        for entry in &table.entries {
            target_map.insert(
                (table.name.as_str(), entry.crc32),
                (entry.text.as_str(), entry.key.as_deref()),
            );
        }
    }

    let mut entries = Vec::new();
    let mut modified = 0;
    let mut added = 0;
    let mut removed = 0;

    for (&(table, crc32), &(old_text, old_key)) in &base_map {
        match target_map.get(&(table, crc32)) {
            Some(&(new_text, new_key)) => {
                if old_text != new_text {
                    modified += 1;
                    entries.push(DiffEntry {
                        table: table.to_string(),
                        crc32,
                        key: new_key.or(old_key).map(str::to_string),
                        kind: DiffKind::Modified,
                        old_text: Some(old_text.to_string()),
                        new_text: Some(new_text.to_string()),
                    });
                }
            }
            None => {
                removed += 1;
                entries.push(DiffEntry {
                    table: table.to_string(),
                    crc32,
                    key: old_key.map(str::to_string),
                    kind: DiffKind::Removed,
                    old_text: Some(old_text.to_string()),
                    new_text: None,
                });
            }
        }
    }

    for (&(table, crc32), &(new_text, new_key)) in &target_map {
        if !base_map.contains_key(&(table, crc32)) {
            added += 1;
            entries.push(DiffEntry {
                table: table.to_string(),
                crc32,
                key: new_key.map(str::to_string),
                kind: DiffKind::Added,
                old_text: None,
                new_text: Some(new_text.to_string()),
            });
        }
    }

    DocumentDiff {
        total_changes: entries.len(),
        modified,
        added,
        removed,
        entries,
    }
}
