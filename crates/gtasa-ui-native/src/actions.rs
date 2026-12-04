//! App actions, GXT file loading, selection, and saving.

use crate::app::GtasaEditorApp;
use crate::prefs::save_prefs;
use gtasa_service::{EntryQuery, EntryRowDto, SaveOptions};
use std::path::Path;

impl GtasaEditorApp {
    pub(crate) fn load_gxt(&mut self, path: &Path) {
        match self.service.open_file(path) {
            Ok(meta) => {
                self.metadata = Some(meta);
                self.tables = self.service.list_tables().unwrap_or_default();
                if !self.tables.iter().any(|t| Some(&t.name) == self.selected_table.as_ref()) {
                    self.selected_table = self.tables.first().map(|t| t.name.clone());
                }
                self.selected_entry = None;
                self.editor_buffer.clear();
                self.editor_dirty = false;
                self.external_reload_banner = false;
                self.prefs.push_recent(path);
                save_prefs(&self.prefs);
                self.refresh_rows();
                self.watcher.watch_parent_of(path);
                self.set_status(format!("Loaded {}", path.display()), false);
            }
            Err(e) => self.set_status(format!("Failed to open {}: {e}", path.display()), true),
        }
    }

    pub(crate) fn load_reference(&mut self, path: &Path) {
        match self.service.open_reference(path) {
            Ok(_) => {
                self.sync_after_service_change();
                self.set_status(format!("Loaded reference {}", path.display()), false);
            }
            Err(e) => self.set_status(format!("Failed to open reference: {e}"), true),
        }
    }

    pub(crate) fn sync_after_service_change(&mut self) {
        self.metadata = self.service.metadata().ok();
        self.tables = self.service.list_tables().unwrap_or_default();
        self.refresh_rows();
    }

    pub(crate) fn refresh_rows(&mut self) {
        if self.service.document().is_none() {
            self.rows.clear();
            self.total_matched = 0;
            return;
        }
        let query = EntryQuery {
            table: self.selected_table.clone(),
            search: self.search_text.clone(),
            use_regex: self.use_regex,
            filter: self.filter_kind,
            offset: 0,
            limit: usize::MAX,
        };
        match self.service.query_entries(&query) {
            Ok(page) => {
                self.total_matched = page.total_matched;
                self.rows = page.entries;
                if let Some((sel_tbl, sel_crc)) = &self.selected_entry {
                    if let Some(row) = self.rows.iter().find(|r| &r.table == sel_tbl && r.crc32 == *sel_crc) {
                        if !self.editor_dirty {
                            self.editor_buffer = row.text.clone();
                        }
                    }
                } else if let Some(first) = self.rows.first() {
                    self.selected_entry = Some((first.table.clone(), first.crc32));
                    self.editor_buffer = first.text.clone();
                    self.editor_dirty = false;
                }
            }
            Err(e) => self.set_status(format!("Query error: {e}"), true),
        }
    }

    pub(crate) fn select_row(&mut self, row: &EntryRowDto) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        self.selected_entry = Some((row.table.clone(), row.crc32));
        self.editor_buffer = row.text.clone();
        self.editor_dirty = false;
    }

    pub(crate) fn commit_editor_buffer(&mut self) {
        let Some((table, crc)) = self.selected_entry.clone() else {
            return;
        };
        match self.service.update_entry(&table, crc, self.editor_buffer.clone()) {
            Ok(_) => {
                self.editor_dirty = false;
                self.sync_after_service_change();
            }
            Err(e) => self.set_status(format!("Update failed: {e}"), true),
        }
    }

    pub(crate) fn commit_and_next(&mut self) {
        self.commit_editor_buffer();
        let Some((cur_tbl, cur_crc)) = &self.selected_entry else {
            return;
        };
        if let Some(idx) = self.rows.iter().position(|r| &r.table == cur_tbl && r.crc32 == *cur_crc) {
            if idx + 1 < self.rows.len() {
                let next = self.rows[idx + 1].clone();
                self.select_row(&next);
            }
        }
    }

    pub(crate) fn move_selection(&mut self, delta: isize) {
        if self.rows.is_empty() {
            return;
        }
        let cur_idx = self
            .selected_entry
            .as_ref()
            .and_then(|(t, c)| self.rows.iter().position(|r| &r.table == t && r.crc32 == *c))
            .unwrap_or(0);
        let next_idx = (cur_idx as isize + delta).clamp(0, self.rows.len() as isize - 1) as usize;
        let target = self.rows[next_idx].clone();
        self.select_row(&target);
    }

    pub(crate) fn save_document(&mut self) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        self.watcher.suppress_next = true;
        match self.service.save_atomic(None, &SaveOptions::default()) {
            Ok(res) => {
                self.sync_after_service_change();
                self.set_status(
                    format!(
                        "Saved {} bytes ({} entries updated){}",
                        res.written_bytes,
                        res.changed_entries,
                        res.backup_path
                            .as_deref()
                            .map(|b| format!(" • Backup: {b}"))
                            .unwrap_or_default()
                    ),
                    false,
                );
            }
            Err(e) => {
                self.watcher.suppress_next = false;
                self.set_status(format!("Save blocked: {e}"), true);
            }
        }
    }

    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::S)) {
            self.save_document_as();
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
            self.save_document();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::O)) {
            self.prompt_open_gxt();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
            self.focus_search_requested = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::H)) {
            self.find_replace_open = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3)) {
            self.jump_next_untranslated();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F4)) {
            self.jump_next_issue();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
            if let Ok(Some((t, c))) = self.service.undo() {
                self.editor_dirty = false;
                self.selected_entry = Some((t, c));
                self.sync_after_service_change();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Y)) {
            if let Ok(Some((t, c))) = self.service.redo() {
                self.editor_dirty = false;
                self.selected_entry = Some((t, c));
                self.sync_after_service_change();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter)) {
            self.commit_and_next();
        }
    }
}
