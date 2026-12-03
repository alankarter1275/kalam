use crate::db::{BulkMetadataEdit, Catalog, LibrarySort, ReadingKinds};
use crate::db::{FormatFilter, ShelfKind, StatusFilter};
use crate::pages::shelf_editor::{open_shelf_editor, ShelfEditorMode};
use crate::models::Book;
use crate::service::{AllBooksSnapshot, LibraryService};
use crate::widgets::book_row::{
    build_book_grid, build_book_grid_selectable, build_skeleton_grid, columns_glyph,
    cover_widget_deferred, finished_tick, invalidate_cover_cache, select_circle, GridGeo,
};
use crate::widgets::chip::{filter_chip, ChipSize};
use crate::widgets::in_app_dialog;
use crate::widgets::menu::{menu_popover, MenuPopover, MenuWidth};
use crate::widgets::pill_button::PillButtonKind;
use crate::widgets::reading_choice::{
    choose_kinds_table, restored_reading_dialog, ChoiceRow, ChooserButtons, RESTORE_BUTTONS,
};
use crate::widgets::segmented::{segmented_control, SegmentedSize};
use gtk::prelude::*;
use relm4::prelude::*;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Debug)]
pub enum AllBooksOut {
    OpenBook {
        book_id: i64,
    },
    /// "Manage shelves…" in the title's shelves menu (decision 163):
    /// the shelves grid page owns shelf housekeeping.
    ManageShelves,
    OpenBookDialog {
        book_id: i64,
    },
    OpenReader {
        book_id: i64,
        chapter: Option<usize>,
    },
    ComicSeries {
        series_name: String,
    },
}

/// Grouping of the grid (decision 167), applied client-side over the
/// sorted books so a group change never re-reads the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupBy {
    #[default]
    None,
    Author,
    Series,
    Format,
    Status,
}

impl GroupBy {
    pub const ALL: [GroupBy; 5] = [
        GroupBy::None,
        GroupBy::Author,
        GroupBy::Series,
        GroupBy::Format,
        GroupBy::Status,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::None => "None",
            GroupBy::Author => "Author",
            GroupBy::Series => "Series",
            GroupBy::Format => "Format",
            GroupBy::Status => "Status",
        }
    }
}

/// §50: the two faces of the library wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

/// §50's toggleable list columns. Title is not among them: a list
/// with no title column is a spreadsheet pretending to be a library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCol {
    Series,
    Format,
    Progress,
    Rating,
    Added,
    LastRead,
}

impl ListCol {
    pub const ALL: [ListCol; 6] = [
        ListCol::Series,
        ListCol::Format,
        ListCol::Progress,
        ListCol::Rating,
        ListCol::Added,
        ListCol::LastRead,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ListCol::Series => "Series",
            ListCol::Format => "Format",
            ListCol::Progress => "Progress",
            ListCol::Rating => "Rating",
            ListCol::Added => "Added",
            ListCol::LastRead => "Last read",
        }
    }

    /// §50's fixed column widths.
    pub fn width(self) -> i32 {
        match self {
            ListCol::Series => 140,
            ListCol::Format => 64,
            ListCol::Progress => 120,
            ListCol::Rating => 70,
            ListCol::Added => 90,
            ListCol::LastRead => 96,
        }
    }

    /// The sort key a caption answers to, when the column has one.
    /// Series and Format group rather than order, so their captions
    /// are labels, not buttons.
    pub fn sort(self) -> Option<LibrarySort> {
        match self {
            ListCol::Series => None,
            ListCol::Format => None,
            ListCol::Progress => Some(LibrarySort::Progress),
            ListCol::Rating => Some(LibrarySort::Rating),
            ListCol::Added => Some(LibrarySort::RecentlyAdded),
            ListCol::LastRead => Some(LibrarySort::RecentlyRead),
        }
    }
}

/// Which of §50's columns stand. All of them, until the reader says
/// otherwise; the columns menu and Reset to default are the only
/// hands that move this.
#[derive(Debug, Clone)]
pub struct ListCols {
    shown: [bool; 6],
}

impl Default for ListCols {
    fn default() -> Self {
        Self { shown: [true; 6] }
    }
}

impl ListCols {
    fn get(&self, col: ListCol) -> bool {
        self.shown[col as usize]
    }

    fn set(&mut self, col: ListCol, on: bool) {
        self.shown[col as usize] = on;
    }
}

#[derive(Debug)]
pub enum AllBooksMsg {
    SearchChanged(String),
    /// Set the search from outside (the author page's "Show books in
    /// library"): the entry text and the query move together, so what
    /// the reader sees is a search they can keep editing.
    SetQuery(String),
    /// Put keyboard focus in the library search (the shell's Ctrl+F).
    FocusSearch,
    SortChanged(LibrarySort),
    /// Ascending / Descending rows of the sort menu (decision 167).
    SetAsc(bool),
    SetGroup(GroupBy),
    ImportFolder,
    SetShelfView(Option<(i64, String, ShelfKind)>),
    /// The list box measured itself; the grid's geometry follows.
    GridResized(i32),
    EditShelfView,
    ShelvesChanged,
    /// Filter-menu picks (decision 168); each is an operator token
    /// appended to the typed query and a chip under the search bar.
    ToggleStatus(StatusFilter),
    ToggleFormat(FormatFilter),
    ToggleTag(String),
    ClearFilters,
    PickFiles,
    FilesChosen(Vec<PathBuf>),
    /// One file finished importing: 1-based index, total, and its title.
    ImportStep {
        done: usize,
        total: usize,
        title: String,
    },
    /// The whole import finished.
    ImportFinished(ImportTally),
    /// A background book-list query finished.
    ///
    /// Carries the generation it was started with, so a slow reply from an
    /// older query cannot land after a newer one and put the wrong list on
    /// screen — which typing quickly into the search box makes easy to hit.
    BooksLoaded {
        gen: u64,
        snap: AllBooksSnapshot,
        unfiltered: bool,
    },
    ContentSearchLoaded {
        gen: u64,
        snap: crate::service::ContentSearchSnapshot,
    },
    IndexStatusLoaded(crate::service::ContentIndexStatusSnapshot),
    TriggerIndexLibrary,
    TriggerReindexLibrary,
    IndexFinished(Result<usize, String>),
    ToggleExpandBook(i64),
    ToggleSelectionMode,
    ToggleSelectBook(i64),
    SelectAll,
    DeselectAll,
    /// §50: the wall's other face.
    SetView(ViewMode),
    /// §50's columns menu: one tick per standing column.
    ToggleColumn(ListCol),
    /// §50's columns menu: every column back, Title as ever locked.
    ResetColumns,
    /// A list caption clicked: the same key again turns the arrow.
    SortColumn(LibrarySort),
    /// Pop §50's columns menu, rebuilt from the state as it stands.
    OpenColumnsMenu,
    /// Re-place §49's floating bar: the bold count, the 40% dimming
    /// on the two actions that need a selection, and the pill itself
    /// on or off the shell overlay. Sent by the page's map hook, and
    /// run at the tail of every message besides.
    SyncBulkBar,
    OpenBulkEditDialog(gtk::Widget),
    ApplyBulkEdit(BulkMetadataEdit),
    /// Ask before deleting the selected books; carries the button as anchor.
    OpenDeleteConfirm(gtk::Widget),
    /// Run the bulk delete on a worker so deleting many books cannot freeze
    /// the grid. Carries what the reader chose to keep for each book, decided
    /// per row in the table rather than once for the whole selection.
    DeleteSelected(Vec<(i64, ReadingKinds)>),
    /// The bulk delete finished; the counts feed the toast and a reload.
    DeleteDone {
        done: usize,
        failed: usize,
    },
    /// An import answer was applied; the page should re-read its list, because
    /// clearing a reading position changes the percentage on the card.
    Settled,
}

/// A book an import brought back with its reading data.
#[derive(Debug, Clone)]
pub struct RestoredBook {
    pub id: i64,
    pub title: String,
    /// The grey second line in the chooser table.
    ///
    /// Read on the import worker, which already has the book open, rather than
    /// looked up when the dialog is built. Building a dialog is UI-thread work,
    /// and a page that reaches for the database handle there is exactly what
    /// `LibraryService` exists to prevent — the query would run while the grid
    /// is waiting to be repainted.
    pub authors: String,
}

/// Ask what to do with the reading data an import just brought back.
///
/// Shared by every page that can start an import, because the question and its
/// consequences are the same whichever button began it. Three pages import
/// books, and three copies of this would drift.
///
/// Asked after the import rather than before it. By now the data is already in
/// the book, so this is a subtraction and not a permission — and it means the
/// question can name real titles rather than the file names the reader picked,
/// because reading the titles out of the files is what the import was for.
/// Asking first would also have meant fingerprinting every chosen file twice,
/// since the fingerprint that finds the rescue copy is computed inside.
///
/// One book gets the single dialog. Several get the table, because a stack of
/// dialogs to click through is worse than one screen of ticks.
///
/// `on_settled` runs once the answer has been applied, so the caller can
/// re-read its list.
pub fn ask_about_restored(
    anchor: &impl IsA<gtk::Widget>,
    service: &LibraryService,
    restored: &[RestoredBook],
    on_settled: impl Fn() + 'static,
) {
    if restored.is_empty() {
        return;
    }
    // Boxed as a trait object because both branches hand it to a worker that
    // outlives this call, and a borrow of the caller's closure would not.
    // `on_done` is not `Send`, so `Rc` is enough.
    let settled: Rc<dyn Fn()> = Rc::new(on_settled);
    let service = service.clone();

    if restored.len() == 1 {
        let book = restored[0].clone();
        let service_for_dialog = service.clone();
        let settled_for_dialog = settled.clone();
        restored_reading_dialog(anchor, &book.title, RESTORE_BUTTONS, move |keep| {
            settle_restored(
                service_for_dialog.clone(),
                vec![(book.id, keep)],
                settled_for_dialog.clone(),
            );
        });
        return;
    }

    // The author goes on the row because two books can share a title, and the
    // reader is about to decide what to throw away.
    let rows: Vec<ChoiceRow> = restored
        .iter()
        .map(|b| ChoiceRow {
            id: b.id,
            title: b.title.clone(),
            detail: b.authors.trim().to_string(),
            initial: ReadingKinds::ALL,
        })
        .collect();
    let count = rows.len();
    let service_for_table = service.clone();
    let settled_for_table = settled.clone();
    choose_kinds_table(
        anchor,
        "Your notes came back",
        &format!(
            "{count} of the books you imported came back with the notes and marks \
             you left in them. Choose what to keep for each. Anything unticked is \
             removed for good."
        ),
        rows,
        RESTORE_BUTTONS,
        move |choices| {
            settle_restored(
                service_for_table.clone(),
                choices,
                settled_for_table.clone(),
            );
        },
    );
}

/// Apply the answers on a worker, then say what happened.
///
/// Each book is settled separately rather than in one transaction, so one
/// failure cannot roll back nine good answers — and the count reported is the
/// count that actually landed.
fn settle_restored(
    service: LibraryService,
    choices: Vec<(i64, ReadingKinds)>,
    settled: Rc<dyn Fn()>,
) {
    let total = choices.len();
    // The handle is taken here, at the edge of the worker, and never used to
    // read on the UI thread: `LibraryService` is what a page holds, and the
    // catalog it wraps is only ever handed to the task below.
    let catalog = service.catalog().clone();
    crate::tasks::spawn(
        format!(
            "Applying your choice for {total} book{}",
            if total == 1 { "" } else { "s" }
        ),
        move |reporter| {
            let mut failed = 0usize;
            for (i, (id, keep)) in choices.iter().enumerate() {
                if reporter.cancelled() {
                    break;
                }
                if catalog.settle_restore(*id, *keep).is_err() {
                    failed += 1;
                    reporter.fail();
                }
                reporter.step(i + 1, total, format!("{}/{total}", i + 1));
            }
            (total - failed, failed)
        },
        |_| {},
        move |(done, failed)| {
            if failed == 0 {
                crate::notify::success(
                    "Your choices are saved",
                    &format!("{done} book{} updated", if done == 1 { "" } else { "s" }),
                );
            } else {
                crate::notify::error(
                    "Some choices were not saved",
                    &format!("{failed} of {} could not be updated", done + failed),
                );
            }
            // `Rc<F>` is not itself callable; the call goes through the pointee.
            (*settled)();
        },
    );
}

#[derive(Debug, Default)]
pub struct ImportTally {
    pub imported: usize,
    pub dupes: usize,
    pub errors: usize,
    pub restored: usize,
    /// Books that came back with reading data, as id and title.
    ///
    /// Kept apart from `restored` because they are reported apart: metadata
    /// edits are simply re-applied, while reading data leaves the book owing
    /// the reader a question. Carried as a list rather than a count because the
    /// question is asked per book, and a count that could disagree with the
    /// list would be two answers to the same thing.
    pub restored_books: Vec<RestoredBook>,
    pub last_title: String,
}

/// The one-line summary shown after an import finishes.
pub fn import_summary(tally: &ImportTally) -> String {
    // Two clauses, because the two counts are different facts and can both be
    // non-zero for the same book. One clause saying "metadata edits" for a book
    // that only came back with its highlights was simply untrue — the defect
    // that splitting `RestoreOutcome` exists to fix.
    let restored_note = if tally.restored > 0 {
        format!(" {} kept your earlier metadata edits.", tally.restored)
    } else {
        String::new()
    };
    let reading_note = if !tally.restored_books.is_empty() {
        format!(
            " {} came back with your notes and marks.",
            tally.restored_books.len()
        )
    } else {
        String::new()
    };
    format!(
        "Import done — {} added, {} already in library, {} failed.{restored_note}{reading_note}{}",
        tally.imported,
        tally.dupes,
        tally.errors,
        if tally.last_title.is_empty() {
            String::new()
        } else {
            format!(" Last: {}", tally.last_title)
        }
    )
}

/// Import `paths` on a worker thread, reporting per file.
pub fn spawn_import(
    catalog: Arc<Catalog>,
    paths: Vec<PathBuf>,
    on_step: impl Fn(usize, usize, String) + 'static,
    on_done: impl FnOnce(ImportTally) + 'static,
) {
    let total = paths.len();
    crate::tasks::spawn(
        "Importing EPUBs",
        move |reporter| {
            let mut tally = ImportTally::default();
            let mut failures: Vec<(String, String)> = Vec::new();
            // Every title this run brings in, so the finished row can expand
            // to name them all rather than just a count.
            let mut imported_titles: Vec<String> = Vec::new();
            for (i, path) in paths.iter().enumerate() {
                if reporter.cancelled() {
                    break;
                }
                match crate::epub::import_epub(&catalog, path) {
                    Ok(r) if r.duplicate => {
                        tally.dupes += 1;
                        tally.last_title = r.title.clone();
                    }
                    Ok(r) => {
                        tally.imported += 1;
                        imported_titles.push(r.title.clone());
                        if r.restored {
                            tally.restored += 1;
                        }
                        if r.reading_restored {
                            // The author is read here, on the worker, because
                            // the chooser table shows it and building that
                            // table is UI-thread work.
                            let authors = catalog
                                .get_book(r.book_id)
                                .ok()
                                .flatten()
                                .map(|b| b.authors)
                                .unwrap_or_default();
                            tally.restored_books.push(RestoredBook {
                                id: r.book_id,
                                title: r.title.clone(),
                                authors,
                            });
                        }
                        // A freshly imported scanned PDF gets the
                        // import-time whole-book OCR scan (2.20). Digital
                        // PDFs end that task immediately with "no scanned
                        // pages"; EPUBs and comics never start it.
                        if r.format == crate::models::BookFormat::Pdf {
                            if let Ok(Some(book)) = catalog.get_book(r.book_id) {
                                crate::pdf_ocr::enqueue_import_scan(
                                    catalog.clone(),
                                    r.book_id,
                                    r.title.clone(),
                                    book.file_path.clone(),
                                );
                            }
                        }
                        tally.last_title = r.title.clone();
                    }
                    Err(err) => {
                        tally.errors += 1;
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        failures.push((format!("Could not import {name}"), format!("{err:#}")));
                    }
                }
                reporter.step(i + 1, total, tally.last_title.clone());
            }
            // The toast for each failure disappears; the task manager's badge
            // does not. Say so here, where the count is known.
            if tally.errors > 0 {
                reporter.fail();
            }
            // The finished row answers "what did it actually do". A single
            // file names itself; a batch gives counts, because sixty titles
            // would be noise.
            reporter.summarize(if total == 1 {
                tally.last_title.clone()
            } else {
                format!(
                    "{} imported, {} duplicates, {} failed",
                    tally.imported, tally.dupes, tally.errors
                )
            });
            reporter.items(imported_titles);
            (tally, failures)
        },
        move |update| on_step(update.done, update.total, update.detail),
        move |(tally, failures)| {
            for (title, detail) in &failures {
                crate::notify::error(title, detail);
            }
            on_done(tally);
        },
    );
}

pub struct AllBooksModel {
    service: LibraryService,
    books: Vec<Book>,
    query: String,
    sort: LibrarySort,
    /// Sort direction; the board's default is the descending one.
    asc: bool,
    status: String,
    /// True while a background import is running; disables the button.
    importing: bool,
    selection_mode: bool,
    selected_books: HashSet<i64>,
    /// §49's floating bar and the faces of it that change with the
    /// selection. Built once in init; while selection mode stands it
    /// rides the shell overlay, so it floats over the scrolling grid
    /// instead of scrolling away with it.
    bulk_bar: gtk::Box,
    bulk_count: gtk::Label,
    bulk_edit: gtk::Button,
    bulk_remove: gtk::Button,
    /// §50: which face the wall wears, which columns stand, and the
    /// two widgets only the list face shows — the Columns trigger
    /// and its menu.
    view: ViewMode,
    cols: ListCols,
    columns_btn: gtk::Button,
    columns_menu: MenuPopover,
    /// CI-only: raise the columns menu once, when the page maps.
    open_columns_on_map: bool,
    /// Monotonic counter for book-list queries. Each request stamps the value
    /// it was started with, and a reply that no longer matches has been
    /// superseded and is dropped.
    reload_gen: u64,
    group: GroupBy,
    /// The shelf chosen from the title's shelves menu, if any: the
    /// page then wears decision 163's shelf face.
    shelf_view: Option<(i64, String, ShelfKind)>,
    /// The width the grid actually got, from the list box's own
    /// allocation; the column count and cover size derive from it
    /// (§48), so the grid fills the page at any window width.
    grid_width: i32,
    /// True while the first query runs: the grid stands as §48's
    /// skeleton cards rather than a blank or a false "empty".
    loading: bool,
    /// The library's size, for the shelves menu's All books count:
    /// the last unfiltered load's row count.
    total_books: usize,
    filter_status: Vec<StatusFilter>,
    filter_format: Vec<FormatFilter>,
    filter_tags: Vec<String>,
    content_results: Vec<crate::content_index::BookContentSearchResult>,
    content_total_matches: usize,
    content_total_books: usize,
    content_duration_ms: u128,
    content_searching: bool,
    index_status: crate::content_index::ContentIndexStatus,
    indexing: bool,
    expanded_books: HashSet<i64>,
}

#[relm4::component(pub)]
impl Component for AllBooksModel {
    type Init = Arc<Catalog>;
    type Input = AllBooksMsg;
    type Output = AllBooksOut;
    type CommandOutput = ();

    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 12,
            set_hexpand: true,

            // §47's title row: the kicker Label over the Display
            // title, the title itself a button with a chevron (the
            // shelves menu, decision 163), and the filled Add books
            // pill at the right (decision 164).
            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 12,

                #[name = "title_btn"]
                gtk::MenuButton {
                    add_css_class: "kalam-title-btn",
                    set_tooltip_text: Some("Shelves"),
                    set_always_show_arrow: false,
                },

                gtk::Box {
                    set_hexpand: true,
                },

                // Decision 163's shelf face: while a shelf is chosen
                // the page says so and offers its editor.
                #[name = "edit_shelf"]
                gtk::Button {
                    add_css_class: "kalam-ghost-btn",
                    set_valign: gtk::Align::Center,
                    set_label: "Edit shelf",
                    #[watch]
                    set_visible: model.shelf_view.is_some(),
                    connect_clicked => AllBooksMsg::EditShelfView,
                },

                // A plain Button, not a MenuButton: every real
                // button on this page sizes exactly as asked, while
                // the MenuButton's hidden toggle node kept inflating
                // this one past its 44. The popover is popped by
                // hand, which is all a MenuButton was adding.
                // Centered, or the row's tallest child — the title
                // block — stretches it to the masthead's height: a
                // horizontal box fills its children by default, and
                // a filled pill 71 high is what that made.
                #[name = "add_books"]
                gtk::Button {
                    add_css_class: "kalam-addbooks-pill",
                    set_valign: gtk::Align::Center,
                },

                // The title's own two labels, named so their watches
                // can reach them; init puts them in the title button's
                // child, where §47 draws them.
                #[name = "title_kicker"]
                gtk::Label {
                    add_css_class: "kalam-lib-kicker",
                    set_halign: gtk::Align::Start,
                    #[watch]
                    set_label: if model.shelf_view.is_some() {
                        "Shelf"
                    } else {
                        "Library"
                    },
                },

                #[name = "title_label"]
                gtk::Label {
                    add_css_class: "kalam-display-title",
                    #[watch]
                    set_label: match &model.shelf_view {
                        Some((_, name, _)) => name.as_str(),
                        None => "All books",
                    },
                },
            },

            // §47's search pill: 44 high, card fill, round ends, the
            // ? circle inside at the right (syntax help, 169). One
            // field searches titles, authors and book text (169).
            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 10,
                add_css_class: "kalam-search-pill",

                gtk::Image {
                    set_icon_name: Some("system-search-symbolic"),
                    set_pixel_size: 16,
                    set_valign: gtk::Align::Center,
                },

                #[name = "search"]
                gtk::Entry {
                    set_hexpand: true,
                    set_placeholder_text: Some("Search title, author, tag:fantasy, status:unread, rating:>3…"),
                    connect_changed[sender] => move |entry| {
                        sender.input(AllBooksMsg::SearchChanged(entry.text().to_string()));
                    },
                },

                #[name = "help_btn"]
                gtk::MenuButton {
                    add_css_class: "kalam-help-btn",
                    set_tooltip_text: Some("Search syntax"),
                    set_always_show_arrow: false,
                },
            },

            // §47's toolbar row, 14 below: the ghost Filter button
            // with its count badge, then at the right the Meta count,
            // the Sort and Group dropdown fields (167, §43), the
            // ghost Select and the small view switch (§22).
            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 8,
                add_css_class: "kalam-toolbar",

                #[name = "filter_btn"]
                gtk::MenuButton {
                    add_css_class: "kalam-ghost-btn",
                    set_always_show_arrow: false,
                    set_valign: gtk::Align::Center,
                },

                // The badge is named here so the widgets struct owns
                // it; init reparents it into the Filter button's
                // custom child, where §17 puts a count.
                #[name = "filter_badge"]
                gtk::Label {
                    add_css_class: "kalam-ui-count-badge",
                    set_visible: false,
                },

                // Active filters as chips with an ×, in this row
                // itself (decision 168, B67): a row of their own
                // above the toolbar jumped the whole page down by
                // its height every time a filter appeared, which
                // the recording caught at 0:04.
                #[name = "chips_row"]
                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_spacing: 8,
                    add_css_class: "kalam-chips-row",
                    set_valign: gtk::Align::Center,
                    #[watch]
                    set_visible: model.filter_count() > 0,
                },

                gtk::Box {
                    set_hexpand: true,
                },

                #[name = "count_label"]
                gtk::Label {
                    add_css_class: "kalam-meta-count",
                    #[watch]
                    set_label: &match &model.shelf_view {
                        Some((_, _, kind)) => format!(
                            "{} shelf · {} books",
                            kind.label(),
                            model.books.len()
                        ),
                        None => format!("{} books", model.books.len()),
                    },
                },

                // §43's dropdown field: the wrapper stays bare and
                // the inner toggle carries the 36-high bordered
                // face, so hover, open and the focus ring all draw
                // the field's own shape.
                #[name = "sort_btn"]
                gtk::MenuButton {
                    add_css_class: "kalam-ui-menu-trigger",
                    add_css_class: "kalam-ui-dropdown",
                    set_always_show_arrow: false,
                    set_tooltip_text: Some("Sort"),
                },

                #[name = "group_btn"]
                gtk::MenuButton {
                    add_css_class: "kalam-ui-menu-trigger",
                    add_css_class: "kalam-ui-dropdown",
                    set_always_show_arrow: false,
                    set_tooltip_text: Some("Group"),
                },

                // The fields' value labels, named here so the watch
                // can reach them; init puts them in their fields.
                #[name = "sort_value"]
                gtk::Label {
                    add_css_class: "kalam-ui-dropdown-value",
                    #[watch]
                    set_label: model.sort.label(),
                },

                #[name = "group_value"]
                gtk::Label {
                    add_css_class: "kalam-ui-dropdown-value",
                    #[watch]
                    set_label: model.group.label(),
                },

                #[name = "select_btn"]
                gtk::Button {
                    add_css_class: "kalam-ghost-btn",
                    set_valign: gtk::Align::Center,
                    #[watch]
                    set_label: if model.selection_mode {
                        "Done"
                    } else {
                        "Select"
                    },
                    connect_clicked => AllBooksMsg::ToggleSelectionMode,
                },

                #[name = "view_holder"]
                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_valign: gtk::Align::Center,
                },
            },

            #[name = "status_label"]
            gtk::Label {
                #[watch]
                set_label: &model.status,
                #[watch]
                set_visible: !model.status.is_empty(),
                add_css_class: "kalam-muted",
                set_halign: gtk::Align::Start,
            },

            // Filling, not start-aligned: a grid that hugs its own
            // width leaves the dead zone the recording showed at
            // the right of every frame (§48 fills edge to margin).
            #[name = "list"]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 0,
                set_halign: gtk::Align::Fill,
                set_hexpand: true,
                set_vexpand: false,
            },

            // Decision 169's indexing notice: a quiet line with the
            // count and a 3px bar, never an error.
            #[name = "index_notice"]
            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 8,
                set_margin_top: 12,
                set_valign: gtk::Align::Center,
            },
        }
    }

    fn init(
        catalog: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let sort = LibrarySort::RecentlyRead;
        let asc = false;
        let service = LibraryService::new(catalog);
        // Deliberately still synchronous, and the one blocking read left on
        // this page. At this point the page is not on screen, so there is no
        // visible UI to freeze and no existing list to preserve — making it
        // asynchronous would render an empty grid and then fill it, which is
        // a worse first impression than waiting a few milliseconds. Revisit
        // when a large library makes this measurable. Everything *after* the
        // page exists goes through `reload`, which is a worker.
        let snap = service.all_books(sort, asc, "");
        let status = match snap.errors.first() {
            Some(err) => format!("Database error: {err}"),
            None => status_line(snap.books.len(), ""),
        };

        let total_books = snap.books.len();
        let (bulk_bar, bulk_count, bulk_edit, bulk_remove) = build_bulk_bar(&sender);
        let columns_menu = menu_popover(MenuWidth::Books);
        let mut model = AllBooksModel {
            service,
            books: snap.books,
            query: String::new(),
            sort,
            asc,
            status,
            importing: false,
            selection_mode: false,
            selected_books: HashSet::new(),
            bulk_bar,
            bulk_count,
            bulk_edit,
            bulk_remove,
            view: ViewMode::Grid,
            cols: ListCols::default(),
            columns_btn: gtk::Button::new(),
            columns_menu,
            open_columns_on_map: false,
            reload_gen: 0,
            group: GroupBy::None,
            shelf_view: None,
            grid_width: 0,
            loading: true,
            total_books,
            filter_status: Vec::new(),
            filter_format: Vec::new(),
            filter_tags: Vec::new(),
            content_results: Vec::new(),
            content_total_matches: 0,
            content_total_books: 0,
            content_duration_ms: 0,
            content_searching: false,
            index_status: crate::content_index::ContentIndexStatus::default(),
            indexing: false,
            expanded_books: HashSet::new(),
        };
        // CI's frame for §49: with KALAM_ALLBOOKS_ACTION=select the
        // page opens in selection mode with the first three books
        // picked, so the floating bar stands with a count and two
        // enabled actions to prove. Nothing inside the app sets it;
        // the bar's own map hook mounts it once the page is up.
        match std::env::var("KALAM_ALLBOOKS_ACTION").as_deref() {
            Ok("select") => {
                model.selection_mode = true;
                for b in model.books.iter().take(3) {
                    model.selected_books.insert(b.id);
                }
            }
            Ok("list") => model.view = ViewMode::List,
            // The list with §50's columns menu raised over it, for the
            // frame that judges the menu: ticks, locked row, fade and
            // the accent reset, over the face they edit.
            Ok("list-menu") => {
                model.view = ViewMode::List;
                model.open_columns_on_map = true;
            }
            _ => {}
        }

        let widgets = view_output!();
        model.check_index_status(&sender);

        // §49's bar rides the shell overlay, one ancestor up, so it
        // floats over whatever the page scrolls. The page's own map
        // and unmap mount and retire it: leaving the page unparents
        // the root, and a bar still parented to the shell would out-
        // live the page that owns it.
        {
            let sin = sender.input_sender().clone();
            let columns_on_map = std::rc::Rc::new(std::cell::Cell::new(model.open_columns_on_map));
            root.connect_map(move |_| {
                crate::timing::note("ab_map", 1);
                let _ = sin.send(AllBooksMsg::SyncBulkBar);
                if columns_on_map.take() {
                    // Not here: popping a popover inside the page's
                    // own map raced the window's first commit and
                    // parked the UI thread for twenty seconds in
                    // §50's first menu frame — a black photograph
                    // and "toplevel windows seen: 0". Four seconds,
                    // the way the reader's proof popovers wait nine:
                    // headless sway needs the window fully settled
                    // before a popover surface can join it, and
                    // screenshot.sh holds this route's stability
                    // window open past the popup. The local timeout
                    // is the reader's own scheduling shape for its
                    // proof popovers: no Send bound on the closure,
                    // so the sender can ride along.
                    crate::timing::note("ab_menu_scheduled", 1);
                    let sin2 = sin.clone();
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(4000),
                        move || {
                            crate::timing::note("ab_menu_due", 1);
                            let _ = sin2.send(AllBooksMsg::OpenColumnsMenu);
                        },
                    );
                }
            });
            let bar = model.bulk_bar.clone();
            root.connect_unmap(move |_| {
                if bar.parent().is_some() {
                    bar.unparent();
                }
            });
        }

        // GTK's MenuButton takes exactly one child, so the §47 custom
        // faces are built here and set, not nested in the view macro.
        let title_child = gtk::Box::new(gtk::Orientation::Vertical, 2);
        widgets.title_kicker.unparent();
        title_child.append(&widgets.title_kicker);
        // The hover face is the title's own row, not the whole
        // button: the kicker stands clear of it.
        let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        title_row.add_css_class("kalam-title-row");
        widgets.title_label.unparent();
        title_row.append(&widgets.title_label);
        // A drawn chevron, not a text glyph (§0): the symbolic
        // theme's own pan-down at the title's side.
        let chevron = gtk::Image::from_icon_name("pan-down-symbolic");
        chevron.add_css_class("kalam-chevron");
        // §47 sizes this one explicitly at 24: it stands beside a
        // Display title, where the default 16 would read as a speck.
        chevron.set_pixel_size(24);
        chevron.set_valign(gtk::Align::Center);
        title_row.append(&chevron);
        title_child.append(&title_row);
        widgets.title_btn.set_child(Some(&title_child));

        let add_child = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let plus = gtk::Image::from_icon_name("list-add-symbolic");
        plus.add_css_class("kalam-addbooks-plus");
        // §47's 18 plus in the 44 pill.
        plus.set_pixel_size(18);
        add_child.append(&plus);
        add_child.append(&gtk::Label::new(Some("Add books")));
        widgets.add_books.set_child(Some(&add_child));
        {
            let pop = add_books_menu(&sender).popover();
            pop.set_parent(&widgets.add_books);
            pop.set_halign(gtk::Align::End);
            widgets.add_books.connect_clicked(move |_| {
                if pop.is_visible() {
                    pop.popdown();
                } else {
                    pop.popup();
                }
            });
        }

        let help_label = gtk::Label::new(Some("?"));
        widgets.help_btn.set_child(Some(&help_label));

        let filter_child = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        filter_child.append(&gtk::Label::new(Some("Filter")));
        widgets.filter_btn.set_child(Some(&filter_child));
        widgets.filter_badge.unparent();
        filter_child.append(&widgets.filter_badge);

        // The §43 dropdown fields: single-check lists, rebuilt onto
        // their buttons whenever the choice moves so the tick stands
        // on the current one.
        widgets
            .sort_btn
            .set_popover(Some(&sort_menu(&sender, model.sort, model.asc).popover()));
        widgets
            .group_btn
            .set_popover(Some(&group_menu(&sender, model.group).popover()));
        // The two fields: value label left, 12px chevron right, the
        // way §43 builds every dropdown field.
        for (button, value) in [
            (&widgets.sort_btn, &widgets.sort_value),
            (&widgets.group_btn, &widgets.group_value),
        ] {
            let chevron = gtk::Image::from_icon_name("pan-down-symbolic");
            chevron.add_css_class("kalam-ui-dropdown-chevron");
            chevron.set_pixel_size(12);
            let field = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            // The view macro named these labels into the toolbar so
            // the widgets struct owns them; GTK refuses to append a
            // child that still has a parent, so they leave the old
            // parent first.
            value.unparent();
            field.append(value);
            field.append(&chevron);
            button.set_child(Some(&field));
        }
        // B65: the four popovers the boards draw (163, 164, 168, 169).
        widgets
            .title_btn
            .set_popover(Some(&shelves_menu(&sender, &model, &root).popover()));
        widgets.help_btn.set_popover(Some(&help_popover()));
        widgets
            .filter_btn
            .set_popover(Some(&filter_menu(&sender, &model).popover()));

        // §22's small segmented switch, now with both faces built:
        // the grid of §48 and the list of §50.
        let s = sender.input_sender().clone();
        let view_switch = segmented_control(
            &["Grid", "List"],
            if model.view == ViewMode::List { 1 } else { 0 },
            SegmentedSize::Small,
            move |i| {
                let _ = s.send(AllBooksMsg::SetView(if i == 0 {
                    ViewMode::Grid
                } else {
                    ViewMode::List
                }));
            },
        );
        widgets.view_holder.append(&view_switch.widget());

        // §50's columns menu, the list face's own: a ghost trigger
        // with the symbolic column icon, popped by hand like Add
        // books, standing only while the list stands. The menu is
        // rebuilt from the model on every opening, so its ticks can
        // never disagree with the columns on screen.
        let cols_btn = gtk::Button::new();
        cols_btn.add_css_class("kalam-ghost-btn");
        cols_btn.set_valign(gtk::Align::Center);
        let cols_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        cols_row.append(&columns_glyph(16));
        cols_row.append(&gtk::Label::new(Some("Columns")));
        cols_btn.set_child(Some(&cols_row));
        cols_btn.set_visible(false);
        cols_btn.set_tooltip_text(Some("Show or hide columns"));
        model.columns_menu.popover().set_parent(&cols_btn);
        model.columns_menu.popover().set_halign(gtk::Align::End);
        {
            let s = sender.input_sender().clone();
            cols_btn.connect_clicked(move |_| {
                let _ = s.send(AllBooksMsg::OpenColumnsMenu);
            });
        }
        model.columns_btn = cols_btn.clone();
        widgets.view_holder.prepend(&cols_btn);

        // §48: the grid's geometry follows the width the list box
        // actually gets, so a resize re-columns the grid instead of
        // leaving a dead zone at the right or an overflow at it.
        {
            let s = sender.input_sender().clone();
            widgets
                .list
                .connect_notify_local(Some("width"), move |w, _| {
                    let _ = s.send(AllBooksMsg::GridResized(w.width()));
                });
        }

        rebuild_index_notice(&widgets.index_notice, &model, &sender);
        rebuild_chips(&widgets.chips_row, &model, &sender);
        rebuild_list(
            &widgets.list,
            &model.books,
            &model.query,
            model.selection_mode,
            &model.selected_books,
            model.group,
            &sender,
            model.grid_geo(),
            model.loading,
            model.view,
            &model.cols,
            model.sort,
            model.asc,
        );

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        msg: Self::Input,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        match msg {
            AllBooksMsg::ImportStep { done, total, title } => {
                self.status = if title.is_empty() {
                    format!("Importing {done} of {total}…")
                } else {
                    format!("Importing {done} of {total} — {title}")
                };
                widgets.status_label.set_label(&self.status);
                return;
            }
            AllBooksMsg::ImportFinished(tally) => {
                self.importing = false;
                self.reload(&sender);

                if tally.imported > 0 {
                    crate::notify::success(
                        &format!(
                            "{} book{} imported",
                            tally.imported,
                            if tally.imported == 1 { "" } else { "s" }
                        ),
                        &tally.last_title,
                    );
                }

                self.status = import_summary(&tally);

                if !tally.restored_books.is_empty() {
                    let s = sender.input_sender().clone();
                    ask_about_restored(root, &self.service, &tally.restored_books, move || {
                        s.send(AllBooksMsg::Settled).ok();
                    });
                }
            }
            AllBooksMsg::Settled => {
                self.reload(&sender);
            }
            AllBooksMsg::BooksLoaded {
                gen,
                snap,
                unfiltered,
            } => {
                // Drop a reply an older query produced. Typing quickly starts
                // several, and without this a slow early result can land after
                // a fast later one and put the wrong list on screen.
                if gen != self.reload_gen {
                    return;
                }
                self.loading = false;
                match snap.errors.first() {
                    // Keep the list already on screen. Clearing it, as the
                    // synchronous version did, turns a failed read into
                    // something that looks like data loss.
                    Some(err) => self.status = format!("Database error: {err}"),
                    None => {
                        let n = snap.books.len();
                        self.books = snap.books;
                        if unfiltered {
                            self.total_books = n;
                        }
                        if !self.status.starts_with("Import done") {
                            self.status = status_line(n, &self.query);
                        }
                    }
                }
            }
            AllBooksMsg::FocusSearch => {
                widgets.search.grab_focus();
                return;
            }
            AllBooksMsg::SetQuery(q) => {
                // Setting the entry text fires search-changed, which
                // arrives as SearchChanged and does the actual reload.
                widgets.search.set_text(&q);
                if self.query != q {
                    sender.input(AllBooksMsg::SearchChanged(q));
                }
            }
            AllBooksMsg::SearchChanged(q) => {
                self.query = q;
                self.status.clear();
                self.reload(&sender);
                // One field searches everything (decision 169): the
                // grid answers metadata, and book text answers
                // alongside once the query is worth indexing into.
                if self.query.trim().len() >= 2 {
                    self.check_index_status(&sender);
                    self.search_content(&sender);
                } else {
                    self.content_results.clear();
                    self.content_searching = false;
                }
            }
            AllBooksMsg::SetAsc(asc) => {
                self.asc = asc;
                widgets
                    .sort_btn
                    .set_popover(Some(&sort_menu(&sender, self.sort, asc).popover()));
                self.reload(&sender);
            }
            AllBooksMsg::SetGroup(group) => {
                self.group = group;
                widgets
                    .group_btn
                    .set_popover(Some(&group_menu(&sender, group).popover()));
            }
            AllBooksMsg::ToggleStatus(status) => {
                toggle_in(&mut self.filter_status, status);
                self.reload(&sender);
                refresh_filter_menu(widgets, &sender, self);
            }
            AllBooksMsg::ToggleFormat(format) => {
                toggle_in(&mut self.filter_format, format);
                self.reload(&sender);
                refresh_filter_menu(widgets, &sender, self);
            }
            AllBooksMsg::ToggleTag(tag) => {
                toggle_in(&mut self.filter_tags, tag);
                self.reload(&sender);
                refresh_filter_menu(widgets, &sender, self);
            }
            AllBooksMsg::ClearFilters => {
                // Filters only. Where the page stands — All books
                // or a shelf — is a place, not a filter, and
                // survives clearing. The recording's worst moment
                // (0:10) was a clear that unhinged the label from
                // the contents; with one source of truth and a
                // reload on every change, neither can drift.
                self.filter_status.clear();
                self.filter_format.clear();
                self.filter_tags.clear();
                self.reload(&sender);
                refresh_filter_menu(widgets, &sender, self);
            }
            AllBooksMsg::ImportFolder => {
                let dialog = gtk::FileDialog::builder()
                    .title("Import books from a folder")
                    .modal(true)
                    .build();
                let s = sender.input_sender().clone();
                let window = root
                    .root()
                    .and_then(|r| r.downcast::<gtk::Window>().ok())
                    .or_else(|| {
                        relm4::main_application()
                            .active_window()
                            .and_then(|w| w.downcast::<gtk::Window>().ok())
                    });
                dialog.select_folder(
                    window.as_ref(),
                    gtk::gio::Cancellable::NONE,
                    move |result| {
                        if let Ok(folder) = result {
                            if let Some(path) = folder.path() {
                                let done = s.clone();
                                crate::tasks::spawn(
                                    "Scanning folder for books",
                                    move |_| crate::app::collect_shortcut_import_files(path),
                                    |_update| {},
                                    move |paths| {
                                        if paths.is_empty() {
                                            crate::notify::info(
                                                "No books found in that folder",
                                                "Choose a folder with EPUB, PDF, CBZ or CBR files.",
                                            );
                                        } else {
                                            let _ = done.send(AllBooksMsg::FilesChosen(paths));
                                        }
                                    },
                                );
                            }
                        }
                    },
                );
            }
            AllBooksMsg::GridResized(width) => {
                self.grid_width = width;
            }
            AllBooksMsg::SetShelfView(view) => {
                // The owner's ruling on the recording: picking a
                // shelf moves the page to that place. It is not a
                // filter — no chip, no badge, and Clear filters
                // leaves it standing. shelf_view is the single
                // source every face reads: title, tick, meta and
                // the query's shelf token all derive from it, so
                // they cannot disagree (B67).
                self.shelf_view = view.clone();
                self.reload(&sender);
                widgets
                    .title_btn
                    .set_popover(Some(&shelves_menu(&sender, self, root).popover()));
            }
            AllBooksMsg::EditShelfView => {
                if let Some((shelf_id, _, _)) = self.shelf_view {
                    let catalog = self.service.catalog().clone();
                    let done = sender.input_sender().clone();
                    open_shelf_editor(
                        root,
                        catalog,
                        ShelfEditorMode::Edit { shelf_id },
                        move || {
                            let _ = done.send(AllBooksMsg::ShelvesChanged);
                        },
                    );
                }
            }
            AllBooksMsg::ShelvesChanged => {
                // The shelf the page stands in may have been
                // renamed or deleted in the editor; the place then
                // falls back to All books rather than querying a
                // name that no longer exists.
                if let Some((_, name, _)) = self.shelf_view.clone() {
                    let gone = !self.service.shelves().shelves.iter().any(|s| s.name == name);
                    if gone {
                        self.shelf_view = None;
                    }
                }
                self.reload(&sender);
                widgets
                    .title_btn
                    .set_popover(Some(&shelves_menu(&sender, self, root).popover()));
            }
            AllBooksMsg::ContentSearchLoaded { gen, snap } => {
                if gen != self.reload_gen {
                    return;
                }
                self.content_searching = false;
                match snap.errors.first() {
                    Some(err) => self.status = format!("Search error: {err}"),
                    None => {
                        self.content_results = snap.results;
                        self.content_total_matches = snap.total_matches;
                        self.content_total_books = snap.total_books;
                        self.content_duration_ms = snap.duration_ms;
                        if self.content_results.is_empty() {
                            self.status = format!("No matches found for “{}”", self.query.trim());
                        } else {
                            self.status = format!(
                                "Found {} match{} across {} book{} ({} ms)",
                                self.content_total_matches,
                                if self.content_total_matches == 1 {
                                    ""
                                } else {
                                    "es"
                                },
                                self.content_total_books,
                                if self.content_total_books == 1 {
                                    ""
                                } else {
                                    "s"
                                },
                                self.content_duration_ms,
                            );
                        }
                    }
                }
            }
            AllBooksMsg::IndexStatusLoaded(snap) => {
                if let Some(err) = snap.errors.first() {
                    self.status = format!("Index status error: {err}");
                }
                self.index_status = snap.status;
                rebuild_index_notice(&widgets.index_notice, self, &sender);
            }
            AllBooksMsg::TriggerIndexLibrary => {
                self.indexing = true;
                let catalog = self.service.catalog().clone();
                let done = sender.input_sender().clone();
                crate::tasks::spawn(
                    "Indexing library",
                    move |_reporter| LibraryService::new(catalog).index_unindexed_books(),
                    |_update| {},
                    move |res| {
                        let _ = done.send(AllBooksMsg::IndexFinished(res));
                    },
                );
            }
            AllBooksMsg::TriggerReindexLibrary => {
                self.indexing = true;
                let catalog = self.service.catalog().clone();
                let done = sender.input_sender().clone();
                crate::tasks::spawn(
                    "Reindexing library",
                    move |_reporter| LibraryService::new(catalog).reindex_all_books(),
                    |_update| {},
                    move |res| {
                        let _ = done.send(AllBooksMsg::IndexFinished(res));
                    },
                );
            }
            AllBooksMsg::IndexFinished(res) => {
                self.indexing = false;
                rebuild_index_notice(&widgets.index_notice, self, &sender);
                self.check_index_status(&sender);
                match res {
                    Ok(count) => {
                        crate::notify::success(
                            "Content search index updated",
                            &format!("{count} books indexed and ready for deep search."),
                        );
                        if self.query.trim().len() >= 2 {
                            self.search_content(&sender);
                        }
                    }
                    Err(err) => {
                        crate::notify::error("Indexing error", &err);
                    }
                }
            }
            AllBooksMsg::ToggleExpandBook(b_id) => {
                if self.expanded_books.contains(&b_id) {
                    self.expanded_books.remove(&b_id);
                } else {
                    self.expanded_books.insert(b_id);
                }
            }
            AllBooksMsg::SortChanged(sort) => {
                self.sort = sort;
                widgets
                    .sort_btn
                    .set_popover(Some(&sort_menu(&sender, sort, self.asc).popover()));
                self.status.clear();
                self.reload(&sender);
            }
            AllBooksMsg::ToggleSelectionMode => {
                self.selection_mode = !self.selection_mode;
                if !self.selection_mode {
                    self.selected_books.clear();
                }
            }
            AllBooksMsg::ToggleSelectBook(id) => {
                if self.selected_books.contains(&id) {
                    self.selected_books.remove(&id);
                } else {
                    self.selected_books.insert(id);
                }
            }
            AllBooksMsg::SelectAll => {
                for b in &self.books {
                    self.selected_books.insert(b.id);
                }
            }
            AllBooksMsg::DeselectAll => {
                self.selected_books.clear();
            }
            AllBooksMsg::SyncBulkBar => {
                self.sync_bulk_bar(root);
            }
            AllBooksMsg::SetView(view) => {
                self.view = view;
            }
            AllBooksMsg::ToggleColumn(col) => {
                let on = !self.cols.get(col);
                self.cols.set(col, on);
            }
            AllBooksMsg::ResetColumns => {
                self.cols = ListCols::default();
            }
            AllBooksMsg::SortColumn(key) => {
                if self.sort == key {
                    self.asc = !self.asc;
                } else {
                    self.sort = key;
                    // Text keys read upwards by default; the "recently"
                    // keys read downwards, as the dropdown has always
                    // presented them.
                    self.asc = matches!(key, LibrarySort::Title | LibrarySort::Author);
                }
                widgets
                    .sort_btn
                    .set_popover(Some(&sort_menu(&sender, self.sort, self.asc).popover()));
                self.status.clear();
                self.reload(&sender);
            }
            AllBooksMsg::OpenColumnsMenu => {
                crate::timing::note("ab_menu_arm", 1);
                rebuild_columns_menu(&self.columns_menu, &self.cols, &sender);
                crate::timing::note("ab_menu_rebuilt", 1);
                let pop = self.columns_menu.popover();
                if pop.is_visible() {
                    pop.popdown();
                } else {
                    pop.popup();
                }
                crate::timing::note("ab_menu_popped", 1);
            }
            AllBooksMsg::OpenBulkEditDialog(anchor) => {
                let content = gtk::Box::new(gtk::Orientation::Vertical, 12);

                let info = gtk::Label::new(Some(&format!(
                    "Editing metadata for {} selected book{}.",
                    self.selected_books.len(),
                    if self.selected_books.len() == 1 {
                        ""
                    } else {
                        "s"
                    }
                )));
                info.set_halign(gtk::Align::Start);
                info.add_css_class("kalam-muted");
                content.append(&info);

                // Add tags
                let add_tags_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let add_tags_check = gtk::CheckButton::with_label("Add tags:");
                let add_tags_entry = gtk::Entry::new();
                add_tags_entry.set_placeholder_text(Some("e.g. favourite, sci-fi"));
                add_tags_entry.set_hexpand(true);
                add_tags_box.append(&add_tags_check);
                add_tags_box.append(&add_tags_entry);
                content.append(&add_tags_box);

                let chk = add_tags_check.clone();
                add_tags_entry.connect_changed(move |e| {
                    chk.set_active(!e.text().trim().is_empty());
                });

                // Set/Replace tags
                let set_tags_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let set_tags_check = gtk::CheckButton::with_label("Set/Replace tags:");
                let set_tags_entry = gtk::Entry::new();
                set_tags_entry.set_placeholder_text(Some("e.g. classic, fiction"));
                set_tags_entry.set_hexpand(true);
                set_tags_box.append(&set_tags_check);
                set_tags_box.append(&set_tags_entry);
                content.append(&set_tags_box);

                let chk = set_tags_check.clone();
                set_tags_entry.connect_changed(move |e| {
                    chk.set_active(!e.text().trim().is_empty());
                });

                // Author
                let author_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let author_check = gtk::CheckButton::with_label("Update Author:");
                let author_entry = gtk::Entry::new();
                author_entry.set_placeholder_text(Some("e.g. Frank Herbert"));
                author_entry.set_hexpand(true);
                author_box.append(&author_check);
                author_box.append(&author_entry);
                content.append(&author_box);

                let chk = author_check.clone();
                author_entry.connect_changed(move |e| {
                    chk.set_active(!e.text().trim().is_empty());
                });

                // Publisher
                let publisher_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let publisher_check = gtk::CheckButton::with_label("Update Publisher:");
                let publisher_entry = gtk::Entry::new();
                publisher_entry.set_placeholder_text(Some("e.g. Chilton Books"));
                publisher_entry.set_hexpand(true);
                publisher_box.append(&publisher_check);
                publisher_box.append(&publisher_entry);
                content.append(&publisher_box);

                let chk = publisher_check.clone();
                publisher_entry.connect_changed(move |e| {
                    chk.set_active(!e.text().trim().is_empty());
                });

                // Reading status
                let status_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let status_check = gtk::CheckButton::with_label("Update Reading Status:");
                let status_combo = gtk::DropDown::from_strings(&["Unread", "Reading", "Finished"]);
                status_box.append(&status_check);
                status_box.append(&status_combo);
                content.append(&status_box);

                let chk = status_check.clone();
                status_combo.connect_selected_notify(move |_| {
                    chk.set_active(true);
                });

                // Buttons
                let btn_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                btn_box.set_halign(gtk::Align::End);
                let cancel = gtk::Button::with_label("Cancel");
                cancel.add_css_class("kalam-secondary-btn");
                let apply = gtk::Button::with_label("Apply Changes");
                apply.add_css_class("kalam-primary-btn");
                btn_box.append(&cancel);
                btn_box.append(&apply);
                content.append(&btn_box);

                let btn = apply.clone();
                add_tags_entry.connect_activate(move |_| {
                    btn.emit_clicked();
                });
                let btn = apply.clone();
                set_tags_entry.connect_activate(move |_| {
                    btn.emit_clicked();
                });
                let btn = apply.clone();
                author_entry.connect_activate(move |_| {
                    btn.emit_clicked();
                });
                let btn = apply.clone();
                publisher_entry.connect_activate(move |_| {
                    btn.emit_clicked();
                });

                let dialog = in_app_dialog::present(
                    &anchor,
                    "Bulk Edit Metadata",
                    in_app_dialog::DialogExit::UnsavedInput,
                    &content,
                );

                if let Some(dlg) = dialog {
                    let d = dlg.clone();
                    cancel.connect_clicked(move |_| d.close());

                    let d = dlg.clone();
                    let s = sender.clone();
                    apply.connect_clicked(move |_| {
                        let add_tags = if add_tags_check.is_active() {
                            let text = add_tags_entry.text();
                            let tags: Vec<String> = text
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                            if !tags.is_empty() {
                                Some(tags)
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        let set_tags = if set_tags_check.is_active() {
                            let text = set_tags_entry.text();
                            let tags: Vec<String> = text
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                            Some(tags)
                        } else {
                            None
                        };

                        let author = if author_check.is_active() {
                            let text = author_entry.text().trim().to_string();
                            if !text.is_empty() {
                                Some(text)
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        let publisher = if publisher_check.is_active() {
                            let text = publisher_entry.text().trim().to_string();
                            if !text.is_empty() {
                                Some(text)
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        let reading_status = if status_check.is_active() {
                            let idx = status_combo.selected();
                            match idx {
                                0 => Some("Unread".to_string()),
                                1 => Some("Reading".to_string()),
                                2 => Some("Finished".to_string()),
                                _ => None,
                            }
                        } else {
                            None
                        };

                        let edit = BulkMetadataEdit {
                            add_tags,
                            set_tags,
                            author,
                            publisher,
                            reading_status,
                        };

                        s.input(AllBooksMsg::ApplyBulkEdit(edit));
                        d.close();
                    });
                }
            }
            AllBooksMsg::ApplyBulkEdit(edit) => {
                let ids: Vec<i64> = self.selected_books.iter().copied().collect();
                if let Err(err) = self.service.catalog().bulk_update_metadata(&ids, &edit) {
                    crate::notify::error("Bulk edit failed", &err.to_string());
                } else {
                    crate::notify::success(
                        "Bulk edit complete",
                        &format!("Updated metadata for {} books", ids.len()),
                    );
                    self.selected_books.clear();
                    self.selection_mode = false;
                    self.reload(&sender);
                }
            }
            AllBooksMsg::OpenDeleteConfirm(anchor) => {
                let count = self.selected_books.len();
                if count == 0 {
                    return;
                }
                // A comic selection deletes its whole series (`delete_book`
                // is series-scoped for comics), so the number the dialog
                // shows must count the chapters, not the cards.
                let ids: Vec<i64> = self.selected_books.iter().copied().collect();
                let catalog = self.service.catalog();
                let real_count = catalog.delete_scope_count(&ids).max(count);
                let rows = choice_rows(catalog, &ids);
                let s = sender.input_sender().clone();
                // Not the old two-button confirm: deleting a book can now keep
                // some of it and lose some of it, and one answer for the whole
                // selection would force the same choice on every book in it.
                let dialog = choose_kinds_table(
                    &anchor,
                    "Delete books",
                    &format!(
                        "Delete {real_count} book{}? The files and their library entries go. \
                         Anything still ticked is kept aside, and comes back if you import the \
                         same file again. Untick what should go for good.",
                        if real_count == 1 { "" } else { "s" }
                    ),
                    rows,
                    // "Cancel" is honest here and would not be on an import:
                    // closing this dialog leaves every book untouched.
                    ChooserButtons {
                        dismiss: "Cancel",
                        confirm: "Delete",
                        confirm_kind: PillButtonKind::Danger,
                    },
                    move |choices| {
                        s.send(AllBooksMsg::DeleteSelected(choices)).ok();
                    },
                );
                if dialog.is_none() {
                    crate::notify::error(
                        "Could not show the confirmation",
                        "Please try again once the page has finished loading.",
                    );
                }
            }
            AllBooksMsg::DeleteSelected(choices) => {
                if choices.is_empty() {
                    return;
                }
                let ids: Vec<i64> = choices.iter().map(|(id, _)| *id).collect();
                // Owned Arc so the worker can outlive this borrow.
                let catalog = self.service.catalog().clone();
                let count = ids.len();
                // What the toast reports: a comic selection removes every
                // chapter of its series, not just the card.
                let real_count = catalog.delete_scope_count(&ids).max(count);
                let s = sender.input_sender().clone();
                crate::tasks::spawn(
                    format!(
                        "Deleting {} book{}",
                        count,
                        if count == 1 { "" } else { "s" }
                    ),
                    move |reporter| {
                        let mut failed = 0usize;
                        for (i, id) in ids.iter().enumerate() {
                            if reporter.cancelled() {
                                break;
                            }
                            // Same courtesy as the single delete: drop the
                            // cached cover so re-importing the path cannot
                            // show the old one.
                            if let Ok(Some(book)) = catalog.get_book(*id) {
                                if let Some(path) = &book.cover_path {
                                    invalidate_cover_cache(path);
                                }
                            }
                            let keep = choices
                                .iter()
                                .find(|(cid, _)| cid == id)
                                .map(|(_, k)| *k)
                                .unwrap_or(ReadingKinds::ALL);
                            if catalog.delete_book_keeping(*id, keep).is_err() {
                                failed += 1;
                                reporter.fail();
                            }
                            reporter.step(i + 1, count, format!("{}/{count}", i + 1));
                        }
                        (real_count, failed)
                    },
                    |_| {},
                    move |(done, failed)| {
                        s.send(AllBooksMsg::DeleteDone { done, failed }).ok();
                    },
                );
            }
            AllBooksMsg::DeleteDone { done, failed } => {
                if failed == 0 {
                    crate::notify::success(
                        "Books removed",
                        &format!("{done} book{} deleted", if done == 1 { "" } else { "s" }),
                    );
                } else {
                    crate::notify::error(
                        "Delete incomplete",
                        &format!("{failed} of {done} could not be deleted"),
                    );
                }
                self.selected_books.clear();
                self.selection_mode = false;
                self.reload(&sender);
            }
            AllBooksMsg::PickFiles => {
                let dialog = gtk::FileDialog::builder()
                    .title("Import EPUB books")
                    .modal(true)
                    .build();

                let filter = gtk::FileFilter::new();
                filter.set_name(Some("Books, Comics, & PDFs (*.epub, *.cbz, *.cbr, *.pdf)"));
                filter.add_suffix("epub");
                filter.add_suffix("cbz");
                filter.add_suffix("cbr");
                filter.add_suffix("pdf");
                filter.add_suffix("pdf");
                filter.add_mime_type("application/epub+zip");
                filter.add_mime_type("application/x-cbz");
                filter.add_mime_type("application/x-cbr");
                filter.add_mime_type("application/pdf");
                let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
                filters.append(&filter);
                dialog.set_filters(Some(&filters));

                let s = sender.clone();
                let window = root.root().and_then(|r| r.downcast::<gtk::Window>().ok());
                let window = window.or_else(|| {
                    relm4::main_application()
                        .active_window()
                        .and_then(|w| w.downcast::<gtk::Window>().ok())
                });

                dialog.open_multiple(
                    window.as_ref(),
                    gtk::gio::Cancellable::NONE,
                    move |result| {
                        if let Ok(files) = result {
                            let mut paths = Vec::new();
                            let n = files.n_items();
                            for i in 0..n {
                                if let Some(obj) = files.item(i) {
                                    if let Ok(file) = obj.downcast::<gtk::gio::File>() {
                                        if let Some(p) = file.path() {
                                            paths.push(p);
                                        }
                                    }
                                }
                            }
                            if !paths.is_empty() {
                                s.input(AllBooksMsg::FilesChosen(paths));
                            }
                        }
                    },
                );
            }
            AllBooksMsg::FilesChosen(paths) => {
                let total = paths.len();
                self.importing = true;
                self.status = format!("Importing 1 of {total}…");

                let catalog = self.service.catalog().clone();
                let step_tx = sender.input_sender().clone();
                let done_tx = sender.input_sender().clone();
                spawn_import(
                    catalog,
                    paths,
                    move |done, total, title| {
                        let _ = step_tx.send(AllBooksMsg::ImportStep { done, total, title });
                    },
                    move |tally| {
                        let _ = done_tx.send(AllBooksMsg::ImportFinished(tally));
                    },
                );
            }
        }

        self.sync_bulk_bar(root);
        // The Columns trigger belongs to the list face alone (§50).
        self.columns_btn.set_visible(self.view == ViewMode::List);
        widgets.select_btn.set_css_classes(if self.selection_mode {
            &["kalam-ghost-btn", "kalam-done"]
        } else {
            &["kalam-ghost-btn"]
        });
        // The badge lives in the Filter button's custom child, so it
        // is refreshed here rather than by a watch in the view macro.
        let count = self.filter_count();
        widgets.filter_badge.set_label(&count.to_string());
        widgets.filter_badge.set_visible(count > 0);
        // One identity for the Filter pill in both states (B67):
        // always the same ghost pill, wearing an accent tint while
        // any filter stands, instead of the bare text the idle
        // state used to be.
        widgets.filter_btn.set_css_classes(if count > 0 {
            &["kalam-ghost-btn", "kalam-filter-on"]
        } else {
            &["kalam-ghost-btn"]
        });
        rebuild_chips(&widgets.chips_row, self, &sender);
        rebuild_list(
            &widgets.list,
            &self.books,
            &self.query,
            self.selection_mode,
            &self.selected_books,
            self.group,
            &sender,
            self.grid_geo(),
            self.loading,
            self.view,
            &self.cols,
            self.sort,
            self.asc,
        );
        // Decision 169: book-text matches stand under the grid as
        // their own section while the query lasts.
        if !self.content_results.is_empty() {
            let head = gtk::Label::new(Some(&format!(
                "In book text · {} match{}",
                self.content_total_matches,
                if self.content_total_matches == 1 {
                    ""
                } else {
                    "es"
                }
            )));
            head.add_css_class("kalam-group-head");
            head.set_halign(gtk::Align::Start);
            widgets.list.append(&head);
            append_content_results(&widgets.list, self, &sender);
        }
        self.update_view(widgets, sender);
    }
}

impl AllBooksModel {
    /// Search book full-text contents on a worker thread.
    fn search_content(&mut self, sender: &ComponentSender<Self>) {
        self.reload_gen += 1;
        let gen = self.reload_gen;
        self.content_searching = true;
        let catalog = self.service.catalog().clone();
        let query = self.query.clone();
        let done = sender.input_sender().clone();
        crate::tasks::spawn(
            "Searching book contents",
            move |_reporter| LibraryService::new(catalog).search_content(&query),
            |_update| {},
            move |snap| {
                let _ = done.send(AllBooksMsg::ContentSearchLoaded { gen, snap });
            },
        );
    }

    /// Check content search index status on a worker thread.
    /// The typed query plus one operator token per active filter
    /// pick (decision 168): chips and grid read one query, so a chip
    /// removed or added is exactly a token removed or added.
    fn effective_query(&self) -> String {
        let mut q = self.query.trim().to_string();
        for token in self.filter_tokens() {
            if q.is_empty() {
                q = token;
            } else {
                q.push(' ');
                q.push_str(&token);
            }
        }
        q
    }

    fn filter_tokens(&self) -> Vec<String> {
        let mut tokens = Vec::new();
        for status in &self.filter_status {
            let v = match status {
                StatusFilter::Unread => "unread",
                StatusFilter::Reading => "reading",
                StatusFilter::Finished => "finished",
            };
            tokens.push(format!("status:{v}"));
        }
        for format in &self.filter_format {
            let v = match format {
                FormatFilter::Epub => "epub",
                FormatFilter::Pdf => "pdf",
                FormatFilter::Comic => "comic",
            };
            tokens.push(format!("format:{v}"));
        }
        // The place the page stands, as the query's shelf token:
        // a place, not a filter (B67).
        if let Some((_, name, _)) = &self.shelf_view {
            tokens.push(format!("shelf:{name}"));
        }
        for tag in &self.filter_tags {
            tokens.push(format!("tag:{tag}"));
        }
        tokens
    }

    /// §48's geometry for the width the list box actually got; the
    /// standard 1280 geometry until the first measurement lands.
    fn grid_geo(&self) -> GridGeo {
        if self.grid_width > 0 {
            GridGeo::for_width(self.grid_width)
        } else {
            GridGeo::standard()
        }
    }

    /// Place §49's bar for the selection as it stands: the count in
    /// bold, the two actions that need a selection dimmed to 40%
    /// without one, and the pill itself mounted on the shell overlay
    /// or retired from it.
    fn sync_bulk_bar(&self, root: &gtk::Box) {
        let n = self.selected_books.len();
        self.bulk_count.set_markup(&format!("<b>{n}</b> selected"));
        let any = n > 0;
        self.bulk_edit.set_sensitive(any);
        self.bulk_remove.set_sensitive(any);
        let mounted = self.bulk_bar.parent().is_some();
        if self.selection_mode && !mounted {
            // Walk up to the shell overlay by hand: `ancestor` wants
            // a StaticType in scope and the walk is four hops of
            // parent() either way.
            let mut node = root.parent();
            while let Some(widget) = node {
                node = widget.parent();
                if let Ok(overlay) = widget.clone().downcast::<gtk::Overlay>() {
                    overlay.add_overlay(&self.bulk_bar);
                    break;
                }
            }
        } else if !self.selection_mode && mounted {
            self.bulk_bar.unparent();
        }
    }

    fn filter_count(&self) -> usize {
        self.filter_status.len()
            + self.filter_format.len()
            + self.filter_tags.len()
    }

    fn check_index_status(&mut self, sender: &ComponentSender<Self>) {
        let catalog = self.service.catalog().clone();
        let done = sender.input_sender().clone();
        crate::tasks::spawn(
            "Checking search index status",
            move |_reporter| LibraryService::new(catalog).index_status(),
            |_update| {},
            move |snap| {
                let _ = done.send(AllBooksMsg::IndexStatusLoaded(snap));
            },
        );
    }

    /// Ask for the book list on a worker thread.
    ///
    /// Roadmap 1.2b pilot. `all_books` is one of the queries whose cost grows
    /// with library size, and this is called on **every keystroke** of the
    /// search box, so it is the worst place on this page to block the UI
    /// thread. The grid keeps whatever it is already showing and swaps the
    /// list in when the reply lands — clearing it for the round trip would
    /// replace something instant with a flicker, which is the one way this
    /// change could make the app feel worse rather than merely safer.
    fn reload(&mut self, sender: &ComponentSender<Self>) {
        self.reload_gen += 1;
        self.loading = true;
        let gen = self.reload_gen;
        let catalog = self.service.catalog().clone();
        let sort = self.sort;
        let asc = self.asc;
        let query = self.effective_query();
        let unfiltered = query.trim().is_empty();
        let done = sender.input_sender().clone();
        crate::tasks::spawn(
            "Loading books",
            move |_reporter| {
                // A fresh service rather than moving this page's own: `new`
                // only clones an `Arc`, the page's handle stays untouched, and
                // `AllBooksSnapshot` is `Send` — asserted by
                // `snapshots_are_send` — so the reply crosses back safely.
                LibraryService::new(catalog).all_books(sort, asc, &query)
            },
            // Nothing to report: this is one query, not a sequence of steps.
            |_update| {},
            move |snap| {
                let _ = done.send(AllBooksMsg::BooksLoaded {
                    gen,
                    snap,
                    unfiltered,
                });
            },
        );
    }
}

/// Decision 167's grouping, shared by both faces: the books under
/// their keys, in order of the key's first appearance.
fn group_books(books: &[Book], group: GroupBy) -> Vec<(String, Vec<Book>)> {
    let mut groups: Vec<(String, Vec<Book>)> = Vec::new();
    for book in books {
        let key = group_key(book, group);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, items)) => items.push(book.clone()),
            None => groups.push((key, vec![book.clone()])),
        }
    }
    groups
}

/// "2026-03-12 10:00:00" — or the date alone — to "12 Mar 26", the
/// width §50 gives the Added and Last read columns. Anything the
/// calendar would not sign passes through as its first ten chars.
fn fmt_day(stamp: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // Space or 'T': the seed and the database both write ISO stamps
    // ("2026-12-03T00:03:50+00:00"); older rows carry a plain date.
    let date = stamp
        .trim()
        .split([' ', 'T'])
        .next()
        .unwrap_or_else(|| stamp.trim());
    let mut parts = date.split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(y), Some(m), Some(d)) if y.len() == 4 => {
            let month = m.parse::<usize>().unwrap_or(0);
            let day = d.parse::<usize>().unwrap_or(0);
            if (1..=12).contains(&month) && (1..=31).contains(&day) {
                return format!("{} {} {}", day, MONTHS[month - 1], &y[2..]);
            }
            date.to_string()
        }
        _ => date.to_string(),
    }
}

/// A Meta cell value, left-aligned and ellipsised like every other
/// column body.
fn list_meta(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("kalam-ui-meta");
    label.set_halign(gtk::Align::Start);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label
}

/// A Body cell value: Series and Format, which are names rather
/// than measurements.
fn list_text(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("kalam-book-text");
    label.set_halign(gtk::Align::Start);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label
}

/// A fixed column's value: ellipsised at the column's own width, so
/// a long series name — or a raw ISO stamp, which is exactly what
/// pushed the Added column 200px off its caption in §50's first CI
/// frame — can never move the columns standing behind it.
fn cell_value(text: &str, width: i32, body: bool) -> gtk::Label {
    let label = if body {
        list_text(text)
    } else {
        list_meta(text)
    };
    label.set_max_width_chars((width / 7).max(4));
    label
}

/// §50's header: captions in text-2 with 8 below, the sorted one in
/// accent with its arrow, over the same 16-gap column grid the rows
/// stand on. Sortable captions are buttons; Series and Format are
/// labels, because they group rather than order.
fn list_header(
    cols: &ListCols,
    sort: LibrarySort,
    asc: bool,
    selection_mode: bool,
    sender: &ComponentSender<AllBooksModel>,
) -> gtk::Box {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    head.add_css_class("kalam-book-head");
    if selection_mode {
        let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        slot.set_size_request(18, -1);
        head.append(&slot);
    }
    let thumb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    thumb.set_size_request(LIST_THUMB_W, -1);
    head.append(&thumb);
    head.append(&head_cap("Title", Some(LibrarySort::Title), sort, asc, -1, sender));
    for col in ListCol::ALL {
        if !cols.get(col) {
            continue;
        }
        head.append(&head_cap(
            col.label(),
            col.sort(),
            sort,
            asc,
            col.width(),
            sender,
        ));
    }
    let more = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    more.set_size_request(32, -1);
    head.append(&more);
    head
}

/// One caption: a flat button with an arrow when it is the sort in
/// force, a plain label when the column cannot order the wall.
/// `width` below zero means the flexible column.
fn head_cap(
    label: &str,
    key: Option<LibrarySort>,
    sort: LibrarySort,
    asc: bool,
    width: i32,
    sender: &ComponentSender<AllBooksModel>,
) -> gtk::Widget {
    match key {
        Some(key) => {
            let sorted = key == sort;
            let btn = gtk::Button::new();
            btn.add_css_class("kalam-book-cap");
            if sorted {
                btn.add_css_class("sorted");
            }
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            row.set_halign(gtk::Align::Start);
            row.set_valign(gtk::Align::Center);
            row.append(&gtk::Label::new(Some(label)));
            if sorted {
                let arrow = gtk::Image::from_icon_name(if asc {
                    "pan-up-symbolic"
                } else {
                    "pan-down-symbolic"
                });
                arrow.set_pixel_size(12);
                row.append(&arrow);
            }
            btn.set_child(Some(&row));
            if width < 0 {
                btn.set_hexpand(true);
            } else {
                btn.set_size_request(width, -1);
            }
            btn.set_tooltip_text(Some("Sort by this column"));
            let s = sender.clone();
            btn.connect_clicked(move |_| {
                s.input(AllBooksMsg::SortColumn(key));
            });
            btn.upcast::<gtk::Widget>()
        }
        None => {
            // A bare label ignores set_size_request inside a box —
            // measured in §50's second frame, where the Series and
            // Format captions sat 50px left of their own columns
            // while every boxed cell held its width. A slot box of
            // the column's width holds it the way the row's cells do.
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            if width >= 0 {
                slot.set_size_request(width, -1);
            }
            let label = list_meta(label);
            label.add_css_class("kalam-book-cap");
            slot.append(&label);
            slot.upcast::<gtk::Widget>()
        }
    }
}

/// §50's list thumbnail: 36 x 50, radius 4 — the cover's own ratio
/// at the size the row gives it.
const LIST_THUMB_W: i32 = 36;
const LIST_THUMB_H: i32 = 50;

/// §50's rows into the list box: one 64px row per book, hairline
/// above, the selection circle leading when selection mode stands.
fn build_list_rows(
    list: &gtk::Box,
    books: &[Book],
    cols: &ListCols,
    selection_mode: bool,
    selected_books: &HashSet<i64>,
    sender: &ComponentSender<AllBooksModel>,
) {
    // The deferred cover fills only from a texture decoded at its own
    // (path, w, h) key, and the list's key is the thumbnail's, not the
    // grid's: without this the rows would stand with blank covers
    // (pitfalls §53, guardrail `deferred_covers_are_warmed…`).
    crate::preload::warm_books(books, 0, LIST_THUMB_W, LIST_THUMB_H);
    for book in books {
        list.append(&list_row(
            book,
            cols,
            selection_mode,
            selected_books.contains(&book.id),
            sender,
        ));
    }
}

/// One §50 row: 36 thumbnail, flexible title over its author, then
/// the standing columns at their fixed widths, then the 32 ⋯ that
/// raises the float. Click opens the book; in selection mode the
/// same click picks the row instead.
fn list_row(
    book: &Book,
    cols: &ListCols,
    selection_mode: bool,
    is_selected: bool,
    sender: &ComponentSender<AllBooksModel>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    row.add_css_class("kalam-book-row");

    if selection_mode {
        let circle = select_circle(is_selected);
        circle.set_valign(gtk::Align::Center);
        row.append(&circle);
    }

    let cover = cover_widget_deferred(book.cover_path.as_deref(), LIST_THUMB_W, LIST_THUMB_H);
    cover.add_css_class("kalam-book-thumb");
    cover.set_valign(gtk::Align::Center);
    row.append(&cover);

    let title_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
    title_col.set_hexpand(true);
    title_col.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some(&book.title));
    title.add_css_class("kalam-book-title");
    title.set_halign(gtk::Align::Start);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title_col.append(&title);
    let authors = book.authors.trim();
    if !authors.is_empty() {
        let by = list_meta(authors);
        by.set_valign(gtk::Align::Center);
        title_col.append(&by);
    }
    row.append(&title_col);

    for col in ListCol::ALL {
        if !cols.get(col) {
            continue;
        }
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        cell.set_size_request(col.width(), -1);
        cell.set_valign(gtk::Align::Center);
        match col {
            ListCol::Series => {
                cell.append(&cell_value(
                    &book.series_display().unwrap_or_else(|| "—".to_string()),
                    col.width(),
                    true,
                ));
            }
            ListCol::Format => {
                cell.append(&cell_value(book.format.as_str(), col.width(), true));
            }
            ListCol::Progress => {
                if book.progress >= 100 {
                    let tick = finished_tick(18);
                    tick.set_valign(gtk::Align::Center);
                    cell.append(&tick);
                    cell.append(&list_meta("Read"));
                } else if book.progress == 0 {
                    cell.append(&list_meta("Unread"));
                } else {
                    let track = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                    track.add_css_class("kalam-cover-progress");
                    track.set_size_request(72, 3);
                    track.set_valign(gtk::Align::Center);
                    let fill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                    fill.add_css_class("kalam-cover-progress-fill");
                    fill.set_size_request((72 * book.progress as i32 / 100).max(3), 3);
                    track.append(&fill);
                    cell.append(&track);
                    cell.append(&list_meta(&format!("{}%", book.progress)));
                }
            }
            ListCol::Rating => match book.rating_stars() {
                Some(stars) => {
                    let star = gtk::Image::from_icon_name("starred-symbolic");
                    star.add_css_class("kalam-book-star");
                    star.set_pixel_size(12);
                    star.set_valign(gtk::Align::Center);
                    cell.append(&star);
                    cell.append(&list_meta(&format!("{stars:.1}")));
                }
                None => {
                    cell.append(&list_meta("—"));
                }
            },
            ListCol::Added => {
                cell.append(&cell_value(&fmt_day(&book.added_at), col.width(), false));
            }
            ListCol::LastRead => match book.last_opened_at.as_deref() {
                Some(stamp) => {
                    cell.append(&cell_value(&fmt_day(stamp), col.width(), false));
                }
                None => {
                    cell.append(&cell_value("—", col.width(), false));
                }
            },
        }
        row.append(&cell);
    }

    let more = gtk::Button::new();
    more.add_css_class("kalam-book-more");
    more.set_icon_name("view-more-symbolic");
    more.set_size_request(32, 32);
    more.set_valign(gtk::Align::Center);
    more.set_tooltip_text(Some("Open the float"));
    let id = book.id;
    let out = sender.output_sender().clone();
    more.connect_clicked(move |_| {
        let _ = out.send(AllBooksOut::OpenBookDialog { book_id: id });
    });
    row.append(&more);

    // The row's own gesture: open the book, or pick the row while
    // selection mode stands. A comic row opens its series, exactly
    // as its card does on the grid.
    let is_comic = matches!(
        book.format,
        crate::models::BookFormat::Cbz | crate::models::BookFormat::Cbr
    );
    let series = book.series.clone();
    let id = book.id;
    let inp = sender.clone();
    let out = sender.output_sender().clone();
    let gesture = gtk::GestureClick::new();
    gesture.connect_pressed(move |_, _, _, _| {
        if selection_mode {
            inp.input(AllBooksMsg::ToggleSelectBook(id));
            return;
        }
        if is_comic {
            if let Some(name) = series.clone() {
                let _ = out.send(AllBooksOut::ComicSeries { series_name: name });
                return;
            }
        }
        let _ = out.send(AllBooksOut::OpenBook { book_id: id });
    });
    row.add_controller(gesture);
    row.set_tooltip_text(Some(if selection_mode {
        "Click: pick this book"
    } else {
        "Click: open the book · ⋯: the float"
    }));

    row
}

/// §50's columns menu, rebuilt on every opening so its ticks can
/// never disagree with the columns on screen: a 40px tick row per
/// toggleable column, the locked Title row at 40%, the 48 fade, a
/// divider, and the accent reset with its Meta hint.
fn rebuild_columns_menu(
    menu: &MenuPopover,
    cols: &ListCols,
    sender: &ComponentSender<AllBooksModel>,
) {
    let list = menu.list();
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    for col in ListCol::ALL {
        let s = sender.clone();
        menu.add_check_item(col.label(), cols.get(col), move |_| {
            s.input(AllBooksMsg::ToggleColumn(col));
        });
    }
    menu.add_unavailable_item_with_chip("Title", "Always shown");
    let fade = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    fade.add_css_class("kalam-menu-fade");
    fade.set_can_target(false);
    menu.list().append(&fade);
    menu.add_separator();
    let s = sender.clone();
    menu.add_destructive_item_with_hint("Reset to default", "Every column", move || {
        s.input(AllBooksMsg::ResetColumns);
    });
}

/// §49's bulk action bar, built once in init: the count in bold over
/// "selected", an accent "Select all" at 12.5, the ghost Deselect all
/// and Bulk edit…, the accent Remove, and the 32 circle that ends
/// selection mode. The pill mounts on the shell overlay while
/// selection mode stands (see `sync_bulk_bar`), which is what makes
/// it float: in the page's own flow it would scroll away with the
/// grid it acts on.
fn build_bulk_bar(
    sender: &relm4::ComponentSender<AllBooksModel>,
) -> (gtk::Box, gtk::Label, gtk::Button, gtk::Button) {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.add_css_class("kalam-bulk-bar");
    bar.set_halign(gtk::Align::Center);
    bar.set_valign(gtk::Align::End);
    bar.set_margin_bottom(32);

    let count = gtk::Label::new(None);
    count.add_css_class("kalam-bulk-count");
    count.set_use_markup(true);
    count.set_valign(gtk::Align::Center);
    bar.append(&count);

    let s = sender.clone();
    let select_all = gtk::Button::with_label("Select all");
    select_all.add_css_class("kalam-bulk-link");
    select_all.set_valign(gtk::Align::Center);
    select_all.connect_clicked(move |_| {
        s.input(AllBooksMsg::SelectAll);
    });
    bar.append(&select_all);

    let s = sender.clone();
    let deselect = gtk::Button::with_label("Deselect all");
    deselect.add_css_class("kalam-ghost-btn");
    deselect.set_valign(gtk::Align::Center);
    deselect.connect_clicked(move |_| {
        s.input(AllBooksMsg::DeselectAll);
    });
    bar.append(&deselect);

    let s = sender.clone();
    let edit = gtk::Button::with_label("Bulk edit…");
    edit.add_css_class("kalam-ghost-btn");
    edit.set_valign(gtk::Align::Center);
    edit.set_sensitive(false);
    edit.connect_clicked(move |btn| {
        s.input(AllBooksMsg::OpenBulkEditDialog(btn.clone().upcast()));
    });
    bar.append(&edit);

    // Removing is the one selection action that cannot be undone, so
    // it keeps its confirmation; §49 dresses it in the accent rather
    // than the old danger outline.
    let s = sender.clone();
    let remove = gtk::Button::with_label("Remove");
    remove.add_css_class("kalam-primary-btn");
    remove.add_css_class("kalam-bulk-remove");
    remove.set_valign(gtk::Align::Center);
    remove.set_sensitive(false);
    remove.connect_clicked(move |btn| {
        s.input(AllBooksMsg::OpenDeleteConfirm(btn.clone().upcast()));
    });
    bar.append(&remove);

    let s = sender.clone();
    let close = gtk::Button::new();
    close.add_css_class("kalam-bulk-close");
    close.set_icon_name("window-close-symbolic");
    close.set_tooltip_text(Some("Done selecting"));
    close.set_valign(gtk::Align::Center);
    close.connect_clicked(move |_| {
        s.input(AllBooksMsg::ToggleSelectionMode);
    });
    bar.append(&close);

    (bar, count, edit, remove)
}

/// The line under the toolbar. §47 puts the count in the toolbar's
/// Meta face, so this line carries only what the count cannot: the
/// gestures the grid answers, and the two empty states.
fn status_line(n: usize, query: &str) -> String {
    if n == 0 {
        if query.trim().is_empty() {
            "No books yet — import an EPUB to get started.".into()
        } else {
            "No matches — try fewer words, or an operator like tag:fantasy.".into()
        }
    } else {
        // §0: no control narrates itself. The two gestures live in
        // every card's tooltip, where a cursor finds them at the
        // moment they matter (B69).
        String::new()
    }
}

/// Add or remove a pick in one of the filter vectors.
fn toggle_in<T: PartialEq>(list: &mut Vec<T>, value: T) {
    match list.iter().position(|v| *v == value) {
        Some(pos) => {
            list.remove(pos);
        }
        None => list.push(value),
    }
}

fn group_key(book: &Book, group: GroupBy) -> String {
    match group {
        GroupBy::None => String::new(),
        GroupBy::Author => {
            if book.authors.is_empty() {
                "Unknown author".to_string()
            } else {
                book.authors.clone()
            }
        }
        GroupBy::Series => book.series.clone().unwrap_or_else(|| "No series".into()),
        GroupBy::Format => match book.format {
            crate::models::BookFormat::Epub => "EPUB",
            crate::models::BookFormat::Pdf => "PDF",
            crate::models::BookFormat::Cbz | crate::models::BookFormat::Cbr => "Comic",
            crate::models::BookFormat::Other => "Other",
        }
        .to_string(),
        GroupBy::Status => if book.progress >= 100 {
            "Finished"
        } else if book.progress == 0 {
            "Unread"
        } else {
            "In progress"
        }
        .to_string(),
    }
}

/// The Sort dropdown of decision 167: six keys with a tick on the
/// current one, a divider, then the two directions.
fn sort_menu(
    sender: &ComponentSender<AllBooksModel>,
    current: LibrarySort,
    asc: bool,
) -> MenuPopover {
    let menu = menu_popover(MenuWidth::Sort);
    for key in LibrarySort::ALL {
        let s = sender.clone();
        menu.add_check_item(key.label(), key == current, move |on| {
            if on {
                s.input(AllBooksMsg::SortChanged(key));
            }
        });
    }
    menu.add_separator();
    let s = sender.clone();
    menu.add_check_item("Ascending", asc, move |on| {
        if on {
            s.input(AllBooksMsg::SetAsc(true));
        }
    });
    let s = sender.clone();
    menu.add_check_item("Descending", !asc, move |on| {
        if on {
            s.input(AllBooksMsg::SetAsc(false));
        }
    });
    menu
}

/// The Group dropdown beside it: five choices, tick on the current.
fn group_menu(sender: &ComponentSender<AllBooksModel>, current: GroupBy) -> MenuPopover {
    let menu = menu_popover(MenuWidth::Group);
    for key in GroupBy::ALL {
        let s = sender.clone();
        menu.add_check_item(key.label(), key == current, move |on| {
            if on {
                s.input(AllBooksMsg::SetGroup(key));
            }
        });
    }
    menu
}

/// Decision 163's shelves menu off the title: All books with its
/// count and a tick, the shelf rows with theirs and their kind, then
/// the two housekeeping rows. Picking a row moves this page to
/// that place — not a filter, a place (B67, the owner's ruling).
fn shelves_menu(
    sender: &ComponentSender<AllBooksModel>,
    model: &AllBooksModel,
    anchor: &gtk::Box,
) -> MenuPopover {
    let menu = menu_popover(MenuWidth::Shelves);
    let s = sender.clone();
    menu.add_check_item_with_count(
        "All books",
        model.total_books,
        model.shelf_view.is_none(),
        move |on| {
            if on {
                s.input(AllBooksMsg::SetShelfView(None));
            }
        },
    );
    menu.add_caption("Shelves");
    for shelf in model.service.shelves().shelves {
        let checked = model
            .shelf_view
            .as_ref()
            .map(|(_, n, _)| *n == shelf.name)
            .unwrap_or(false);
        let label = format!("{} · {}", shelf.name, shelf.kind.label());
        let view = Some((shelf.id, shelf.name.clone(), shelf.kind));
        let s = sender.clone();
        menu.add_check_item_with_count(
            &label,
            shelf.book_count,
            checked,
            move |on| {
                s.input(AllBooksMsg::SetShelfView(if on { view.clone() } else { None }));
            },
        );
    }
    menu.add_separator();
    let s = sender.output_sender().clone();
    menu.add_item("Manage shelves…", move || {
        let _ = s.send(AllBooksOut::ManageShelves);
    });
    let catalog = model.service.catalog().clone();
    let done = sender.input_sender().clone();
    let anchor = anchor.to_owned();
    menu.add_destructive_item("New shelf…", move || {
        let done = done.clone();
        open_shelf_editor(
            &anchor,
            catalog.clone(),
            ShelfEditorMode::Create(ShelfKind::Manual),
            move || {
                let _ = done.send(AllBooksMsg::ShelvesChanged);
            },
        );
    });
    menu
}

/// Decision 164's Add books menu: the two choosers with their §13
/// key chips, and the one row Part 2 owns, dimmed with its chip.
fn add_books_menu(sender: &ComponentSender<AllBooksModel>) -> MenuPopover {
    let menu = menu_popover(MenuWidth::Books);
    let s = sender.clone();
    menu.add_item_with_key("Import files…", "Ctrl+I", move || {
        s.input(AllBooksMsg::PickFiles);
    });
    let s = sender.clone();
    menu.add_item_with_key("Import a folder…", "Ctrl+Shift+I", move || {
        s.input(AllBooksMsg::ImportFolder);
    });
    menu.add_separator();
    menu.add_unavailable_item_with_chip("Find online…", "Not available yet");
    menu
}

/// Decision 168's filter popover, B67: two tick-circle groups, the
/// Tag submenu, and Clear filters with its count. The Shelf submenu
/// the board drew is gone on the owner's ruling — shelves are
/// places the page stands, chosen off the title, never filters.
/// Everything here is multi-select and applies at once; the chips
/// beside the Filter pill are the same picks seen from the other
/// side.
fn filter_menu(sender: &ComponentSender<AllBooksModel>, model: &AllBooksModel) -> MenuPopover {
    let menu = menu_popover(MenuWidth::Tools);
    menu.add_caption("Status");
    for (label, status) in [
        ("Unread", StatusFilter::Unread),
        ("In progress", StatusFilter::Reading),
        ("Finished", StatusFilter::Finished),
    ] {
        let checked = model.filter_status.contains(&status);
        let s = sender.clone();
        menu.add_check_item(label, checked, move |_| {
            s.input(AllBooksMsg::ToggleStatus(status));
        });
    }
    menu.add_caption("Format");
    for (label, format) in [
        ("EPUB", FormatFilter::Epub),
        ("PDF", FormatFilter::Pdf),
        ("Comic", FormatFilter::Comic),
    ] {
        let checked = model.filter_format.contains(&format);
        let s = sender.clone();
        menu.add_check_item(label, checked, move |_| {
            s.input(AllBooksMsg::ToggleFormat(format));
        });
    }
    menu.add_separator();
    menu.add_submenu("Tag", tag_submenu(sender, model));
    menu.add_separator();
    let s = sender.clone();
    menu.add_destructive_item_with_count("Clear filters", model.filter_count(), move || {
        s.input(AllBooksMsg::ClearFilters);
    });
    menu
}

/// The Tag submenu: a find field over the tick-circle tag rows,
/// scrolling under decision 90's 48px fade.
fn tag_submenu(sender: &ComponentSender<AllBooksModel>, model: &AllBooksModel) -> MenuPopover {
    let sub = menu_popover(MenuWidth::Tools);
    let tags = model.service.tags().tags;
    let rows = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let build_rows = {
        let rows = rows.clone();
        let tags = tags.clone();
        let picked = model.filter_tags.clone();
        let sender = sender.clone();
        move |want: &str| {
            while let Some(child) = rows.first_child() {
                rows.remove(&child);
            }
            let want = want.trim().to_lowercase();
            for (tag, count) in tags.iter() {
                if !want.is_empty() && !tag.to_lowercase().contains(&want) {
                    continue;
                }
                let checked = picked.contains(tag);
                let s = sender.clone();
                let t = tag.clone();
                rows.append(&check_row_with_count(tag, *count as usize, checked, move |_| {
                    s.input(AllBooksMsg::ToggleTag(t.clone()));
                }));
            }
        }
    };
    build_rows("");

    let entry = gtk::Entry::new();
    entry.add_css_class("kalam-ui-menu-tagfind");
    entry.set_placeholder_text(Some("Find a tag"));
    {
        let build = build_rows;
        entry.connect_changed(move |entry| {
            build(entry.text().as_ref());
        });
    }
    sub.list().append(&entry);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_max_content_height(280);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_child(Some(&rows));
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scrolled));
    let fade = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    fade.add_css_class("kalam-menu-fade");
    fade.set_valign(gtk::Align::End);
    fade.set_can_target(false);
    overlay.add_overlay(&fade);
    sub.list().append(&overlay);
    sub
}

/// One tick-circle row for the tag submenu, where the rows rebuild
/// under the find field and cannot be plain menu items.
fn check_row_with_count(
    label: &str,
    count: usize,
    checked: bool,
    on_toggle: impl Fn(bool) + 'static,
) -> gtk::Button {
    use crate::widgets::chip::count_badge;
    let tick = crate::widgets::menu::check_tick(checked);
    let state = std::rc::Rc::new(std::cell::Cell::new(checked));
    let button = gtk::Button::new();
    button.add_css_class("kalam-ui-menu-item");
    button.set_hexpand(true);
    button.set_halign(gtk::Align::Fill);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.append(&tick);
    let text = gtk::Label::new(Some(label));
    text.add_css_class("kalam-ui-menu-item-label");
    text.set_halign(gtk::Align::Start);
    text.set_hexpand(true);
    text.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&text);
    content.append(&count_badge(count));
    button.set_child(Some(&content));
    button.connect_clicked(move |_| {
        let next = !state.get();
        state.set(next);
        if next {
            tick.add_css_class("checked");
        } else {
            tick.remove_css_class("checked");
        }
        on_toggle(next);
    });
    button
}

/// Decision 169's syntax card: a `card` popover, 360 wide with 20 of
/// padding, anchored under the ? at the field's right end.
fn help_popover() -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.add_css_class("kalam-ui-menu");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_halign(gtk::Align::End);
    popover.set_autohide(true);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("kalam-help-card");
    card.set_size_request(348, -1);
    let title = gtk::Label::new(Some("Search syntax"));
    title.add_css_class("kalam-ui-state-heading");
    title.set_halign(gtk::Align::Start);
    card.append(&title);
    for (op, desc) in [
        ("tag:fantasy", "books carrying the tag"),
        ("author:herbert", "by author, any part of the name"),
        (
            "status:unread",
            "unread, reading or finished",
        ),
        ("rating:>=4", "your rating, in stars out of five"),
        ("\"the night\"", "that exact phrase"),
    ] {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.add_css_class("kalam-help-row");
        let op_label = gtk::Label::new(Some(op));
        op_label.add_css_class("kalam-help-op");
        op_label.set_halign(gtk::Align::Start);
        op_label.set_size_request(110, -1);
        row.append(&op_label);
        let desc_label = gtk::Label::new(Some(desc));
        desc_label.add_css_class("kalam-meta-count");
        desc_label.set_halign(gtk::Align::Start);
        desc_label.set_wrap(true);
        desc_label.set_hexpand(true);
        row.append(&desc_label);
        card.append(&row);
    }
    let closing = gtk::Label::new(Some(
        "Words without a prefix search titles, authors and book text.",
    ));
    closing.add_css_class("kalam-meta-count");
    closing.add_css_class("kalam-help-row");
    closing.set_halign(gtk::Align::Start);
    closing.set_wrap(true);
    card.append(&closing);

    popover.set_child(Some(&card));
    popover
}

/// Rebuild the filter popover after a pick changed elsewhere — a
/// chip's ×, Clear filters — but never while it stands open: the
/// rows keep their own ticks, and swapping the popover would close
/// it mid-pick.
fn refresh_filter_menu(
    widgets: &AllBooksModelWidgets,
    sender: &ComponentSender<AllBooksModel>,
    model: &AllBooksModel,
) {
    if let Some(open) = widgets.filter_btn.popover() {
        if open.is_visible() {
            return;
        }
    }
    widgets
        .filter_btn
        .set_popover(Some(&filter_menu(sender, model).popover()));
}

/// The active filters as chips with an ×, in the toolbar row beside
/// the Filter pill (decision 168, B67). Shelves never stand here —
/// a place is not a filter — and clearing lives on each chip's own
/// × and in the filter menu's Clear filters row.
fn rebuild_chips(row: &gtk::Box, model: &AllBooksModel, sender: &ComponentSender<AllBooksModel>) {
    while let Some(child) = row.first_child() {
        row.remove(&child);
    }
    if model.filter_count() == 0 {
        return;
    }
    for status in model.filter_status.clone() {
        let label = match status {
            StatusFilter::Unread => "Unread",
            StatusFilter::Reading => "In progress",
            StatusFilter::Finished => "Finished",
        };
        let s = sender.clone();
        row.append(&filter_chip(
            &format!("{label} ×"),
            true,
            ChipSize::Standard,
            move |on| {
                if !on {
                    s.input(AllBooksMsg::ToggleStatus(status));
                }
            },
        ));
    }
    for format in model.filter_format.clone() {
        let label = match format {
            FormatFilter::Epub => "EPUB",
            FormatFilter::Pdf => "PDF",
            FormatFilter::Comic => "Comic",
        };
        let s = sender.clone();
        row.append(&filter_chip(
            &format!("{label} ×"),
            true,
            ChipSize::Standard,
            move |on| {
                if !on {
                    s.input(AllBooksMsg::ToggleFormat(format));
                }
            },
        ));
    }
    for tag in model.filter_tags.clone() {
        let s = sender.clone();
        let t = tag.clone();
        row.append(&filter_chip(
            &format!("{tag} ×"),
            true,
            ChipSize::Standard,
            move |on| {
                if !on {
                    s.input(AllBooksMsg::ToggleTag(t.clone()));
                }
            },
        ));
    }
}

/// Decision 169's indexing line: a quiet notice with the count and
/// the button that starts or restarts the index. It never reads as
/// an error, and it stands empty while there is nothing to say.
fn rebuild_index_notice(
    row: &gtk::Box,
    model: &AllBooksModel,
    sender: &ComponentSender<AllBooksModel>,
) {
    while let Some(child) = row.first_child() {
        row.remove(&child);
    }
    let st = &model.index_status;
    let text = if model.indexing {
        "Indexing book text in the background…".to_string()
    } else if st.indexed_books < st.total_books {
        format!(
            "{} of {} books indexed for search · {} still to go",
            st.indexed_books,
            st.total_books,
            st.total_books.saturating_sub(st.indexed_books)
        )
    } else {
        format!(
            "Book text index ready · {} words searchable",
            st.total_words
        )
    };
    let label = gtk::Label::new(Some(&text));
    label.add_css_class("kalam-meta-count");
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    row.append(&label);
    if model.indexing {
        let spinner = gtk::Spinner::new();
        spinner.start();
        row.append(&spinner);
    } else if st.indexed_books < st.total_books {
        let s = sender.clone();
        let go = gtk::Button::with_label("Index now");
        go.add_css_class("kalam-ghost-btn");
        go.connect_clicked(move |_| s.input(AllBooksMsg::TriggerIndexLibrary));
        row.append(&go);
    } else {
        let s = sender.clone();
        let again = gtk::Button::with_label("Reindex");
        again.add_css_class("kalam-ghost-btn");
        again.connect_clicked(move |_| s.input(AllBooksMsg::TriggerReindexLibrary));
        row.append(&again);
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_list(
    list: &gtk::Box,
    books: &[Book],
    query: &str,
    selection_mode: bool,
    selected_books: &HashSet<i64>,
    group: GroupBy,
    sender: &ComponentSender<AllBooksModel>,
    geo: GridGeo,
    loading: bool,
    view: ViewMode,
    cols: &ListCols,
    sort: LibrarySort,
    asc: bool,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    // §48: while the first query runs the grid stands as skeleton
    // cards in its own geometry, not as a blank page or a false
    // "your library is empty".
    if loading && books.is_empty() {
        list.append(&build_skeleton_grid(geo));
        return;
    }

    if books.is_empty() {
        let query = query.trim();
        let message = if query.is_empty() {
            "Your library is empty.\nClick “+ Import EPUB” to add books.".to_string()
        } else {
            format!("No books match “{query}”.\nTry another search, or clear it to see everything.")
        };
        let empty = gtk::Label::new(Some(&message));
        empty.add_css_class("kalam-placeholder");
        empty.set_wrap(true);
        list.append(&empty);
        return;
    }

    // §50: the list face. One header, then 64px rows; grouped, the
    // headings stand over their own runs of rows exactly as they
    // stand over their grids.
    if view == ViewMode::List {
        // The list face's own proof line for CI's navigation check:
        // grid_build belongs to build_book_grid, so a list-only frame
        // had nothing to show the page really rendered (§50, B71).
        crate::timing::note("list_build", books.len());
        list.append(&list_header(cols, sort, asc, selection_mode, sender));
        if group != GroupBy::None {
            for (key, items) in group_books(books, group) {
                let head = gtk::Label::new(Some(&format!("{} · {}", key, items.len())));
                head.add_css_class("kalam-group-head");
                head.set_halign(gtk::Align::Start);
                list.append(&head);
                build_list_rows(list, &items, cols, selection_mode, selected_books, sender);
            }
            return;
        }
        build_list_rows(list, books, cols, selection_mode, selected_books, sender);
        return;
    }

    // Decision 167: groups are headings over their own grids, cards
    // inside a group following the sort.
    if group != GroupBy::None {
        for (key, items) in group_books(books, group) {
            let head = gtk::Label::new(Some(&format!("{} · {}", key, items.len())));
            head.add_css_class("kalam-group-head");
            head.set_halign(gtk::Align::Start);
            list.append(&head);
            build_into(list, &items, selection_mode, selected_books, sender, geo);
        }
        return;
    }
    build_into(list, books, selection_mode, selected_books, sender, geo);
}

/// One grid of books into the list box, selectable or not.
fn build_into(
    list: &gtk::Box,
    books: &[Book],
    selection_mode: bool,
    selected_books: &HashSet<i64>,
    sender: &ComponentSender<AllBooksModel>,
    geo: GridGeo,
) {
    let s = sender.clone();
    let s2 = sender.clone();

    if selection_mode {
        let sel_set = selected_books.clone();
        let grid = build_book_grid_selectable(
            books,
            geo,
            move |id| sel_set.contains(&id),
            move |id| {
                s.input(AllBooksMsg::ToggleSelectBook(id));
            },
            move |id| {
                s2.input(AllBooksMsg::ToggleSelectBook(id));
            },
        );
        list.append(&grid);
    } else {
        let comics_map: std::collections::HashMap<i64, Option<String>> = books
            .iter()
            .filter(|b| {
                matches!(
                    b.format,
                    crate::models::BookFormat::Cbz | crate::models::BookFormat::Cbr
                )
            })
            .map(|b| (b.id, b.series.clone()))
            .collect();
        let cm_rc = std::rc::Rc::new(comics_map);
        let cm = cm_rc.clone();
        let grid = build_book_grid(
            books,
            geo,
            move |id| {
                if let Some(Some(ser)) = cm.get(&id) {
                    s.output(AllBooksOut::ComicSeries {
                        series_name: ser.clone(),
                    })
                    .ok();
                    return;
                }
                s.output(AllBooksOut::OpenBook { book_id: id }).ok();
            },
            move |id| {
                s2.output(AllBooksOut::OpenBookDialog { book_id: id }).ok();
            },
        );
        list.append(&grid);
    }
}

/// Build one table row per selected card.
///
/// A comic is a single card on the grid but several chapters underneath, and
/// `delete_book_keeping` is series-scoped for comics — one row, one tick, and
/// the whole series follows it. The row says so, because "one book" on screen
/// is really twelve files being deleted.
fn choice_rows(catalog: &Catalog, ids: &[i64]) -> Vec<ChoiceRow> {
    ids.iter()
        .filter_map(|id| {
            let book = catalog.get_book(*id).ok().flatten()?;
            let covers = catalog.delete_scope_count(&[*id]);
            let authors = book.authors.trim();
            let detail = if covers > 1 {
                // Inside this branch the count is at least two, so the plural
                // is the only form that can ever be printed.
                let chapters = format!("{covers} chapters");
                if authors.is_empty() {
                    chapters
                } else {
                    format!("{authors} · {chapters}")
                }
            } else {
                authors.to_string()
            };
            Some(ChoiceRow {
                id: *id,
                title: book.title.clone(),
                detail,
                // Everything starts ticked. Deleting has always kept the
                // reading data, so the table must not change that by default.
                initial: ReadingKinds::ALL,
            })
        })
        .collect()
}

fn append_content_results(
    list: &gtk::Box,
    model: &AllBooksModel,
    sender: &ComponentSender<AllBooksModel>,
) {
    let summary_lbl = gtk::Label::new(Some(&format!(
        "Found {} match{} across {} book{} ({} ms)",
        model.content_total_matches,
        if model.content_total_matches == 1 {
            ""
        } else {
            "es"
        },
        model.content_total_books,
        if model.content_total_books == 1 {
            ""
        } else {
            "s"
        },
        model.content_duration_ms,
    )));
    summary_lbl.add_css_class("kalam-muted");
    summary_lbl.set_halign(gtk::Align::Start);
    summary_lbl.set_margin_bottom(12);
    list.append(&summary_lbl);

    for res in &model.content_results {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card.add_css_class("kalam-card");
        card.set_margin_bottom(12);

        // Header row: Cover + Title/Author/Match count + Action buttons
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        header.set_valign(gtk::Align::Center);

        // Cover
        let pic = gtk::Picture::new();
        pic.set_can_shrink(true);
        pic.set_size_request(48, 70);
        if let Some(ref cover_path) = res.book.cover_path {
            if cover_path.exists() {
                pic.set_filename(Some(cover_path));
            }
        }
        header.append(&pic);

        // Info
        let info = gtk::Box::new(gtk::Orientation::Vertical, 4);
        info.set_hexpand(true);
        let title_lbl = gtk::Label::new(Some(&res.book.title));
        title_lbl.add_css_class("kalam-card-title");
        title_lbl.set_halign(gtk::Align::Start);
        title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);

        let author_lbl = gtk::Label::new(Some(&res.book.authors));
        author_lbl.add_css_class("kalam-card-meta");
        author_lbl.set_halign(gtk::Align::Start);

        let badge_lbl = gtk::Label::new(Some(&format!(
            "{} match{}",
            res.total_matches,
            if res.total_matches == 1 { "" } else { "es" },
        )));
        badge_lbl.add_css_class("kalam-card-badge");
        badge_lbl.set_halign(gtk::Align::Start);

        info.append(&title_lbl);
        info.append(&author_lbl);
        info.append(&badge_lbl);
        header.append(&info);

        // Actions: [ Read ] and [ Details ]
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_valign(gtk::Align::Center);

        let read_btn = gtk::Button::with_label("Read Book");
        read_btn.add_css_class("kalam-primary-btn");
        let b_id = res.book.id;
        let s = sender.clone();
        read_btn.connect_clicked(move |_| {
            s.output(AllBooksOut::OpenReader {
                book_id: b_id,
                chapter: None,
            })
            .ok();
        });
        actions.append(&read_btn);

        let details_btn = gtk::Button::with_label("Details");
        details_btn.add_css_class("kalam-secondary-btn");
        let s_det = sender.clone();
        details_btn.connect_clicked(move |_| {
            s_det.output(AllBooksOut::OpenBook { book_id: b_id }).ok();
        });
        actions.append(&details_btn);

        header.append(&actions);
        card.append(&header);

        // Snippets container
        let snippets_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        snippets_box.set_margin_top(8);

        let is_expanded = model.expanded_books.contains(&res.book.id);
        let visible_matches = if is_expanded {
            &res.matches[..]
        } else {
            let cap = res.matches.len().min(3);
            &res.matches[..cap]
        };

        for m in visible_matches {
            let snip_btn = gtk::Button::new();
            snip_btn.add_css_class("kalam-search-snippet-row");
            snip_btn.set_has_frame(false);

            let content_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let ch_lbl = gtk::Label::new(Some(&m.chapter_title));
            ch_lbl.add_css_class("kalam-search-snippet-chapter");
            ch_lbl.set_halign(gtk::Align::Start);

            let txt_lbl = gtk::Label::new(None);
            txt_lbl.set_use_markup(true);
            txt_lbl.set_markup(&m.snippet);
            txt_lbl.add_css_class("kalam-search-snippet-text");
            txt_lbl.set_halign(gtk::Align::Start);
            txt_lbl.set_xalign(0.0);
            txt_lbl.set_wrap(true);

            content_box.append(&ch_lbl);
            content_box.append(&txt_lbl);
            snip_btn.set_child(Some(&content_box));

            let s_snip = sender.clone();
            let ch_idx = m.chapter_index;
            snip_btn.connect_clicked(move |_| {
                s_snip
                    .output(AllBooksOut::OpenReader {
                        book_id: b_id,
                        chapter: Some(ch_idx),
                    })
                    .ok();
            });
            snippets_box.append(&snip_btn);
        }
        card.append(&snippets_box);

        if res.matches.len() > 3 {
            let toggle_btn = gtk::Button::new();
            toggle_btn.add_css_class("kalam-secondary-btn");
            toggle_btn.set_halign(gtk::Align::Start);
            toggle_btn.set_margin_top(4);
            if is_expanded {
                toggle_btn.set_label("Show fewer matches ▲");
            } else {
                let more = res.matches.len() - 3;
                toggle_btn.set_label(&format!(
                    "Show {more} more match{} in this book ▼",
                    if more == 1 { "" } else { "es" }
                ));
            }
            let s_exp = sender.clone();
            toggle_btn.connect_clicked(move |_| {
                s_exp.input(AllBooksMsg::ToggleExpandBook(b_id));
            });
            card.append(&toggle_btn);
        }

        list.append(&card);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_import_reads_naturally() {
        let tally = ImportTally {
            imported: 3,
            last_title: "Dune".into(),
            ..Default::default()
        };
        assert_eq!(
            import_summary(&tally),
            "Import done — 3 added, 0 already in library, 0 failed. Last: Dune"
        );
    }

    #[test]
    fn restored_edits_are_called_out_but_only_when_there_were_some() {
        // The note exists so a book that comes back with its old title does
        // not look like the import ignored the file.
        let none = ImportTally {
            imported: 1,
            ..Default::default()
        };
        assert!(!import_summary(&none).contains("kept your earlier"));

        let some = ImportTally {
            imported: 1,
            restored: 1,
            ..Default::default()
        };
        assert!(import_summary(&some).contains("1 kept your earlier metadata edits."));
    }

    /// Reading data gets its own clause, and never borrows the metadata one.
    ///
    /// This is the regression that splitting the restore outcome was for: the
    /// summary used to say "kept your earlier metadata edits" for any restore at
    /// all, so a book that came back with only its highlights was described as
    /// having kept edits nobody had made.
    #[test]
    fn a_restore_of_reading_data_does_not_claim_metadata_edits() {
        let reading_only = ImportTally {
            imported: 1,
            restored_books: vec![RestoredBook {
                id: 1,
                title: "Dune".to_string(),
                authors: "Frank Herbert".to_string(),
            }],
            ..Default::default()
        };
        let s = import_summary(&reading_only);
        assert!(
            s.contains("1 came back with your notes and marks."),
            "the reading clause is missing: {s}"
        );
        assert!(
            !s.contains("metadata edits"),
            "a highlights-only restore claimed metadata edits: {s}"
        );

        // And the two facts coexist without either swallowing the other.
        let both = ImportTally {
            imported: 2,
            restored: 1,
            restored_books: vec![
                RestoredBook {
                    id: 1,
                    title: "Dune".to_string(),
                    authors: "Frank Herbert".to_string(),
                },
                RestoredBook {
                    id: 2,
                    title: "Neuromancer".to_string(),
                    authors: "William Gibson".to_string(),
                },
            ],
            ..Default::default()
        };
        let s = import_summary(&both);
        assert!(s.contains("1 kept your earlier metadata edits."), "{s}");
        assert!(s.contains("2 came back with your notes and marks."), "{s}");
    }

    #[test]
    fn an_empty_title_leaves_off_the_last_clause() {
        // Every file failing means there is no title to report; the summary
        // should not trail off with a dangling "Last: ".
        let tally = ImportTally {
            errors: 2,
            ..Default::default()
        };
        let text = import_summary(&tally);
        assert!(text.ends_with("2 failed."), "got {text:?}");
        assert!(!text.contains("Last:"));
    }
}
