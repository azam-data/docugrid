//! What an agent may do with each command.
//!
//! [`policy`] matches every request DocuGrid knows, with no catch-all, so a
//! new command doesn't build until someone decides what agents may do
//! with it.

use docugrid_core::ipc::Request;

/// What a command does, as far as an agent is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Looks only; changes nothing. Not logged.
    Read,
    /// Opens a file the agent names (`"file"`) and only reads it. Not
    /// logged.
    OpenToRead,
    /// Changes the open document in memory. Logged.
    Change,
    /// Opens a file the agent names (`"file"`) and brings it into the
    /// document, or opens it as the document. Logged.
    Open,
    /// Writes the document (`.dgd`); needs an `--edit` folder. Logged.
    Save,
    /// Writes a PDF or Word file; needs an `--export` folder. Logged.
    Export,
    /// Never for agents, with the reason.
    PeopleOnly(&'static str),
}

impl Policy {
    /// A word for listings.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::OpenToRead => "open_to_read",
            Self::Change => "change",
            Self::Open => "open",
            Self::Save => "save",
            Self::Export => "export",
            Self::PeopleOnly(_) => "people_only",
        }
    }

    /// Whether running it is written to the file's agent log.
    #[must_use]
    pub fn logged(self) -> bool {
        !matches!(self, Self::Read | Self::OpenToRead)
    }

    /// Whether it can say what it would do without doing it (rule 6): all
    /// but those that only look.
    #[must_use]
    pub fn takes_dry_run(self) -> bool {
        self.logged() && !matches!(self, Self::PeopleOnly(_))
    }

    /// Whether it may name a `"file"`.
    #[must_use]
    pub fn takes_file(self) -> bool {
        matches!(
            self,
            Self::OpenToRead | Self::Open | Self::Save | Self::Export
        )
    }
}

/// Why agents don't see the recent list: it names files outside the
/// folders they were given.
const RECENT: &str =
    "the list of recent reports is for people; agents open files with open_document";

/// Why agents don't ask what is at a cell: they name a figure, not a place.
const AT_A_CELL: &str = "it says what a click on a cell of a pivot table is at; agents name the \
     figure to pivot_rows";

/// Why agents don't search a text they send: they have it themselves.
const EDITORS: &str = "it searches the text in the app's SQL Editor and Steps Editor; agents have \
     the text they write themselves";

/// Why agents don't empty the SQL history: people go back to what they ran.
const SQL_HISTORY: &str = "only a person can clear the SQL history";

/// Why agents have nothing to do with recovery copies: they are of reports
/// that people had open.
const RECOVERY: &str = "recovery copies are for people working in DocuGrid; agents save with save";

/// Why agents don't see the kept reviews: they are of PDFs outside the
/// folders they were given, with people's signatures.
const REVIEWS: &str = "the sign-back reviews kept on this PC are for people; agents open the PDF \
     with signback_open_pdf and see what is in the studio with signback_state";

/// Why agents leave the version history alone: it is what people go back to
/// when a change, an agent's too, was wrong.
const VERSIONS: &str = "the versions kept in a report are for people working in DocuGrid";

/// Why agents don't print: paper goes to a person's printer from their
/// dialog.
const PRINT: &str = "printing is for people at the Windows app; agents can export a PDF";

/// Why agents don't see the writing settings: they are one person's, for
/// all their reports.
const WRITING: &str = "the writing settings and the user's own dictionary are for people";

/// Commands renamed since they were released (rule 7), as (old name, new
/// name). The old name keeps working: its variant in `Request` has
/// `#[serde(alias = "old name")]`, and `tests/steady.rs` checks both.
pub const RENAMED: &[(&str, &str)] = &[];

/// The command's name and what agents may do with it.
#[must_use]
// `{ .. }` on every arm, unit variants too, so a variant that gains fields
// keeps compiling and stays listed here.
#[allow(clippy::unneeded_struct_pattern)]
pub fn policy(request: &Request) -> (&'static str, Policy) {
    match request {
        Request::AppInfo { .. } => ("app_info", Policy::Read),
        Request::State { .. } => ("state", Policy::Read),
        Request::Outline { .. } => ("outline", Policy::Read),
        Request::Document { .. } => ("document", Policy::Read),
        Request::NewDocument { .. } => ("new_document", Policy::Change),
        Request::Documents { .. } => ("documents", Policy::Read),
        Request::SwitchDocument { .. } => ("switch_document", Policy::Change),
        Request::AddDocument { .. } => ("add_document", Policy::Change),
        Request::DuplicateDocument { .. } => ("duplicate_document", Policy::Change),
        Request::RenameDocument { .. } => ("rename_document", Policy::Change),
        Request::MoveDocument { .. } => ("move_document", Policy::Change),
        Request::DeleteDocument { .. } => ("delete_document", Policy::Change),
        Request::AddGroup { .. } => ("add_group", Policy::Change),
        Request::RenameGroup { .. } => ("rename_group", Policy::Change),
        Request::MoveGroup { .. } => ("move_group", Policy::Change),
        Request::DeleteGroup { .. } => ("delete_group", Policy::Change),
        Request::RestoreDeleted { .. } => ("restore_deleted", Policy::Change),
        Request::SetDocumentSetting { .. } => ("set_document_setting", Policy::Change),
        Request::OpenDocument { .. } => ("open_document", Policy::Open),
        Request::RecentFiles { .. } => ("recent_files", Policy::PeopleOnly(RECENT)),
        Request::OpenRecent { .. } => ("open_recent", Policy::PeopleOnly(RECENT)),
        Request::ForgetRecent { .. } => ("forget_recent", Policy::PeopleOnly(RECENT)),
        Request::KeepSafe { .. } => ("keep_safe", Policy::PeopleOnly(RECOVERY)),
        Request::RecoveryCopies { .. } => ("recovery_copies", Policy::PeopleOnly(RECOVERY)),
        Request::Recover { .. } => ("recover", Policy::PeopleOnly(RECOVERY)),
        Request::DropRecovery { .. } => ("drop_recovery", Policy::PeopleOnly(RECOVERY)),
        Request::Versions { .. } => ("versions", Policy::PeopleOnly(VERSIONS)),
        Request::KeepVersion { .. } => ("keep_version", Policy::PeopleOnly(VERSIONS)),
        Request::RestoreVersion { .. } => ("restore_version", Policy::PeopleOnly(VERSIONS)),
        Request::DropVersions { .. } => ("drop_versions", Policy::PeopleOnly(VERSIONS)),
        Request::CompareVersions { .. } => ("compare_versions", Policy::PeopleOnly(VERSIONS)),
        Request::Templates { .. } => ("templates", Policy::Read),
        Request::TemplatePreview { .. } => ("template_preview", Policy::Read),
        Request::TemplateOpen { .. } => ("template_open", Policy::OpenToRead),
        Request::TemplateCreate { .. } => ("template_create", Policy::Change),
        Request::KeepSampleFigures { .. } => ("keep_sample_figures", Policy::Change),
        Request::Unlock { .. } => (
            "unlock",
            Policy::PeopleOnly("passphrases and keyfiles are for people"),
        ),
        Request::CancelUnlock { .. } => ("cancel_unlock", Policy::Read),
        Request::Save { .. } => ("save", Policy::Save),
        Request::SaveAs { .. } => ("save_as", Policy::Save),
        Request::Edit { .. } => ("edit", Policy::Change),
        Request::AddText { .. } => ("add_text", Policy::Change),
        Request::Paste { .. } => ("paste", Policy::Change),
        Request::Insert { .. } => ("insert", Policy::Change),
        Request::SetTextKind { .. } => ("set_text_kind", Policy::Change),
        Request::FormatText { .. } => ("format_text", Policy::Change),
        Request::FormatParagraphs { .. } => ("format_paragraphs", Policy::Change),
        Request::FormatList { .. } => ("format_list", Policy::Change),
        Request::MoveListItem { .. } => ("move_list_item", Policy::Change),
        Request::SealStep { .. } => ("seal_step", Policy::Read),
        Request::Comments => ("comments", Policy::Read),
        Request::SavedTexts { .. } => ("saved_texts", Policy::Read),
        Request::Citations { .. } => ("citations", Policy::Read),
        Request::IndexTerms { .. } => ("index_terms", Policy::Read),
        Request::InsertSavedText { .. } => ("insert_saved_text", Policy::Change),
        Request::Frames => ("frames", Policy::Read),
        Request::AddFreeLayout { .. } => ("add_free_layout", Policy::Change),
        Request::AddFrame { .. } => ("add_frame", Policy::Change),
        Request::ChangeFrame { .. } => ("change_frame", Policy::Change),
        Request::LinkFrames { .. } => ("link_frames", Policy::Change),
        Request::DeleteFrame { .. } => ("delete_frame", Policy::Change),
        Request::DeleteFramePage { .. } => ("delete_frame_page", Policy::Change),
        Request::SetFigure { .. } => ("set_figure", Policy::Change),
        Request::AddSidebar { .. } => ("add_sidebar", Policy::Change),
        Request::SetSidebar { .. } => ("set_sidebar", Policy::Change),
        Request::Changes => ("changes", Policy::Read),
        Request::SettleChanges { .. } => ("settle_changes", Policy::Change),
        Request::Find { .. } => ("find", Policy::Read),
        Request::FindInText { .. } => ("find_in_text", Policy::PeopleOnly(EDITORS)),
        Request::Replace { .. } => ("replace", Policy::Change),
        Request::CountWords { .. } => ("count_words", Policy::Read),
        Request::Proofread { .. } => ("proofread", Policy::Read),
        Request::SpellingSuggestions { .. } => ("spelling_suggestions", Policy::Read),
        Request::LearnWord { .. } => ("learn_word", Policy::PeopleOnly(WRITING)),
        Request::IgnoreGrammar { .. } => ("ignore_grammar", Policy::PeopleOnly(WRITING)),
        Request::WritingSettings { .. } => ("writing_settings", Policy::PeopleOnly(WRITING)),
        Request::SetWritingSettings { .. } => ("set_writing_settings", Policy::PeopleOnly(WRITING)),
        Request::Undo { .. } => ("undo", Policy::Change),
        Request::Redo { .. } => ("redo", Policy::Change),
        Request::Preview { .. } => ("preview", Policy::Read),
        Request::PageMap { .. } => ("page_map", Policy::Read),
        Request::LiveLayout { .. } => ("live_layout", Policy::Read),
        Request::LiveRecheck { .. } => ("live_recheck", Policy::Read),
        Request::LiveSvgs { .. } => ("live_svgs", Policy::Read),
        Request::LiveCaret { .. } => ("live_caret", Policy::Read),
        Request::LiveSelect { .. } => ("live_select", Policy::Read),
        Request::LiveMove { .. } => ("live_move", Policy::Read),
        Request::LiveText { .. } => ("live_text", Policy::Read),
        Request::LiveFigures { .. } => ("live_figures", Policy::Read),
        Request::LiveBlocks { .. } => ("live_blocks", Policy::Read),
        Request::LiveMarks { .. } => ("live_marks", Policy::Read),
        Request::LiveHidden { .. } => ("live_hidden", Policy::Read),
        Request::LiveChanges { .. } => ("live_changes", Policy::Read),
        Request::LiveProof { .. } => ("live_proof", Policy::Read),
        Request::LiveEditPlace { .. } => ("live_edit_place", Policy::Read),
        Request::LivePlace { .. } => ("live_place", Policy::Read),
        Request::LiveCell { .. } => ("live_cell", Policy::Read),
        Request::LiveEnd { .. } => ("live_end", Policy::Read),
        Request::ExportPdf { .. } => ("export_pdf", Policy::Export),
        Request::ExportDocx { .. } => ("export_docx", Policy::Export),
        Request::MailMergeTable { .. } => ("mail_merge_table", Policy::Read),
        Request::Print { .. } => ("print", Policy::PeopleOnly(PRINT)),
        Request::SignbackOpenPdf { .. } => ("signback_open_pdf", Policy::Open),
        Request::SignbackReviews { .. } => ("signback_reviews", Policy::PeopleOnly(REVIEWS)),
        Request::SignbackOpenReview { .. } => ("signback_open_review", Policy::PeopleOnly(REVIEWS)),
        Request::SignbackDropReview { .. } => ("signback_drop_review", Policy::PeopleOnly(REVIEWS)),
        Request::SignbackState { .. } => ("signback_state", Policy::Read),
        Request::SignbackShowScan { .. } => ("signback_show_scan", Policy::Read),
        Request::SignbackAddScan { .. } => ("signback_add_scan", Policy::Open),
        Request::SignbackRefusedScan { .. } => ("signback_refused_scan", Policy::Read),
        Request::SignbackErase { .. } => ("signback_erase", Policy::Change),
        Request::SignbackUndoErase { .. } => ("signback_undo_erase", Policy::Change),
        Request::SignbackRemoveScan { .. } => ("signback_remove_scan", Policy::Change),
        Request::SignbackSave { .. } => ("signback_save", Policy::Export),
        Request::SignbackNextRound { .. } => ("signback_next_round", Policy::Change),
        Request::SignbackVerify { .. } => ("signback_verify", Policy::OpenToRead),
        Request::ResolvePills { .. } => ("resolve_pills", Policy::Read),
        Request::DrawSparklines { .. } => ("draw_sparklines", Policy::Read),
        Request::CheckEquation { .. } => ("check_equation", Policy::Read),
        Request::Fonts { .. } => ("fonts", Policy::Read),
        Request::SetDocumentFont { .. } => ("set_document_font", Policy::Change),
        Request::SetWholeFonts { .. } => ("set_whole_fonts", Policy::Change),
        Request::SetFullPictures { .. } => ("set_full_pictures", Policy::Change),
        Request::SetHyphenation { .. } => ("set_hyphenation", Policy::Change),
        Request::SetReportLook { .. } => ("set_report_look", Policy::Change),
        Request::SaveStyle { .. } => ("save_style", Policy::Change),
        Request::RemoveStyle { .. } => ("remove_style", Policy::Change),
        Request::FollowFileLook { .. } => ("follow_file_look", Policy::Change),
        Request::SetRunning { .. } => ("set_running", Policy::Change),
        Request::SetPageSetup { .. } => ("set_page_setup", Policy::Change),
        Request::InsertImage { .. } => ("insert_image", Policy::Open),
        Request::AddImage { .. } => ("add_image", Policy::Change),
        Request::Asset { .. } => ("asset", Policy::Read),
        Request::OpenLink { .. } => (
            "open_link",
            Policy::PeopleOnly("agents can't open links outside DocuGrid"),
        ),
        Request::CalcOverview { .. } => ("calc_overview", Policy::Read),
        Request::CalcCells { .. } => ("calc_cells", Policy::Read),
        Request::CalcSetCell { .. } => ("calc_set_cell", Policy::Change),
        Request::CalcAddSheet { .. } => ("calc_add_sheet", Policy::Change),
        Request::CalcSetSheetHidden { .. } => ("calc_set_sheet_hidden", Policy::Change),
        Request::CalcReferencedBy { .. } => ("calc_referenced_by", Policy::Read),
        Request::CalcSetCells { .. } => ("calc_set_cells", Policy::Change),
        Request::CalcClear { .. } => ("calc_clear", Policy::Change),
        Request::CalcCopy { .. } => ("calc_copy", Policy::Read),
        Request::CalcPaste { .. } => ("calc_paste", Policy::Change),
        Request::CalcUndo { .. } => ("calc_undo", Policy::Change),
        Request::CalcRedo { .. } => ("calc_redo", Policy::Change),
        Request::CalcCreateTable { .. } => ("calc_create_table", Policy::Change),
        Request::CalcImpact { .. } => ("calc_impact", Policy::Read),
        Request::CalcRenameSheet { .. } => ("calc_rename_sheet", Policy::Change),
        Request::CalcDeleteSheet { .. } => ("calc_delete_sheet", Policy::Change),
        Request::CalcDuplicateSheet { .. } => ("calc_duplicate_sheet", Policy::Change),
        Request::CalcMoveSheet { .. } => ("calc_move_sheet", Policy::Change),
        Request::CalcSetSheetColor { .. } => ("calc_set_sheet_color", Policy::Change),
        Request::CalcRenameTable { .. } => ("calc_rename_table", Policy::Change),
        Request::CalcDeleteTable { .. } => ("calc_delete_table", Policy::Change),
        Request::CalcConvertTable { .. } => ("calc_convert_table", Policy::Change),
        Request::CalcResizeTable { .. } => ("calc_resize_table", Policy::Change),
        Request::CalcTableEdit { .. } => ("calc_table_edit", Policy::Change),
        Request::CalcDefineName { .. } => ("calc_define_name", Policy::Change),
        Request::CalcUpdateName { .. } => ("calc_update_name", Policy::Change),
        Request::CalcDeleteName { .. } => ("calc_delete_name", Policy::Change),
        Request::CalcLocate { .. } => ("calc_locate", Policy::Read),
        Request::CalcInsertRows { .. } => ("calc_insert_rows", Policy::Change),
        Request::CalcDeleteRows { .. } => ("calc_delete_rows", Policy::Change),
        Request::CalcInsertColumns { .. } => ("calc_insert_columns", Policy::Change),
        Request::CalcDeleteColumns { .. } => ("calc_delete_columns", Policy::Change),
        Request::CalcSetSize { .. } => ("calc_set_size", Policy::Change),
        Request::CalcSetHidden { .. } => ("calc_set_hidden", Policy::Change),
        Request::CalcFreeze { .. } => ("calc_freeze", Policy::Change),
        Request::CalcFormat { .. } => ("calc_format", Policy::Change),
        Request::CalcMerge { .. } => ("calc_merge", Policy::Change),
        Request::CalcUnsupported { .. } => ("calc_unsupported", Policy::Read),
        Request::ChartRender { .. } => ("chart_render", Policy::Read),
        Request::ChartSvg { .. } => ("chart_svg", Policy::Read),
        Request::ChartFromTable { .. } => ("chart_from_table", Policy::Change),
        Request::ChartGet { .. } => ("chart_get", Policy::Read),
        Request::ChartFromView { .. } => ("chart_from_view", Policy::Change),
        Request::ChartSave { .. } => ("chart_save", Policy::Change),
        Request::ChartList { .. } => ("chart_list", Policy::Read),
        Request::ChartRename { .. } => ("chart_rename", Policy::Change),
        Request::ChartDuplicate { .. } => ("chart_duplicate", Policy::Change),
        Request::ChartDelete { .. } => ("chart_delete", Policy::Change),
        Request::DocNewTable { .. } => ("doc_new_table", Policy::Change),
        Request::DataState { .. } => ("data_state", Policy::Read),
        Request::DataAddFile { .. } => ("data_add_file", Policy::Open),
        Request::DataPaste { .. } => ("data_paste", Policy::Change),
        Request::DataRemoveSource { .. } => ("data_remove_source", Policy::Change),
        Request::DataAddView { .. } => ("data_add_view", Policy::Change),
        Request::PivotFields { .. } => ("pivot_fields", Policy::Read),
        Request::PivotRows { .. } => ("pivot_rows", Policy::Read),
        Request::PivotFigure { .. } => ("pivot_figure", Policy::PeopleOnly(AT_A_CELL)),
        Request::AddPivot { .. } => ("add_pivot", Policy::Change),
        Request::ChangePivot { .. } => ("change_pivot", Policy::Change),
        Request::DataUpdateView { .. } => ("data_update_view", Policy::Change),
        Request::DataSetSteps { .. } => ("data_set_steps", Policy::Change),
        Request::DataStepsText { .. } => ("data_steps_text", Policy::Read),
        Request::DataSetStepsText { .. } => ("data_set_steps_text", Policy::Change),
        Request::CloseWindow => ("close_window", Policy::PeopleOnly("agents have no windows")),
        Request::OpenEditorWindow { .. } => (
            "open_editor_window",
            Policy::PeopleOnly("agents have no windows"),
        ),
        Request::DataTidyStepsText { .. } => ("data_tidy_steps_text", Policy::Read),
        Request::DataPreview { .. } => ("data_preview", Policy::Read),
        Request::DataAddCalcSource { .. } => ("data_add_calc_source", Policy::Change),
        Request::DataDistinct { .. } => ("data_distinct", Policy::Read),
        Request::DataAddRelationship { .. } => ("data_add_relationship", Policy::Change),
        Request::DataRemoveRelationship { .. } => ("data_remove_relationship", Policy::Change),
        Request::DataCheckRelationship { .. } => ("data_check_relationship", Policy::Read),
        Request::DataJoinSummary { .. } => ("data_join_summary", Policy::Read),
        Request::DataSqlTables { .. } => ("data_sql_tables", Policy::Read),
        Request::DataSqlFunctions { .. } => ("data_sql_functions", Policy::Read),
        Request::DataSqlUndo { .. } => ("data_sql_undo", Policy::Change),
        Request::DataSqlLog { .. } => ("data_sql_log", Policy::Read),
        Request::DataSqlClearLog { .. } => (
            "data_sql_clear_log",
            Policy::PeopleOnly("only a person can clear the SQL change log"),
        ),
        Request::DataSqlHistory { .. } => ("data_sql_history", Policy::Read),
        Request::DataSqlClearHistory { .. } => {
            ("data_sql_clear_history", Policy::PeopleOnly(SQL_HISTORY))
        }
        Request::DataSqlRun { .. } => ("data_sql_run", Policy::Change),
        Request::DataSummary { .. } => ("data_summary", Policy::Read),
        Request::DataRenameSource { .. } => ("data_rename_source", Policy::Change),
        Request::DataSendToCalc { .. } => ("data_send_to_calc", Policy::Change),
        Request::TrustApprove { .. } => (
            "trust_approve",
            Policy::PeopleOnly("only a person can trust linked files and saved SQL views"),
        ),
        Request::TrustApproveAll { .. } => (
            "trust_approve_all",
            Policy::PeopleOnly("only a person can trust linked files and saved SQL views"),
        ),
        Request::RefreshAll { .. } => ("refresh_all", Policy::Change),
        Request::PassphraseStrength { .. } => (
            "passphrase_strength",
            Policy::PeopleOnly("passphrases and keyfiles are for people"),
        ),
        Request::GeneratePassphrase { .. } => (
            "generate_passphrase",
            Policy::PeopleOnly("passphrases and keyfiles are for people"),
        ),
        Request::Protect { .. } => (
            "protect",
            Policy::PeopleOnly("passphrases and keyfiles are for people"),
        ),
        Request::Unprotect { .. } => (
            "unprotect",
            Policy::PeopleOnly("passphrases and keyfiles are for people"),
        ),
        Request::Security { .. } => ("security", Policy::Read),
        Request::AgentLog { .. } => ("agent_log", Policy::Read),
    }
}

/// Every command, by name, with its policy (for `dgd commands`). Kept in
/// step with [`policy`] by a test.
pub const COMMANDS: &[(&str, Policy)] = &[
    ("app_info", Policy::Read),
    ("state", Policy::Read),
    ("outline", Policy::Read),
    ("document", Policy::Read),
    ("new_document", Policy::Change),
    ("documents", Policy::Read),
    ("switch_document", Policy::Change),
    ("add_document", Policy::Change),
    ("duplicate_document", Policy::Change),
    ("rename_document", Policy::Change),
    ("move_document", Policy::Change),
    ("delete_document", Policy::Change),
    ("add_group", Policy::Change),
    ("rename_group", Policy::Change),
    ("move_group", Policy::Change),
    ("delete_group", Policy::Change),
    ("restore_deleted", Policy::Change),
    ("set_document_setting", Policy::Change),
    ("open_document", Policy::Open),
    ("recent_files", Policy::PeopleOnly(RECENT)),
    ("open_recent", Policy::PeopleOnly(RECENT)),
    ("forget_recent", Policy::PeopleOnly(RECENT)),
    ("keep_safe", Policy::PeopleOnly(RECOVERY)),
    ("recovery_copies", Policy::PeopleOnly(RECOVERY)),
    ("recover", Policy::PeopleOnly(RECOVERY)),
    ("drop_recovery", Policy::PeopleOnly(RECOVERY)),
    ("versions", Policy::PeopleOnly(VERSIONS)),
    ("keep_version", Policy::PeopleOnly(VERSIONS)),
    ("restore_version", Policy::PeopleOnly(VERSIONS)),
    ("drop_versions", Policy::PeopleOnly(VERSIONS)),
    ("compare_versions", Policy::PeopleOnly(VERSIONS)),
    ("templates", Policy::Read),
    ("template_preview", Policy::Read),
    ("template_open", Policy::OpenToRead),
    ("template_create", Policy::Change),
    ("keep_sample_figures", Policy::Change),
    (
        "unlock",
        Policy::PeopleOnly("passphrases and keyfiles are for people"),
    ),
    ("cancel_unlock", Policy::Read),
    ("save", Policy::Save),
    ("save_as", Policy::Save),
    ("edit", Policy::Change),
    ("add_text", Policy::Change),
    ("paste", Policy::Change),
    ("insert", Policy::Change),
    ("set_text_kind", Policy::Change),
    ("format_text", Policy::Change),
    ("format_paragraphs", Policy::Change),
    ("format_list", Policy::Change),
    ("move_list_item", Policy::Change),
    ("seal_step", Policy::Read),
    ("comments", Policy::Read),
    ("saved_texts", Policy::Read),
    ("citations", Policy::Read),
    ("index_terms", Policy::Read),
    ("frames", Policy::Read),
    ("add_free_layout", Policy::Change),
    ("add_frame", Policy::Change),
    ("change_frame", Policy::Change),
    ("link_frames", Policy::Change),
    ("delete_frame", Policy::Change),
    ("delete_frame_page", Policy::Change),
    ("set_figure", Policy::Change),
    ("add_sidebar", Policy::Change),
    ("set_sidebar", Policy::Change),
    ("insert_saved_text", Policy::Change),
    ("changes", Policy::Read),
    ("settle_changes", Policy::Change),
    ("find", Policy::Read),
    ("find_in_text", Policy::PeopleOnly(EDITORS)),
    ("replace", Policy::Change),
    ("count_words", Policy::Read),
    ("proofread", Policy::Read),
    ("spelling_suggestions", Policy::Read),
    ("learn_word", Policy::PeopleOnly(WRITING)),
    ("ignore_grammar", Policy::PeopleOnly(WRITING)),
    ("writing_settings", Policy::PeopleOnly(WRITING)),
    ("set_writing_settings", Policy::PeopleOnly(WRITING)),
    ("undo", Policy::Change),
    ("redo", Policy::Change),
    ("preview", Policy::Read),
    ("page_map", Policy::Read),
    ("live_layout", Policy::Read),
    ("live_recheck", Policy::Read),
    ("live_svgs", Policy::Read),
    ("live_caret", Policy::Read),
    ("live_select", Policy::Read),
    ("live_move", Policy::Read),
    ("live_text", Policy::Read),
    ("live_figures", Policy::Read),
    ("live_blocks", Policy::Read),
    ("live_marks", Policy::Read),
    ("live_hidden", Policy::Read),
    ("live_changes", Policy::Read),
    ("live_proof", Policy::Read),
    ("live_edit_place", Policy::Read),
    ("live_place", Policy::Read),
    ("live_cell", Policy::Read),
    ("live_end", Policy::Read),
    ("export_pdf", Policy::Export),
    ("export_docx", Policy::Export),
    ("mail_merge_table", Policy::Read),
    ("print", Policy::PeopleOnly(PRINT)),
    ("signback_open_pdf", Policy::Open),
    ("signback_reviews", Policy::PeopleOnly(REVIEWS)),
    ("signback_open_review", Policy::PeopleOnly(REVIEWS)),
    ("signback_drop_review", Policy::PeopleOnly(REVIEWS)),
    ("signback_state", Policy::Read),
    ("signback_show_scan", Policy::Read),
    ("signback_add_scan", Policy::Open),
    ("signback_refused_scan", Policy::Read),
    ("signback_erase", Policy::Change),
    ("signback_undo_erase", Policy::Change),
    ("signback_remove_scan", Policy::Change),
    ("signback_save", Policy::Export),
    ("signback_next_round", Policy::Change),
    ("signback_verify", Policy::OpenToRead),
    ("resolve_pills", Policy::Read),
    ("draw_sparklines", Policy::Read),
    ("check_equation", Policy::Read),
    ("fonts", Policy::Read),
    ("set_document_font", Policy::Change),
    ("set_whole_fonts", Policy::Change),
    ("set_full_pictures", Policy::Change),
    ("set_hyphenation", Policy::Change),
    ("set_report_look", Policy::Change),
    ("save_style", Policy::Change),
    ("remove_style", Policy::Change),
    ("follow_file_look", Policy::Change),
    ("set_running", Policy::Change),
    ("set_page_setup", Policy::Change),
    ("insert_image", Policy::Open),
    ("add_image", Policy::Change),
    ("asset", Policy::Read),
    (
        "open_link",
        Policy::PeopleOnly("agents can't open links outside DocuGrid"),
    ),
    ("calc_overview", Policy::Read),
    ("calc_cells", Policy::Read),
    ("calc_set_cell", Policy::Change),
    ("calc_add_sheet", Policy::Change),
    ("calc_set_sheet_hidden", Policy::Change),
    ("calc_referenced_by", Policy::Read),
    ("calc_set_cells", Policy::Change),
    ("calc_clear", Policy::Change),
    ("calc_copy", Policy::Read),
    ("calc_paste", Policy::Change),
    ("calc_undo", Policy::Change),
    ("calc_redo", Policy::Change),
    ("calc_create_table", Policy::Change),
    ("calc_impact", Policy::Read),
    ("calc_rename_sheet", Policy::Change),
    ("calc_delete_sheet", Policy::Change),
    ("calc_duplicate_sheet", Policy::Change),
    ("calc_move_sheet", Policy::Change),
    ("calc_set_sheet_color", Policy::Change),
    ("calc_rename_table", Policy::Change),
    ("calc_delete_table", Policy::Change),
    ("calc_convert_table", Policy::Change),
    ("calc_resize_table", Policy::Change),
    ("calc_table_edit", Policy::Change),
    ("calc_define_name", Policy::Change),
    ("calc_update_name", Policy::Change),
    ("calc_delete_name", Policy::Change),
    ("calc_locate", Policy::Read),
    ("calc_insert_rows", Policy::Change),
    ("calc_delete_rows", Policy::Change),
    ("calc_insert_columns", Policy::Change),
    ("calc_delete_columns", Policy::Change),
    ("calc_set_size", Policy::Change),
    ("calc_set_hidden", Policy::Change),
    ("calc_freeze", Policy::Change),
    ("calc_format", Policy::Change),
    ("calc_merge", Policy::Change),
    ("calc_unsupported", Policy::Read),
    ("chart_render", Policy::Read),
    ("chart_svg", Policy::Read),
    ("chart_from_table", Policy::Change),
    ("chart_get", Policy::Read),
    ("chart_from_view", Policy::Change),
    ("chart_save", Policy::Change),
    ("chart_list", Policy::Read),
    ("chart_rename", Policy::Change),
    ("chart_duplicate", Policy::Change),
    ("chart_delete", Policy::Change),
    ("doc_new_table", Policy::Change),
    ("data_state", Policy::Read),
    ("data_add_file", Policy::Open),
    ("data_paste", Policy::Change),
    ("data_remove_source", Policy::Change),
    ("data_add_view", Policy::Change),
    ("pivot_fields", Policy::Read),
    ("pivot_rows", Policy::Read),
    ("pivot_figure", Policy::PeopleOnly(AT_A_CELL)),
    ("add_pivot", Policy::Change),
    ("change_pivot", Policy::Change),
    ("data_update_view", Policy::Change),
    ("data_set_steps", Policy::Change),
    ("data_steps_text", Policy::Read),
    ("data_set_steps_text", Policy::Change),
    ("close_window", Policy::PeopleOnly("agents have no windows")),
    (
        "open_editor_window",
        Policy::PeopleOnly("agents have no windows"),
    ),
    ("data_tidy_steps_text", Policy::Read),
    ("data_preview", Policy::Read),
    ("data_add_calc_source", Policy::Change),
    ("data_distinct", Policy::Read),
    ("data_add_relationship", Policy::Change),
    ("data_remove_relationship", Policy::Change),
    ("data_check_relationship", Policy::Read),
    ("data_join_summary", Policy::Read),
    ("data_sql_tables", Policy::Read),
    ("data_sql_functions", Policy::Read),
    ("data_sql_undo", Policy::Change),
    ("data_sql_log", Policy::Read),
    (
        "data_sql_clear_log",
        Policy::PeopleOnly("only a person can clear the SQL change log"),
    ),
    ("data_sql_history", Policy::Read),
    ("data_sql_clear_history", Policy::PeopleOnly(SQL_HISTORY)),
    ("data_sql_run", Policy::Change),
    ("data_summary", Policy::Read),
    ("data_rename_source", Policy::Change),
    ("data_send_to_calc", Policy::Change),
    (
        "trust_approve",
        Policy::PeopleOnly("only a person can trust linked files and saved SQL views"),
    ),
    (
        "trust_approve_all",
        Policy::PeopleOnly("only a person can trust linked files and saved SQL views"),
    ),
    ("refresh_all", Policy::Change),
    (
        "passphrase_strength",
        Policy::PeopleOnly("passphrases and keyfiles are for people"),
    ),
    (
        "generate_passphrase",
        Policy::PeopleOnly("passphrases and keyfiles are for people"),
    ),
    (
        "protect",
        Policy::PeopleOnly("passphrases and keyfiles are for people"),
    ),
    (
        "unprotect",
        Policy::PeopleOnly("passphrases and keyfiles are for people"),
    ),
    ("security", Policy::Read),
    ("agent_log", Policy::Read),
];
