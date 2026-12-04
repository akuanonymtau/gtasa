//! GTA San Andreas GXT (version 4) binary parser and deterministic serializer.

use crate::charset::{decode_gtasa, encode_gtasa, CharsetError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use thiserror::Error;

const GXT_VERSION_SA: u16 = 4;
const BLOCK_TABL: &[u8; 4] = b"TABL";
const BLOCK_TKEY: &[u8; 4] = b"TKEY";
const BLOCK_TDAT: &[u8; 4] = b"TDAT";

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
        let version = read_u16_le(data, 0)?;
        if version != GXT_VERSION_SA {
            return Err(GxtError::UnsupportedVersion(version));
        }
        let bits_per_char = read_u16_le(data, 2)?;
        if bits_per_char != 8 {
            return Err(GxtError::UnsupportedBitsPerChar(bits_per_char));
        }

        expect_magic(data, 4, BLOCK_TABL, "TABL")?;
        let tabl_size = read_u32_le(data, 8)? as usize;
        if tabl_size % 12 != 0 || 12 + tabl_size > data.len() {
            return Err(GxtError::InvalidBlockSize {
                block: "TABL",
                size: tabl_size as u32,
                offset: 8,
            });
        }

        let num_tables = tabl_size / 12;
        let mut tables = Vec::with_capacity(num_tables);

        for i in 0..num_tables {
            let dir_pos = 12 + i * 12;
            let table_name = decode_fixed_ascii(slice_checked(data, dir_pos, 8)?);
            let table_offset = read_u32_le(data, dir_pos + 8)? as usize;

            let mut cursor = table_offset;
            if table_name != "MAIN" {
                // Non-MAIN tables repeat their 8-byte name right before TKEY.
                let _inner_name = slice_checked(data, cursor, 8)?;
                cursor += 8;
            }

            expect_magic(data, cursor, BLOCK_TKEY, "TKEY")?;
            let tkey_size = read_u32_le(data, cursor + 4)? as usize;
            if tkey_size % 8 != 0 || cursor + 8 + tkey_size > data.len() {
                return Err(GxtError::InvalidBlockSize {
                    block: "TKEY",
                    size: tkey_size as u32,
                    offset: cursor + 4,
                });
            }
            let tkey_start = cursor + 8;
            let num_entries = tkey_size / 8;

            let tdat_header = tkey_start + tkey_size;
            expect_magic(data, tdat_header, BLOCK_TDAT, "TDAT")?;
            let tdat_size = read_u32_le(data, tdat_header + 4)? as usize;
            let tdat_start = tdat_header + 8;
            let tdat_data = slice_checked(data, tdat_start, tdat_size)?;

            let mut entries = Vec::with_capacity(num_entries);
            for j in 0..num_entries {
                let entry_pos = tkey_start + j * 8;
                let str_offset = read_u32_le(data, entry_pos)?;
                let crc32 = read_u32_le(data, entry_pos + 4)?;

                let off = str_offset as usize;
                if off >= tdat_data.len() {
                    return Err(GxtError::StringOffsetOutOfBounds {
                        table: table_name,
                        str_offset,
                        tdat_len: tdat_data.len(),
                    });
                }
                let rel_end = tdat_data[off..]
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(tdat_data.len() - off);
                let text = decode_gtasa(&tdat_data[off..off + rel_end]);

                entries.push(GxtEntry {
                    crc32,
                    key: None,
                    text,
                });
            }

            tables.push(GxtTable {
                name: table_name,
                entries,
            });
        }

        Ok(Self {
            version,
            bits_per_char,
            tables,
        })
    }

    /// Serialize this document deterministically into GTA SA GXT v4 bytes.
    ///
    /// Guarantees:
    /// - `TKEY` entries in every table are sorted ascending by `uint32` CRC32 hash
    ///   (required by GTA SA's binary search lookup).
    /// - Every table offset in `TABL` is 4-byte aligned with `0x00` padding.
    pub fn serialize_bytes(&self) -> Result<Vec<u8>, GxtError> {
        if self.version != GXT_VERSION_SA {
            return Err(GxtError::UnsupportedVersion(self.version));
        }
        if self.bits_per_char != 8 {
            return Err(GxtError::UnsupportedBitsPerChar(self.bits_per_char));
        }

        let tabl_size = (self.tables.len() * 12) as u32;
        let mut out = Vec::with_capacity(12 + tabl_size as usize + 65536);

        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.bits_per_char.to_le_bytes());
        out.extend_from_slice(BLOCK_TABL);
        out.extend_from_slice(&tabl_size.to_le_bytes());

        // Reserve space for TABL directory entries.
        let tabl_dir_start = out.len();
        out.resize(tabl_dir_start + tabl_size as usize, 0);

        let mut table_offsets = Vec::with_capacity(self.tables.len());

        for table in &self.tables {
            if table.name.is_empty() || table.name.len() > 7 || !table.name.is_ascii() {
                return Err(GxtError::InvalidTableName(table.name.clone()));
            }

            // Align each table start to a 4-byte boundary.
            while out.len() % 4 != 0 {
                out.push(0);
            }
            let abs_offset = out.len() as u32;
            table_offsets.push((encode_fixed_ascii(&table.name), abs_offset));

            if table.name != "MAIN" {
                out.extend_from_slice(&encode_fixed_ascii(&table.name));
            }

            // Sort entries by CRC32 ascending while packing TDAT strings.
            let mut sorted_indices: Vec<usize> = (0..table.entries.len()).collect();
            sorted_indices.sort_by_key(|&idx| table.entries[idx].crc32);

            let mut tdat_payload = Vec::new();
            let mut tkey_pairs: Vec<(u32, u32)> = Vec::with_capacity(sorted_indices.len());

            for idx in sorted_indices {
                let entry = &table.entries[idx];
                let encoded =
                    encode_gtasa(&entry.text).map_err(|source| GxtError::EncodeEntry {
                        table: table.name.clone(),
                        crc32: entry.crc32,
                        source,
                    })?;
                let str_offset = tdat_payload.len() as u32;
                tdat_payload.extend_from_slice(&encoded);
                tdat_payload.push(0);
                tkey_pairs.push((str_offset, entry.crc32));
            }

            let tkey_size = (tkey_pairs.len() * 8) as u32;
            out.extend_from_slice(BLOCK_TKEY);
            out.extend_from_slice(&tkey_size.to_le_bytes());
            for (str_offset, crc32) in tkey_pairs {
                out.extend_from_slice(&str_offset.to_le_bytes());
                out.extend_from_slice(&crc32.to_le_bytes());
            }

            let tdat_size = tdat_payload.len() as u32;
            out.extend_from_slice(BLOCK_TDAT);
            out.extend_from_slice(&tdat_size.to_le_bytes());
            out.extend_from_slice(&tdat_payload);
        }

        // Backpatch TABL directory.
        for (i, (fixed_name, abs_offset)) in table_offsets.into_iter().enumerate() {
            let pos = tabl_dir_start + i * 12;
            out[pos..pos + 8].copy_from_slice(&fixed_name);
            out[pos + 8..pos + 12].copy_from_slice(&abs_offset.to_le_bytes());
        }

        Ok(out)
    }

    /// Total entry count across all tables.
    pub fn total_entries(&self) -> usize {
        self.tables.iter().map(|t| t.entries.len()).sum()
    }

    /// Look up a table by name (case-insensitive convenience or exact).
    pub fn table(&self, name: &str) -> Option<&GxtTable> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// Look up a mutable table by name.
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

fn slice_checked(data: &[u8], start: usize, len: usize) -> Result<&[u8], GxtError> {
    let end = start.checked_add(len).ok_or(GxtError::UnexpectedEof(start))?;
    data.get(start..end).ok_or(GxtError::UnexpectedEof(start))
}

fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, GxtError> {
    let bytes = slice_checked(data, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, GxtError> {
    let bytes = slice_checked(data, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn expect_magic(
    data: &[u8],
    offset: usize,
    expected_bytes: &[u8; 4],
    expected_name: &'static str,
) -> Result<(), GxtError> {
    let found_bytes = slice_checked(data, offset, 4)?;
    if found_bytes != expected_bytes {
        return Err(GxtError::InvalidBlockMagic {
            expected: expected_name,
            found: String::from_utf8_lossy(found_bytes).into_owned(),
            offset,
        });
    }
    Ok(())
}

fn decode_fixed_ascii(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

fn encode_fixed_ascii(name: &str) -> [u8; 8] {
    let mut buf = [0u8; 8];
    let bytes = name.as_bytes();
    let len = bytes.len().min(7);
    buf[..len].copy_from_slice(&bytes[..len]);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn workspace_text_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../text")
    }

    #[test]
    fn roundtrip_all_workspace_gxt_files() {
        let dir = workspace_text_dir();
        if !dir.exists() {
            return;
        }
        let files = [
            "american.gxt",
            "french.gxt",
            "german.gxt",
            "italian.gxt",
            "spanish.gxt",
        ];
        for file in files {
            let path = dir.join(file);
            if !path.exists() {
                continue;
            }
            let doc = GxtDocument::from_file(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
            let reserialized = doc.serialize_bytes().unwrap_or_else(|e| panic!("{file}: {e}"));
            let reparsed = GxtDocument::parse_bytes(&reserialized)
                .unwrap_or_else(|e| panic!("{file} reparse: {e}"));
            assert_eq!(doc, reparsed, "semantic mismatch after roundtrip of {file}");
        }
    }
}
