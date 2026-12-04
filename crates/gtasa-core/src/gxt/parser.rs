//! Binary parser for GTA San Andreas GXT v4 payloads.

use super::{
    GxtDocument, GxtEntry, GxtError, GxtTable, BLOCK_TABL, BLOCK_TDAT, BLOCK_TKEY, GXT_VERSION_SA,
};
use crate::charset::decode_gtasa;

pub(crate) fn parse_gxt_bytes(data: &[u8]) -> Result<GxtDocument, GxtError> {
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
        tables.push(parse_single_table(data, table_name, table_offset)?);
    }

    Ok(GxtDocument {
        version,
        bits_per_char,
        tables,
    })
}

fn parse_single_table(
    data: &[u8],
    table_name: String,
    table_offset: usize,
) -> Result<GxtTable, GxtError> {
    let mut cursor = table_offset;
    if table_name != "MAIN" {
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
    let tdat_data = slice_checked(data, tdat_header + 8, tdat_size)?;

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

    Ok(GxtTable {
        name: table_name,
        entries,
    })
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
