//! File dialogs, Save As, Key Dictionary import, JSON export, validation jump, and dirty guard.

use crate::app::{GtasaEditorApp, PendingDirtyAction};
use gtasa_service::{EntryFilterKind, EntryQuery, SaveOptions};
use std::path::PathBuf;

impl GtasaEditorApp {
    pub(crate) fn has_unsaved_changes(&self) -> bool {
        self.editor_dirty || self.metadata.as_ref().is_some_and(|m| m.dirty)
    }

    pub(crate) fn prompt_open_gxt(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("GTA SA GXT", &["gxt"]).pick_file() {
            self.request_open_gxt(path);
        }
    }

    pub(crate) fn request_open_gxt(&mut self, path: PathBuf) {
        if self.has_unsaved_changes() {
            self.pending_dirty_action = Some(PendingDirtyAction::OpenFile(path));
        } else {
            self.load_gxt(&path);
        }
    }

    pub(crate) fn execute_pending_dirty(&mut self, pending: PendingDirtyAction, ctx: &egui::Context) {
        self.pending_dirty_action = None;
        match pending {
            PendingDirtyAction::OpenFile(path) => self.load_gxt(&path),
            PendingDirtyAction::ExitApp => {
                self.allow_close_now = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub(crate) fn save_document_as(&mut self) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        let Some(target) = rfd::FileDialog::new()
            .add_filter("GTA SA GXT", &["gxt"])
            .set_file_name("american.gxt")
            .save_file()
        else {
            return;
        };

        self.watcher.suppress_next = true;
        match self.service.save_atomic(Some(&target), &SaveOptions::default()) {
            Ok(res) => {
                self.prefs.push_recent(&target);
                crate::prefs::save_prefs(&self.prefs);
                self.watcher.watch_parent_of(&target);
                self.sync_after_service_change();
                self.set_status(format!("Saved As {} ({} bytes)", res.path, res.written_bytes), false);
            }
            Err(e) => {
                self.watcher.suppress_next = false;
                self.set_status(format!("Save As failed: {e}"), true);
            }
        }
    }

    pub(crate) fn import_key_dictionary(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("GXT Key Dictionary", &["txt", "ini", "lst"])
            .pick_file()
        else {
            return;
        };
        match self.service.load_key_dictionary(&path) {
            Ok(cnt) => {
                self.sync_after_service_change();
                self.set_status(format!("Loaded {cnt} key(s) from {}", path.display()), false);
            }
            Err(e) => self.set_status(format!("Dictionary import failed: {e}"), true),
        }
    }

    pub(crate) fn export_matched_json(&mut self) {
        let Some(out) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("gtasa_export.json")
            .save_file()
        else {
            return;
        };
        match serde_json::to_vec_pretty(&self.rows) {
            Ok(bytes) => match std::fs::write(&out, bytes) {
                Ok(_) => self.set_status(format!("Exported {} entries to {}", self.rows.len(), out.display()), false),
                Err(e) => self.set_status(format!("Export write failed: {e}"), true),
            },
            Err(e) => self.set_status(format!("JSON serialize failed: {e}"), true),
        }
    }

    pub(crate) fn open_validate_report(&mut self) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        match self.service.validate_all() {
            Ok(report) => {
                self.last_validation = Some(report);
                self.validate_modal_open = true;
            }
            Err(e) => self.set_status(format!("Validation failed: {e}"), true),
        }
    }

    pub(crate) fn jump_to_entry(&mut self, table: &str, crc32: u32) {
        self.selected_table = Some(table.to_string());
        self.filter_kind = EntryFilterKind::All;
        self.search_text.clear();
        self.refresh_rows();
        if let Some(row) = self.rows.iter().find(|r| r.table == table && r.crc32 == crc32).cloned() {
            self.select_row(&row);
        }
    }

    pub(crate) fn jump_next_issue(&mut self) {
        self.jump_next_by_filter(EntryFilterKind::ErrorsOnly, "No lint issues found.");
    }

    pub(crate) fn jump_next_untranslated(&mut self) {
        self.jump_next_by_filter(EntryFilterKind::Untranslated, "No untranslated entries found.");
    }

    fn jump_next_by_filter(&mut self, kind: EntryFilterKind, empty_msg: &str) {
        let query = EntryQuery {
            table: self.selected_table.clone(),
            search: String::new(),
            use_regex: false,
            filter: kind,
            offset: 0,
            limit: usize::MAX,
        };
        let Ok(page) = self.service.query_entries(&query) else { return };
        let Some(first) = page.entries.first() else {
            self.set_status(empty_msg, false);
            return;
        };
        let target = if let Some(cur) = &self.selected_entry {
            page.entries
                .iter()
                .position(|r| r.table == cur.0 && r.crc32 == cur.1)
                .and_then(|idx| page.entries.get(idx + 1))
                .unwrap_or(first)
        } else {
            first
        };
        self.jump_to_entry(&target.table.clone(), target.crc32);
    }
}
