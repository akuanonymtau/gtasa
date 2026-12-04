//! Key dictionary loading, batch Find & Replace, and JSON export helpers.

use super::{GtasaService, ServiceError};
use regex::RegexBuilder;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ReplaceResult {
    pub matched_entries: usize,
    pub updated_entries: usize,
}

impl GtasaService {
    /// Load a key dictionary file (`KEY_NAME` or `0xCRC32=KEY_NAME`) and re-annotate document.
    pub fn load_key_dictionary(&mut self, path: impl AsRef<Path>) -> Result<usize, ServiceError> {
        let count = self.dict.load_file(path)?;
        if let Some(doc) = &mut self.doc {
            for table in &mut doc.tables {
                for entry in &mut table.entries {
                    if let Some(name) = self.dict.resolve(entry.crc32) {
                        entry.key = Some(name.to_string());
                    }
                }
            }
        }
        Ok(count)
    }

    /// Count or apply Find & Replace across one table or the whole document.
    pub fn find_and_replace(
        &mut self,
        table_filter: Option<&str>,
        find: &str,
        replace: &str,
        use_regex: bool,
        case_sensitive: bool,
        dry_run: bool,
    ) -> Result<ReplaceResult, ServiceError> {
        let doc = self.doc.as_ref().ok_or(ServiceError::NoDocumentLoaded)?;
        if find.is_empty() {
            return Ok(ReplaceResult {
                matched_entries: 0,
                updated_entries: 0,
            });
        }

        let re = if use_regex {
            Some(
                RegexBuilder::new(find)
                    .case_insensitive(!case_sensitive)
                    .build()?,
            )
        } else if !case_sensitive {
            Some(
                RegexBuilder::new(&regex::escape(find))
                    .case_insensitive(true)
                    .build()?,
            )
        } else {
            None
        };

        let mut updates: Vec<(String, u32, String)> = Vec::new();
        for table in &doc.tables {
            if table_filter.is_some_and(|tf| tf != table.name) {
                continue;
            }
            for entry in &table.entries {
                let new_text = if let Some(r) = &re {
                    if !r.is_match(&entry.text) {
                        continue;
                    }
                    r.replace_all(&entry.text, replace).into_owned()
                } else {
                    if !entry.text.contains(find) {
                        continue;
                    }
                    entry.text.replace(find, replace)
                };
                updates.push((table.name.clone(), entry.crc32, new_text));
            }
        }

        let matched_entries = updates.len();
        if dry_run {
            return Ok(ReplaceResult {
                matched_entries,
                updated_entries: 0,
            });
        }

        let mut updated_entries = 0;
        for (tbl, crc, text) in updates {
            self.update_entry(&tbl, crc, text)?;
            updated_entries += 1;
        }
        Ok(ReplaceResult {
            matched_entries,
            updated_entries,
        })
    }
}
