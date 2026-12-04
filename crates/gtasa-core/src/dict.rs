//! CRC32 (JamCRC) key hashing and optional dictionary lookup for GTA SA GXT keys.

use crate::gxt::GxtDocument;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Compute the GTA San Andreas GXT CRC32 hash (JamCRC: bitwise-NOT of IEEE CRC32).
#[inline]
pub fn gxt_key_crc32(key: &str) -> u32 {
    !crc32fast::hash(key.as_bytes())
}

/// Bidirectional key dictionary mapping CRC32 hashes to human-readable GXT key names.
#[derive(Debug, Clone, Default)]
pub struct KeyDictionary {
    by_crc: HashMap<u32, String>,
}

impl KeyDictionary {
    /// Create a dictionary preloaded with common GTA SA menu/system keys.
    pub fn with_builtin_defaults() -> Self {
        let mut dict = Self::default();
        const BUILTINS: &[&str] = &[
            "FET_NEW", "FET_LG", "FET_SG", "FET_OPT", "FET_QG", "FET_DG", "FET_MIG",
            "FET_RSO", "FET_DEF", "FET_LAN", "FET_CTL", "FET_AUD", "FET_DIS", "BACK",
            "YES", "NO", "OK", "CANCEL", "FE_HLPG", "FE_HLPO", "STEAL_4",
            "FESZ_CA", "FESZ_OK", "FESZ_WR", "FESZ_QZ", "FES_NGA", "FES_LOA", "FES_SAV",
            "STATS", "MAP", "BRIEF", "DUMMY", "FEH_STA", "FEH_MAP", "FEH_BRI", "FEH_GAL",
            "FEH_OPT", "FEH_LOA", "FEH_SAV", "FEH_QUI",
        ];
        for &key in BUILTINS {
            dict.insert(key);
        }
        dict
    }

    /// Load newline-separated key names (ignoring `#` comments and blank lines).
    pub fn load_file(&mut self, path: impl AsRef<Path>) -> std::io::Result<usize> {
        let content = fs::read_to_string(path)?;
        let mut count = 0;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            // Support either plain `KEY_NAME` or `0x12345678=KEY_NAME` / `KEY_NAME=...`
            if let Some((left, right)) = trimmed.split_once('=') {
                let l = left.trim();
                let r = right.trim();
                if let Some(hex) = l.strip_prefix("0x").or_else(|| l.strip_prefix("0X")) {
                    if let Ok(crc) = u32::from_str_radix(hex, 16) {
                        self.by_crc.insert(crc, r.to_string());
                        count += 1;
                        continue;
                    }
                }
                self.insert(l);
                count += 1;
            } else {
                self.insert(trimmed);
                count += 1;
            }
        }
        Ok(count)
    }

    /// Insert a key name and compute its JamCRC hash.
    pub fn insert(&mut self, key: &str) {
        self.by_crc.insert(gxt_key_crc32(key), key.to_string());
    }

    /// Resolve a CRC32 hash to a key name if known.
    pub fn resolve(&self, crc32: u32) -> Option<&str> {
        self.by_crc.get(&crc32).map(String::as_str)
    }

    /// Annotate all matching entries in a `GxtDocument` with resolved key names.
    pub fn annotate_document(&self, doc: &mut GxtDocument) {
        for table in &mut doc.tables {
            for entry in &mut table.entries {
                if entry.key.is_none() {
                    if let Some(name) = self.resolve(entry.crc32) {
                        entry.key = Some(name.to_string());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jamcrc_matches_observed_american_gxt_hashes() {
        assert_eq!(gxt_key_crc32("FET_LG"), 0x90d4_4556);
        assert_eq!(gxt_key_crc32("FET_SG"), 0x5d8e_4bc8);
        assert_eq!(gxt_key_crc32("FET_OPT"), 0xe95b_8fa6);
        assert_eq!(gxt_key_crc32("BACK"), 0xa4a4_d37c);
        assert_eq!(gxt_key_crc32("FE_HLPG"), 0xd5bd_2e16);
    }
}
