//! Deterministic binary serializer for GTA San Andreas GXT v4 payloads.

use super::{GxtDocument, GxtError, BLOCK_TABL, BLOCK_TDAT, BLOCK_TKEY, GXT_VERSION_SA};
use crate::charset::encode_gtasa;

/// Guarantees ascending `TKEY` CRC32 ordering and 4-byte aligned table offsets.
pub(crate) fn serialize_gxt_bytes(doc: &GxtDocument) -> Result<Vec<u8>, GxtError> {
    if doc.version != GXT_VERSION_SA {
        return Err(GxtError::UnsupportedVersion(doc.version));
    }
    if doc.bits_per_char != 8 {
        return Err(GxtError::UnsupportedBitsPerChar(doc.bits_per_char));
    }

    let tabl_size = (doc.tables.len() * 12) as u32;
    let mut out = Vec::with_capacity(12 + tabl_size as usize + 65536);

    out.extend_from_slice(&doc.version.to_le_bytes());
    out.extend_from_slice(&doc.bits_per_char.to_le_bytes());
    out.extend_from_slice(BLOCK_TABL);
    out.extend_from_slice(&tabl_size.to_le_bytes());

    let tabl_dir_start = out.len();
    out.resize(tabl_dir_start + tabl_size as usize, 0);

    let mut table_offsets = Vec::with_capacity(doc.tables.len());
    for table in &doc.tables {
        if table.name.is_empty() || table.name.len() > 7 || !table.name.is_ascii() {
            return Err(GxtError::InvalidTableName(table.name.clone()));
        }
        while out.len() % 4 != 0 {
            out.push(0);
        }
        let abs_offset = out.len() as u32;
        table_offsets.push((encode_fixed_ascii(&table.name), abs_offset));

        if table.name != "MAIN" {
            out.extend_from_slice(&encode_fixed_ascii(&table.name));
        }

        let mut sorted_indices: Vec<usize> = (0..table.entries.len()).collect();
        sorted_indices.sort_by_key(|&idx| table.entries[idx].crc32);

        let mut tdat_payload = Vec::new();
        let mut tkey_pairs: Vec<(u32, u32)> = Vec::with_capacity(sorted_indices.len());
        for idx in sorted_indices {
            let entry = &table.entries[idx];
            let encoded = encode_gtasa(&entry.text).map_err(|source| GxtError::EncodeEntry {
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

    for (i, (fixed_name, abs_offset)) in table_offsets.into_iter().enumerate() {
        let pos = tabl_dir_start + i * 12;
        out[pos..pos + 8].copy_from_slice(&fixed_name);
        out[pos + 8..pos + 12].copy_from_slice(&abs_offset.to_le_bytes());
    }

    Ok(out)
}

fn encode_fixed_ascii(name: &str) -> [u8; 8] {
    let mut buf = [0u8; 8];
    let bytes = name.as_bytes();
    let len = bytes.len().min(7);
    buf[..len].copy_from_slice(&bytes[..len]);
    buf
}
