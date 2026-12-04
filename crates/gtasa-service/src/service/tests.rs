//! Integration tests for `GtasaService`.

use super::*;
use crate::{EntryQuery, SaveOptions};
use gtasa_core::PatchItem;
use std::fs;
use std::path::PathBuf;

fn temp_copy_of_american() -> Option<(PathBuf, PathBuf)> {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../text/american.gxt");
    if !src.exists() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("gtasa_svc_test_{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let dst = dir.join("american.gxt");
    fs::copy(&src, &dst).ok()?;
    Some((dir, dst))
}

#[test]
fn service_query_undo_redo_and_strict_patch_work() {
    let Some((dir, path)) = temp_copy_of_american() else {
        return;
    };

    let mut svc = GtasaService::new();
    let meta = svc.open_file(&path).expect("open temp american.gxt");
    assert_eq!(meta.table_count, 127);
    assert_eq!(meta.total_entries, 16588);

    let page = svc
        .query_entries(&EntryQuery {
            table: Some("MAIN".to_string()),
            search: "FET_LG".to_string(),
            limit: 10,
            ..Default::default()
        })
        .expect("query FET_LG");
    assert_eq!(page.total_matched, 1);
    assert_eq!(page.entries[0].text, "Load Game");

    svc.update_entry("MAIN", 0x90d4_4556, "Muat Permainan".to_string())
        .expect("update entry");
    assert_eq!(svc.metadata().unwrap().modified_count, 1);

    svc.undo().expect("undo");
    assert_eq!(svc.metadata().unwrap().modified_count, 0);

    svc.redo().expect("redo");
    assert_eq!(svc.metadata().unwrap().modified_count, 1);

    let bad_patch = vec![PatchItem {
        table: "MAIN".to_string(),
        crc32: Some(0x90d4_4556),
        key: None,
        new_text: "~rBroken tag".to_string(),
    }];
    assert!(svc.apply_patch_batch(&bad_patch, true).is_err());

    let save_res = svc
        .save_atomic(
            None,
            &SaveOptions {
                backup: true,
                strict: true,
                source: "ai_mcp".to_string(),
            },
        )
        .expect("save atomic");
    assert!(save_res.backup_path.is_some());
    assert!(save_res.changes_log_path.is_some());

    let reloaded = svc.reload_from_disk().expect("reload");
    assert_eq!(reloaded.ai_pending_count, 1);

    let dry = svc
        .find_and_replace(Some("MAIN"), "Permainan", "Game", false, true, true)
        .expect("dry replace");
    assert_eq!(dry.matched_entries, 1);
    assert_eq!(dry.updated_entries, 0);

    let applied = svc
        .find_and_replace(Some("MAIN"), "Permainan", "Game", false, true, false)
        .expect("apply replace");
    assert_eq!(applied.updated_entries, 1);

    let _ = fs::remove_dir_all(dir);
}
