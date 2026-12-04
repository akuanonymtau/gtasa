//! Main 3-panel `gtasa-editor` desktop application built cleanly over `gtasa-service`.

use crate::preview::{build_highlighted_job, render_gtasa_hud_preview};
use crate::theme::{apply_theme, configure_fonts, palette};
use egui::{Color32, FontFamily, FontId, Key, Modifiers, RichText};
use egui_extras::{Column, TableBuilder};
use gtasa_core::{normalize_for_gtasa, LintSeverity};
use gtasa_service::{
    EntryFilterKind, EntryQuery, EntryRowDto, FileMetadataDto, GtasaService, SaveOptions,
    TableSummaryDto,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

const QUICK_TAGS: &[(&str, &str)] = &[
    ("~z~", "Subtitle"),
    ("~n~", "Newline"),
    ("~r~", "Red"),
    ("~g~", "Green"),
    ("~b~", "Blue"),
    ("~y~", "Yellow"),
    ("~w~", "White"),
    ("~h~", "Highlight"),
    ("~1~", "Number"),
];

pub struct GtasaEditorApp {
    service: GtasaService,
    dark_mode: bool,
    metadata: Option<FileMetadataDto>,
    tables: Vec<TableSummaryDto>,
    table_filter_text: String,

    selected_table: Option<String>,
    search_text: String,
    use_regex: bool,
    filter_kind: EntryFilterKind,
    focus_search_requested: bool,

    rows: Vec<EntryRowDto>,
    total_matched: usize,

    selected_entry: Option<(String, u32)>,
    editor_buffer: String,
    editor_dirty: bool,

    status_message: String,
    status_is_error: bool,
    external_reload_banner: bool,

    _watcher: Option<RecommendedWatcher>,
    watch_rx: Option<Receiver<notify::Result<Event>>>,
    suppress_next_watch_reload: bool,
}

impl GtasaEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let dark_mode = true;
        configure_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, dark_mode);

        let mut app = Self {
            service: GtasaService::new(),
            dark_mode,
            metadata: None,
            tables: Vec::new(),
            table_filter_text: String::new(),
            selected_table: Some("MAIN".to_string()),
            search_text: String::new(),
            use_regex: false,
            filter_kind: EntryFilterKind::All,
            focus_search_requested: false,
            rows: Vec::new(),
            total_matched: 0,
            selected_entry: None,
            editor_buffer: String::new(),
            editor_dirty: false,
            status_message: "Open a GTA San Andreas .gxt file to begin.".to_string(),
            status_is_error: false,
            external_reload_banner: false,
            _watcher: None,
            watch_rx: None,
            suppress_next_watch_reload: false,
        };

        if let Some(path) = initial_file {
            app.load_gxt(&path);
        }
        app
    }

    fn load_gxt(&mut self, path: &Path) {
        match self.service.open_file(path) {
            Ok(meta) => {
                self.metadata = Some(meta);
                self.tables = self.service.list_tables().unwrap_or_default();
                if !self
                    .tables
                    .iter()
                    .any(|t| Some(&t.name) == self.selected_table.as_ref())
                {
                    self.selected_table = self.tables.first().map(|t| t.name.clone());
                }
                self.selected_entry = None;
                self.editor_buffer.clear();
                self.editor_dirty = false;
                self.external_reload_banner = false;
                self.refresh_rows();
                self.setup_watcher(path);
                self.set_status(format!("Loaded {}", path.display()), false);
            }
            Err(e) => {
                self.set_status(format!("Failed to open {}: {e}", path.display()), true);
            }
        }
    }

    fn load_reference(&mut self, path: &Path) {
        match self.service.open_reference(path) {
            Ok(meta) => {
                self.metadata = Some(meta);
                self.tables = self.service.list_tables().unwrap_or_default();
                self.refresh_rows();
                self.set_status(format!("Loaded reference {}", path.display()), false);
            }
            Err(e) => {
                self.set_status(format!("Failed to open reference: {e}"), true);
            }
        }
    }

    fn setup_watcher(&mut self, path: &Path) {
        let (tx, rx) = mpsc::channel();
        if let Ok(mut watcher) = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        }) {
            if let Some(parent) = path.parent() {
                if watcher.watch(parent, RecursiveMode::NonRecursive).is_ok() {
                    self._watcher = Some(watcher);
                    self.watch_rx = Some(rx);
                    return;
                }
            }
        }
        self._watcher = None;
        self.watch_rx = None;
    }

    fn poll_file_watcher(&mut self) {
        let Some(rx) = &self.watch_rx else {
            return;
        };
        let Some(current_path) = self.service.file_path().map(Path::to_path_buf) else {
            return;
        };
        let file_name = current_path.file_name().map(|n| n.to_os_string());
        let changes_name = file_name
            .as_ref()
            .map(|n| format!("{}.changes.json", n.to_string_lossy()));

        let mut external_change = false;
        while let Ok(ev_res) = rx.try_recv() {
            if let Ok(ev) = ev_res {
                for p in &ev.paths {
                    let name = p.file_name().map(|n| n.to_os_string());
                    if name == file_name
                        || name
                            .as_ref()
                            .is_some_and(|n| changes_name.as_deref() == Some(&n.to_string_lossy()))
                    {
                        external_change = true;
                    }
                }
            }
        }

        if external_change {
            if self.suppress_next_watch_reload {
                self.suppress_next_watch_reload = false;
                return;
            }
            let has_unsaved = self.metadata.as_ref().is_some_and(|m| m.dirty) || self.editor_dirty;
            if has_unsaved {
                self.external_reload_banner = true;
            } else if let Some(path) = self.service.file_path().map(Path::to_path_buf) {
                self.load_gxt(&path);
                self.set_status(
                    "External update detected (AI/CLI) — reloaded automatically.",
                    false,
                );
            }
        }
    }

    fn refresh_rows(&mut self) {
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
            limit: 20_000,
        };
        match self.service.query_entries(&query) {
            Ok(page) => {
                self.total_matched = page.total_matched;
                self.rows = page.entries;
                if let Some((sel_tbl, sel_crc)) = &self.selected_entry {
                    if let Some(row) = self
                        .rows
                        .iter()
                        .find(|r| &r.table == sel_tbl && r.crc32 == *sel_crc)
                    {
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
            Err(e) => {
                self.set_status(format!("Query error: {e}"), true);
            }
        }
    }

    fn select_row(&mut self, row: &EntryRowDto) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        self.selected_entry = Some((row.table.clone(), row.crc32));
        self.editor_buffer = row.text.clone();
        self.editor_dirty = false;
    }

    fn commit_editor_buffer(&mut self) {
        let Some((table, crc)) = self.selected_entry.clone() else {
            return;
        };
        match self
            .service
            .update_entry(&table, crc, self.editor_buffer.clone())
        {
            Ok(_issues) => {
                self.editor_dirty = false;
                self.metadata = self.service.metadata().ok();
                self.tables = self.service.list_tables().unwrap_or_default();
                self.refresh_rows();
            }
            Err(e) => self.set_status(format!("Update failed: {e}"), true),
        }
    }

    fn commit_and_next(&mut self) {
        self.commit_editor_buffer();
        let Some((cur_tbl, cur_crc)) = &self.selected_entry else {
            return;
        };
        if let Some(idx) = self
            .rows
            .iter()
            .position(|r| &r.table == cur_tbl && r.crc32 == *cur_crc)
        {
            if idx + 1 < self.rows.len() {
                let next = self.rows[idx + 1].clone();
                self.select_row(&next);
            }
        }
    }

    fn move_selection(&mut self, delta: isize) {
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

    fn save_document(&mut self) {
        if self.editor_dirty {
            self.commit_editor_buffer();
        }
        self.suppress_next_watch_reload = true;
        match self.service.save_atomic(None, &SaveOptions::default()) {
            Ok(res) => {
                self.metadata = self.service.metadata().ok();
                self.tables = self.service.list_tables().unwrap_or_default();
                self.refresh_rows();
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
                self.suppress_next_watch_reload = false;
                self.set_status(format!("Save blocked: {e}"), true);
            }
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
            self.save_document();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
            self.focus_search_requested = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
            if let Ok(Some((t, c))) = self.service.undo() {
                self.editor_dirty = false;
                self.selected_entry = Some((t, c));
                self.metadata = self.service.metadata().ok();
                self.tables = self.service.list_tables().unwrap_or_default();
                self.refresh_rows();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Y)) {
            if let Ok(Some((t, c))) = self.service.redo() {
                self.editor_dirty = false;
                self.selected_entry = Some((t, c));
                self.metadata = self.service.metadata().ok();
                self.tables = self.service.list_tables().unwrap_or_default();
                self.refresh_rows();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter)) {
            self.commit_and_next();
        }
    }
}

impl eframe::App for GtasaEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_file_watcher();
        self.handle_shortcuts(ctx);

        let pal = palette(self.dark_mode);

        // Top toolbar
        egui::TopBottomPanel::top("top_toolbar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("gtasa")
                            .font(FontId::new(20.0, FontFamily::Name("display".into())))
                            .color(pal.accent),
                    );
                    ui.separator();

                    if ui.button("Open .gxt").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("GTA SA GXT", &["gxt"])
                            .pick_file()
                        {
                            self.load_gxt(&path);
                        }
                    }

                    if ui.button("Reference .gxt").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("GTA SA GXT", &["gxt"])
                            .pick_file()
                        {
                            self.load_reference(&path);
                        }
                    }

                    if self
                        .metadata
                        .as_ref()
                        .is_some_and(|m| m.reference_path.is_some())
                        && ui.button("Clear Ref").clicked()
                    {
                        self.service.clear_reference();
                        self.metadata = self.service.metadata().ok();
                        self.refresh_rows();
                    }

                    let has_doc = self.metadata.is_some();
                    if ui
                        .add_enabled(has_doc, egui::Button::new("Save (Ctrl+S)"))
                        .clicked()
                    {
                        self.save_document();
                    }

                    let can_undo = self.metadata.as_ref().is_some_and(|m| m.can_undo);
                    let can_redo = self.metadata.as_ref().is_some_and(|m| m.can_redo);
                    if ui.add_enabled(can_undo, egui::Button::new("Undo")).clicked() {
                        let _ = self.service.undo();
                        self.editor_dirty = false;
                        self.metadata = self.service.metadata().ok();
                        self.tables = self.service.list_tables().unwrap_or_default();
                        self.refresh_rows();
                    }
                    if ui.add_enabled(can_redo, egui::Button::new("Redo")).clicked() {
                        let _ = self.service.redo();
                        self.editor_dirty = false;
                        self.metadata = self.service.metadata().ok();
                        self.tables = self.service.list_tables().unwrap_or_default();
                        self.refresh_rows();
                    }

                    ui.separator();
                    ui.label("Search:");
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search_text)
                            .hint_text("Text, key, or 0xCRC32...")
                            .desired_width(190.0),
                    );
                    if self.focus_search_requested {
                        search_resp.request_focus();
                        self.focus_search_requested = false;
                    }
                    if search_resp.changed() {
                        self.refresh_rows();
                    }
                    if ui.checkbox(&mut self.use_regex, "Regex").changed() {
                        self.refresh_rows();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_label = if self.dark_mode { "Light" } else { "Dark" };
                        if ui.button(theme_label).clicked() {
                            self.dark_mode = !self.dark_mode;
                            apply_theme(ctx, self.dark_mode);
                        }
                    });
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Filter:").small().weak());
                    let ai_cnt = self
                        .metadata
                        .as_ref()
                        .map(|m| m.ai_pending_count)
                        .unwrap_or(0);
                    let filters = [
                        (EntryFilterKind::All, "All".to_string()),
                        (EntryFilterKind::Modified, "Modified".to_string()),
                        (EntryFilterKind::ErrorsOnly, "Lint Issues".to_string()),
                        (EntryFilterKind::Untranslated, "Untranslated".to_string()),
                        (
                            EntryFilterKind::AiPending,
                            if ai_cnt > 0 {
                                format!("AI Review ({ai_cnt})")
                            } else {
                                "AI Review".to_string()
                            },
                        ),
                    ];
                    for (kind, label) in filters {
                        let selected = self.filter_kind == kind;
                        if ui.selectable_label(selected, label).clicked() {
                            self.filter_kind = kind;
                            self.refresh_rows();
                        }
                    }

                    if ai_cnt > 0 {
                        ui.separator();
                        if ui.button("Accept All AI Changes").clicked() {
                            self.service.accept_all_ai_changes();
                            self.metadata = self.service.metadata().ok();
                            self.tables = self.service.list_tables().unwrap_or_default();
                            self.refresh_rows();
                        }
                    }
                });

                if self.external_reload_banner {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("External file update detected on disk (AI/CLI).")
                                .color(pal.warn)
                                .strong(),
                        );
                        if ui.button("Reload from Disk").clicked() {
                            if let Some(p) = self.service.file_path().map(Path::to_path_buf) {
                                self.load_gxt(&p);
                            }
                        }
                        if ui.button("Dismiss").clicked() {
                            self.external_reload_banner = false;
                        }
                    });
                }
            });

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let msg_color = if self.status_is_error {
                        pal.err
                    } else {
                        pal.muted
                    };
                    ui.label(RichText::new(&self.status_message).small().color(msg_color));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(meta) = &self.metadata {
                            ui.label(
                                RichText::new(format!(
                                    "Entries: {}  |  Modified: {}  |  Errors: {}  |  Warnings: {}  |  AI: {}",
                                    meta.total_entries,
                                    meta.modified_count,
                                    meta.error_count,
                                    meta.warning_count,
                                    meta.ai_pending_count
                                ))
                                .small()
                                .color(pal.muted),
                            );
                        }
                    });
                });
            });

        // Left panel: Table navigator
        egui::SidePanel::left("tables_panel")
            .resizable(true)
            .default_width(205.0)
            .min_width(165.0)
            .max_width(300.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("TABLES ({})", self.tables.len()))
                            .small()
                            .strong(),
                    );
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.table_filter_text)
                        .hint_text("Filter tables...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let all_selected = self.selected_table.is_none();
                    if ui.selectable_label(all_selected, "All Tables").clicked() {
                        self.selected_table = None;
                        self.refresh_rows();
                    }
                    ui.separator();

                    let needle = self.table_filter_text.trim().to_ascii_lowercase();
                    let mut clicked_table: Option<String> = None;
                    for t in &self.tables {
                        if !needle.is_empty() && !t.name.to_ascii_lowercase().contains(&needle) {
                            continue;
                        }
                        let selected = self.selected_table.as_deref() == Some(t.name.as_str());
                        let mut label = format!("{} ({})", t.name, t.entry_count);
                        if t.error_count > 0 {
                            label.push_str(" !");
                        } else if t.ai_pending_count > 0 {
                            label.push_str(" *AI");
                        } else if t.modified_count > 0 {
                            label.push_str(" •");
                        }
                        if ui.selectable_label(selected, label).clicked() {
                            clicked_table = Some(t.name.clone());
                        }
                    }
                    if let Some(tbl) = clicked_table {
                        self.selected_table = Some(tbl);
                        self.refresh_rows();
                    }
                });
            });

        // Right panel: Inspector, Tag Palette, & Live GTA SA HUD Preview
        egui::SidePanel::right("inspector_panel")
            .resizable(true)
            .default_width(370.0)
            .min_width(300.0)
            .max_width(520.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(4.0);
                    let selected_row = self.selected_entry.as_ref().and_then(|(t, c)| {
                        self.rows
                            .iter()
                            .find(|r| &r.table == t && r.crc32 == *c)
                            .cloned()
                    });

                    let Some(row) = selected_row else {
                        ui.label(
                            RichText::new("Select an entry from the grid to edit and preview.")
                                .weak(),
                        );
                        return;
                    };

                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}  •  {}", row.table, row.crc32_hex)).strong());
                        if let Some(k) = &row.key {
                            ui.label(
                                RichText::new(k)
                                    .monospace()
                                    .color(pal.accent),
                            );
                        }
                    });

                    if row.ai_pending {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("AI Pending Review").small().color(pal.ai).strong());
                            if ui.small_button("Accept").clicked() {
                                self.service.accept_ai_change(&row.table, row.crc32);
                                self.metadata = self.service.metadata().ok();
                                self.tables = self.service.list_tables().unwrap_or_default();
                                self.refresh_rows();
                            }
                            if ui.small_button("Revert").clicked() {
                                let _ = self.service.revert_entry(&row.table, row.crc32);
                                self.editor_dirty = false;
                                self.metadata = self.service.metadata().ok();
                                self.tables = self.service.list_tables().unwrap_or_default();
                                self.refresh_rows();
                            }
                        });
                    }

                    ui.separator();

                    if let Some(ref_text) = &row.reference_text {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Reference").small().strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Copy to Editor").clicked() {
                                    self.editor_buffer = ref_text.clone();
                                    self.editor_dirty = true;
                                }
                            });
                        });
                        let mut ro = ref_text.clone();
                        ui.add(
                            egui::TextEdit::multiline(&mut ro)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .interactive(true),
                        );
                        ui.add_space(4.0);
                    }

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Subtitle / Text Editor").small().strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Normalize Punctuation").clicked() {
                                self.editor_buffer = normalize_for_gtasa(&self.editor_buffer);
                                self.editor_dirty = true;
                            }
                        });
                    });

                    let edit_resp = ui.add(
                        egui::TextEdit::multiline(&mut self.editor_buffer)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                    if edit_resp.changed() {
                        self.editor_dirty = true;
                    }

                    // Tag quick-insert chips
                    ui.horizontal_wrapped(|ui| {
                        for &(tag, desc) in QUICK_TAGS {
                            if ui
                                .small_button(tag)
                                .on_hover_text(format!("Append {tag} ({desc})"))
                                .clicked()
                            {
                                self.editor_buffer.push_str(tag);
                                self.editor_dirty = true;
                            }
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button("Apply & Next (Ctrl+Enter)")
                            .clicked()
                        {
                            self.commit_and_next();
                        }
                        if ui.button("Apply").clicked() {
                            self.commit_editor_buffer();
                        }
                        if row.modified && ui.button("Revert Row").clicked() {
                            let _ = self.service.revert_entry(&row.table, row.crc32);
                            self.editor_dirty = false;
                            self.metadata = self.service.metadata().ok();
                            self.tables = self.service.list_tables().unwrap_or_default();
                            self.refresh_rows();
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(RichText::new("Tag Syntax View").small().weak());
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let job = build_highlighted_job(&self.editor_buffer, self.dark_mode);
                        ui.label(job);
                    });

                    ui.add_space(6.0);
                    let live_issues = gtasa_core::lint_entry(
                        &self.editor_buffer,
                        row.reference_text.as_deref(),
                    );
                    if live_issues.is_empty() {
                        ui.label(
                            RichText::new("Lint: OK (GTA SA tags & 8-bit charset valid)")
                                .small()
                                .color(pal.ok),
                        );
                    } else {
                        for issue in &live_issues {
                            let c = match issue.severity {
                                LintSeverity::Error => pal.err,
                                LintSeverity::Warning => pal.warn,
                            };
                            ui.label(RichText::new(format!("• {}", issue.message)).small().color(c));
                        }
                    }

                    ui.add_space(8.0);
                    render_gtasa_hud_preview(ui, &self.editor_buffer);
                });
            });

        // Center panel: Virtualized entry grid
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.metadata.is_none() {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(
                            RichText::new("GTA San Andreas Subtitle Editor")
                                .font(FontId::new(30.0, FontFamily::Name("display".into()))),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Click 'Open .gxt' above to load american.gxt or another GXT v4 file.")
                                .weak(),
                        );
                    });
                });
                return;
            }

            if ui.input(|i| i.key_pressed(Key::ArrowDown)) && !ctx.wants_keyboard_input() {
                self.move_selection(1);
            } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) && !ctx.wants_keyboard_input() {
                self.move_selection(-1);
            }

            ui.horizontal(|ui| {
                let tbl_label = self.selected_table.as_deref().unwrap_or("All Tables");
                ui.label(
                    RichText::new(format!("{tbl_label} — {} matched", self.total_matched))
                        .small()
                        .strong(),
                );
            });
            ui.add_space(4.0);

            let has_ref = self
                .metadata
                .as_ref()
                .is_some_and(|m| m.reference_path.is_some());
            let mut clicked_row: Option<EntryRowDto> = None;
            let selected_key = self.selected_entry.clone();

            let mut table = TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(28.0)) // Status
                .column(Column::initial(118.0).at_least(90.0)); // Key / CRC32

            if has_ref {
                table = table.column(Column::initial(220.0).at_least(120.0));
            } else {
                table = table.column(Column::initial(78.0).at_least(65.0)); // Table name
            }
            table = table.column(Column::remainder().at_least(180.0)); // Text

            table
                .header(24.0, |mut header| {
                    header.col(|ui| {
                        ui.label(RichText::new("St").small().strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Key / CRC32").small().strong());
                    });
                    header.col(|ui| {
                        let title = if has_ref { "Reference" } else { "Table" };
                        ui.label(RichText::new(title).small().strong());
                    });
                    header.col(|ui| {
                        ui.label(RichText::new("Text").small().strong());
                    });
                })
                .body(|body| {
                    body.rows(24.0, self.rows.len(), |mut row_ui| {
                        let idx = row_ui.index();
                        let row = &self.rows[idx];
                        let is_selected = selected_key.as_ref()
                            == Some(&(row.table.clone(), row.crc32));

                        row_ui.set_selected(is_selected);

                        row_ui.col(|ui| {
                            let (glyph, color) = if row
                                .issues
                                .iter()
                                .any(|i| i.severity == LintSeverity::Error)
                            {
                                ("!", pal.err)
                            } else if !row.issues.is_empty() {
                                ("▲", pal.warn)
                            } else if row.ai_pending {
                                ("AI", pal.ai)
                            } else if row.modified {
                                ("●", pal.modified)
                            } else {
                                ("•", Color32::from_rgb(90, 98, 112))
                            };
                            ui.label(RichText::new(glyph).small().color(color).strong());
                        });

                        row_ui.col(|ui| {
                            let key_label = row
                                .key
                                .as_deref()
                                .unwrap_or(row.crc32_hex.as_str());
                            let resp = ui.add(
                                egui::Label::new(RichText::new(key_label).monospace().small())
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            );
                            if resp.clicked() {
                                clicked_row = Some(row.clone());
                            }
                        });

                        row_ui.col(|ui| {
                            let col_text = if has_ref {
                                row.reference_text.as_deref().unwrap_or("")
                            } else {
                                row.table.as_str()
                            };
                            let resp = ui.add(
                                egui::Label::new(RichText::new(col_text).small().weak())
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            );
                            if resp.clicked() {
                                clicked_row = Some(row.clone());
                            }
                        });

                        row_ui.col(|ui| {
                            let resp = ui.add(
                                egui::Label::new(RichText::new(&row.text).small())
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            );
                            if resp.clicked() {
                                clicked_row = Some(row.clone());
                            }
                        });
                    });
                });

            if let Some(r) = clicked_row {
                self.select_row(&r);
            }
        });
    }
}
