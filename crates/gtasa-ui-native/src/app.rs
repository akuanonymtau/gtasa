//! Thin `gtasa-editor` application coordinator delegating UI to modular panels.

use crate::ai_worker::AiWorker;
use crate::prefs::{load_prefs, EditorPrefs};
use crate::theme::{apply_theme, configure_fonts, palette};
use crate::ui::ai_batch::BatchScope;
use crate::ui::ai_modal::{render_ai_modal, AiModalTab};
use crate::ui::dialogs::render_dialogs;
use crate::ui::entries_grid::{render_entries_grid, render_status_bar};
use crate::ui::find_replace::{render_find_replace_modal, FindReplaceState};
use crate::ui::inspector::render_inspector_panel;
use crate::ui::menu_bar::render_menu_bar;
use crate::ui::tables_panel::render_tables_panel;
use crate::ui::toolbar::render_top_toolbar;
use crate::ui::translate_to::{render_translate_to_modal, OneClickScope};
use crate::watcher::{FileWatcher, WatchPoll};
use gtasa_service::{
    load_ai_config, AiConfig, EntryFilterKind, EntryRowDto, FileMetadataDto, GtasaService,
    TableSummaryDto, ValidationReportDto,
};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum PendingDirtyAction {
    OpenFile(PathBuf),
    ExitApp,
}

pub struct GtasaEditorApp {
    pub(crate) service: GtasaService,
    pub(crate) prefs: EditorPrefs,
    pub(crate) dark_mode: bool,
    pub(crate) metadata: Option<FileMetadataDto>,
    pub(crate) tables: Vec<TableSummaryDto>,
    pub(crate) table_filter_text: String,

    pub(crate) selected_table: Option<String>,
    pub(crate) search_text: String,
    pub(crate) use_regex: bool,
    pub(crate) filter_kind: EntryFilterKind,
    pub(crate) focus_search_requested: bool,

    pub(crate) rows: Vec<EntryRowDto>,
    pub(crate) total_matched: usize,
    pub(crate) selected_entry: Option<(String, u32)>,
    pub(crate) editor_buffer: String,
    pub(crate) editor_dirty: bool,

    pub(crate) status_message: String,
    pub(crate) status_is_error: bool,
    pub(crate) external_reload_banner: bool,

    pub(crate) ai_config: AiConfig,
    pub(crate) ai_worker: AiWorker,
    pub(crate) ai_modal_open: bool,
    pub(crate) ai_modal_tab: AiModalTab,
    pub(crate) ai_show_api_key: bool,
    pub(crate) ai_model_filter: String,
    pub(crate) ai_batch_scope: BatchScope,
    pub(crate) ai_batch_limit: usize,

    pub(crate) translate_to_open: bool,
    pub(crate) translate_to_search: String,
    pub(crate) translate_to_scope: OneClickScope,

    pub(crate) find_replace_open: bool,
    pub(crate) find_replace: FindReplaceState,
    pub(crate) validate_modal_open: bool,
    pub(crate) last_validation: Option<ValidationReportDto>,
    pub(crate) help_tags_open: bool,
    pub(crate) help_shortcuts_open: bool,
    pub(crate) about_open: bool,
    pub(crate) pending_dirty_action: Option<PendingDirtyAction>,
    pub(crate) allow_close_now: bool,

    pub(crate) watcher: FileWatcher,
}

impl GtasaEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let prefs = load_prefs();
        let dark_mode = prefs.dark_mode;
        configure_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, dark_mode);

        let mut app = Self {
            service: GtasaService::new(),
            prefs,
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
            ai_config: load_ai_config(),
            ai_worker: AiWorker::new(),
            ai_modal_open: false,
            ai_modal_tab: AiModalTab::Settings,
            ai_show_api_key: false,
            ai_model_filter: String::new(),
            ai_batch_scope: BatchScope::UntranslatedInTable,
            ai_batch_limit: 50,
            translate_to_open: false,
            translate_to_search: String::new(),
            translate_to_scope: OneClickScope::default(),
            find_replace_open: false,
            find_replace: FindReplaceState::default(),
            validate_modal_open: false,
            last_validation: None,
            help_tags_open: false,
            help_shortcuts_open: false,
            about_open: false,
            pending_dirty_action: None,
            allow_close_now: false,
            watcher: FileWatcher::new(),
        };

        if let Some(path) = initial_file {
            app.load_gxt(&path);
        }
        app
    }

    pub(crate) fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
    }
}

impl eframe::App for GtasaEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close_now && self.has_unsaved_changes() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_dirty_action = Some(PendingDirtyAction::ExitApp);
        }

        if let WatchPoll::ExternalChange = self.watcher.poll(self.service.file_path()) {
            if self.has_unsaved_changes() {
                self.external_reload_banner = true;
            } else if let Some(path) = self.service.file_path().map(Path::to_path_buf) {
                self.load_gxt(&path);
                self.set_status("External update detected (AI/CLI) — reloaded automatically.", false);
            }
        }

        self.poll_ai_events(ctx);
        self.handle_shortcuts(ctx);

        let pal = palette(self.dark_mode);
        render_menu_bar(self, ctx);
        render_top_toolbar(self, ctx, &pal);
        render_status_bar(self, ctx, &pal);
        render_tables_panel(self, ctx);
        render_inspector_panel(self, ctx, &pal);
        render_entries_grid(self, ctx, &pal);

        render_ai_modal(self, ctx, &pal);
        render_translate_to_modal(self, ctx, &pal);
        render_find_replace_modal(self, ctx, &pal);
        render_dialogs(self, ctx, &pal);
    }
}
