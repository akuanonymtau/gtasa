//! GTA San Andreas GXT (version 4) binary model, parser, and writer.

mod parser;
mod writer;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use thiserror::Error;

use crate::charset::CharsetError;

pub(crate) const GXT_VERSION_SA: u16 = 4;
pub(crate) const BLOCK_TABL: &[u8; 4] = b"TABL";
pub(crate) const BLOCK_TKEY: &[u8; 4] = b"TKEY";
pub(crate) const BLOCK_TDAT: &[u8; 4] = b"TDAT";

#[derive(Debug, Error)]
pub enum GxtError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unexpected EOF at offset 0x{0:x}")]
    UnexpectedEof(usize),
    #[error("unsupported GXT version {0} (expected 4)")]
    UnsupportedVersion(u16),
    #[error("unsupported bits_per_char {0} (expected 8)")]
    UnsupportedBitsPerChar(u16),
    #[error("expected '{expected}' block at 0x{offset:x}, found '{found}'")]
    InvalidBlockMagic {
        expected: &'static str,
        found: String,
        offset: usize,
    },
    #[error("invalid {block} block size {size} at 0x{offset:x}")]
    InvalidBlockSize {
        block: &'static str,
        size: u32,
        offset: usize,
    },
    #[error("table '{table}' entry offset 0x{str_offset:x} out of TDAT bounds (0x{tdat_len:x})")]
    StringOffsetOutOfBounds {
        table: String,
        str_offset: u32,
        tdat_len: usize,
    },
    #[error("table '{table}' entry 0x{crc32:08x} encoding error: {source}")]
    EncodeEntry {
        table: String,
        crc32: u32,
        #[source]
        source: CharsetError,
    },
    #[error("invalid table name '{0}': must be 1..=7 ASCII characters")]
    InvalidTableName(String),
}

/// Complete parsed GTA San Andreas GXT file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtDocument {
    pub version: u16,
    pub bits_per_char: u16,
    pub tables: Vec<GxtTable>,
}

/// A named GXT table (`MAIN` or a mission/sub-table such as `AMBULAE`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtTable {
    pub name: String,
    pub entries: Vec<GxtEntry>,
}

/// A single CRC32-keyed string entry inside a GXT table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtEntry {
    pub crc32: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub text: String,
}

impl GxtDocument {
    /// Parse a `.gxt` file from disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, GxtError> {
        let bytes = fs::read(path)?;
        Self::parse_bytes(&bytes)
    }

    /// Parse a GTA SA GXT v4 binary payload.
    pub fn parse_bytes(data: &[u8]) -> Result<Self, GxtError> {
        parser::parse_gxt_bytes(data)
    }

    /// Serialize this document deterministically into GTA SA GXT v4 bytes.
    pub fn serialize_bytes(&self) -> Result<Vec<u8>, GxtError> {
        writer::serialize_gxt_bytes(self)
    }

    /// Total entry count across all tables.
    pub fn total_entries(&self) -> usize {
        self.tables.iter().map(|t| t.entries.len()).sum()
    }

    /// Look up a table by exact name.
    pub fn table(&self, name: &str) -> Option<&GxtTable> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// Look up a mutable table by exact name.
    pub fn table_mut(&mut self, name: &str) -> Option<&mut GxtTable> {
        self.tables.iter_mut().find(|t| t.name == name)
    }

    /// Build a fast lookup map of `(table_name, crc32) -> &str`.
    pub fn index_by_table_and_crc(&self) -> HashMap<(&str, u32), &str> {
        let mut map = HashMap::with_capacity(self.total_entries());
        for table in &self.tables {
            for entry in &table.entries {
                map.insert((table.name.as_str(), entry.crc32), entry.text.as_str());
            }
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn roundtrip_all_workspace_gxt_files() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../text");
        if !dir.exists() {
            return;
        }
        for file in ["american.gxt", "french.gxt", "german.gxt", "italian.gxt", "spanish.gxt"] {
            let path = dir.join(file);
            if !path.exists() {
                continue;
            }
            let doc = GxtDocument::from_file(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
            let bytes = doc.serialize_bytes().unwrap_or_else(|e| panic!("{file}: {e}"));
            let reparsed = GxtDocument::parse_bytes(&bytes)
                .unwrap_or_else(|e| panic!("{file} reparse: {e}"));
            assert_eq!(doc, reparsed, "semantic mismatch after roundtrip of {file}");
        }
    }
}
