//! SQLite catalog access — P1 books + P2 progress + P3 annotations & dictionary.

use crate::models::{Book, BookFormat, ComicChapter, ComicSeries};
use crate::paths::{book_dir, catalog_db, ensure_data_dirs, resolve_library_file};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

mod annotations;
mod authors;
mod dictionaries;
mod editor;
mod history;
mod lookup_history;
mod metadata;
mod patches;
mod pdf_annotations;
mod prefs;
mod pronunciation;
mod reading_stash;
pub mod search;
mod series;
mod shelves;
mod stats;

mod tags;

pub use dictionaries::{
    EntryData, PhraseLookup, BUNDLED_ANTONYMS_NAME, BUNDLED_IDIOMS_NAME, BUNDLED_SYNONYMS_NAME,
    BUNDLED_WORDNET_NAME,
};
pub use editor::EditorVersion;
pub(crate) use series::heuristic_series_key;
pub use tags::BulkMetadataEdit;
// Only the engine's tests name `Sense` directly; keep it out of the non-test
// build so it is not an unused import.
#[cfg(test)]
pub use dictionaries::Sense;
pub use history::SessionRow;
pub use lookup_history::DictLookup;
#[allow(unused_imports)]
pub use pronunciation::pronunciation_for;
#[allow(unused_imports)]
pub use search::{
    build_search_sql, parse_search_query, FormatFilter, RatingOp, SearchFilter, ShelfFilter,
    StatusFilter,
};
pub use series::{
    remove_comic_series_cover, series_key, write_comic_series_cover, ComicSeriesEdit,
    ComicSeriesMetadataPatch, ComicSeriesUpdateOutcome, SeriesWork,
};

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("content search: {0}")]
    ContentSearch(String),
    #[error("ocr cache: {0}")]
    OcrCache(String),
    #[error("pdf annotation: {0}")]
    PdfAnnotation(String),
    /// A rejected author edit/merge. The message is written for the
    /// person who asked for the change, so it is shown as-is.
    #[error("{0}")]
    Author(String),
    /// A rejected comic-series edit or metadata application, likewise
    /// written for the person who asked for the change.
    #[error("{0}")]
    ComicSeries(String),
}

pub type Result<T> = std::result::Result<T, DbError>;

/// Bumped whenever `migrate()` learns new tables/columns.
/// v3 = P3 annotations & dictionary · v4 = P4 shelves, lists, history, sessions
/// · v5 = ratings + reading goals · v6 = publisher/published/series index
/// · v7 = remembered metadata edits, keyed by file hash · v8 = reader bookmarks
/// · v9 = cached author profiles and aliases · v10 = series cache (Open Library)
/// · v11 = dictionary headword key (fold_key) + idx_dict_entries_key
/// · v12 = dictionary priority + combined_words merged store
/// · v13 = saved_words.known (review status for vocabulary tools)
/// · v14 = dict_lookups (append-only lookup history, Phase 10)
/// · v15 = book_content_fts (SQLite FTS5 virtual table for library-wide deep search) + book_search_index_status
/// · v16 = page_ocr_cache (persistent per-page OCR results keyed by file fingerprint)
/// · v17 = purge comic bubble-OCR rows from page_ocr_cache (feature removed in 2.17;
///          the table itself stays because scanned-PDF OCR still uses it)
/// · v18 = legacy EPUB edit-patch rows (retained for sidecar compatibility)
/// · v19 = the "underline" highlight *colour* retires into the underline
///          *style* (decision 28): colour='underline' rows become
///          style='underline' in the default yellow
/// · v20 = stable PDF page identities and page-anchored drawing objects
///          (decisions 66, 69 and 72)
/// · v21 = hand-edited author fields, locked against metadata refresh
///          (decisions 48 and 112)
/// · v22 = fetched comic-series metadata, its source link and cover,
///          and hand-edited field locks (decisions 46 and 48)
/// · v23 = saved words become one dictionary entry per word rather than one
///          per book, so the word column gains its uniqueness rule
pub const SCHEMA_VERSION: i64 = 23;

/// The process-wide library handle: one connection behind one lock.
///
/// The lock is a safety requirement, not a scheduling policy. A SQLite
/// connection cannot cross threads, so something has to serialise access, and
/// a mutex is the smallest thing that does. This comment used to say that the
/// app is single-threaded for the UI and that imports run there too — true in
/// the P1 era, and the reason no ordering rule seemed worth writing down.
/// Roadmap 1.2 ("move blocking SQLite off the UI thread", done 2026-09-19)
/// retired that assumption, and `docs/WORKING.md` made it a standing rule:
/// catalog queries go to `tasks.rs` workers. From then on the screen and its
/// workers shared this lock with nobody in charge of it. Linux hands an unfair
/// mutex to whoever asks next, so two housekeeping jobs asking a hundred times
/// each could keep the screen out for half a second — pitfalls §105 sighted
/// that queue and fixed the slow query in front of it, §109 measured the queue
/// itself once there was an instrument able to.
///
/// The rule now is that the screen goes first, and it lives in
/// [`crate::lockwatch`]: [`Catalog::conn`] raises a flag before it blocks, a
/// worker about to take the lock gives way two milliseconds at a time while
/// that flag is set, capped at 50 ms per attempt so a stuck flag can slow the
/// library down but never stop it. Build-decisions B20 records the ruling and
/// what was deliberately not adopted instead.
///
/// Two consequences worth knowing at a call site. The flag makes the ordering
/// fair; it does not make holding fast, so a long UI-thread hold still freezes
/// the screen — it just no longer starves the workers queued behind it as
/// well. And `PRAGMA busy_timeout` can never help a waiter here: SQLite's own
/// patience sits behind this mutex, so a thread stuck in front of the lock
/// never reaches the lock SQLite is guarding.
pub struct Catalog {
    conn: Mutex<Connection>,
    /// `library_stats()` runs ~20 aggregates and is called on Home, the
    /// Library dashboard and Analytics. The result is memoised against
    /// SQLite's total_changes() counter: any write anywhere bumps it, so the
    /// cache cannot go stale and no write path has to remember to clear it.
    stats_cache: Mutex<Option<(i64, LibraryStats)>>,
    /// Set while restoring remembered metadata.
    ///
    /// restore_overrides applies the saved values through the normal edit
    /// path, which re-stashes as it goes — and at that moment the book still
    /// has its freshly-imported cover, so the stash was being overwritten with
    /// the EPUB default before the real cover could be copied back.
    restoring: std::sync::atomic::AtomicBool,
    /// Rows written by **reading activity** (progress saves, session
    /// telemetry, mark-book-opened) — the writes that happen because you read
    /// a book, none of which add, remove or retitle anything. Subtracted from
    /// `total_changes()` by [`Catalog::page_cache_token`] so a reading session
    /// does not evict the app's page cache. See that method for the contract.
    activity_rows: std::sync::atomic::AtomicI64,
}

// ---------------------------------------------------------------------------
// Domain structs for P3
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[allow(dead_code)] // model mirrors the row; several fields below are not yet surfaced
pub struct Annotation {
    pub id: i64,
    pub book_id: i64,
    pub kind: String, // highlight | quote | note
    pub chapter_index: i64,
    pub start_path: String,
    pub start_offset: i64,
    pub end_path: String,
    pub end_offset: i64,
    pub color: String,
    pub style: String,
    pub text_excerpt: String,
    pub note: String,
    pub cfi: Option<String>,
    pub created_at: String,
    #[allow(dead_code)] // written on update; no edited-at stamp is shown yet
    pub updated_at: String,
}

/// A legacy EPUB edit record retained so old database rows can continue to
/// round-trip through sidecars. The EPUB editor and all apply/render paths
/// have been removed; this record is not acted on by the current app.
#[derive(Debug, Clone)]
pub struct PatchRecord {
    pub id: i64,
    pub book_id: i64,
    /// `text` today; whole-file (raw mode) and structural kinds are later
    /// Phase 6 steps — the column is ready so they need no migration.
    pub kind: String,
    /// The entry's container path, e.g. `text/chapter3.xhtml`.
    pub href: String,
    pub chapter_index: i64,
    /// What to find, in source space (entity-escaped DOM text).
    pub find_text: String,
    pub replace_text: String,
    /// Anchor text around the find, disambiguating repeated words — the
    /// same find-again-by-context idea as the locator quote layer.
    pub context_before: String,
    pub context_after: String,
    /// Legacy source label from the removed editor.
    pub source: String,
    /// The whole-file guard (kind `file`): the entry's SHA-256 when the
    /// raw-mode edit was made, hex. Empty for the find/replace kinds —
    /// their find text is their own guard.
    pub before_hash: String,
    /// The historical status stored by the removed editor.
    pub status: String,
    pub created_at: String,
    pub applied_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SavedWord {
    pub id: i64,
    pub word: String,
    pub definition: String,
    pub dict_name: Option<String>,
    pub book_id: Option<i64>,
    pub chapter_index: Option<i64>,
    pub context_text: Option<String>,
    pub created_at: String,
    /// Phase 7: review status — true once the word is marked as known.
    pub known: bool,
}

/// A saved word queued for spaced-repetition review (roadmap #5).
pub struct ReviewCard {
    pub id: i64,
    pub word: String,
    pub definition: String,
}

/// Current unix time in seconds, for the SRS schedule.
fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Book identity attached to a saved quote — the library dashboard renders
/// cover, book and author per quote card.
#[derive(Debug, Clone)]
pub struct QuoteRef {
    pub title: String,
    pub author: String,
    pub cover_path: Option<PathBuf>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReadingBookmark {
    pub id: i64,
    #[allow(dead_code)] // bookmarks load per-book, so the id is never read back
    pub book_id: i64,
    pub chapter_index: i64,
    pub fraction: f64,
    pub label: String,
    #[allow(dead_code)] // kept for future date sorting; not displayed
    pub created_at: String,
}

/// One physical PDF page's durable identity (decisions 69 and 72).
///
/// Page-bound drawing objects name the page they live on by `page_id`;
/// `position` is only that page's current place in the file (1-based).
/// A later page edit can move positions without moving the objects off
/// the pages they were drawn on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PdfPageIdentity {
    pub page_id: String,
    pub position: usize,
}

/// The geometry of one object drawn on a PDF page, in source-page
/// points. The JSON stored in SQLite is this enum verbatim, so a new
/// object kind is a new variant rather than a schema change.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PdfDrawingGeometry {
    Stroke {
        /// `pen` or `highlighter` (decision 66).
        tool: String,
        points: Vec<(f32, f32)>,
    },
    Shape {
        /// `rectangle`, `ellipse`, `line` or `arrow`.
        shape: String,
        start: (f32, f32),
        end: (f32, f32),
        filled: bool,
    },
    Text {
        /// `(x, y, width, height)` in source-page points.
        rect: (f32, f32, f32, f32),
        text: String,
        /// `s`, `m` or `l`.
        size: String,
        paper_background: bool,
    },
    Sticky {
        point: (f32, f32),
        text: String,
    },
}

impl PdfDrawingGeometry {
    /// The stored `kind` column's value for this geometry.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Stroke { tool, .. } if tool == "highlighter" => "highlighter",
            Self::Stroke { .. } => "pen",
            Self::Shape { .. } => "shape",
            Self::Text { .. } => "text",
            Self::Sticky { .. } => "sticky",
        }
    }

    /// Move the whole object by a source-space delta.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Self::Stroke { points, .. } => {
                for point in points {
                    point.0 += dx;
                    point.1 += dy;
                }
            }
            Self::Shape { start, end, .. } => {
                start.0 += dx;
                start.1 += dy;
                end.0 += dx;
                end.1 += dy;
            }
            Self::Text { rect, .. } => {
                rect.0 += dx;
                rect.1 += dy;
            }
            Self::Sticky { point, .. } => {
                point.0 += dx;
                point.1 += dy;
            }
        }
    }

    /// Turn the whole object with its page (decision 69), in the
    /// page's old displayed space of `page_width` × `page_height`
    /// points. A clockwise quarter turn is the same mapping the
    /// reader's own view rotation uses to carry a source point to
    /// the screen, so a stroke stays over the words it was drawn
    /// on after the file's `/Rotate` catches up with it.
    ///
    /// A text box keeps only its new axis-aligned home: its words
    /// are re-set upright in the page's new orientation when they
    /// are next painted, exactly as they would be had the page
    /// always stood that way.
    pub fn rotate_clockwise(&mut self, degrees: i32, page_width: f32, page_height: f32) {
        if page_width <= 0.0 || page_height <= 0.0 {
            return;
        }
        let turn = |point: (f32, f32)| match degrees.rem_euclid(360) {
            90 => (page_height - point.1, point.0),
            180 => (page_width - point.0, page_height - point.1),
            270 => (point.1, page_width - point.0),
            _ => point,
        };
        match self {
            Self::Stroke { points, .. } => {
                for point in points {
                    *point = turn(*point);
                }
            }
            Self::Shape { start, end, .. } => {
                *start = turn(*start);
                *end = turn(*end);
            }
            Self::Text { rect, .. } => {
                let corners = [
                    turn((rect.0, rect.1)),
                    turn((rect.0 + rect.2, rect.1)),
                    turn((rect.0, rect.1 + rect.3)),
                    turn((rect.0 + rect.2, rect.1 + rect.3)),
                ];
                let min_x = corners.iter().map(|p| p.0).fold(f32::MAX, f32::min);
                let min_y = corners.iter().map(|p| p.1).fold(f32::MAX, f32::min);
                let max_x = corners.iter().map(|p| p.0).fold(f32::MIN, f32::max);
                let max_y = corners.iter().map(|p| p.1).fold(f32::MIN, f32::max);
                *rect = (min_x, min_y, max_x - min_x, max_y - min_y);
            }
            Self::Sticky { point, .. } => {
                *point = turn(*point);
            }
        }
    }
}

/// One saved PDF drawing object. Colour names are the five highlight
/// hues plus `ink` (decision 67); width and geometry are source-page
/// points, never display pixels.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PdfDrawing {
    pub id: i64,
    pub book_id: i64,
    pub page_id: String,
    pub color: String,
    pub opacity: f64,
    pub width_pts: f64,
    pub geometry: PdfDrawingGeometry,
    pub created_at: String,
    #[allow(dead_code)] // written on update; no edited-at stamp is shown yet
    pub updated_at: String,
}

/// How much of the reader's own work sits on a set of PDF pages.
/// The delete prompt (decision 69) is only owed when this is not
/// empty, and its copy names these counts — so they are kept by
/// kind rather than summed into one vague "annotations".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PdfPageBoundCounts {
    pub highlights: usize,
    pub quotes: usize,
    pub notes: usize,
    pub drawings: usize,
    pub bookmarks: usize,
}

impl PdfPageBoundCounts {
    pub fn is_empty(&self) -> bool {
        self.highlights == 0
            && self.quotes == 0
            && self.notes == 0
            && self.drawings == 0
            && self.bookmarks == 0
    }
}

/// One surviving page whose drawings must turn with it when a
/// page edit is applied: the page's identity, its size in the
/// orientation the drawings were made against, and the staged
/// clockwise turn.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPageRotationRewrite {
    pub page_id: String,
    pub page_width: f32,
    pub page_height: f32,
    pub clockwise_degrees: i32,
}

/// Everything the catalog rewrites when a PDF page edit lands:
/// the book's pages named by identity in their new order (a name
/// the book does not have yet is an inserted page; a name it has
/// that is missing here is a deleted one), and the turns its
/// surviving pages' drawings must make.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPageEditRewrite {
    pub ordered_page_ids: Vec<String>,
    pub rotations: Vec<PdfPageRotationRewrite>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct AuthorWork {
    pub title: String,
    pub first_publish_year: Option<i64>,
    pub subjects: Vec<String>,
    pub cover_id: Option<i64>,
    #[serde(default)]
    pub cover_file: Option<String>,
    pub work_key: String,
    #[serde(default)]
    pub series_key: String,
    #[serde(default)]
    pub series_name: String,
    #[serde(default)]
    pub series_position: String,
    #[serde(default)]
    pub rating_average: Option<f32>,
    #[serde(default)]
    pub rating_count: i64,
}

#[derive(Debug, Clone, Default)]
pub struct AuthorProfile {
    #[allow(dead_code)] // authors are keyed by name; the row id is unused
    pub id: i64,
    pub canonical_name: String,
    pub sort_name: String,
    pub normalized_name: String,
    pub bio: String,
    pub birth_date: String,
    pub death_date: String,
    pub top_work: String,
    pub top_subjects: Vec<String>,
    pub openlibrary_key: String,
    pub photo_file: Option<String>,
    pub photo_path: Option<PathBuf>,
    pub work_count: i64,
    pub works: Vec<AuthorWork>,
    pub aliases: Vec<String>,
    pub fetched_at: String,
    pub source_url: String,
    /// Profile fields the reader edited by hand. A later metadata fetch
    /// keeps these values instead of replacing them (decision 48). The
    /// strings are the `AUTHOR_FIELD_*` constants below.
    pub manual_fields: Vec<String>,
}

/// Names recorded in [`AuthorProfile::manual_fields`].
pub const AUTHOR_FIELD_NAME: &str = "name";
pub const AUTHOR_FIELD_SORT_NAME: &str = "sort_name";
pub const AUTHOR_FIELD_BIO: &str = "bio";
pub const AUTHOR_FIELD_BIRTH_DATE: &str = "birth_date";
pub const AUTHOR_FIELD_DEATH_DATE: &str = "death_date";
pub const AUTHOR_FIELD_ALIASES: &str = "aliases";
pub const AUTHOR_FIELD_PHOTO: &str = "photo";

/// What an Edit author save should do with the portrait. `Replace`
/// carries a file name inside the authors directory; the service layer
/// writes the image there before the catalog transaction begins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AuthorPhotoEdit {
    #[default]
    Keep,
    Remove,
    Replace(String),
}

/// The editable author fields, as one value so the rename, the profile
/// rewrite and the field locks are decided together in one transaction.
#[derive(Debug, Clone, Default)]
pub struct AuthorEdit {
    pub name: String,
    pub sort_name: String,
    pub bio: String,
    pub birth_date: String,
    pub death_date: String,
    pub aliases: Vec<String>,
    pub photo: AuthorPhotoEdit,
}

/// The result of an author edit or merge: the name the author page
/// should show now, and how many book rows were rewritten to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorEditOutcome {
    pub name: String,
    pub books_updated: usize,
}

#[derive(Debug, Clone)]
pub struct Dictionary {
    #[allow(dead_code)] // lookups go by name; the id is internal
    pub id: i64,
    pub name: String,
    pub lang: Option<String>,
    pub entry_count: i64,
    #[allow(dead_code)] // bookkeeping column; not displayed
    pub added_at: String,
    /// Merged-store priority (schema v12): lower numbers speak first.
    #[allow(dead_code)]
    // the merged store orders by priority in SQL; the field mirrors the column
    pub priority: i64,
}

#[derive(Debug, Clone)]
pub struct DictEntry {
    #[allow(dead_code)] // entries are addressed by word; the id is internal
    pub id: i64,
    #[allow(dead_code)] // the word->dict join happens in SQL; not read in Rust
    pub dict_id: i64,
    pub word: String,
    pub definition: String,
}

// ---------------------------------------------------------------------------
// Domain structs for P4
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfKind {
    Manual,
    Smart,
}

impl ShelfKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ShelfKind::Manual => "manual",
            ShelfKind::Smart => "smart",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ShelfKind::Manual => "Manual",
            ShelfKind::Smart => "Smart",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "smart" => ShelfKind::Smart,
            _ => ShelfKind::Manual,
        }
    }
}

/// Which parts of a book's reading data a choice covers.
///
/// Five, not six, and both omissions are because the data does not work the
/// way the words suggest:
///
/// - **Notes are not separate.** A note is free text attached to a highlight or
///   a quote, not a row of its own, so it travels with the mark it was written
///   on. A "notes" checkbox could only mean "keep the highlight, throw away the
///   words I wrote on it".
/// - **Underlines are not separate.** They are highlights whose `style` is
///   `underline`, which is what schema v19 made of the old "underline" colour.
///   They count as highlights.
///
/// Shelf and reading-list placement is deliberately absent from the choice.
/// That is where a book lives rather than work done inside it, so it always
/// comes back and is never offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingKinds {
    /// Where you were in the book.
    pub position: bool,
    pub bookmarks: bool,
    /// Highlights, including the ones drawn as underlines.
    pub highlights: bool,
    pub quotes: bool,
    /// Ink on PDF pages: pen, highlighter, shapes, text boxes, sticky notes.
    pub ink: bool,
}

impl ReadingKinds {
    pub const ALL: Self = Self {
        position: true,
        bookmarks: true,
        highlights: true,
        quotes: true,
        ink: true,
    };

    pub const NONE: Self = Self {
        position: false,
        bookmarks: false,
        highlights: false,
        quotes: false,
        ink: false,
    };

    pub fn is_empty(&self) -> bool {
        *self == Self::NONE
    }

    pub fn is_all(&self) -> bool {
        *self == Self::ALL
    }

    /// The kinds this does not cover.
    ///
    /// The two questions this type answers run in opposite directions. Deleting
    /// asks what to keep, and clears nothing. An import has already put
    /// everything back, so its answer has to be turned around before it reaches
    /// the database: what the reader keeps is what must *not* be cleared. Both
    /// are the same five ticks, and neither caller should hand-write the
    /// inversion.
    pub fn complement(self) -> Self {
        Self {
            position: !self.position,
            bookmarks: !self.bookmarks,
            highlights: !self.highlights,
            quotes: !self.quotes,
            ink: !self.ink,
        }
    }

    /// Whether an annotation row of this `kind` is covered. Only `highlight`
    /// and `quote` are ever created — an unrecognised kind counts as a
    /// highlight, so a new kind lands somewhere sensible rather than nowhere.
    pub fn covers_annotation(&self, kind: &str) -> bool {
        match kind {
            "quote" => self.quotes,
            _ => self.highlights,
        }
    }
}

/// `Default` is `ALL`, not `NONE`. Everything was captured unconditionally
/// before this type existed, so a forgotten field must fail towards keeping
/// the reader's work rather than discarding it.
impl Default for ReadingKinds {
    fn default() -> Self {
        Self::ALL
    }
}

/// What a re-import brought back, split in two.
///
/// The halves are told to the reader differently: metadata edits are simply
/// re-applied and mentioned in passing, while reading data is something the
/// app asks about. One boolean could not carry that distinction, and reporting
/// "kept your earlier metadata edits" for a book that only came back with its
/// highlights would simply be untrue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RestoreOutcome {
    pub metadata: bool,
    pub reading: bool,
}

impl RestoreOutcome {
    #[allow(dead_code)] // used by tests now, and by the import dialog next
    pub fn any(&self) -> bool {
        self.metadata || self.reading
    }
}

/// What a clear actually removed, so the confirmation can say something true
/// rather than "done".
///
/// Highlights and quotes are counted apart because they are separate choices,
/// even though both live in the `annotations` table and are told apart only by
/// its `kind` column. `position` is a flag rather than a count: there is at
/// most one row per book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClearTally {
    pub position: bool,
    pub bookmarks: usize,
    pub highlights: usize,
    pub quotes: usize,
    pub ink: usize,
}

impl ClearTally {
    /// Total rows removed, counting the position row as one.
    pub fn total(&self) -> usize {
        self.bookmarks + self.highlights + self.quotes + self.ink + usize::from(self.position)
    }

    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }
}

/// One rescue copy of a book's reading data, as the settings panel lists it.
///
/// A copy is written when a book is deleted, filed under the file's
/// fingerprint, and put back if that same file is imported again. So the
/// normal state for a copy is orphaned: its book is gone from the library, and
/// the copy is the only thing left of the work done in it.
///
/// A copy can also belong to a book that is still there. A restore deliberately
/// does not prune the stash, so after a delete-and-reimport the book has its
/// data back *and* the copy is still filed — which is what makes a second
/// delete-and-reimport work. Both kinds are listed, because both are things the
/// reader may want to let go of.
///
/// Dropping a copy never destroys live data. It removes the safety net: after
/// it, deleting the book and importing it again starts clean.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StashEntry {
    /// The fingerprint the copy is filed under. This is the row's identity —
    /// an orphaned copy has no book id left to go by.
    pub file_hash: String,
    /// When the copy was last written.
    pub updated_at: String,
    /// The book this copy belongs to, when one is still in the library.
    pub book_id: Option<i64>,
    pub book_title: Option<String>,
    /// Whether that book is still waiting for the reader to say what to keep.
    /// Only meaningful alongside `book_id`.
    pub pending: bool,
    /// What the copy holds, counted the same way a clear counts, so one
    /// description serves both.
    pub contents: ClearTally,
    /// Whether the copy also holds shelf or reading-list placement. Those are
    /// always put back and never offered as a choice, so they are not in
    /// `contents` — but a copy holding only placement is not empty, and saying
    /// "nothing" about it would be a lie.
    pub placement: bool,
}

#[derive(Debug, Clone)]
pub struct Shelf {
    pub id: i64,
    pub name: String,
    pub kind: ShelfKind,
    pub description: String,
    /// JSON rule document; empty for manual shelves.
    pub rules: String,
    #[allow(dead_code)] // shelves render unsorted for now; ordering column retained
    pub position: i64,
    #[allow(dead_code)] // not displayed
    pub created_at: String,
    #[allow(dead_code)] // not displayed
    pub updated_at: String,
    /// Live count, filled in by `list_shelves`.
    pub book_count: usize,
}

impl Shelf {
    pub fn rule_set(&self) -> crate::shelf_rules::RuleSet {
        crate::shelf_rules::RuleSet::parse(&self.rules)
    }

    /// Card subtitle: rule summary for smart shelves, description otherwise.
    pub fn summary(&self) -> String {
        match self.kind {
            ShelfKind::Smart => self.rule_set().describe(),
            ShelfKind::Manual => {
                if self.description.trim().is_empty() {
                    "Hand-picked books".to_string()
                } else {
                    self.description.clone()
                }
            }
        }
    }
}

/// A row in the ordered to-be-read list.
#[derive(Debug, Clone)]
pub struct ReadingListEntry {
    pub book: Book,
    #[allow(dead_code)] // order comes from the query's ORDER BY; field mirrors the column
    pub position: i64,
    #[allow(dead_code)] // the list shows titles only; notes not surfaced yet
    pub note: String,
    #[allow(dead_code)] // not displayed
    pub added_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Opened,
    Finished,
    Unfinished,
    Imported,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Opened => "opened",
            EventKind::Finished => "finished",
            EventKind::Unfinished => "unfinished",
            EventKind::Imported => "imported",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EventKind::Opened => "Opened",
            EventKind::Finished => "Finished",
            EventKind::Unfinished => "Marked unread",
            EventKind::Imported => "Imported",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            EventKind::Opened => "document-open-recent-symbolic",
            EventKind::Finished => "object-select-symbolic",
            EventKind::Unfinished => "view-refresh-symbolic",
            EventKind::Imported => "list-add-symbolic",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "finished" => EventKind::Finished,
            "unfinished" => EventKind::Unfinished,
            "imported" => EventKind::Imported,
            _ => EventKind::Opened,
        }
    }
}

/// A history row joined with its book title for display.
#[derive(Debug, Clone)]
pub struct ReadingEvent {
    #[allow(dead_code)] // events are displayed, never edited; the id is unused
    pub id: i64,
    pub book_id: i64,
    pub kind: EventKind,
    pub at: String,
    pub detail: String,
    pub book_title: String,
    pub book_authors: String,
}

/// Aggregated numbers for the Analytics page.
#[derive(Debug, Clone, Default)]
pub struct LibraryStats {
    pub total_books: i64,
    pub finished: i64,
    pub reading: i64,
    pub unread: i64,
    pub highlights: i64,
    pub quotes: i64,
    pub saved_words: i64,
    pub shelves: i64,
    pub reading_list: i64,
    pub total_seconds: i64,
    pub seconds_last_7: i64,
    pub seconds_last_30: i64,
    pub sessions: i64,
    pub finished_last_30: i64,
    pub added_last_30: i64,
    pub current_streak_days: i64,
    pub longest_streak_days: i64,
    /// Mean minutes per day across days that had any reading (last 30 days).
    pub avg_minutes_per_active_day: i64,
    /// (label, count) — newest month last.
    pub added_by_month: Vec<(String, i64)>,
    /// (label, seconds) — last 14 days, oldest first.
    pub minutes_by_day: Vec<(String, i64)>,
    pub top_tags: Vec<(String, i64)>,
    pub top_authors: Vec<(String, i64)>,
    pub most_read: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightColor {
    Yellow,
    Green,
    Blue,
    Pink,
    Orange,
    Underline,
}

impl HighlightColor {
    pub fn as_str(self) -> &'static str {
        match self {
            HighlightColor::Yellow => "yellow",
            HighlightColor::Green => "green",
            HighlightColor::Blue => "blue",
            HighlightColor::Pink => "pink",
            HighlightColor::Orange => "orange",
            HighlightColor::Underline => "underline",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "green" => HighlightColor::Green,
            "blue" => HighlightColor::Blue,
            "pink" | "rose" => HighlightColor::Pink,
            "orange" => HighlightColor::Orange,
            "underline" => HighlightColor::Underline,
            _ => HighlightColor::Yellow,
        }
    }

    pub const ALL: &'static [HighlightColor] = &[
        HighlightColor::Yellow,
        HighlightColor::Green,
        HighlightColor::Blue,
        HighlightColor::Pink,
        HighlightColor::Orange,
        HighlightColor::Underline,
    ];

    pub const SOFT_FIVE: &'static [HighlightColor] = &[
        HighlightColor::Yellow,
        HighlightColor::Green,
        HighlightColor::Blue,
        HighlightColor::Pink,
        HighlightColor::Orange,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnnotationStyle {
    #[default]
    Solid,
    Underline,
    Squiggly,
    Strikeout,
}

impl AnnotationStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            AnnotationStyle::Solid => "solid",
            AnnotationStyle::Underline => "underline",
            AnnotationStyle::Squiggly => "squiggly",
            AnnotationStyle::Strikeout => "strikeout",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AnnotationStyle::Solid => "Solid tint",
            AnnotationStyle::Underline => "Underline",
            AnnotationStyle::Squiggly => "Squiggly",
            AnnotationStyle::Strikeout => "Strikeout",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "underline" | "straight" => AnnotationStyle::Underline,
            "squiggly" | "wavy" => AnnotationStyle::Squiggly,
            "strikeout" | "strike" => AnnotationStyle::Strikeout,
            _ => AnnotationStyle::Solid,
        }
    }

    pub const ALL: &'static [AnnotationStyle] = &[
        AnnotationStyle::Solid,
        AnnotationStyle::Underline,
        AnnotationStyle::Squiggly,
        AnnotationStyle::Strikeout,
    ];
}

// ---------------------------------------------------------------------------
// A0 step 7 — query counting (test-only)
//
// Why counting statements rather than timing them: the CI runner's wall-clock
// swings ~60% between identical runs (`startup_dicts`, byte-identical work,
// measured 2774 ms and 3740 ms on consecutive runs), so any time threshold
// loose enough not to flake is too loose to catch a real regression. A query
// count is an integer, is identical on every machine, and catches the failure
// that has actually bitten this repo three times (§16, §18): a loop that
// issues one query per row.
// ---------------------------------------------------------------------------

#[cfg(test)]
thread_local! {
    /// Statements executed on this thread while a counter is installed.
    ///
    /// Thread-local rather than a global counter because `cargo test` runs
    /// tests in parallel: a shared counter would make every query-count test
    /// depend on what the others happened to be doing, which is exactly the
    /// kind of flake this is meant to replace.
    static QUERY_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
impl Catalog {
    /// Count the SQL statements one call issues.
    ///
    /// `Connection::trace` takes a bare `fn(&str)`, not a closure, so the
    /// counter has to live outside it — hence the thread-local above rather
    /// than something captured. It also needs `&mut Connection`, which the
    /// guard provides through `DerefMut`.
    ///
    /// The hook is installed for the duration of `f` and removed afterwards,
    /// so a test that forgets to stop counting cannot affect a later one.
    pub(crate) fn count_queries<T>(&self, f: impl FnOnce() -> T) -> usize {
        fn bump(_sql: &str) {
            QUERY_COUNT.with(|c| c.set(c.get() + 1));
        }

        QUERY_COUNT.with(|c| c.set(0));
        // Each guard is scoped and dropped before `f` runs: `f` takes the same
        // lock, and holding it across the call would deadlock.
        {
            let mut conn = self.conn();
            conn.trace(Some(bump));
        }

        let _ = f();

        let n = QUERY_COUNT.with(|c| c.get());
        {
            let mut conn = self.conn();
            conn.trace(None);
        }
        n
    }
}

/// The connection lock, with a record of who is holding it.
///
/// Derefs to `Connection`, so the call sites — there are a few hundred — read
/// exactly as they did when this was a bare `MutexGuard`. The `Drop` is the
/// reason for the wrapper: releasing is what lets the stall watchdog say the
/// lock is *free* rather than guess, which is the half of the diagnosis that
/// was missing when a frozen screen blamed a task that had finished 27 seconds
/// earlier (pitfalls §109, `src/lockwatch.rs`).
pub(crate) struct ConnGuard<'a> {
    inner: std::sync::MutexGuard<'a, Connection>,
}

impl<'a> ConnGuard<'a> {
    /// Record the wait `waiting` measures, then this thread as the holder.
    fn new(
        inner: std::sync::MutexGuard<'a, Connection>,
        waiting: crate::lockwatch::Waiting,
    ) -> Self {
        crate::lockwatch::note_acquire(waiting);
        Self { inner }
    }
}

impl Drop for ConnGuard<'_> {
    fn drop(&mut self) {
        // This runs before `inner` drops, so the record says "free" a moment
        // before the mutex itself lets go. Nothing can slip into that gap:
        // the next holder needs the mutex, which `inner` still has. And the
        // release is a compare-exchange on our own thread number, so even a
        // late release cannot erase a record that is already somebody else's.
        crate::lockwatch::note_release();
    }
}

impl std::ops::Deref for ConnGuard<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.inner
    }
}

impl std::ops::DerefMut for ConnGuard<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.inner
    }
}

impl Catalog {
    /// Take the connection lock, recovering from poisoning, and record who
    /// holds it from here until the guard drops.
    ///
    /// A panic on any thread while holding this lock used to make every later
    /// `expect("db lock")` abort the whole app. SQLite itself is unharmed by
    /// the panic, so carrying on with the data is strictly better than dying.
    ///
    /// The guard is a [`ConnGuard`] rather than a bare `MutexGuard` so that
    /// both ends of a wait are recorded. A screen frozen on this lock then
    /// names the job holding it, instead of blaming whatever activity label
    /// happened to run last (pitfalls §109).
    ///
    /// `before_blocking` is also where the screen asks to go first: it raises
    /// a flag that makes a worker about to take this lock sleep instead, for
    /// as long as the screen is waiting and no longer. Linux hands an unfair
    /// mutex to whoever asks next, and two background jobs asking a hundred
    /// times each kept the screen out for half a second at a stretch.
    pub(crate) fn conn(&self) -> ConnGuard<'_> {
        let waiting = crate::lockwatch::before_blocking();
        let guard = self.conn.lock().unwrap_or_else(|poisoned| {
            eprintln!("kalam: recovered a poisoned database lock");
            poisoned.into_inner()
        });
        ConnGuard::new(guard, waiting)
    }

    pub fn open() -> Result<Self> {
        ensure_data_dirs()?;
        let path = catalog_db();
        let conn = Connection::open(&path)?;
        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            -- WAL already survives crashes; full fsync per commit is the
            -- single biggest cost on spinning disks and cheap SSDs.
            PRAGMA synchronous = NORMAL;
            -- 64 MB page cache and memory temp tables: the catalog is small
            -- enough to sit in RAM, which removes most read latency.
            PRAGMA cache_size = -64000;
            PRAGMA temp_store = MEMORY;
            PRAGMA mmap_size = 268435456;
            -- Wait out a write lock instead of failing on it. Without this
            -- the timeout is zero, so a second Kalam instance, or a background
            -- task overlapping a save, surfaces as SQLITE_BUSY rather than
            -- waiting the few milliseconds the lock is held.
            PRAGMA busy_timeout = 5000;
            ",
        )?;
        let cat = Self {
            conn: Mutex::new(conn),
            stats_cache: Mutex::new(None),
            restoring: std::sync::atomic::AtomicBool::new(false),
            activity_rows: std::sync::atomic::AtomicI64::new(0),
        };
        cat.migrate()?;
        Ok(cat)
    }

    /// In-memory catalog with the full schema applied — tests only.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let cat = Self {
            conn: Mutex::new(conn),
            stats_cache: Mutex::new(None),
            restoring: std::sync::atomic::AtomicBool::new(false),
            activity_rows: std::sync::atomic::AtomicI64::new(0),
        };
        cat.migrate()?;
        Ok(cat)
    }

    /// Count `rows` rows as reading activity, not content change. Called by
    /// exactly the writes named on `activity_rows`; anything else must stay
    /// un-counted, because a wrongly-counted content write is a stale page.
    pub(crate) fn note_activity_rows(&self, rows: usize) {
        if rows > 0 {
            self.activity_rows
                .fetch_add(rows as i64, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS books (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                uuid          TEXT    NOT NULL UNIQUE,
                title         TEXT    NOT NULL,
                sort_title    TEXT    NOT NULL,
                authors       TEXT    NOT NULL DEFAULT '',
                series        TEXT,
                description   TEXT    NOT NULL DEFAULT '',
                format        TEXT    NOT NULL,
                file_name     TEXT    NOT NULL,
                file_hash     TEXT    NOT NULL,
                import_hash   TEXT,
                cover_name    TEXT,
                added_at      TEXT    NOT NULL,
                progress      INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS tags (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE COLLATE NOCASE
            );

            CREATE TABLE IF NOT EXISTS book_tags (
                book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                PRIMARY KEY (book_id, tag_id)
            );

            CREATE INDEX IF NOT EXISTS idx_books_title ON books(sort_title);
            CREATE INDEX IF NOT EXISTS idx_books_added ON books(added_at);
            CREATE INDEX IF NOT EXISTS idx_books_hash ON books(file_hash);
            CREATE INDEX IF NOT EXISTS idx_books_authors ON books(authors COLLATE NOCASE);

            CREATE TABLE IF NOT EXISTS reading_progress (
                book_id       INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
                chapter_index INTEGER NOT NULL DEFAULT 0,
                fraction      REAL    NOT NULL DEFAULT 0.0,
                updated_at    TEXT    NOT NULL
            );

            -- P3 tables
            CREATE TABLE IF NOT EXISTS annotations (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id       INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                kind          TEXT    NOT NULL,
                chapter_index INTEGER NOT NULL,
                start_path    TEXT    NOT NULL,
                start_offset  INTEGER NOT NULL,
                end_path      TEXT    NOT NULL,
                end_offset    INTEGER NOT NULL,
                color         TEXT    NOT NULL DEFAULT 'yellow',
                style         TEXT    NOT NULL DEFAULT 'solid',
                text_excerpt  TEXT    NOT NULL DEFAULT '',
                note          TEXT    NOT NULL DEFAULT '',
                cfi           TEXT,
                created_at    TEXT    NOT NULL,
                updated_at    TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_annotations_book ON annotations(book_id);
            CREATE INDEX IF NOT EXISTS idx_annotations_book_chapter ON annotations(book_id, chapter_index);
            CREATE INDEX IF NOT EXISTS idx_annotations_kind ON annotations(kind);

            CREATE TABLE IF NOT EXISTS saved_words (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                word          TEXT    NOT NULL,
                definition    TEXT    NOT NULL,
                dict_name     TEXT,
                book_id       INTEGER REFERENCES books(id) ON DELETE SET NULL,
                chapter_index INTEGER,
                context_text  TEXT,
                created_at    TEXT    NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_saved_words_word
                ON saved_words(word COLLATE NOCASE);

            CREATE TABLE IF NOT EXISTS reading_bookmarks (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id       INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                chapter_index INTEGER NOT NULL,
                fraction      REAL    NOT NULL DEFAULT 0.0,
                label         TEXT    NOT NULL DEFAULT '',
                created_at    TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_reading_bookmarks_book
                ON reading_bookmarks(book_id, chapter_index, created_at DESC);

            -- v20: stable PDF page identities (decision 69). A drawing
            -- names a page by identity; position is only where that page
            -- currently sits, so a later page edit moves positions, not
            -- the drawings off their pages.
            CREATE TABLE IF NOT EXISTS pdf_page_identities (
                book_id  INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                page_id  TEXT    NOT NULL,
                position INTEGER NOT NULL,
                PRIMARY KEY (book_id, page_id),
                UNIQUE (book_id, position)
            );

            -- v20: objects drawn on PDF pages (decisions 66, 72).
            -- Geometry is the PdfDrawingGeometry JSON in source-page
            -- points; SQLite stays the truth and kalam.json its backup.
            CREATE TABLE IF NOT EXISTS pdf_drawings (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id    INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                page_id    TEXT    NOT NULL,
                kind       TEXT    NOT NULL,
                color      TEXT    NOT NULL DEFAULT 'ink',
                opacity    REAL    NOT NULL DEFAULT 1.0,
                width_pts  REAL    NOT NULL DEFAULT 3.0,
                geometry   TEXT    NOT NULL,
                created_at TEXT    NOT NULL,
                updated_at TEXT    NOT NULL,
                FOREIGN KEY (book_id, page_id)
                    REFERENCES pdf_page_identities(book_id, page_id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_pdf_drawings_book_page
                ON pdf_drawings(book_id, page_id, id);

            CREATE TABLE IF NOT EXISTS dictionaries (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                name        TEXT    NOT NULL UNIQUE,
                lang        TEXT,
                entry_count INTEGER NOT NULL DEFAULT 0,
                added_at    TEXT    NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dict_entries (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                dict_id    INTEGER NOT NULL REFERENCES dictionaries(id) ON DELETE CASCADE,
                word       TEXT    NOT NULL COLLATE NOCASE,
                definition TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_dict_entries_word ON dict_entries(word COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_dict_entries_dict ON dict_entries(dict_id);

            -- v12: merged dictionary store. One row per headword key; the
            -- dictionary that speaks for a word is the one with the lowest
            -- priority (ties: lowest id). `senses` is a JSON array of that
            -- dictionary's definitions for the word. The reader searches
            -- only this table — never the raw entries — so a word always
            -- appears once.
            CREATE TABLE IF NOT EXISTS combined_words (
                key     TEXT    PRIMARY KEY COLLATE NOCASE,
                word    TEXT    NOT NULL,
                dict_id INTEGER NOT NULL REFERENCES dictionaries(id) ON DELETE CASCADE,
                senses  TEXT    NOT NULL
            );

            -- P4 tables
            CREATE TABLE IF NOT EXISTS shelves (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                name        TEXT    NOT NULL UNIQUE COLLATE NOCASE,
                kind        TEXT    NOT NULL DEFAULT 'manual',  -- manual | smart
                description TEXT    NOT NULL DEFAULT '',
                rules       TEXT    NOT NULL DEFAULT '',        -- JSON for smart shelves
                position    INTEGER NOT NULL DEFAULT 0,
                created_at  TEXT    NOT NULL,
                updated_at  TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_shelves_position ON shelves(position);

            CREATE TABLE IF NOT EXISTS shelf_books (
                shelf_id INTEGER NOT NULL REFERENCES shelves(id) ON DELETE CASCADE,
                book_id  INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                position INTEGER NOT NULL DEFAULT 0,
                added_at TEXT    NOT NULL,
                PRIMARY KEY (shelf_id, book_id)
            );
            CREATE INDEX IF NOT EXISTS idx_shelf_books_shelf ON shelf_books(shelf_id, position);
            CREATE INDEX IF NOT EXISTS idx_shelf_books_book ON shelf_books(book_id);

            CREATE TABLE IF NOT EXISTS reading_list (
                book_id  INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
                position INTEGER NOT NULL DEFAULT 0,
                note     TEXT    NOT NULL DEFAULT '',
                added_at TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_reading_list_position ON reading_list(position);

            -- Append-only history log: opened | finished | unfinished | imported
            CREATE TABLE IF NOT EXISTS reading_events (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id    INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                kind       TEXT    NOT NULL,
                at         TEXT    NOT NULL,
                detail     TEXT    NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_reading_events_book ON reading_events(book_id);
            CREATE INDEX IF NOT EXISTS idx_reading_events_at ON reading_events(at DESC);
            CREATE INDEX IF NOT EXISTS idx_reading_events_kind ON reading_events(kind);

            -- v14: append-only dictionary lookup history (Phase 10).
            -- book_id/chapter_index are nullable: the sidebar search logs
            -- lookups that are not tied to a book. `found` = the lookup
            -- resolved to senses (misses are the signal for pack gaps).
            CREATE TABLE IF NOT EXISTS dict_lookups (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                word          TEXT    NOT NULL,
                book_id       INTEGER REFERENCES books(id) ON DELETE SET NULL,
                chapter_index INTEGER,
                context_text  TEXT    NOT NULL DEFAULT '',
                found         INTEGER NOT NULL DEFAULT 1,
                at            TEXT    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_dict_lookups_word ON dict_lookups(word COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_dict_lookups_at ON dict_lookups(at DESC);

            -- One row per reader visit; closed out when the reader shuts down.
            CREATE TABLE IF NOT EXISTS reading_sessions (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id     INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                started_at  TEXT    NOT NULL,
                ended_at    TEXT,
                seconds     INTEGER NOT NULL DEFAULT 0,
                start_pct   INTEGER NOT NULL DEFAULT 0,
                end_pct     INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_reading_sessions_book ON reading_sessions(book_id);
            CREATE INDEX IF NOT EXISTS idx_reading_sessions_started ON reading_sessions(started_at DESC);

            -- P4.1: tiny key/value store for UI preferences that must survive
            -- restarts (reader theme, font size, ...).
            CREATE TABLE IF NOT EXISTS app_prefs (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            -- v7: metadata you edited by hand, remembered against the file's
            -- content hash so it survives removing and re-importing the book.
            -- Deliberately NOT cascaded from books: the whole point is that it
            -- outlives the catalog row.
            CREATE TABLE IF NOT EXISTS metadata_overrides (
                file_hash    TEXT PRIMARY KEY,
                title        TEXT,
                authors      TEXT,
                series       TEXT,
                series_index REAL,
                publisher    TEXT,
                published    TEXT,
                description  TEXT,
                tags         TEXT,
                rating       INTEGER,
                cover_name   TEXT,
                -- Whether the reader ever edited this book by hand. A delete
                -- captures the metadata of every removed book, so the row alone
                -- cannot say an edit happened; see `restore_overrides`.
                hand_edited  INTEGER NOT NULL DEFAULT 0,
                updated_at   TEXT NOT NULL
            );

            -- Reading data you cannot get back from the file: your place in
            -- the book, bookmarks, highlights and notes, PDF ink, and which
            -- shelf or reading list the book sat on. Remembered against the
            -- same content hash as `metadata_overrides`, for the same reason
            -- and with the same lifecycle. The payload is one JSON document
            -- rather than a mirror of every table: the shapes are already
            -- serde types, the sidecar serialises the same data the same way,
            -- and a document per deleted book keeps this to one table instead
            -- of nine.
            CREATE TABLE IF NOT EXISTS reading_overrides (
                file_hash  TEXT PRIMARY KEY,
                payload    TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS author_profiles (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                canonical_name    TEXT NOT NULL,
                sort_name         TEXT NOT NULL DEFAULT '',
                normalized_name   TEXT NOT NULL UNIQUE,
                bio               TEXT NOT NULL DEFAULT '',
                birth_date        TEXT NOT NULL DEFAULT '',
                death_date        TEXT NOT NULL DEFAULT '',
                top_work          TEXT NOT NULL DEFAULT '',
                top_subjects_json TEXT NOT NULL DEFAULT '[]',
                openlibrary_key   TEXT NOT NULL DEFAULT '',
                photo_file        TEXT,
                work_count        INTEGER NOT NULL DEFAULT 0,
                works_json        TEXT NOT NULL DEFAULT '[]',
                fetched_at        TEXT NOT NULL DEFAULT '',
                source_url        TEXT NOT NULL DEFAULT '',
                -- v21: fields edited by hand in Edit author; a metadata
                -- refresh must not overwrite them (decision 48).
                manual_fields_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE INDEX IF NOT EXISTS idx_author_profiles_name
                ON author_profiles(canonical_name COLLATE NOCASE);

            CREATE TABLE IF NOT EXISTS author_aliases (
                author_id         INTEGER NOT NULL REFERENCES author_profiles(id) ON DELETE CASCADE,
                alias             TEXT NOT NULL,
                normalized_alias  TEXT NOT NULL UNIQUE,
                PRIMARY KEY (author_id, normalized_alias)
            );
            CREATE INDEX IF NOT EXISTS idx_author_aliases_author
                ON author_aliases(author_id);

            -- v10: series listings fetched from Open Library, one row per
            -- series so the series page caches first-time only.
            CREATE TABLE IF NOT EXISTS series_cache (
                series_key TEXT PRIMARY KEY,
                source     TEXT NOT NULL,
                fetched_at TEXT NOT NULL,
                works_json TEXT NOT NULL
            );
            -- v11: remote content platform (Manga/Fiction)
            CREATE TABLE IF NOT EXISTS remote_books (
                id             TEXT PRIMARY KEY, -- uuid
                source_id      TEXT NOT NULL,    -- e.g. "mangadex"
                remote_id      TEXT NOT NULL,    -- unique ID from the source
                title          TEXT NOT NULL,
                author         TEXT NOT NULL,
                description    TEXT NOT NULL,
                cover_url      TEXT,
                added_at       TEXT NOT NULL,
                last_update_at TEXT,
                status         TEXT NOT NULL DEFAULT 'Ongoing'
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_remote_books_source_remote 
                ON remote_books(source_id, remote_id);

            CREATE TABLE IF NOT EXISTS remote_chapters (
                id             TEXT PRIMARY KEY, -- uuid
                book_id        TEXT NOT NULL REFERENCES remote_books(id) ON DELETE CASCADE,
                chapter_id     TEXT NOT NULL,    -- remote chapter ID
                title          TEXT NOT NULL,
                number         REAL NOT NULL,    -- FLOAT
                volume         REAL,             -- FLOAT
                url            TEXT,
                read_status    TEXT NOT NULL DEFAULT 'Unread', -- 'Unread', 'Reading', 'Read'
                fetched_at     TEXT NOT NULL,
                downloaded_path TEXT             -- Future proofing for local CBZ downloads
            );
            CREATE INDEX IF NOT EXISTS idx_remote_chapters_book 
                ON remote_chapters(book_id);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_remote_chapters_book_chapter
                ON remote_chapters(book_id, chapter_id);

            -- v13: dedicated local comic series & chapters hierarchy
            CREATE TABLE IF NOT EXISTS comic_series (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                title          TEXT NOT NULL UNIQUE COLLATE NOCASE,
                sort_title     TEXT NOT NULL,
                author         TEXT NOT NULL DEFAULT 'Unknown',
                description    TEXT NOT NULL DEFAULT '',
                cover_book_id  INTEGER REFERENCES books(id) ON DELETE SET NULL,
                status         TEXT NOT NULL DEFAULT 'Ongoing',
                created_at     TEXT NOT NULL,
                updated_at     TEXT NOT NULL,
                last_read_at   TEXT,
                -- v22: fetched comic-series metadata (decision 46).
                -- Credits/genres/manual locks are JSON lists; the
                -- manual list names COMIC_SERIES_FIELD_* values a
                -- refresh must not overwrite (decision 48).
                original_title TEXT NOT NULL DEFAULT '',
                credits_json   TEXT NOT NULL DEFAULT '[]',
                publisher      TEXT NOT NULL DEFAULT '',
                serialization  TEXT NOT NULL DEFAULT '',
                published      TEXT NOT NULL DEFAULT '',
                end_date       TEXT NOT NULL DEFAULT '',
                media_type     TEXT NOT NULL DEFAULT '',
                genres_json    TEXT NOT NULL DEFAULT '[]',
                known_volumes  INTEGER NOT NULL DEFAULT 0,
                known_chapters INTEGER NOT NULL DEFAULT 0,
                metadata_source TEXT NOT NULL DEFAULT '',
                metadata_source_id TEXT NOT NULL DEFAULT '',
                metadata_source_url TEXT NOT NULL DEFAULT '',
                metadata_fetched_at TEXT NOT NULL DEFAULT '',
                manual_fields_json TEXT NOT NULL DEFAULT '[]',
                cover_file     TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_comic_series_sort_title 
                ON comic_series(sort_title);
            CREATE INDEX IF NOT EXISTS idx_comic_series_last_read 
                ON comic_series(last_read_at);

            CREATE TABLE IF NOT EXISTS comic_chapters (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                series_id      INTEGER NOT NULL REFERENCES comic_series(id) ON DELETE CASCADE,
                book_id        INTEGER NOT NULL UNIQUE REFERENCES books(id) ON DELETE CASCADE,
                chapter_number REAL NOT NULL,
                volume_number  REAL,
                chapter_title  TEXT NOT NULL DEFAULT '',
                created_at     TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_comic_chapters_series 
                ON comic_chapters(series_id, chapter_number);

            -- v15: Library-wide full-text content search index (SQLite FTS5)
            CREATE VIRTUAL TABLE IF NOT EXISTS book_content_fts USING fts5(
                book_id UNINDEXED,
                chapter_index UNINDEXED,
                chapter_title UNINDEXED,
                content,
                tokenize = 'unicode61 remove_diacritics 2'
            );

            CREATE TABLE IF NOT EXISTS book_search_index_status (
                book_id        INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
                indexed_at     TEXT NOT NULL,
                total_chapters INTEGER NOT NULL DEFAULT 0,
                total_words    INTEGER NOT NULL DEFAULT 0
            );

            -- v16: Persistent OCR page cache. OCR on a scanned page takes
            -- seconds and used to be recomputed from scratch every time the
            -- book was opened; the results are stored here keyed by a
            -- file fingerprint (size + mtime) so any change to the file -
            -- a remaster, a re-download - automatically invalidates the
            -- cached page and forces a fresh OCR.
            CREATE TABLE IF NOT EXISTS page_ocr_cache (
                book_id         INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                page_num        INTEGER NOT NULL,
                file_fingerprint TEXT NOT NULL,
                payload         TEXT NOT NULL,
                PRIMARY KEY (book_id, page_num)
            );
            CREATE INDEX IF NOT EXISTS idx_book_search_status_indexed
                ON book_search_index_status(indexed_at);

            -- v18: legacy EPUB editor history. The editor is removed, but
            -- keep this table so existing patch rows and sidecars survive
            -- upgrades and can still be copied during sidecar refreshes.
            CREATE TABLE IF NOT EXISTS patches (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id        INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                kind           TEXT NOT NULL DEFAULT 'text',
                href           TEXT NOT NULL,
                chapter_index  INTEGER NOT NULL DEFAULT 0,
                find_text      TEXT NOT NULL,
                replace_text   TEXT NOT NULL,
                context_before TEXT NOT NULL DEFAULT '',
                context_after  TEXT NOT NULL DEFAULT '',
                source         TEXT NOT NULL DEFAULT 'typo',
                status         TEXT NOT NULL DEFAULT 'pending',
                created_at     TEXT NOT NULL,
                applied_at     TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_patches_book
                ON patches(book_id, status);
            CREATE TABLE IF NOT EXISTS editor_snapshots (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                book_id       INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                label         TEXT NOT NULL,
                file_name     TEXT NOT NULL,
                files_changed INTEGER NOT NULL DEFAULT 0,
                created_at    TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_editor_snapshots_book
                ON editor_snapshots(book_id, id);
            "#,
        )?;

        // books.last_opened_at / finished_at were added in v4; ALTER is the only
        // way to extend an existing table created by v1–v3.
        add_column_if_missing(&conn, "books", "last_opened_at", "TEXT")?;
        add_column_if_missing(&conn, "books", "finished_at", "TEXT")?;
        // Set when a re-import brought reading data back and the reader has
        // not yet said whether to keep it — either because they chose "ask me
        // when I open it", or because the import ran with no window to ask
        // from (a watched folder, a download). Lives on the book rather than
        // in the notification: the bell holds 200 entries and can be cleared
        // in one click, and a decision that can be lost by tidying up is not a
        // decision. Additive, so no version bump — the ALTER block below runs
        // on every open, including a fresh database.
        add_column_if_missing(
            &conn,
            "books",
            "restore_pending",
            "INTEGER NOT NULL DEFAULT 0",
        )?;
        // Legacy whole-file guard from the removed EPUB editor. Preserve the
        // column so old patch rows remain readable.
        add_column_if_missing(&conn, "patches", "before_hash", "TEXT NOT NULL DEFAULT ''")?;
        // v5: half-star ratings stored as 0..=10 (i.e. tenths of the 5-star
        // scale x2) so "3.5 stars" is an integer 7 and needs no float compare.
        add_column_if_missing(&conn, "books", "rating", "INTEGER NOT NULL DEFAULT 0")?;
        // v6: publication details. `series_index` is REAL because half-numbers
        // ("book 2.5") are common in series, and 0 means "not set".
        add_column_if_missing(&conn, "books", "publisher", "TEXT NOT NULL DEFAULT ''")?;
        add_column_if_missing(&conn, "books", "published", "TEXT NOT NULL DEFAULT ''")?;
        add_column_if_missing(&conn, "books", "series_index", "REAL NOT NULL DEFAULT 0")?;
        // The fingerprint a book arrived with, frozen. `file_hash` follows the
        // bytes, so cleaning a book or writing metadata into it moves that value;
        // this one never moves. Remembered edits are filed under it, which is what
        // keeps them reachable from the file the owner still has on disk after the
        // library's own copy has been edited or deleted.
        add_column_if_missing(&conn, "books", "import_hash", "TEXT")?;

        // Indexed *after* the ALTERs above, since these columns do not exist in
        // the CREATE TABLE that older databases were built from.
        // Stats and the dashboard filter on them on every visit.
        conn.execute_batch(
            "
            CREATE INDEX IF NOT EXISTS idx_books_progress ON books(progress);
            CREATE INDEX IF NOT EXISTS idx_books_last_opened ON books(last_opened_at DESC);
            CREATE INDEX IF NOT EXISTS idx_books_finished ON books(finished_at);
            ",
        )?;

        // v11: precomputed dictionary headword key (fold_key — lowercased,
        // diacritics stripped, whitespace collapsed) so exact/prefix lookups
        // hit an index instead of a case-insensitive LIKE scan over word.
        // Added after the CREATE TABLE because older databases were built
        // without it, exactly like the books columns above.
        add_column_if_missing(&conn, "dict_entries", "key", "TEXT")?;
        conn.execute_batch(
            "
            CREATE INDEX IF NOT EXISTS idx_dict_entries_key ON dict_entries(key COLLATE NOCASE);
            ",
        )?;

        // Backfill the key column for rows imported before v11. Computed in
        // Rust (SQLite cannot strip diacritics), batched in small write
        // transactions; guarded by `key IS NULL` so it runs at most once.
        // The read guard is dropped first so the write transaction can take
        // the connection.
        drop(conn);
        self.backfill_dict_entry_keys()?;
        let mut conn = self.conn();

        // v12: dictionary priority (lower = shown first; imports default 100)
        // and the merged store. Databases that already have entries get the
        // store built once here; later rebuilds happen whenever the
        // dictionary set changes (import / remove / bundled install).
        add_column_if_missing(
            &conn,
            "dictionaries",
            "priority",
            "INTEGER NOT NULL DEFAULT 100",
        )?;
        let has_entries: i64 =
            conn.query_row("SELECT COUNT(*) FROM dict_entries", [], |r| r.get(0))?;
        let combined_empty: i64 =
            conn.query_row("SELECT COUNT(*) FROM combined_words", [], |r| r.get(0))?;
        if has_entries > 0 && combined_empty == 0 {
            drop(conn);
            self.rebuild_combined_dictionary()?;
            conn = self.conn();
        }

        // v13: saved_words.known — Phase 7 review status. Existing rows
        // default to 0 (unknown), so nothing needs a backfill.
        add_column_if_missing(&conn, "saved_words", "known", "INTEGER NOT NULL DEFAULT 0")?;
        // Roadmap #5: spaced-repetition review state for saved words.
        add_column_if_missing(
            &conn,
            "saved_words",
            "srs_due",
            "INTEGER NOT NULL DEFAULT 0",
        )?;
        add_column_if_missing(
            &conn,
            "saved_words",
            "srs_interval",
            "REAL NOT NULL DEFAULT 0",
        )?;
        add_column_if_missing(
            &conn,
            "saved_words",
            "srs_ease",
            "REAL NOT NULL DEFAULT 2.5",
        )?;

        // Unified annotation system: style column (solid, underline, squiggly, strikeout)
        add_column_if_missing(
            &conn,
            "annotations",
            "style",
            "TEXT NOT NULL DEFAULT 'solid'",
        )?;

        // v21: hand-edited author fields (see AUTHOR_FIELD_*).
        add_column_if_missing(
            &conn,
            "author_profiles",
            "manual_fields_json",
            "TEXT NOT NULL DEFAULT '[]'",
        )?;
        // Existing rows default to 0, which reads as "not known to be an edit".
        // Nothing is lost by that: `restore_overrides` also compares the saved
        // values against the fresh import, so a real change is still reported.
        add_column_if_missing(
            &conn,
            "metadata_overrides",
            "hand_edited",
            "INTEGER NOT NULL DEFAULT 0",
        )?;

        // v22: fetched comic-series metadata and its hand-edited
        // locks (decisions 46/48, COMIC_SERIES_FIELD_*).
        for (column, ty) in [
            ("original_title", "TEXT NOT NULL DEFAULT ''"),
            ("credits_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("publisher", "TEXT NOT NULL DEFAULT ''"),
            ("serialization", "TEXT NOT NULL DEFAULT ''"),
            ("published", "TEXT NOT NULL DEFAULT ''"),
            ("end_date", "TEXT NOT NULL DEFAULT ''"),
            ("media_type", "TEXT NOT NULL DEFAULT ''"),
            ("genres_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("known_volumes", "INTEGER NOT NULL DEFAULT 0"),
            ("known_chapters", "INTEGER NOT NULL DEFAULT 0"),
            ("metadata_source", "TEXT NOT NULL DEFAULT ''"),
            ("metadata_source_id", "TEXT NOT NULL DEFAULT ''"),
            ("metadata_source_url", "TEXT NOT NULL DEFAULT ''"),
            ("metadata_fetched_at", "TEXT NOT NULL DEFAULT ''"),
            ("manual_fields_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("cover_file", "TEXT"),
        ] {
            add_column_if_missing(&conn, "comic_series", column, ty)?;
        }

        let version: Option<i64> = conn
            .query_row("SELECT version FROM schema_version LIMIT 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        if version.is_none() {
            conn.execute(
                "INSERT INTO schema_version (version) VALUES (?1)",
                params![SCHEMA_VERSION],
            )?;
        } else if let Some(v) = version {
            if v < SCHEMA_VERSION {
                // v17: comic bubble OCR was removed entirely (ROADMAP 2.17).
                // The page_ocr_cache table stays — scanned-PDF OCR still uses
                // it — but every comic row in it is now dead weight. Comic
                // fingerprints carry a trailing mode tag ("size:mtime:always"
                // or "size:mtime:color") that PDF fingerprints ("size:mtime")
                // never have, so this deletes exactly the comic rows and
                // keeps every cached PDF page.
                if v < 17 {
                    conn.execute(
                        "DELETE FROM page_ocr_cache WHERE file_fingerprint LIKE '%:%:%'",
                        [],
                    )?;
                }
                // v19 (decision 28): "underline" was a sixth highlight
                // *colour*; the underline *style* covers it, and the
                // chip now offers five colours × four styles. Rows whose
                // style never said anything of its own take the style;
                // a row that deliberately paired the colour with another
                // style keeps that style and only loses the colour name.
                if v < 19 {
                    conn.execute(
                        "UPDATE annotations SET style = 'underline', color = 'yellow' \
                         WHERE lower(color) = 'underline' \
                           AND (style = '' OR lower(style) = 'solid')",
                        [],
                    )?;
                    conn.execute(
                        "UPDATE annotations SET color = 'yellow' \
                         WHERE lower(color) = 'underline'",
                        [],
                    )?;
                }
                // v23: a saved word is one entry in one personal dictionary,
                // not one entry per book, so the word column gains a
                // uniqueness rule. Order matters here and it is not
                // cosmetic: `migrate` returns `Result` and `Catalog::open`
                // propagates it, so a failed statement stops the app from
                // opening at all. The old per-book existence check let the
                // same word be saved once per book, and creating a unique
                // index over a table that still holds those duplicates
                // would fail — so merge them away first.
                //
                // The oldest row of each word is kept, which preserves the
                // provenance that actually matters (`book_id` records where
                // the word was first met), and `known` is carried over if
                // any copy of the word had it, so grading a word as learned
                // in one book is not lost by the merge.
                if v < 23 {
                    conn.execute(
                        "UPDATE saved_words SET known = 1 \
                         WHERE lower(word) IN ( \
                             SELECT lower(word) FROM saved_words WHERE known = 1)",
                        [],
                    )?;
                    conn.execute(
                        "DELETE FROM saved_words WHERE id NOT IN ( \
                             SELECT MIN(id) FROM saved_words GROUP BY lower(word))",
                        [],
                    )?;
                    // Drop before create: the older schema made this index
                    // non-unique under the same name, and `CREATE UNIQUE
                    // INDEX IF NOT EXISTS` matches on name, so it would
                    // silently leave the non-unique one standing.
                    conn.execute_batch(
                        "DROP INDEX IF EXISTS idx_saved_words_word; \
                         CREATE UNIQUE INDEX idx_saved_words_word \
                             ON saved_words(word COLLATE NOCASE);",
                    )?;
                }
                conn.execute(
                    "UPDATE schema_version SET version = ?1",
                    params![SCHEMA_VERSION],
                )?;
            }
        }
        drop(conn);

        self.migrate_comic_series_and_chapters()?;
        Ok(())
    }

    /// Saved words that are due for spaced-repetition review, soonest first.
    /// Words never reviewed (`srs_due = 0`) are always due.
    pub fn due_review_words(&self, limit: i64) -> Result<Vec<ReviewCard>> {
        let conn = self.conn();
        let now = now_epoch();
        let mut stmt = conn.prepare_cached(
            "SELECT id, word, definition FROM saved_words
             WHERE srs_due <= ?1
             ORDER BY srs_due ASC, id ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![now, limit], |r| {
            Ok(ReviewCard {
                id: r.get(0)?,
                word: r.get(1)?,
                definition: r.get(2)?,
            })
        })?;
        Ok(rows.flatten().collect())
    }

    /// How many saved words are currently due, for the header/badge.
    pub fn due_review_count(&self) -> Result<i64> {
        let conn = self.conn();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM saved_words WHERE srs_due <= ?1",
            params![now_epoch()],
            |r| r.get(0),
        )?;
        Ok(count)
    }

    /// Record a spaced-repetition answer (0 = again, 1 = good, 2 = easy) with a
    /// simple SM-2-style schedule and reschedule the word.
    pub fn record_review(&self, id: i64, quality: i32) -> Result<()> {
        let conn = self.conn();
        let (interval, ease): (f64, f64) = conn.query_row(
            "SELECT srs_interval, srs_ease FROM saved_words WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (interval, ease) = match quality {
            0 => (0.0, (ease - 0.2).max(1.3)),
            1 => (if interval < 1.0 { 1.0 } else { interval * ease }, ease),
            _ => (
                if interval < 1.0 {
                    2.0
                } else {
                    interval * ease * 1.3
                },
                ease + 0.15,
            ),
        };
        let due = if quality == 0 {
            now_epoch() + 600 // "again" resurfaces in ten minutes
        } else {
            now_epoch() + (interval * 86_400.0) as i64
        };
        conn.execute(
            "UPDATE saved_words SET srs_interval = ?1, srs_ease = ?2, srs_due = ?3 WHERE id = ?4",
            params![interval, ease, due, id],
        )?;
        Ok(())
    }

    /// Every book's uuid — used to spot orphaned reader caches.
    pub fn all_uuids(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached("SELECT uuid FROM books")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.flatten().collect())
    }

    /// Just `(uuid, cover_name)` for books that have a cover.
    ///
    /// The thumbnail backfill needs exactly these two columns, but was calling
    /// [`Catalog::list_books`], which selects all 21 fields of every book *and*
    /// runs a second query joining `tags` — none of which it reads. On a
    /// 2,000-book library that is two full table scans and 2,000 `Book`
    /// structs built and dropped, on every launch, to answer a question about
    /// files on disk.
    ///
    /// Books with no cover are filtered in SQL rather than in the loop: they
    /// can never have a thumbnail, so carrying them out of the database only
    /// to skip them is pure waste.
    pub fn books_with_covers(&self) -> Result<Vec<(String, String)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT uuid, cover_name FROM books \
             WHERE cover_name IS NOT NULL AND cover_name <> ''",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.flatten().collect())
    }

    pub fn list_books(&self, sort: SortKey, query: &str) -> Result<Vec<Book>> {
        let (mapped, asc) = match sort {
            SortKey::Title => (LibrarySort::Title, true),
            SortKey::Author => (LibrarySort::Author, true),
            SortKey::Added => (LibrarySort::RecentlyAdded, false),
        };
        self.list_books_sorted(mapped, asc, query)
    }

    /// The All books listing: any of the six designed keys in either
    /// direction, under the same operator search as always.
    pub fn list_books_sorted(
        &self,
        sort: LibrarySort,
        asc: bool,
        query: &str,
    ) -> Result<Vec<Book>> {
        let conn = self.conn();
        let order = sort.order(asc);
        let order = order.as_str();

        let filters = search::parse_search_query(query);
        let (sql, sql_params) = search::build_search_sql(&filters, order);

        let mut stmt = conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(sql_params.iter()), row_to_book)?;
        let mut books = rows.collect::<std::result::Result<Vec<_>, _>>()?;

        hydrate_books(&conn, &mut books)?;
        Ok(books)
    }

    /// Index a book's full content for library-wide search.
    pub fn index_book_content(&self, book_id: i64) -> Result<()> {
        crate::content_index::index_book(self, book_id)
            .map_err(|e| DbError::ContentSearch(e.to_string()))
    }

    /// Index all unindexed books into the full-text search index.
    pub fn index_all_unindexed_books(&self) -> Result<usize> {
        crate::content_index::index_all_unindexed(self)
            .map_err(|e| DbError::ContentSearch(e.to_string()))
    }

    /// Rebuild the library full-text search index from scratch.
    pub fn reindex_all_books(&self) -> Result<usize> {
        crate::content_index::reindex_all(self).map_err(|e| DbError::ContentSearch(e.to_string()))
    }

    /// Status of the library-wide content search index.
    pub fn get_content_index_status(&self) -> Result<crate::content_index::ContentIndexStatus> {
        crate::content_index::get_index_status(self)
            .map_err(|e| DbError::ContentSearch(e.to_string()))
    }

    /// Search across the full text of all books in the library.
    pub fn search_book_contents(
        &self,
        query: &str,
    ) -> Result<Vec<crate::content_index::BookContentSearchResult>> {
        crate::content_index::search_content(self, query)
            .map_err(|e| DbError::ContentSearch(e.to_string()))
    }

    /// Newest books, capped. Pages that show a handful of covers were calling
    /// `list_books` and loading the entire library to display six of them.
    /// When comic series exist, individual chapters are collapsed into their parent
    /// series so that a 100-chapter comic import does not flood the recent books strip.
    pub fn recent_books(&self, limit: usize) -> Result<Vec<Book>> {
        let conn = self.conn();
        let sql = format!(
            "SELECT {BOOK_COLUMNS}
             FROM books
             WHERE books.id IN (
                 SELECT b.id
                 FROM books b
                 LEFT JOIN comic_chapters c ON c.book_id = b.id
                 WHERE c.id IS NULL
                 ORDER BY b.added_at DESC
                 LIMIT ?1
             )
             OR books.id IN (
                 SELECT COALESCE(s.cover_book_id, (
                     SELECT cc.book_id FROM comic_chapters cc
                     WHERE cc.series_id = s.id
                     ORDER BY cc.chapter_number ASC LIMIT 1
                 ))
                 FROM comic_series s
                 ORDER BY s.updated_at DESC
                 LIMIT ?1
             )
             ORDER BY books.added_at DESC
             LIMIT ?1"
        );
        let mut stmt = conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(params![limit as i64], row_to_book)?;
        let mut books = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        hydrate_books(&conn, &mut books)?;

        if !books.is_empty() {
            let holders = vec!["?"; books.len()].join(",");
            let sql = format!(
                "SELECT c.book_id, s.title, s.author
                 FROM comic_series s
                 JOIN comic_chapters c ON c.series_id = s.id
                 WHERE c.book_id IN ({holders})"
            );
            let ids: Vec<i64> = books.iter().map(|b| b.id).collect();
            let mut by_book: std::collections::HashMap<i64, (String, String)> =
                std::collections::HashMap::new();
            {
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt.query_map(rusqlite::params_from_iter(ids.iter()), |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
                    ))
                })?;
                for row in rows {
                    let (book_id, meta) = row?;
                    by_book.insert(book_id, meta);
                }
            }

            for b in &mut books {
                if let Some((s_title, s_author)) = by_book.remove(&b.id) {
                    b.title = s_title.clone();
                    if !s_author.is_empty() {
                        b.authors = s_author;
                    }
                    b.series = Some(s_title);
                }
            }
        }

        Ok(books)
    }

    pub fn add_remote_book(
        &self,
        book: &crate::sources::RemoteBookDetails,
        source_id: &str,
    ) -> anyhow::Result<()> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "INSERT OR REPLACE INTO remote_books (id, source_id, remote_id, title, author, description, cover_url, added_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'), ?8)"
        )?;

        let id_str = format!("{}-{}", source_id, book.remote_id);

        stmt.execute(rusqlite::params![
            id_str,
            source_id,
            book.remote_id,
            book.title,
            book.author,
            book.description,
            book.cover_url,
            book.status,
        ])?;
        Ok(())
    }

    pub fn list_remote_books(
        &self,
        source_id_filter: Option<&str>,
    ) -> anyhow::Result<Vec<crate::sources::RemoteBookDetails>> {
        let conn = self.conn();

        // Two separate queries with proper parameterized placeholders — never
        // format user-supplied strings into SQL. The `source_id_filter` path
        // used to do `format!("WHERE source_id = '{src}'")`; that is gone.
        let sql_filtered =
            "SELECT source_id, remote_id, title, author, description, cover_url, status \
                               FROM remote_books WHERE source_id = ?1 ORDER BY added_at DESC";
        let sql_unfiltered =
            "SELECT source_id, remote_id, title, author, description, cover_url, status \
                               FROM remote_books ORDER BY added_at DESC";

        let mut res = Vec::new();

        match source_id_filter {
            Some(src) => {
                let mut stmt = conn.prepare(sql_filtered)?;
                let rows = stmt.query_map(rusqlite::params![src], |row| {
                    Ok(crate::sources::RemoteBookDetails {
                        remote_id: row.get(1)?,
                        title: row.get(2)?,
                        author: row.get(3)?,
                        description: row.get(4)?,
                        cover_url: row.get(5)?,
                        status: row.get(6)?,
                        tags: Vec::new(),
                    })
                })?;
                for r in rows {
                    res.push(r?);
                }
            }
            None => {
                let mut stmt = conn.prepare(sql_unfiltered)?;
                let rows = stmt.query_map([], |row| {
                    Ok(crate::sources::RemoteBookDetails {
                        remote_id: row.get(1)?,
                        title: row.get(2)?,
                        author: row.get(3)?,
                        description: row.get(4)?,
                        cover_url: row.get(5)?,
                        status: row.get(6)?,
                        tags: Vec::new(),
                    })
                })?;
                for r in rows {
                    res.push(r?);
                }
            }
        }

        Ok(res)
    }

    pub fn add_remote_chapters(
        &self,
        book_remote_id: &str,
        source_id: &str,
        chapters: &[crate::sources::RemoteChapter],
    ) -> anyhow::Result<()> {
        let book_id_str = format!("{}-{}", source_id, book_remote_id);

        // Use the poisoned-lock-safe helper, and batch all inserts in one
        // transaction so they land in a single disk write instead of one
        // fsync per chapter.
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO remote_chapters (id, book_id, chapter_id, title, number, volume, url, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))"
            )?;

            for ch in chapters {
                let ch_id_str = format!("{}-{}", book_id_str, ch.chapter_id);
                stmt.execute(rusqlite::params![
                    ch_id_str,
                    book_id_str,
                    ch.chapter_id,
                    ch.title,
                    ch.number,
                    ch.volume,
                    ch.url,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Persist an OCR'd page's text layer so reopening the book does not
    /// recompute it. Keyed by (book, page) with a file fingerprint (size +
    /// mtime); any change to the book file invalidates the cached page.
    pub fn save_page_ocr(
        &self,
        book_id: i64,
        page_num: usize,
        file_fingerprint: &str,
        page_text: &crate::pdf::PdfPageText,
    ) -> Result<()> {
        let payload = serde_json::to_string(page_text)
            .map_err(|e| DbError::OcrCache(format!("serialize page: {e}")))?;
        let conn = self.conn();
        conn.execute(
            "INSERT OR REPLACE INTO page_ocr_cache (book_id, page_num, file_fingerprint, payload)
             VALUES (?1, ?2, ?3, ?4)",
            params![book_id, page_num as i64, file_fingerprint, payload],
        )?;
        Ok(())
    }

    /// Load a previously cached OCR result for a page. Returns `None` when
    /// nothing is cached for this book/page, or when the file fingerprint
    /// no longer matches (the file changed since the cache was written).
    pub fn load_page_ocr(
        &self,
        book_id: i64,
        page_num: usize,
        file_fingerprint: &str,
    ) -> Result<Option<crate::pdf::PdfPageText>> {
        let conn = self.conn();
        let payload: Option<String> = conn
            .query_row(
                "SELECT payload FROM page_ocr_cache
                 WHERE book_id = ?1 AND page_num = ?2 AND file_fingerprint = ?3",
                params![book_id, page_num as i64, file_fingerprint],
                |r| r.get(0),
            )
            .optional()?;
        match payload {
            Some(json) => {
                let page = serde_json::from_str(&json)
                    .map_err(|e| DbError::OcrCache(format!("deserialize page: {e}")))?;
                Ok(Some(page))
            }
            None => Ok(None),
        }
    }

    pub fn get_book(&self, id: i64) -> Result<Option<Book>> {
        let conn = self.conn();
        let mut book = conn
            .query_row(
                &format!("SELECT {BOOK_COLUMNS} FROM books WHERE books.id = ?1"),
                params![id],
                row_to_book,
            )
            .optional()?;
        if let Some(ref mut b) = book {
            b.tags = tags_for_book(&conn, b.id)?;
            b.cover_path = b
                .cover_name
                .as_ref()
                .map(|name| resolve_library_file(&b.uuid, name));
            b.file_path = resolve_library_file(&b.uuid, &b.file_name);
        }
        Ok(book)
    }

    /// Fetch many books at once, keyed by id.
    ///
    /// Callers that enrich a list (saved quotes, the dashboard feed) used to
    /// call [`Catalog::get_book`] in a loop. That is `2N + 1` queries, because
    /// `get_book` runs a second query for tags — 500 quotes meant roughly
    /// 1,001 round trips on every keystroke in the search box. This does it in
    /// two queries total regardless of `N`.
    ///
    /// Ids that do not exist are simply absent from the map, which lets the
    /// caller keep distinguishing "no such book" from "the read failed".
    pub fn books_by_ids(&self, ids: &[i64]) -> Result<HashMap<i64, Book>> {
        let mut out: HashMap<i64, Book> = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        // De-duplicate: the same book usually owns many quotes.
        let mut unique: Vec<i64> = ids.to_vec();
        unique.sort_unstable();
        unique.dedup();

        let conn = self.conn();
        // SQLite caps host parameters (999 by default), so chunk defensively.
        for chunk in unique.chunks(500) {
            let holders = vec!["?"; chunk.len()].join(",");
            let sql = format!("SELECT {BOOK_COLUMNS} FROM books WHERE books.id IN ({holders})");
            let mut stmt = conn.prepare(&sql)?;
            let params = rusqlite::params_from_iter(chunk.iter());
            let rows = stmt.query_map(params, row_to_book)?;
            for b in rows {
                let mut b = b?;
                b.cover_path = b
                    .cover_name
                    .as_ref()
                    .map(|name| resolve_library_file(&b.uuid, name));
                b.file_path = resolve_library_file(&b.uuid, &b.file_name);
                out.insert(b.id, b);
            }
        }

        // One tags query for the whole batch instead of one per book.
        for chunk in unique.chunks(500) {
            let holders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT bt.book_id, t.name FROM tags t
                 JOIN book_tags bt ON bt.tag_id = t.id
                 WHERE bt.book_id IN ({holders})
                 ORDER BY t.name COLLATE NOCASE"
            );
            let mut stmt = conn.prepare(&sql)?;
            let params = rusqlite::params_from_iter(chunk.iter());
            let rows = stmt.query_map(params, |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (book_id, tag) = row?;
                if let Some(b) = out.get_mut(&book_id) {
                    b.tags.push(tag);
                }
            }
        }
        Ok(out)
    }

    pub fn find_by_hash(&self, hash: &str) -> Result<Option<i64>> {
        let conn = self.conn();
        let id = conn
            .query_row(
                "SELECT id FROM books WHERE file_hash = ?1 LIMIT 1",
                params![hash],
                |r| r.get(0),
            )
            .optional()?;
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_book(
        &self,
        uuid: &str,
        title: &str,
        authors: &str,
        series: Option<&str>,
        description: &str,
        format: BookFormat,
        file_name: &str,
        file_hash: &str,
        cover_name: Option<&str>,
        tags: &[String],
    ) -> Result<i64> {
        let conn = self.conn();
        let added = chrono_like_now();
        let sort_title = title.to_lowercase();
        conn.execute(
            "INSERT INTO books
                (uuid, title, sort_title, authors, series, description, format,
                 file_name, file_hash, cover_name, added_at, progress)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,0)",
            params![
                uuid,
                title,
                sort_title,
                authors,
                series,
                description,
                format.as_str(),
                file_name,
                file_hash,
                cover_name,
                added,
            ],
        )?;
        let id = conn.last_insert_rowid();
        for tag in tags {
            let tag = tag.trim();
            if tag.is_empty() {
                continue;
            }
            conn.execute(
                "INSERT OR IGNORE INTO tags (name) VALUES (?1)",
                params![tag],
            )?;
            let tag_id: i64 = conn.query_row(
                "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                params![tag],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO book_tags (book_id, tag_id) VALUES (?1, ?2)",
                params![id, tag_id],
            )?;
        }
        Ok(id)
    }

    pub fn delete_book(&self, id: i64) -> Result<()> {
        self.delete_book_keeping(id, ReadingKinds::ALL)
    }

    /// Delete a book, remembering only `keep` for a later re-import.
    ///
    /// `delete_book` is this with `ReadingKinds::ALL`, which is what every
    /// caller wanted before the choice existed. The variants that take a choice
    /// are separate methods rather than a changed signature because 18 call
    /// sites delete a book, and only the two confirmation dialogs have anything
    /// to ask.
    pub fn delete_book_keeping(&self, id: i64, keep: ReadingKinds) -> Result<()> {
        // Owner field report, 2026-10-02: every surface shows a comic as
        // its series — the collapsed card, the drawer, the page — so
        // "delete this" at one chapter's book row removed one chapter of
        // seventy and left the rest. A comic chapter is therefore deleted
        // at its series' scope, everywhere, as one semantic. The choice
        // travels with it: one card is every chapter, so one answer covers
        // every chapter.
        if let Some(series_id) = self.comic_series_id_for_book(id)? {
            return self.delete_comic_series_keeping(series_id, keep);
        }
        self.delete_book_single(id, keep)
    }

    /// The series a comic chapter belongs to, if the book is one.
    fn comic_series_id_for_book(&self, book_id: i64) -> Result<Option<i64>> {
        let conn = self.conn();
        Ok(conn
            .query_row(
                "SELECT series_id FROM comic_chapters WHERE book_id = ?1",
                params![book_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Delete a comic series: every chapter through the same single-book
    /// path (so overrides, thumbnails, files and folders are handled
    /// identically), then the series row itself. The series folder goes
    /// with the last chapter's cleanup.
    #[allow(dead_code)] // `delete_book_keeping` calls the _keeping form directly
    pub fn delete_comic_series(&self, series_id: i64) -> Result<()> {
        self.delete_comic_series_keeping(series_id, ReadingKinds::ALL)
    }

    pub fn delete_comic_series_keeping(&self, series_id: i64, keep: ReadingKinds) -> Result<()> {
        let book_ids: Vec<i64> = {
            let conn = self.conn();
            let mut stmt = conn.prepare_cached(
                "SELECT book_id FROM comic_chapters WHERE series_id = ?1
                 ORDER BY chapter_number ASC",
            )?;
            let rows = stmt.query_map(params![series_id], |r| r.get::<_, i64>(0))?;
            rows.collect::<std::result::Result<Vec<_>, _>>()?
        };
        for id in book_ids {
            self.delete_book_single(id, keep)?;
        }
        let conn = self.conn();
        conn.execute("DELETE FROM comic_series WHERE id = ?1", params![series_id])?;
        Ok(())
    }

    /// How many book rows deleting these ids would remove. Comic
    /// selections take their whole series with them, so the confirmation
    /// dialog counts every chapter, not the one card that was clicked.
    pub fn delete_scope_count(&self, ids: &[i64]) -> usize {
        let mut unique: Vec<i64> = ids.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.is_empty() {
            return 0;
        }
        let conn = self.conn();
        let mut total = 0usize;
        for chunk in unique.chunks(500) {
            let holders = vec!["?"; chunk.len()].join(",");
            // Regular books in the selection…
            let regular: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM books
                         WHERE id IN ({holders})
                           AND id NOT IN (SELECT book_id FROM comic_chapters)"
                    ),
                    rusqlite::params_from_iter(chunk.iter()),
                    |r| r.get(0),
                )
                .unwrap_or(0);
            // …plus every chapter of every series the selection touches.
            let comic: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM comic_chapters
                         WHERE series_id IN (
                             SELECT DISTINCT series_id FROM comic_chapters
                             WHERE book_id IN ({holders})
                         )"
                    ),
                    rusqlite::params_from_iter(chunk.iter()),
                    |r| r.get(0),
                )
                .unwrap_or(0);
            total += (regular + comic) as usize;
        }
        total
    }

    fn delete_book_single(&self, id: i64, keep: ReadingKinds) -> Result<()> {
        let book = match self.get_book(id)? {
            Some(b) => b,
            None => return Ok(()),
        };
        // Capture the metadata first: the row is about to go, and re-importing
        // the same file should not lose your work. This runs for every deleted
        // book, edited or not, and it has to -- not every edit path stashes on
        // its own (the comic series editor does not), so making the capture
        // conditional would lose real work. What the capture must not do is
        // decide what gets *reported* later; see `restore_overrides`.
        let _ = self.capture_overrides_before_delete(id);
        // And the reading data, which the cascade below destroys and which
        // cannot be derived from the file again: the place in the book, the
        // bookmarks, the highlights, the PDF ink, the shelf it sat on.
        // Same fingerprint, same lifecycle, separate table -- see
        // `db::reading_stash` for what is deliberately left out and why.
        let _ = self.remember_reading_kinds(id, keep);
        {
            let conn = self.conn();
            let _ = conn.execute(
                "DELETE FROM book_content_fts WHERE book_id = ?1",
                params![id],
            );
            let _ = conn.execute(
                "DELETE FROM book_search_index_status WHERE book_id = ?1",
                params![id],
            );
            let _ = conn.execute("DELETE FROM page_ocr_cache WHERE book_id = ?1", params![id]);
            conn.execute("DELETE FROM books WHERE id = ?1", params![id])?;
        }
        let dir = book_dir(&book.uuid);
        // Item 2.22: a comic chapter lives in its series folder, addressed
        // library-relative, so it has no per-book folder to remove. Delete
        // the chapter's own files, and take the series folder with them when
        // this was its last chapter — a folder holding only covers of
        // deleted chapters is orphans and nothing else. Chapters are copied
        // to disk before their row is inserted, so any remaining archive
        // means a live chapter, not a race.
        if book.file_name.contains('/') {
            if book.file_path.is_file() {
                let _ = fs::remove_file(&book.file_path);
            }
            if let Some(cover) = &book.cover_path {
                if cover.is_file() {
                    let _ = fs::remove_file(cover);
                }
            }
            if let Some(series_dir) = book.file_path.parent() {
                // A placed chapter may still own a legacy per-book folder —
                // the field state of 2026-10-02 had covers stranded there.
                // That folder is entirely this book's, exactly like any
                // other book folder, so it goes with the book.
                if dir.exists() && dir != series_dir {
                    let _ = fs::remove_dir_all(&dir);
                }
                let has_archives = fs::read_dir(series_dir)
                    .map(|entries| {
                        entries.filter_map(|e| e.ok()).any(|e| {
                            e.path()
                                .extension()
                                .and_then(|x| x.to_str())
                                .is_some_and(|x| {
                                    x.eq_ignore_ascii_case("cbz") || x.eq_ignore_ascii_case("cbr")
                                })
                        })
                    })
                    .unwrap_or(true); // unreadable: assume occupied, leave it be
                if !has_archives {
                    let _ = fs::remove_dir_all(series_dir);
                }
            }
        } else if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
        // A0 step 3: drop the cover thumbnail so the cache cannot grow with
        // deleted books — both the cover-path key and the legacy uuid key a
        // pre-2026-10-05 import may still carry.
        crate::thumbs::remove_thumbnail(book.cover_path.as_deref(), &book.uuid);
        // The startup backfill skips itself when the book count matches its
        // last complete run. A delete followed by an import nets to the same
        // count, which would wrongly skip the new book, so forget the marker
        // here — the cost of an unnecessary pass is far lower than the cost of
        // a book permanently without a thumbnail.
        crate::thumbs::invalidate_backfill_marker(self);
        Ok(())
    }

    /// Point a book row at new stored file/cover names without touching any
    /// files. Used by the comic-series migration (item 2.22), which moves a
    /// chapter's file and updates its row in the same step, so path
    /// resolution never sees a half-moved book. `None` leaves that column
    /// exactly as it was.
    pub fn set_book_file_names(
        &self,
        book_id: i64,
        file_name: Option<&str>,
        cover_name: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn();
        match (file_name, cover_name) {
            (Some(f), Some(c)) => conn.execute(
                "UPDATE books SET file_name = ?1, cover_name = ?2 WHERE id = ?3",
                params![f, c, book_id],
            )?,
            (Some(f), None) => conn.execute(
                "UPDATE books SET file_name = ?1 WHERE id = ?2",
                params![f, book_id],
            )?,
            (None, Some(c)) => conn.execute(
                "UPDATE books SET cover_name = ?1 WHERE id = ?2",
                params![c, book_id],
            )?,
            (None, None) => 0,
        };
        Ok(())
    }

    /// Detailed reading position (chapter + in-chapter fraction).
    pub fn get_reading_progress(&self, book_id: i64) -> Result<Option<(usize, f64)>> {
        let conn = self.conn();
        let row = conn
            .query_row(
                "SELECT chapter_index, fraction FROM reading_progress WHERE book_id = ?1",
                params![book_id],
                |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, f64>(1)?)),
            )
            .optional()?;
        Ok(row)
    }

    /// Reading positions for many books at once — `get_reading_progress`
    /// batched. The dashboard feed used to call the single-book form once per
    /// Opened event; the step-4 `service.my_library()` budget exists to keep
    /// it batched. Same shape as `books_by_ids`: dedupe, chunk at 500,
    /// empty input is not an error and issues nothing.
    pub fn reading_progress_by_ids(&self, ids: &[i64]) -> Result<HashMap<i64, (usize, f64)>> {
        let mut out: HashMap<i64, (usize, f64)> = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let mut unique: Vec<i64> = ids.to_vec();
        unique.sort_unstable();
        unique.dedup();

        let conn = self.conn();
        for chunk in unique.chunks(500) {
            let holders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT book_id, chapter_index, fraction FROM reading_progress \
                 WHERE book_id IN ({holders})"
            );
            let mut stmt = conn.prepare(&sql)?;
            let params = rusqlite::params_from_iter(chunk.iter());
            let rows = stmt.query_map(params, |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    (r.get::<_, i64>(1)? as usize, r.get::<_, f64>(2)?),
                ))
            })?;
            for row in rows {
                let (id, progress) = row?;
                out.insert(id, progress);
            }
        }
        Ok(out)
    }

    /// Books that have a saved reading position, most recently saved first,
    /// each paired with the chapter the position sits in — Home's pager
    /// source (§60). The `reading_progress` row is the truth about "in
    /// progress": it exists once a reader saves a position and goes when the
    /// position is cleared, which is exactly the card's contract. Books are
    /// re-sequenced by hand because `books_by_ids` answers with a map.
    pub fn books_in_progress(&self, limit: usize) -> Result<Vec<(Book, usize)>> {
        // Scoped, and the scope is the whole fix. The catalog is one
        // connection behind one *non-reentrant* mutex, so a guard held across
        // another `Catalog` call — here `books_by_ids`, which takes the same
        // lock — deadlocks the calling thread with the lock in its own hands.
        // The thread that froze was Home's snapshot worker, and because it
        // froze holding the lock, the first page build froze behind it: splash
        // on screen, window never realized, nothing spinning (pitfalls §106).
        let rows_out: Vec<(i64, usize)> = {
            let conn = self.conn();
            let mut stmt = conn.prepare_cached(
                "SELECT book_id, chapter_index FROM reading_progress \
                 ORDER BY updated_at DESC LIMIT ?1",
            )?;
            let mut out: Vec<(i64, usize)> = Vec::new();
            let rows = stmt.query_map(params![limit as i64], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? as usize))
            })?;
            for row in rows {
                out.push(row?);
            }
            out
        };
        if rows_out.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<i64> = rows_out.iter().map(|(id, _)| *id).collect();
        let books = self.books_by_ids(&ids)?;
        Ok(rows_out
            .into_iter()
            .filter_map(|(id, chapter)| books.get(&id).map(|b| (b.clone(), chapter)))
            .collect())
    }

    /// Save position and update the books.progress percent (0–100).
    ///
    /// For readers whose saved positions start at zero, which is most of them:
    /// EPUB chapters and comic pages. PDF numbers its pages from 1 and calls
    /// [`Catalog::set_reading_progress_from`] with that base instead.
    pub fn set_reading_progress(
        &self,
        book_id: i64,
        chapter_index: usize,
        fraction: f64,
        chapter_count: usize,
    ) -> Result<()> {
        self.set_reading_progress_from(book_id, chapter_index, fraction, chapter_count, 0)
    }

    /// As [`set_reading_progress`], for a reader whose saved position starts at
    /// `first_index` rather than zero.
    ///
    /// PDF numbers pages from 1; comics and EPUB from 0. The percentage has to
    /// subtract the base, because the same column holds both kinds and the
    /// formula cannot tell them apart. Without the subtraction every PDF book
    /// reads one page ahead of where it actually is: never 0% on the first
    /// page, and 100% a page before the end.
    ///
    /// The stored `chapter_index` deliberately keeps whatever base the reader
    /// restores from. This fixes the displayed percentage without moving
    /// anyone's saved position, so nothing migrates, no bookmark shifts, and a
    /// book opened tomorrow lands on the same page it left today.
    pub fn set_reading_progress_from(
        &self,
        book_id: i64,
        chapter_index: usize,
        fraction: f64,
        chapter_count: usize,
        first_index: usize,
    ) -> Result<()> {
        let conn = self.conn();
        let frac = fraction.clamp(0.0, 1.0);
        let now = chrono_like_now();
        let saved = conn.execute(
            "INSERT INTO reading_progress (book_id, chapter_index, fraction, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(book_id) DO UPDATE SET
               chapter_index = excluded.chapter_index,
               fraction = excluded.fraction,
               updated_at = excluded.updated_at",
            params![book_id, chapter_index as i64, frac, now],
        )?;
        // Overall percent across chapters, in the reader's own base: how many
        // whole units past the first one, plus the fraction of the current one.
        let reached = chapter_index.saturating_sub(first_index) as f64 + frac;
        let overall = if chapter_count == 0 {
            0.0
        } else {
            reached / (chapter_count as f64) * 100.0
        };
        let pct = overall.round().clamp(0.0, 100.0) as i64;
        let saved = saved
            + conn.execute(
                "UPDATE books SET progress = ?1 WHERE id = ?2",
                params![pct, book_id],
            )?;
        drop(conn);
        // Reading activity, not content: this runs on every page turn, and it
        // is the write that used to evict the whole page cache mid-session
        // (the field run measured the cache mostly dead for exactly this
        // reason).
        self.note_activity_rows(saved);

        // Deliberately NOT refreshing the sidecar here.
        //
        // This runs on every page turn. Rewriting a JSON file that often would
        // be pointless disk traffic, and the thing it would protect — your
        // exact place in a book — is the least valuable field in the backup
        // and the one most quickly re-found. `checkpoint_session` in the
        // reader already persists progress to the database on leaving a book,
        // and the sidecar picks the position up on the next real edit.
        //
        // Worth stating rather than leaving as an omission: everything else
        // that changes a book does refresh it, so a reader glancing at those
        // call sites would otherwise read this one as a bug.
        Ok(())
    }

    /// Translate a book's spine-keyed rows through a reading-order change
    /// (Phase 6 step 10). `order` is the *new* spine as old indices —
    /// `order[j]` is the chapter that now sits at position `j` — so a row on
    /// old index `i` moves to the `j` where `order[j] == i`.
    ///
    /// One `CASE` statement per table, not a pair-by-pair run of updates:
    /// a swap performed as two `UPDATE`s undoes itself. The annotations'
    /// stored locator JSON is rewritten field by field — `spine_href` is the
    /// primary anchor there, so this is belt and braces, but a stale
    /// `spine_index` beside a true href is a bug factory.
    ///
    /// The pending `patches` rows are history, not state — their
    /// `chapter_index` is where the edit was *made* — and they are keyed by
    /// href when it matters, so they are not remapped.
    pub fn remap_spine_indices(&self, book_id: i64, order: &[usize]) -> Result<()> {
        let conn = self.conn();
        let moved: Vec<(usize, usize)> = order
            .iter()
            .enumerate()
            .filter_map(|(new, &old)| (old != new).then_some((old, new)))
            .collect();
        if moved.is_empty() {
            return Ok(());
        }
        let cases = moved
            .iter()
            .map(|(old, new)| format!("WHEN {old} THEN {new}"))
            .collect::<Vec<_>>()
            .join(" ");
        for table in [
            "reading_progress",
            "annotations",
            "saved_words",
            "reading_bookmarks",
        ] {
            conn.execute(
                &format!(
                    "UPDATE {table} SET chapter_index = CASE chapter_index {cases} \
                     ELSE chapter_index END WHERE book_id = ?1"
                ),
                params![book_id],
            )?;
        }
        // The annotations' locator JSON: rewrite `spine_index` in place,
        // preserving every other field — including fields a future version
        // might add that this one does not know.
        let mut stmt =
            conn.prepare("SELECT id, cfi FROM annotations WHERE book_id = ?1 AND cfi IS NOT NULL")?;
        let rows: Vec<(i64, String)> = stmt
            .query_map(params![book_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        drop(stmt);
        for (id, cfi) in rows {
            let Ok(mut locator) = serde_json::from_str::<serde_json::Value>(&cfi) else {
                continue; // not ours to touch
            };
            // The locator shape is `{"start": {...}, "end": {...}}` with the
            // spine_index inside each endpoint (engine.rs `locator_to_json`).
            let mut changed = false;
            for endpoint in ["start", "end"] {
                let Some(point) = locator.get_mut(endpoint) else {
                    continue;
                };
                let Some(old) = point.get("spine_index").and_then(|v| v.as_u64()) else {
                    continue;
                };
                let Some(new) = order
                    .iter()
                    .position(|&o| o as u64 == old)
                    .filter(|&new| new as u64 != old)
                else {
                    continue; // unmoved, or off the end of the new spine
                };
                point["spine_index"] = serde_json::json!(new);
                changed = true;
            }
            if changed {
                if let Ok(text) = serde_json::to_string(&locator) {
                    conn.execute(
                        "UPDATE annotations SET cfi = ?1 WHERE id = ?2",
                        params![text, id],
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// Shared projection so every book query returns the same column order.
pub(crate) const BOOK_COLUMNS: &str =
    "books.id, books.uuid, books.title, books.authors, books.series, \
     books.description, books.format, books.file_name, books.file_hash, books.cover_name, \
     books.added_at, books.progress, books.rating, books.publisher, books.published, \
     books.series_index, books.last_opened_at";

/// How wide `BOOK_COLUMNS` is, and therefore the index the first extra
/// column of a `SELECT {BOOK_COLUMNS}, extra …` query lands on.
///
/// Hand-counted numbers are how the reading list broke: `list_reading_list`
/// read its own three columns from 16, 17 and 18, and §50's `last_opened_at`
/// moved them all one to the right without touching that file. The constant
/// lives beside the projection and the test below counts the projection, so
/// the next column added fails in one place with a sentence rather than in
/// six tests with an index.
pub(crate) const BOOK_COLUMN_COUNT: usize = 17;

/// Sessions longer than this are almost certainly an idle window.
const MAX_SESSION_SECONDS: i64 = 6 * 60 * 60;

/// Fill tags + resolved paths for a freshly queried batch of books.
fn hydrate_books(conn: &Connection, books: &mut [Book]) -> Result<()> {
    if books.is_empty() {
        return Ok(());
    }

    // One query for every book's tags, rather than one query per book. With a
    // few hundred books the old loop was the dominant cost of opening any page
    // that showed a list.
    // Bound parameters, not interpolated ids. The values are `i64`s straight
    // from the database, so nothing here was injectable — but this was the
    // one dynamic `IN (...)` in the codebase built by string concatenation
    // while `books_by_ids` and `finished_ids_among` next door both use
    // placeholders. An inconsistency in a security-relevant pattern is how
    // the next one gets written against user input, so it now matches them.
    let holders = vec!["?"; books.len()].join(",");
    let sql = format!(
        "SELECT bt.book_id, t.name FROM tags t
         JOIN book_tags bt ON bt.tag_id = t.id
         WHERE bt.book_id IN ({holders})
         ORDER BY t.name COLLATE NOCASE"
    );
    let ids: Vec<i64> = books.iter().map(|b| b.id).collect();

    let mut by_book: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
    {
        // Plain prepare: the placeholder count varies with the page size, so
        // caching would grow the statement cache without bound.
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(ids.iter()), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (book_id, tag) = row?;
            by_book.entry(book_id).or_default().push(tag);
        }
    }

    for book in books.iter_mut() {
        book.tags = by_book.remove(&book.id).unwrap_or_default();
        book.cover_path = book
            .cover_name
            .as_ref()
            .map(|name| resolve_library_file(&book.uuid, name));
        book.file_path = resolve_library_file(&book.uuid, &book.file_name);
    }
    Ok(())
}

fn row_to_shelf(row: &rusqlite::Row<'_>) -> rusqlite::Result<Shelf> {
    let kind: String = row.get(2)?;
    Ok(Shelf {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: ShelfKind::from_str_lossy(&kind),
        description: row.get(3)?,
        rules: row.get(4)?,
        position: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        book_count: 0,
    })
}

/// `ALTER TABLE ... ADD COLUMN` guarded by a PRAGMA lookup, so migrations stay
/// idempotent on databases created by older versions.
fn add_column_if_missing(conn: &Connection, table: &str, column: &str, ty: &str) -> Result<()> {
    let mut stmt = conn.prepare_cached(&format!("PRAGMA table_info({table})"))?;
    let existing: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !existing.iter().any(|c| c.eq_ignore_ascii_case(column)) {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ty}"))?;
    }
    Ok(())
}

/// Longest and current run of consecutive days, given day keys (`YYYY-MM-DD`)
/// sorted newest first.
fn streaks(days_desc: &[String]) -> (i64, i64) {
    if days_desc.is_empty() {
        return (0, 0);
    }
    let nums: Vec<i64> = days_desc.iter().filter_map(|d| days_from_iso(d)).collect();
    if nums.is_empty() {
        return (0, 0);
    }

    // The user's today, not UTC's. `days_desc` is now bucketed by local day
    // (see `local_day_sql`), so comparing it against a UTC "today" would be
    // an off-by-one-day for anyone east or west of Greenwich for part of the
    // clock — including the 05:30 window that broke streaks at UTC+05:30.
    let today = days_from_iso(&local_today()).unwrap_or(nums[0]);
    // A streak is "current" if the newest day is today or yesterday.
    let mut current = 0;
    if today - nums[0] <= 1 {
        current = 1;
        for pair in nums.windows(2) {
            if pair[0] - pair[1] == 1 {
                current += 1;
            } else {
                break;
            }
        }
    }

    let mut longest = 1;
    let mut run = 1;
    for pair in nums.windows(2) {
        if pair[0] - pair[1] == 1 {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 1;
        }
    }
    (current, longest)
}

fn days_from_iso(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    Some(days_from_civil(y, m, d))
}

/// Howard Hinnant's `days_from_civil` — inverse of `civil_from_days` below.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Whole days since the Unix epoch, for weekday arithmetic.
pub fn days_since_epoch() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as i64)
        .unwrap_or(0)
}

/// Seconds to add to UTC to get the user's local wall-clock time.
///
/// # Why this exists
///
/// Every timestamp is *stored* as ISO-8601 UTC, which is right and does not
/// change. But every day-bucket used to be computed as the UTC date, and a
/// day-bucket is a **wall-clock** question: "did I read today?" means the
/// user's today, not Greenwich's.
///
/// At UTC+05:30 — the timezone this project is developed in — reading between
/// midnight and 05:30 local was filed under the *previous* day. That shifted
/// the 14-day chart, made "last 7 days" a window offset by five and a half
/// hours, and, worst of all, broke reading streaks: a late-night reader could
/// read every single night and still see the streak reset, because two
/// consecutive local days collapsed into one UTC day.
///
/// # Why SQLite computes it
///
/// The project deliberately has no `chrono`/`time` dependency, and reading
/// `/etc/localtime` by hand is a TZif parser nobody should write. SQLite is
/// already linked, already knows the OS timezone, and answers this in one
/// query. Computed once per process: the offset can technically change under
/// a running process (DST), but a reader app that is wrong for one evening
/// after a DST shift and right again on restart is an acceptable trade for
/// not carrying a timezone database.
pub fn local_offset_seconds() -> i64 {
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        // A scratch in-memory connection: this must work before (and
        // independently of) the catalog being open.
        let Ok(conn) = Connection::open_in_memory() else {
            return 0;
        };
        conn.query_row(
            "SELECT CAST(strftime('%s', 'now', 'localtime') AS INTEGER)
                  - CAST(strftime('%s', 'now') AS INTEGER)",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
    })
}

/// SQL fragment: the **local** calendar day (`YYYY-MM-DD`) of a stored UTC
/// timestamp column.
///
/// Use this anywhere a query groups or filters by day. Writing
/// `substr(col, 1, 10)` instead takes the UTC date and reintroduces the bug
/// described on [`local_offset_seconds`].
///
/// `datetime(col, 'localtime')` is not used here: it would make the result
/// depend on the timezone of whatever process runs the query, whereas the
/// offset above is resolved once and shared with the Rust-side day maths, so
/// SQL and Rust always agree on where a day boundary is.
pub fn local_day_sql(column: &str) -> String {
    let offset = local_offset_seconds();
    format!("substr(datetime({column}, '{offset:+} seconds'), 1, 10)")
}

/// ISO-8601 **UTC** timestamp for the instant of local midnight, `days` ago.
///
/// The value is still UTC because that is what the stored columns are
/// compared against; the *boundary* it names is the user's midnight, not
/// Greenwich's. That is the whole distinction: "the last 7 days" should start
/// at 00:00 in the user's kitchen.
pub fn iso_days_ago(days: i64) -> String {
    iso_days_ago_at(days, now_unix(), local_offset_seconds())
}

/// [`iso_days_ago`] with the clock and the timezone injected.
///
/// Split out so the day maths is testable without depending on the machine's
/// timezone — `docs/pitfalls.md` §19: a test run in UTC would pass on every
/// version of this function, including the broken one.
fn iso_days_ago_at(days: i64, now: i64, offset: i64) -> String {
    let then = (now - days.max(0) * 86400).max(0);
    // Snap to midnight *in local time*: shift into local, truncate the
    // day there, then shift back to UTC for storage comparison.
    let local = then + offset;
    let local_midnight = local - local.rem_euclid(86400);
    let utc_midnight = (local_midnight - offset).max(0);
    format_unix_utc(utc_midnight as u64)
}

/// Seconds since the Unix epoch, or 0 if the clock is before it.
fn now_unix() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The local calendar date `days` ago, as `YYYY-MM-DD`.
///
/// The label counterpart to [`iso_days_ago`]: that returns a UTC *instant* to
/// compare a column against, this returns the *day string* a
/// [`local_day_sql`] bucket will carry. Chart code needs the second one, and
/// using `iso_days_ago(n)[..10]` for it is wrong — that is the UTC date of a
/// local midnight, which is the previous day for any positive offset.
pub fn local_day_ago(days: i64) -> String {
    local_day_ago_at(days, now_unix(), local_offset_seconds())
}

/// [`local_day_ago`] with the clock and timezone injected, for tests.
fn local_day_ago_at(days: i64, now: i64, offset: i64) -> String {
    let local = (now + offset - days.max(0) * 86400).max(0);
    format_unix_utc(local as u64)[..10].to_string()
}

/// Today's local calendar date as `YYYY-MM-DD`.
///
/// The counterpart to [`local_day_sql`] on the Rust side, so streak maths and
/// chart labels agree with what the queries bucketed.
pub fn local_today() -> String {
    local_day_ago_at(0, now_unix(), local_offset_seconds())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Title,
    Author,
    Added,
}

/// The All books page's sort order (decision 167): six keys, either
/// direction, each a plain column order so the search SQL can take it
/// as its ORDER BY verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySort {
    RecentlyRead,
    RecentlyAdded,
    Title,
    Author,
    Progress,
    Rating,
}

impl LibrarySort {
    pub const ALL: [LibrarySort; 6] = [
        LibrarySort::RecentlyRead,
        LibrarySort::RecentlyAdded,
        LibrarySort::Title,
        LibrarySort::Author,
        LibrarySort::Progress,
        LibrarySort::Rating,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LibrarySort::RecentlyRead => "Recently read",
            LibrarySort::RecentlyAdded => "Recently added",
            LibrarySort::Title => "Title A–Z",
            LibrarySort::Author => "Author A–Z",
            LibrarySort::Progress => "Progress",
            LibrarySort::Rating => "Rating",
        }
    }

    /// The ORDER BY body for this key in this direction. Unread books
    /// have no last-opened stamp and sort last either way.
    pub fn order(self, asc: bool) -> String {
        let dir = if asc { "ASC" } else { "DESC" };
        let body = match self {
            LibrarySort::RecentlyRead => {
                if asc {
                    "books.last_opened_at ASC NULLS LAST".to_string()
                } else {
                    "books.last_opened_at DESC".to_string()
                }
            }
            LibrarySort::RecentlyAdded => format!("books.added_at {dir}"),
            LibrarySort::Title => {
                format!("books.sort_title COLLATE NOCASE {dir}")
            }
            LibrarySort::Author => {
                format!("books.authors COLLATE NOCASE {dir}, books.sort_title COLLATE NOCASE {dir}")
            }
            LibrarySort::Progress => format!("books.progress {dir}"),
            LibrarySort::Rating => format!("books.rating {dir}"),
        };
        body
    }
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Title => "Title",
            SortKey::Author => "Author",
            SortKey::Added => "Added",
        }
    }

    pub const ALL: &'static [SortKey] = &[SortKey::Title, SortKey::Author, SortKey::Added];
}

fn row_to_book(row: &rusqlite::Row<'_>) -> rusqlite::Result<Book> {
    let format_str: String = row.get(6)?;
    Ok(Book {
        id: row.get(0)?,
        uuid: row.get(1)?,
        title: row.get(2)?,
        authors: row.get(3)?,
        series: row.get(4)?,
        description: row.get(5)?,
        format: BookFormat::from_str_lossy(&format_str),
        file_name: row.get(7)?,
        file_hash: row.get(8)?,
        cover_name: row.get(9)?,
        added_at: row.get(10)?,
        progress: row.get::<_, i64>(11)? as u8,
        // Older rows predate the column; treat a read failure as unrated.
        rating: row.get::<_, i64>(12).unwrap_or(0) as u8,
        publisher: row.get::<_, String>(13).unwrap_or_default(),
        published: row.get::<_, String>(14).unwrap_or_default(),
        series_index: row.get::<_, f64>(15).unwrap_or(0.0) as f32,
        last_opened_at: row.get::<_, Option<String>>(16).unwrap_or(None),
        tags: Vec::new(),
        cover_path: None,
        file_path: PathBuf::new(),
    })
}

fn row_to_annotation(row: &rusqlite::Row<'_>) -> rusqlite::Result<Annotation> {
    Ok(Annotation {
        id: row.get(0)?,
        book_id: row.get(1)?,
        kind: row.get(2)?,
        chapter_index: row.get(3)?,
        start_path: row.get(4)?,
        start_offset: row.get(5)?,
        end_path: row.get(6)?,
        end_offset: row.get(7)?,
        color: row.get(8)?,
        style: row.get(9)?,
        text_excerpt: row.get(10)?,
        note: row.get(11)?,
        cfi: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

fn row_to_saved_word(row: &rusqlite::Row<'_>) -> rusqlite::Result<SavedWord> {
    Ok(SavedWord {
        id: row.get(0)?,
        word: row.get(1)?,
        definition: row.get(2)?,
        dict_name: row.get(3)?,
        book_id: row.get(4)?,
        chapter_index: row.get(5)?,
        context_text: row.get(6)?,
        created_at: row.get(7)?,
        known: row.get::<_, i64>(8)? != 0,
    })
}

fn row_to_reading_bookmark(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReadingBookmark> {
    Ok(ReadingBookmark {
        id: row.get(0)?,
        book_id: row.get(1)?,
        chapter_index: row.get(2)?,
        fraction: row.get(3)?,
        label: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn tags_for_book(conn: &Connection, book_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT t.name FROM tags t
         JOIN book_tags bt ON bt.tag_id = t.id
         WHERE bt.book_id = ?1
         ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![book_id], |r| r.get(0))?;
    let mut tags = Vec::new();
    for t in rows {
        tags.push(t?);
    }
    Ok(tags)
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Current time in the same ISO-8601 UTC format every stored timestamp uses.
pub fn chrono_like_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc(secs)
}

fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let tod = secs % 86400;
    let (y, m, d) = civil_from_days(days);
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

pub fn hash_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf_rules::{MatchMode, Rule, RuleField, RuleOp, RuleSet};

    #[test]
    fn reading_progress_by_ids_batches_and_skips_missing() {
        let cat = Catalog::open_in_memory().unwrap();
        // Three books; progress on two of them, repeated ids in the input
        // like a feed that mentions the same book twice.
        let a = seed(&cat, "Alpha", "A", &[]);
        let b = seed(&cat, "Beta", "B", &[]);
        let c = seed(&cat, "Gamma", "C", &[]);
        cat.set_reading_progress(a, 2, 0.25, 10).unwrap();
        cat.set_reading_progress(b, 4, 0.5, 8).unwrap();

        // No ids: not an error, no statements.
        assert!(cat.reading_progress_by_ids(&[]).unwrap().is_empty());

        let out = cat.reading_progress_by_ids(&[a, b, a, c]).unwrap();
        assert_eq!(out.len(), 2, "repeats collapse, missing ids are absent");
        assert_eq!(out[&a], (2usize, 0.25));
        assert_eq!(out[&b], (4usize, 0.5));
        assert!(!out.contains_key(&c));
    }

    #[test]
    fn remap_spine_indices_moves_every_spine_keyed_row() {
        // A reading-order change (Phase 6 step 10) must carry position,
        // highlights, saved words and bookmarks with it — and rewrite the
        // stored locators' spine_index without disturbing their other
        // fields. What it must not touch: another book's rows, or a row on
        // a chapter the order did not move.
        let cat = Catalog::open_in_memory().unwrap();
        let book = seed(&cat, "Remap", "R", &[]);
        let other = seed(&cat, "Other", "O", &[]);

        // Everything sits on old chapter 1; one annotation sits on 2.
        cat.set_reading_progress(book, 1, 0.5, 4).unwrap();
        cat.set_reading_progress(other, 1, 0.9, 4).unwrap();
        let moved = cat
            .insert_annotation(
                book,
                "highlight",
                1,
                "",
                0,
                "",
                0,
                "yellow",
                "solid",
                "moved excerpt",
                "n",
            )
            .unwrap();
        let still = cat
            .insert_annotation(
                book,
                "highlight",
                2,
                "",
                0,
                "",
                0,
                "yellow",
                "solid",
                "still excerpt",
                "n",
            )
            .unwrap();
        cat.update_annotation_cfi(
            moved,
            r#"{"kalam_locator":1,"start":{"spine_href":"ch2.xhtml","spine_index":1,"char_offset":10,"locator_version":1,"quote":{"prefix":"","exact":"moved","suffix":""},"spine_fraction":0.1,"book_progression":0.05},"end":{"spine_href":"ch2.xhtml","spine_index":1,"char_offset":20,"locator_version":1,"quote":{"prefix":"","exact":"excerpt","suffix":""},"spine_fraction":0.12,"book_progression":0.06}}"#,
        )
        .unwrap();
        cat.update_annotation_cfi(
            still,
            r#"{"kalam_locator":1,"start":{"spine_href":"ch3.xhtml","spine_index":2,"char_offset":1,"locator_version":1},"end":{"spine_href":"ch3.xhtml","spine_index":2,"char_offset":9,"locator_version":1}}"#,
        )
        .unwrap();
        cat.insert_saved_word("word", "def", None, Some(book), Some(1), None)
            .unwrap();
        cat.insert_saved_word("otherword", "def", None, Some(other), Some(1), None)
            .unwrap();
        cat.insert_reading_bookmark(book, 1, 0.5, "mark").unwrap();

        // New spine as old indices: old 1 reads first now.
        cat.remap_spine_indices(book, &[1, 0, 2]).unwrap();

        assert_eq!(cat.get_reading_progress(book).unwrap(), Some((0, 0.5)));
        assert_eq!(cat.get_reading_progress(other).unwrap(), Some((1, 0.9)));
        let annotations = cat.get_annotations_for_book(book).unwrap();
        let moved_row = annotations.iter().find(|a| a.id == moved).unwrap();
        let still_row = annotations.iter().find(|a| a.id == still).unwrap();
        assert_eq!(moved_row.chapter_index, 0);
        assert_eq!(still_row.chapter_index, 2, "an unmoved chapter stays put");
        // The locator's spine_index moved with the row; href and offsets
        // survive verbatim.
        let cfi: serde_json::Value =
            serde_json::from_str(moved_row.cfi.as_deref().unwrap()).unwrap();
        assert_eq!(cfi["start"]["spine_index"], 0);
        assert_eq!(cfi["end"]["spine_index"], 0);
        assert_eq!(cfi["start"]["spine_href"], "ch2.xhtml");
        assert_eq!(cfi["start"]["char_offset"], 10);
        let still_cfi: serde_json::Value =
            serde_json::from_str(still_row.cfi.as_deref().unwrap()).unwrap();
        assert_eq!(
            still_cfi["start"]["spine_index"], 2,
            "unmoved locator untouched"
        );
        let words = cat.get_saved_words_for_scope(book, "book").unwrap();
        assert_eq!(words[0].chapter_index, Some(0));
        let marks = cat.list_reading_bookmarks(book).unwrap();
        assert_eq!(marks[0].chapter_index, 0);
        let other_words = cat.get_saved_words_for_scope(other, "book").unwrap();
        assert_eq!(
            other_words[0].chapter_index,
            Some(1),
            "other books untouched"
        );

        // An identity order is a no-op, not a shuffle.
        cat.remap_spine_indices(book, &[0, 1, 2]).unwrap();
        assert_eq!(cat.get_reading_progress(book).unwrap(), Some((0, 0.5)));
    }

    fn seed(cat: &Catalog, title: &str, authors: &str, tags: &[&str]) -> i64 {
        let uuid = format!("uuid-{title}");
        let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
        cat.insert_book(
            &uuid,
            title,
            authors,
            None,
            "",
            BookFormat::Epub,
            "book.epub",
            &format!("hash-{title}"),
            None,
            &tags,
        )
        .expect("insert")
    }

    #[test]
    fn migrations_land_on_current_version() {
        let cat = Catalog::open_in_memory().unwrap();
        let conn = cat.conn.lock().unwrap();
        let v: i64 = conn
            .query_row("SELECT version FROM schema_version LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    #[test]
    fn v19_retires_the_underline_colour_into_the_style() {
        // Decision 28: "underline" the colour becomes underline the
        // style in the default yellow — unless the row already carried
        // a deliberate style of its own, which it keeps.
        let cat = Catalog::open_in_memory().unwrap();
        let book = seed(&cat, "Underline Migration", "A", &[]);
        {
            let conn = cat.conn();
            for (style, text) in [("solid", "plain"), ("squiggly", "wavy")] {
                conn.execute(
                    "INSERT INTO annotations \
                     (book_id, kind, chapter_index, start_path, start_offset, \
                      end_path, end_offset, color, style, text_excerpt, note, \
                      created_at, updated_at) \
                     VALUES (?1, 'highlight', 0, '', 0, '', 1, 'underline', ?2, ?3, '', '', '')",
                    params![book, style, text],
                )
                .unwrap();
            }
            conn.execute("UPDATE schema_version SET version = 18", [])
                .unwrap();
        }
        cat.migrate().unwrap();
        let rows = cat.get_annotations_for_book(book).unwrap();
        let plain = rows.iter().find(|r| r.text_excerpt == "plain").unwrap();
        assert_eq!(plain.style, "underline");
        assert_eq!(plain.color, "yellow");
        let wavy = rows.iter().find(|r| r.text_excerpt == "wavy").unwrap();
        assert_eq!(wavy.style, "squiggly", "a deliberate style survives");
        assert_eq!(wavy.color, "yellow");
    }

    /// A database written before v23 could hold the same word once per
    /// book, because the existence check was book-scoped. Creating the
    /// unique index over such a table fails, and `migrate` propagates its
    /// error to `Catalog::open` — so the app would not start at all. The
    /// migration therefore merges first: oldest row kept, `known` carried
    /// over if any copy of the word had it.
    #[test]
    fn v23_merges_duplicate_saved_words_before_making_the_word_unique() {
        let cat = Catalog::open_in_memory().unwrap();
        let book = seed(&cat, "Words Migration", "A", &[]);
        {
            let conn = cat.conn();
            // Recreate the v22 shape: same index name, not unique.
            conn.execute_batch(
                "DROP INDEX IF EXISTS idx_saved_words_word; \
                 CREATE INDEX idx_saved_words_word \
                     ON saved_words(word COLLATE NOCASE);",
            )
            .unwrap();
            // Two rows for one word, as the old per-book check allowed.
            // The newer copy is the one marked known, so the merge has to
            // carry that flag onto the older row it keeps.
            for (n, known) in [(1, 0), (2, 1)] {
                let stamp = format!("2026-01-0{n}T00:00:00Z");
                conn.execute(
                    "INSERT INTO saved_words \
                         (word, definition, book_id, created_at, known) \
                     VALUES ('ubiquitous', 'present everywhere', ?1, ?2, ?3)",
                    params![book, stamp, known],
                )
                .unwrap();
            }
            conn.execute("UPDATE schema_version SET version = 22", [])
                .unwrap();
        }

        cat.migrate().unwrap();

        let rows = cat.list_saved_words("", None).unwrap();
        assert_eq!(rows.len(), 1, "the duplicates merge into one entry");
        assert!(rows[0].known, "known survives the merge if any copy had it");
        assert_eq!(rows[0].book_id, Some(book));

        let dup = cat.conn().execute(
            "INSERT INTO saved_words (word, definition, created_at) \
             VALUES ('ubiquitous', 'x', '')",
            [],
        );
        assert!(dup.is_err(), "the index is unique again after migrating");
    }

    #[test]
    fn saved_words_known_flag_round_trips_and_filters() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = cat
            .insert_saved_word(
                "serendipity",
                "a happy accident",
                Some("WordNet"),
                None,
                None,
                Some("luck, chance"),
            )
            .unwrap();
        let b = cat
            .insert_saved_word(
                "wander",
                "to walk aimlessly",
                Some("WordNet"),
                None,
                None,
                None,
            )
            .unwrap();

        // Fresh rows are unknown (to review).
        let all = cat.list_saved_words("", None).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|w| !w.known));
        assert_eq!(cat.list_saved_words("", Some(false)).unwrap().len(), 2);
        assert!(cat.list_saved_words("", Some(true)).unwrap().is_empty());

        // Mark one known; the flag round-trips and the filters split.
        cat.set_saved_word_known(a, true).unwrap();
        let known = cat.list_saved_words("", Some(true)).unwrap();
        assert_eq!(known.len(), 1);
        assert_eq!(known[0].id, a);
        assert!(known[0].known);
        let review = cat.list_saved_words("", Some(false)).unwrap();
        assert_eq!(review.len(), 1);
        assert_eq!(review[0].id, b);

        // Toggling back works too.
        cat.set_saved_word_known(a, false).unwrap();
        assert_eq!(cat.list_saved_words("", Some(true)).unwrap().len(), 0);
        assert_eq!(cat.list_saved_words("", Some(false)).unwrap().len(), 2);

        // Search still combines with the filter.
        cat.set_saved_word_known(b, true).unwrap();
        let hits = cat.list_saved_words("wan", Some(true)).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].word, "wander");
        assert!(cat
            .list_saved_words("serendipity", Some(true))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn manual_shelf_membership_round_trips() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "Dune", "Frank Herbert", &["scifi"]);
        let b = seed(&cat, "Emma", "Jane Austen", &["classic"]);
        let shelf_id = cat
            .create_shelf("Favourites", ShelfKind::Manual, "", "")
            .unwrap();

        cat.add_book_to_shelf(shelf_id, a).unwrap();
        cat.add_book_to_shelf(shelf_id, b).unwrap();
        // Duplicate add must not create a second row.
        cat.add_book_to_shelf(shelf_id, a).unwrap();

        let shelf = cat.get_shelf(shelf_id).unwrap().unwrap();
        assert_eq!(shelf.book_count, 2);

        cat.remove_book_from_shelf(shelf_id, b).unwrap();
        let shelf = cat.get_shelf(shelf_id).unwrap().unwrap();
        assert_eq!(shelf.book_count, 1);
        assert_eq!(cat.shelves_for_book(a).unwrap().len(), 1);
    }

    #[test]
    fn smart_shelf_filters_by_tag_and_progress() {
        let cat = Catalog::open_in_memory().unwrap();
        let dune = seed(&cat, "Dune", "Frank Herbert", &["scifi", "classic"]);
        seed(&cat, "Emma", "Jane Austen", &["classic"]);
        seed(&cat, "Neuromancer", "William Gibson", &["scifi"]);

        // Dune is half read; the others are untouched.
        cat.set_reading_progress(dune, 5, 0.5, 10).unwrap();

        let mut rules = RuleSet::default();
        rules
            .rules
            .push(Rule::new(RuleField::Tag, RuleOp::Is, "scifi"));
        rules
            .rules
            .push(Rule::new(RuleField::Progress, RuleOp::Is, "unread"));

        let id = cat
            .create_shelf("Unread scifi", ShelfKind::Smart, "", &rules.to_json())
            .unwrap();
        let shelf = cat.get_shelf(id).unwrap().unwrap();
        let books = cat.shelf_books(&shelf, SortKey::Title, "").unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].title, "Neuromancer");

        // Same rules with ANY should widen the result.
        let mut any = rules.clone();
        any.set_mode(MatchMode::Any);
        assert_eq!(cat.count_matching_rules(&any).unwrap(), 3);
    }

    #[test]
    fn smart_shelf_search_binds_alongside_rules() {
        let cat = Catalog::open_in_memory().unwrap();
        seed(&cat, "Dune", "Frank Herbert", &["scifi"]);
        seed(&cat, "Neuromancer", "William Gibson", &["scifi"]);

        let mut rules = RuleSet::default();
        rules
            .rules
            .push(Rule::new(RuleField::Tag, RuleOp::Is, "scifi"));
        let id = cat
            .create_shelf("Scifi", ShelfKind::Smart, "", &rules.to_json())
            .unwrap();
        let shelf = cat.get_shelf(id).unwrap().unwrap();

        // Regression: rule params and the search term share one statement.
        let hits = cat.shelf_books(&shelf, SortKey::Title, "neuro").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Neuromancer");
    }

    #[test]
    fn empty_smart_shelf_matches_nothing() {
        let cat = Catalog::open_in_memory().unwrap();
        seed(&cat, "Dune", "Frank Herbert", &["scifi"]);
        let id = cat.create_shelf("Empty", ShelfKind::Smart, "", "").unwrap();
        let shelf = cat.get_shelf(id).unwrap().unwrap();
        assert_eq!(shelf.book_count, 0);
    }

    #[test]
    fn reading_list_reorders() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        let b = seed(&cat, "B", "x", &[]);
        let c = seed(&cat, "C", "x", &[]);
        for id in [a, b, c] {
            cat.add_to_reading_list(id).unwrap();
        }

        let titles: Vec<String> = cat
            .list_reading_list()
            .unwrap()
            .iter()
            .map(|e| e.book.title.clone())
            .collect();
        assert_eq!(titles, vec!["A", "B", "C"]);

        cat.move_reading_list_entry(c, -1).unwrap();
        let titles: Vec<String> = cat
            .list_reading_list()
            .unwrap()
            .iter()
            .map(|e| e.book.title.clone())
            .collect();
        assert_eq!(titles, vec!["A", "C", "B"]);

        // Moving past the edge is a no-op, not an error.
        cat.move_reading_list_entry(a, -1).unwrap();
        assert_eq!(cat.list_reading_list().unwrap().len(), 3);
    }

    #[test]
    fn reading_list_note_and_meta_are_not_book_fields() {
        // Regression: list_reading_list once read position/note/added_at from
        // indices 12..14, which are actually progress/rating/publisher. Give
        // the book non-default values so the wrong reads would be visible.
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        cat.conn()
            .execute(
                "UPDATE books SET progress = 42, rating = 4, publisher = 'TestPub' WHERE id = ?1",
                params![a],
            )
            .unwrap();
        cat.add_to_reading_list(a).unwrap();
        cat.set_reading_list_note(a, "my note").unwrap();

        let entries = cat.list_reading_list().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].position, 0);
        assert_eq!(entries[0].note, "my note");
        assert!(!entries[0].added_at.is_empty());
        assert_ne!(entries[0].added_at, "TestPub");
        // The book row itself still hydrates its real values.
        assert_eq!(entries[0].book.progress, 42);
        assert_eq!(entries[0].book.rating, 4);
        assert_eq!(entries[0].book.publisher, "TestPub");
    }

    #[test]
    fn finishing_a_book_clears_it_from_the_reading_list() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        cat.add_to_reading_list(a).unwrap();
        assert!(cat.is_in_reading_list(a).unwrap());

        cat.set_book_finished(a, true).unwrap();
        assert!(!cat.is_in_reading_list(a).unwrap());
        assert!(cat.book_finished_at(a).unwrap().is_some());

        cat.set_book_finished(a, false).unwrap();
        assert!(cat.book_finished_at(a).unwrap().is_none());
    }

    #[test]
    fn auto_finish_fires_once() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        assert!(!cat.auto_finish_if_complete(a, 50).unwrap());
        assert!(cat.auto_finish_if_complete(a, 100).unwrap());
        assert!(!cat.auto_finish_if_complete(a, 100).unwrap());
    }

    #[test]
    fn opening_twice_in_an_hour_logs_one_event() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        cat.mark_book_opened(a).unwrap();
        cat.mark_book_opened(a).unwrap();
        let events = cat.list_events(Some(EventKind::Opened), "", 50).unwrap();
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn sessions_clamp_absurd_durations() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &[]);
        let sid = cat.start_reading_session(a, 0).unwrap();
        cat.end_reading_session(sid, 99_999_999, 10).unwrap();
        assert_eq!(cat.total_reading_seconds(a).unwrap(), MAX_SESSION_SECONDS);
    }

    #[test]
    fn tags_browse_counts_books() {
        let cat = Catalog::open_in_memory().unwrap();
        seed(&cat, "Dune", "Frank Herbert", &["scifi", "classic"]);
        seed(&cat, "Emma", "Jane Austen", &["classic"]);

        let tags = cat.list_tags_with_counts().unwrap();
        assert_eq!(tags[0], ("classic".to_string(), 2));
        assert_eq!(
            cat.books_with_tag("scifi", SortKey::Title).unwrap().len(),
            1
        );
    }

    #[test]
    fn stats_reflect_library_state() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "A", "x", &["t"]);
        seed(&cat, "B", "y", &[]);
        cat.set_reading_progress(a, 1, 0.5, 10).unwrap();

        let stats = cat.library_stats().unwrap();
        assert_eq!(stats.total_books, 2);
        assert_eq!(stats.reading, 1);
        assert_eq!(stats.unread, 1);
        assert_eq!(stats.minutes_by_day.len(), 14);
    }

    /// The sequence the owner actually performs, and the reason `import_hash`
    /// exists. Importing copies the file into the library; editing metadata
    /// rewrites that copy, so the copy's hash moves; deleting the book deletes
    /// the copy; re-importing comes from the owner's own original file, whose
    /// hash never changed. The edits must still come back, which means they have
    /// to be filed under the arrival fingerprint rather than the one the
    /// rewritten copy ended up with.
    ///
    /// `edits_survive_delete_and_reimport` does not cover this. It re-imports a
    /// file whose bytes never changed, so the old hash key looked correct there
    /// and the bug stayed invisible: the overrides had been re-pointed to a hash
    /// belonging to a file that no longer existed. That gap is why this test
    /// exists separately rather than as an extra assertion in the other one.
    #[test]
    fn edits_survive_a_hash_change_then_delete_and_reimport() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Nyxia", "S. Reintgen", &["scifi"]);
        let arrival = cat.get_book(id).unwrap().unwrap().file_hash;

        cat.update_book_metadata(
            id,
            "Nyxia Uprising",
            "Scott Reintgen",
            None,
            0.0,
            "",
            "",
            "Edited by hand.",
            &["scifi".into()],
        )
        .unwrap();

        // The app wrote the edit into its own copy, so that copy's bytes and
        // hash both moved. The owner's original file is untouched throughout.
        cat.rehash_book(id, &arrival, "hash-of-the-rewritten-copy")
            .unwrap();
        let rewritten = cat.get_book(id).unwrap().unwrap();
        assert_eq!(rewritten.file_hash, "hash-of-the-rewritten-copy");

        cat.delete_book(id).unwrap();
        assert!(cat.get_book(id).unwrap().is_none());

        // Re-import from the owner's folder: original bytes, so the arrival
        // hash, under a brand new book id.
        let new_id = cat
            .insert_book(
                "uuid-original-again",
                "Nyxia",
                "S. Reintgen",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &arrival,
                None,
                &[],
            )
            .unwrap();

        assert!(cat.restore_overrides(new_id).unwrap().metadata);
        let restored = cat.get_book(new_id).unwrap().unwrap();
        assert_eq!(restored.title, "Nyxia Uprising");
        assert_eq!(restored.description, "Edited by hand.");
    }

    #[test]
    fn edits_survive_delete_and_reimport() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Nyxia", "S. Reintgen", &["scifi"]);
        let hash = cat.get_book(id).unwrap().unwrap().file_hash;

        cat.update_book_metadata(
            id,
            "Nyxia Uprising",
            "Scott Reintgen",
            Some("The Nyxia Triad"),
            3.0,
            "Random House",
            "2019",
            "Edited by hand.",
            &["scifi".into(), "ya".into()],
        )
        .unwrap();
        cat.set_book_rating(id, 9).unwrap();

        // Removing the book must not discard the edits.
        cat.delete_book(id).unwrap();
        assert!(cat.get_book(id).unwrap().is_none());

        // Re-import: same file, so the same hash.
        let new_id = cat
            .insert_book(
                "uuid-again",
                "Nyxia",
                "S. Reintgen",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &hash,
                None,
                &[],
            )
            .unwrap();
        assert!(cat.restore_overrides(new_id).unwrap().metadata);

        let restored = cat.get_book(new_id).unwrap().unwrap();
        assert_eq!(restored.title, "Nyxia Uprising");
        assert_eq!(restored.authors, "Scott Reintgen");
        assert_eq!(restored.series.as_deref(), Some("The Nyxia Triad"));
        assert_eq!(restored.series_index, 3.0);
        assert_eq!(restored.publisher, "Random House");
        assert_eq!(restored.rating, 9);
        assert_eq!(restored.tags.len(), 2);
    }

    /// Deleting a book and re-importing the same file brings back the hand-edited
    /// METADATA *and* the READING data: position, bookmarks and annotations.
    ///
    /// This test used to pin the opposite, as a known gap. Both halves of the
    /// mechanism are named here because the shape of the fix follows from them.
    /// `reading_progress`, `reading_bookmarks` and `annotations` all carry
    /// `REFERENCES books(id) ON DELETE CASCADE`, and the catalog runs with
    /// `PRAGMA foreign_keys = ON` in both `Catalog::open` and
    /// `Catalog::open_in_memory`, so deleting the book row genuinely destroys
    /// them -- the middle block below still asserts that, and it is the reason
    /// the rescue has to happen *before* the delete rather than after it.
    /// `books.id` is AUTOINCREMENT, so the re-import gets a fresh id and nothing
    /// could be re-attached to the old one even if it had survived.
    ///
    /// So `remember_overrides` stashes ten metadata columns into
    /// `metadata_overrides` keyed by `file_hash`, and `remember_reading` stashes
    /// the reading rows into `reading_overrides` against the same fingerprint;
    /// `restore_overrides` puts both back. See `db::reading_stash` for what is
    /// deliberately left out -- the rebuildable indexes, the editor snapshots
    /// whose files are addressed by a uuid the re-import does not reuse, and a
    /// legacy `patches` table with no writer at all.
    ///
    /// The sidecar is *not* the mechanism, though it looks like it should be:
    /// `Sidecar.reading_position` is documented as surviving a rebuild, but the
    /// file is written to `library/<uuid>/kalam.json`, inside the very folder
    /// `delete_book_single` removes, `set_reading_progress` deliberately does not
    /// refresh it, and `read_sidecar` has no caller on the import path.
    #[test]
    fn delete_and_reimport_keeps_reading_data() {
        let cat = Catalog::open_in_memory().unwrap();
        // Unique title: insert_annotation refreshes the sidecar, which writes
        // real files under the data dir, and these tests run in parallel.
        let id = seed(&cat, "ReadingDataGap", "x", &["scifi"]);
        let hash = cat.get_book(id).unwrap().unwrap().file_hash;

        // One of each kind of reading data.
        cat.set_reading_progress(id, 7, 0.42, 20).unwrap();
        cat.insert_reading_bookmark(id, 7, 0.42, "the good part")
            .unwrap();
        cat.insert_annotation(
            id,
            "highlight",
            7,
            "",
            0,
            "",
            0,
            "yellow",
            "solid",
            "quoted text",
            "my note",
        )
        .unwrap();

        // And a hand edit, so one test shows the contrast.
        cat.update_book_metadata(
            id,
            "Renamed By Hand",
            "x",
            None,
            0.0,
            "",
            "",
            "Edited description.",
            &["scifi".into()],
        )
        .unwrap();
        cat.set_book_rating(id, 8).unwrap();

        // Prove the reading data was really there. Without this the "gone"
        // assertions below would pass just as happily if nothing had ever been
        // written, and a check that cannot fail is not a check (pitfalls §21).
        assert_eq!(cat.get_reading_progress(id).unwrap(), Some((7, 0.42)));
        assert_eq!(cat.list_reading_bookmarks(id).unwrap().len(), 1);
        assert_eq!(cat.get_annotations_for_book(id).unwrap().len(), 1);

        cat.delete_book(id).unwrap();
        assert!(cat.get_book(id).unwrap().is_none());

        // Destroyed, not merely detached. This is what decides the shape of the
        // rescue: orphaned rows could have been re-attached to the new id, but
        // the cascade has already run, so anything that preserves this data has
        // to capture it BEFORE the delete. Kept as an assertion rather than a
        // comment because it is also what proves the last block below is reading
        // the stash and not rows that somehow survived.
        assert_eq!(cat.get_reading_progress(id).unwrap(), None);
        assert!(cat.list_reading_bookmarks(id).unwrap().is_empty());
        assert!(cat.get_annotations_for_book(id).unwrap().is_empty());

        // Re-import the same file: same hash, so the metadata stash matches.
        let new_id = cat
            .insert_book(
                "uuid-reading-data-gap-again",
                "ReadingDataGap",
                "x",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &hash,
                None,
                &[],
            )
            .unwrap();
        assert_ne!(new_id, id, "AUTOINCREMENT must hand out a fresh id");
        let outcome = cat.restore_overrides(new_id).unwrap();
        assert!(outcome.metadata, "the hand edits came back");
        assert!(outcome.reading, "and so did the reading data");

        // Metadata came back.
        let restored = cat.get_book(new_id).unwrap().unwrap();
        assert_eq!(restored.title, "Renamed By Hand");
        assert_eq!(restored.description, "Edited description.");
        assert_eq!(restored.rating, 8);

        // Reading data came back too, re-keyed onto the fresh id.
        assert_eq!(cat.get_reading_progress(new_id).unwrap(), Some((7, 0.42)));
        let marks = cat.list_reading_bookmarks(new_id).unwrap();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].label, "the good part");
        assert_eq!(marks[0].book_id, new_id, "re-keyed onto the new book");
        let annos = cat.get_annotations_for_book(new_id).unwrap();
        assert_eq!(annos.len(), 1);
        assert_eq!(annos[0].text_excerpt, "quoted text");
        assert_eq!(annos[0].note, "my note");
        assert_eq!(annos[0].book_id, new_id, "re-keyed onto the new book");
    }

    #[test]
    fn a_restored_book_keeps_its_cover() {
        // NOTE: this test writes real files under the data dir (book cover +
        // the stashed override copy). The seeded title must stay unique so
        // its uuid/hash paths cannot collide with the other cover tests,
        // which run in parallel.
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "CoverRestored", "x", &[]);
        let book = cat.get_book(id).unwrap().unwrap();
        let hash = book.file_hash.clone();

        // Put a real file where the cover is expected.
        let dir = crate::paths::book_dir(&book.uuid);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("cover.png"), b"not-really-a-png-but-long-enough").unwrap();
        cat.set_cover_name(id, Some("cover.png")).unwrap();

        cat.delete_book(id).unwrap();

        let new_id = cat
            .insert_book(
                "uuid-restored-cover",
                "A",
                "x",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &hash,
                None,
                &[],
            )
            .unwrap();
        assert!(cat.restore_overrides(new_id).unwrap().metadata);

        let restored = cat.get_book(new_id).unwrap().unwrap();
        assert!(restored.cover_name.is_some(), "cover was not restored");
        assert!(
            restored.cover_path.as_ref().is_some_and(|p| p.is_file()),
            "cover file missing on disk"
        );

        // Tidy up so the test does not leave files in the real data dir.
        let _ = std::fs::remove_dir_all(crate::paths::book_dir(&restored.uuid));
        let _ = cat.forget_overrides(id);
    }

    #[test]
    fn replacing_a_cover_updates_the_remembered_copy() {
        // The bug: editing metadata stashed the cover, then the new cover was
        // written afterwards, so the override kept the *previous* jacket and a
        // re-import restored the wrong image.
        // Unique seeded title: this test writes real files (book dir + stashed
        // override cover) and must not collide with the other cover tests.
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "CoverSwap", "x", &[]);
        let book = cat.get_book(id).unwrap().unwrap();
        let hash = book.file_hash.clone();
        let dir = crate::paths::book_dir(&book.uuid);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(dir.join("old.png"), vec![b'o'; 600]).unwrap();
        cat.set_cover_name(id, Some("old.png")).unwrap();

        // Swap in a different cover, as the metadata editor does.
        std::fs::write(dir.join("new.png"), vec![b'n'; 600]).unwrap();
        cat.set_cover_name(id, Some("new.png")).unwrap();

        cat.delete_book(id).unwrap();
        let new_id = cat
            .insert_book(
                "uuid-cover-swap",
                "A",
                "x",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &hash,
                None,
                &[],
            )
            .unwrap();
        assert!(cat.restore_overrides(new_id).unwrap().metadata);

        let restored = cat.get_book(new_id).unwrap().unwrap();
        let bytes = std::fs::read(restored.cover_path.as_ref().unwrap()).unwrap();
        assert_eq!(bytes[0], b'n', "restored the pre-swap cover");

        let _ = std::fs::remove_dir_all(crate::paths::book_dir(&restored.uuid));
        let _ = std::fs::remove_dir_all(dir);
        let _ = cat.forget_overrides(id);
    }

    #[test]
    fn restoring_does_not_clobber_the_stashed_cover() {
        // Regression: restore_overrides applies metadata through the normal
        // edit path, which re-stashes. At that moment the book still has the
        // freshly-imported cover, so the saved image was overwritten with the
        // EPUB default a moment before it was due to be copied back.
        // Unique seeded title: this test writes real files (book dir + stashed
        // override cover) and must not collide with the other cover tests.
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "CoverClobber", "x", &[]);
        let book = cat.get_book(id).unwrap().unwrap();
        let hash = book.file_hash.clone();
        let dir = crate::paths::book_dir(&book.uuid);
        std::fs::create_dir_all(&dir).unwrap();

        // A distinctive custom cover.
        std::fs::write(dir.join("custom.png"), vec![b'C'; 800]).unwrap();
        cat.set_cover_name(id, Some("custom.png")).unwrap();
        cat.delete_book(id).unwrap();

        // Re-import: the new book arrives with a *different* cover on disk,
        // standing in for whatever the EPUB supplies.
        let new_id = cat
            .insert_book(
                "uuid-clobber",
                "A",
                "x",
                None,
                "",
                BookFormat::Epub,
                "book.epub",
                &hash,
                Some("epub-default.png"),
                &[],
            )
            .unwrap();
        let fresh_dir = crate::paths::book_dir("uuid-clobber");
        std::fs::create_dir_all(&fresh_dir).unwrap();
        std::fs::write(fresh_dir.join("epub-default.png"), vec![b'E'; 800]).unwrap();

        assert!(cat.restore_overrides(new_id).unwrap().metadata);

        let restored = cat.get_book(new_id).unwrap().unwrap();
        let bytes = std::fs::read(restored.cover_path.as_ref().unwrap()).unwrap();
        assert_eq!(
            bytes[0], b'C',
            "restored the EPUB default instead of the saved cover"
        );

        let _ = std::fs::remove_dir_all(&fresh_dir);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = cat.forget_overrides(id);
    }

    /// The import summary tells the reader how many books "kept your earlier
    /// metadata edits", and that count comes from `RestoreOutcome::metadata`. A
    /// delete used to stash metadata for every book and report all of it as an
    /// edit on the way back, so the claim was made for books nobody had touched.
    /// Re-seeding under the same title is what a real re-import does: same file,
    /// same fingerprint, same metadata.
    #[test]
    fn a_delete_of_an_unedited_book_claims_no_metadata_edits() {
        let cat = Catalog::open_in_memory().unwrap();

        // Read but never edited: the position comes back, the claim does not.
        let plain = seed(&cat, "Plain", "x", &[]);
        cat.set_reading_progress(plain, 3, 0.5, 10).unwrap();
        cat.delete_book(plain).unwrap();

        let plain_again = seed(&cat, "Plain", "x", &[]);
        let outcome = cat.restore_overrides(plain_again).unwrap();
        assert!(outcome.reading, "the reading position still comes back");
        assert!(
            !outcome.metadata,
            "nothing was ever edited, so no edit can have been kept"
        );
        assert_eq!(cat.get_book(plain_again).unwrap().unwrap().title, "Plain");

        // Edited by hand: the capture marks it, and the rename comes back.
        let edited = seed(&cat, "Edited", "x", &[]);
        cat.update_book_metadata(edited, "Renamed", "x", None, 0.0, "", "", "", &[])
            .unwrap();
        cat.delete_book(edited).unwrap();

        let edited_again = seed(&cat, "Edited", "x", &[]);
        assert!(
            cat.restore_overrides(edited_again).unwrap().metadata,
            "a real edit is still remembered across the delete"
        );
        assert_eq!(
            cat.get_book(edited_again).unwrap().unwrap().title,
            "Renamed"
        );
    }

    #[test]
    fn a_different_file_gets_no_overrides() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "A", "x", &[]);
        cat.update_book_metadata(id, "Edited", "x", None, 0.0, "", "", "", &[])
            .unwrap();

        // A book whose bytes differ has a different hash and must be untouched.
        let other = seed(&cat, "B", "y", &[]);
        assert!(!cat.restore_overrides(other).unwrap().any());
        assert_eq!(cat.get_book(other).unwrap().unwrap().title, "B");
    }

    #[test]
    fn forgetting_overrides_gives_a_clean_import() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "A", "x", &[]);
        cat.update_book_metadata(id, "Edited", "x", None, 0.0, "", "", "", &[])
            .unwrap();

        cat.forget_overrides(id).unwrap();
        assert!(!cat.restore_overrides(id).unwrap().any());
    }

    #[test]
    fn page_cache_token_ignores_reading_activity_but_not_content() {
        // The owner's field run measured the page cache mostly dead: every
        // progress save bumped the write counter and evicted every cached
        // page. The page-cache token must ignore a whole reading round trip
        // (mark-opened, session start/checkpoint/end, progress saves) while
        // still seeing every content write — and finishing a book counts as
        // content even when the reader does it itself, because it mutates
        // the reading list and the finished flag.
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Dune", "Herbert", &[]);

        let page_before = cat.page_cache_token();
        let stats_before = cat.change_token();

        cat.mark_book_opened(id).unwrap();
        let sid = cat.start_reading_session(id, 0).unwrap();
        cat.checkpoint_reading_session(sid, 60, 5).unwrap();
        cat.set_reading_progress(id, 3, 0.5, 10).unwrap();
        cat.end_reading_session(sid, 120, 6).unwrap();
        // A second mark within the hour writes no event row; the stamp
        // itself is still activity.
        cat.mark_book_opened(id).unwrap();

        assert_eq!(
            cat.page_cache_token(),
            page_before,
            "a whole reading round trip must not evict the page cache"
        );
        assert_ne!(
            cat.change_token(),
            stats_before,
            "but the stats token must see all of it (stats refresh)"
        );

        // Content writes move it: add to reading list, edit, another book.
        cat.add_to_reading_list(id).unwrap();
        assert_ne!(cat.page_cache_token(), page_before);
        let page_after_list = cat.page_cache_token();

        // Auto-finish at 100% is content, even from inside the reader.
        cat.set_reading_progress(id, 10, 1.0, 10).unwrap();
        assert_eq!(
            cat.page_cache_token(),
            page_after_list,
            "the progress save itself is still activity"
        );
        assert!(
            cat.auto_finish_if_complete(id, 100).unwrap(),
            "seeded progress should cross the finish line"
        );
        assert_ne!(
            cat.page_cache_token(),
            page_after_list,
            "finishing mutates the reading list and the finished flag"
        );
    }

    #[test]
    fn stats_cache_refreshes_after_a_write() {
        let cat = Catalog::open_in_memory().unwrap();
        seed(&cat, "A", "x", &[]);
        assert_eq!(cat.library_stats().unwrap().total_books, 1);

        // A second call must hit the cache and still be correct.
        assert_eq!(cat.library_stats().unwrap().total_books, 1);

        // Any write bumps total_changes(), so the next read recomputes.
        seed(&cat, "B", "y", &[]);
        assert_eq!(cat.library_stats().unwrap().total_books, 2);
    }

    #[test]
    fn recent_books_is_bounded_and_newest_first() {
        let cat = Catalog::open_in_memory().unwrap();
        for name in ["A", "B", "C"] {
            seed(&cat, name, "x", &["t"]);
        }
        let books = cat.recent_books(2).unwrap();
        assert_eq!(books.len(), 2);
        // Tags must still be hydrated by the batched lookup.
        assert_eq!(books[0].tags, vec!["t".to_string()]);
    }

    #[test]
    fn batched_tag_hydration_matches_per_book() {
        let cat = Catalog::open_in_memory().unwrap();
        seed(&cat, "Dune", "Herbert", &["scifi", "classic"]);
        seed(&cat, "Emma", "Austen", &["classic"]);
        seed(&cat, "Bare", "Nobody", &[]);

        let books = cat.list_books(SortKey::Title, "").unwrap();
        let find = |t: &str| books.iter().find(|b| b.title == t).unwrap().tags.clone();
        assert_eq!(find("Dune").len(), 2);
        assert_eq!(find("Emma"), vec!["classic".to_string()]);
        // A book with no tags must come back empty, not missing.
        assert!(find("Bare").is_empty());
    }

    #[test]
    fn recent_quotes_carries_its_book_title() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Dune", "Herbert", &[]);
        cat.insert_annotation(
            id,
            "quote",
            0,
            "p",
            0,
            "p",
            9,
            "yellow",
            "solid",
            "Fear is the mind-killer",
            "",
        )
        .unwrap();

        let quotes = cat.recent_quotes(5).unwrap();
        assert_eq!(quotes.len(), 1);
        assert_eq!(quotes[0].1.title, "Dune");
        assert_eq!(cat.count_quotes().unwrap(), 1);
    }

    #[test]
    fn reading_bookmarks_round_trip() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Dune", "Herbert", &[]);
        let mark = cat
            .insert_reading_bookmark(id, 2, 0.35, "The doors of stone")
            .unwrap();
        let all = cat.list_reading_bookmarks(id).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, mark);
        assert_eq!(all[0].chapter_index, 2);
        assert!((all[0].fraction - 0.35).abs() < f64::EPSILON);
        assert_eq!(all[0].label, "The doors of stone");
        cat.delete_reading_bookmark(mark).unwrap();
        assert!(cat.list_reading_bookmarks(id).unwrap().is_empty());
    }

    #[test]
    fn metadata_edit_round_trips_new_fields() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Dune", "Frank Herbert", &["scifi"]);

        cat.update_book_metadata(
            id,
            "Dune Messiah",
            "Frank Herbert",
            Some("Dune"),
            2.5,
            "Ace",
            "1969",
            "Sequel.",
            &["scifi".into(), "classic".into()],
        )
        .unwrap();

        let b = cat.get_book(id).unwrap().unwrap();
        assert_eq!(b.title, "Dune Messiah");
        assert_eq!(b.series.as_deref(), Some("Dune"));
        assert_eq!(b.series_index, 2.5);
        assert_eq!(b.publisher, "Ace");
        assert_eq!(b.published, "1969");
        assert_eq!(b.tags.len(), 2);
        // Fractional indexes must not render as "2.5.0".
        assert_eq!(b.series_display().as_deref(), Some("Dune #2.5"));
    }

    #[test]
    fn whole_series_numbers_drop_the_decimal() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "A", "x", &[]);
        cat.update_book_metadata(id, "A", "x", Some("Trilogy"), 3.0, "", "", "", &[])
            .unwrap();
        let b = cat.get_book(id).unwrap().unwrap();
        assert_eq!(b.series_display().as_deref(), Some("Trilogy #3"));
    }

    #[test]
    fn series_display_sanitizes_polluted_series() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "A", "x", &[]);
        cat.update_book_metadata(
            id,
            "Naruto – Digital Colored Comics - Ch. 2",
            "Unknown",
            Some("Naruto – Digital Colored Comics - Ch. 2"),
            0.0,
            "",
            "",
            "",
            &[],
        )
        .unwrap();
        let b = cat.get_book(id).unwrap().unwrap();
        assert_eq!(
            b.series_display().as_deref(),
            Some("Naruto - Digital Colored Comics #2")
        );
    }

    #[test]
    fn editing_tags_prunes_orphans() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "A", "x", &["temporary"]);
        cat.update_book_metadata(id, "A", "x", None, 0.0, "", "", "", &["kept".into()])
            .unwrap();
        let tags = cat.list_tags_with_counts().unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].0, "kept");
    }

    #[test]
    fn shelf_name_collisions_are_detected() {
        let cat = Catalog::open_in_memory().unwrap();
        let id = cat
            .create_shelf("Favourites", ShelfKind::Manual, "", "")
            .unwrap();
        assert!(cat.shelf_name_taken("favourites", None).unwrap());
        // The shelf being edited doesn't collide with itself.
        assert!(!cat.shelf_name_taken("Favourites", Some(id)).unwrap());
        assert!(!cat.shelf_name_taken("Other", None).unwrap());
    }

    #[test]
    fn streak_helpers_handle_gaps() {
        assert_eq!(streaks(&[]), (0, 0));
        let days = vec![
            "2026-01-10".to_string(),
            "2026-01-09".to_string(),
            "2026-01-05".to_string(),
        ];
        // Not adjacent to today, so current is 0 but the run of 2 is longest.
        let (_, longest) = streaks(&days);
        assert_eq!(longest, 2);
    }

    #[test]
    fn ocr_page_cache_round_trips_and_invalidates_on_file_change() {
        use crate::pdf::{PdfPageText, PdfTextChar, PdfTextLine};

        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Scanned Book", "Author", &[]);

        let page = PdfPageText {
            page_num: 3,
            width_pts: 595.2,
            height_pts: 841.9,
            lines: vec![PdfTextLine {
                text: "Hello scan".to_string(),
                x0: 57.0,
                y0: 100.0,
                x1: 200.0,
                y1: 118.0,
                chars: vec![
                    PdfTextChar {
                        ch: 'H',
                        x0: 57.0,
                        y0: 100.0,
                        x1: 66.0,
                        y1: 118.0,
                    },
                    PdfTextChar {
                        ch: 'i',
                        x0: 68.0,
                        y0: 100.0,
                        x1: 73.0,
                        y1: 118.0,
                    },
                ],
            }],
        };

        // Nothing cached yet.
        assert!(cat.load_page_ocr(id, 3, "123:456").unwrap().is_none());

        // Save and read back with the same fingerprint: identical content.
        cat.save_page_ocr(id, 3, "123:456", &page).unwrap();
        let loaded = cat.load_page_ocr(id, 3, "123:456").unwrap().unwrap();
        assert_eq!(loaded, page);

        // A different fingerprint (the file changed) must not match.
        assert!(cat.load_page_ocr(id, 3, "999:888").unwrap().is_none());

        // Re-saving under a new fingerprint replaces the old row.
        cat.save_page_ocr(id, 3, "999:888", &page).unwrap();
        assert!(cat.load_page_ocr(id, 3, "123:456").unwrap().is_none());
        assert!(cat.load_page_ocr(id, 3, "999:888").unwrap().is_some());

        // Deleting the book clears its cached pages.
        cat.delete_book(id).unwrap();
        assert!(cat.load_page_ocr(id, 3, "999:888").unwrap().is_none());
    }

    #[test]
    fn book_first_opened_is_none_not_an_error_for_a_never_opened_book() {
        // `MIN(at)` over zero rows returns one row containing NULL, so this
        // used to be a hard error that every caller hid with `.ok().flatten()`
        // -- which is exactly how it stayed unnoticed.
        let cat = Catalog::open_in_memory().unwrap();
        let id = seed(&cat, "Dune", "Herbert", &[]);

        let first = cat
            .book_first_opened(id)
            .expect("never opened is not a failure");
        assert!(first.is_none());

        cat.log_event(id, EventKind::Opened, "").unwrap();
        assert!(cat.book_first_opened(id).unwrap().is_some());
    }

    #[test]
    fn finished_book_ids_batches_the_finished_flag() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "Dune", "Herbert", &[]);
        let b = seed(&cat, "Emma", "Austen", &[]);
        let c = seed(&cat, "Ulysses", "Joyce", &[]);
        cat.set_book_finished(a, true).unwrap();
        cat.set_book_finished(c, true).unwrap();

        let done = cat.finished_book_ids(&[a, b, c]).unwrap();
        assert!(done.contains(&a));
        assert!(!done.contains(&b), "unfinished book must not appear");
        assert!(done.contains(&c));
        assert_eq!(done.len(), 2);

        // It agrees with the per-row call it replaces.
        for id in [a, b, c] {
            let single = cat.book_finished_at(id).unwrap().is_some();
            assert_eq!(single, done.contains(&id), "book {id}");
        }

        assert!(cat.finished_book_ids(&[]).unwrap().is_empty());
    }

    #[test]
    fn books_by_ids_batches_and_keeps_tags() {
        let cat = Catalog::open_in_memory().unwrap();
        let a = seed(&cat, "Dune", "Herbert", &["scifi", "classic"]);
        let b = seed(&cat, "Emma", "Austen", &[]);

        // Duplicate and unknown ids are both tolerated: the same book usually
        // owns many quotes, and a deleted book must not fail the whole read.
        let map = cat.books_by_ids(&[a, b, a, 9999]).unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map[&a].title, "Dune");
        assert_eq!(map[&b].title, "Emma");
        assert!(!map.contains_key(&9999));

        // Tags survive the batch path (they come from a second query).
        let mut tags = map[&a].tags.clone();
        tags.sort();
        assert_eq!(tags, vec!["classic".to_string(), "scifi".to_string()]);
        assert!(map[&b].tags.is_empty());

        // It agrees with the one-at-a-time path it replaces.
        let single = cat.get_book(a).unwrap().unwrap();
        assert_eq!(single.title, map[&a].title);
        assert_eq!(single.file_path, map[&a].file_path);
    }

    #[test]
    fn book_column_count_matches_the_projection() {
        // The width the reading list and anything else appended to
        // BOOK_COLUMNS measures its own columns from.
        let projected = BOOK_COLUMNS
            .replace('\\', " ")
            .split(',')
            .filter(|c| !c.trim().is_empty())
            .count();
        assert_eq!(
            projected, BOOK_COLUMN_COUNT,
            "BOOK_COLUMNS gained or lost a column; move BOOK_COLUMN_COUNT with it \
             and check every query that appends columns after the projection"
        );
    }

    #[test]
    fn books_by_ids_on_no_ids_is_not_an_error() {
        let cat = Catalog::open_in_memory().unwrap();
        assert!(cat.books_by_ids(&[]).unwrap().is_empty());
    }

    /// The freeze this guards (pitfalls §106). `books_in_progress` held the
    /// connection guard across `books_by_ids`, which takes the same
    /// non-reentrant lock, so the calling thread deadlocked with the lock in
    /// its own hands — and everything queued behind that lock, starting with
    /// the first page build, froze with it. The app showed its splash screen
    /// and never got a window.
    ///
    /// No unit test caught it because nothing called the method. The check
    /// that does build Home — the `keys` smoke group, on a seeded library that
    /// *does* have books in progress — froze, and published the proof: four
    /// frames at 0.8% lit, "essentially black; the window probably never
    /// drew", 26 s to settle. Nothing reddened, because the smoke job is
    /// allowed to fail without failing the run and the black-frame guardrail
    /// reads the top-level `ci-logs/` copies, which on a branch hold main's
    /// reports (pitfalls §106, §108). So: seed a position, and read it back
    /// through the same path Home takes.
    ///
    /// A regression here would *hang* rather than fail, which is worse than no
    /// test at all, so the call runs on its own thread against a deadline —
    /// the bounded-poll idiom `tasks.rs` uses for the same reason.
    #[test]
    fn books_in_progress_reads_positions_without_taking_the_lock_twice() {
        let cat = std::sync::Arc::new(Catalog::open_in_memory().unwrap());
        let id = seed(&cat, "Dune", "Herbert", &[]);
        cat.set_reading_progress(id, 2, 0.5, 10).unwrap();

        let (tx, rx) = std::sync::mpsc::channel();
        let worker = cat.clone();
        std::thread::spawn(move || {
            let _ = tx.send(worker.books_in_progress(5));
        });
        let cards = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("books_in_progress never returned: the connection lock was taken twice")
            .expect("the read itself failed");

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].0.id, id);
        assert_eq!(cards[0].1, 2, "the chapter the saved position sits in");
    }

    #[test]
    fn iso_days_ago_is_midnight_aligned_in_utc() {
        // With no offset, local midnight IS UTC midnight.
        let s = iso_days_ago_at(3, 1_760_000_000, 0);
        assert!(s.ends_with("T00:00:00Z"), "{s}");
    }

    #[test]
    fn iso_days_ago_snaps_to_local_midnight_not_utc_midnight() {
        // The bug this fixes. At UTC+05:30 the user's midnight is 18:30Z the
        // previous day, so a day window must START there -- snapping to
        // 00:00Z would include five and a half hours of the user's previous
        // day and exclude the same from today.
        let ist = 5 * 3600 + 1800;
        let s = iso_days_ago_at(0, 1_760_000_000, ist);
        assert!(
            s.ends_with("T18:30:00Z"),
            "expected local midnight expressed in UTC, got {s}"
        );

        // West of Greenwich the boundary moves the other way: UTC-05:00
        // means local midnight is 05:00Z the same day.
        let est = -5 * 3600;
        let s = iso_days_ago_at(0, 1_760_000_000, est);
        assert!(s.ends_with("T05:00:00Z"), "{s}");
    }

    #[test]
    fn a_local_day_label_is_the_users_date_not_utcs() {
        // 2025-10-09T08:53:20Z. At UTC+05:30 that is already 14:23 local on
        // the 9th -- same date here.
        let now = 1_760_000_000;
        let ist = 5 * 3600 + 1800;
        assert_eq!(local_day_ago_at(0, now, ist), "2025-10-09");

        // The case that mattered: 20:00Z on the 9th is 01:30 on the *10th*
        // in Kolkata. Bucketing by UTC filed that reading under the 9th and
        // is exactly how a late-night reader lost a streak.
        let late = 1_760_040_000; // 2025-10-09T20:00:00Z
        assert_eq!(
            local_day_ago_at(0, late, ist),
            "2025-10-10",
            "reading after local midnight belongs to the new local day"
        );
        assert_eq!(
            local_day_ago_at(0, late, 0),
            "2025-10-09",
            "and in UTC it would have been filed a day earlier -- the bug"
        );
    }

    #[test]
    fn local_day_labels_walk_backwards_one_day_at_a_time() {
        let now = 1_760_000_000;
        let ist = 5 * 3600 + 1800;
        assert_eq!(local_day_ago_at(1, now, ist), "2025-10-08");
        assert_eq!(local_day_ago_at(2, now, ist), "2025-10-07");
        // Across a month boundary.
        assert_eq!(local_day_ago_at(9, now, ist), "2025-09-30");
    }

    #[test]
    fn local_day_sql_produces_a_shifted_date_expression() {
        // The SQL text is generated, so assert its shape: a wrong sign here
        // would move every chart bar by a day and be invisible in review.
        let sql = local_day_sql("started_at");
        assert!(sql.starts_with("substr(datetime(started_at,"), "{sql}");
        assert!(sql.ends_with("), 1, 10)"), "{sql}");
        // The offset must carry an explicit sign for SQLite's modifier syntax.
        assert!(sql.contains('+') || sql.contains('-'), "{sql}");
    }

    #[test]
    fn local_day_sql_and_rust_agree_on_the_same_instant() {
        // The invariant that matters: the SQL bucket and the Rust label must
        // name the same day, or the zero-fill loop silently misses every bar.
        let conn = Connection::open_in_memory().unwrap();
        let offset = local_offset_seconds();
        let stamp = chrono_like_now();

        let sql = format!("SELECT {}", local_day_sql("?1"));
        let from_sql: String = conn.query_row(&sql, params![stamp], |r| r.get(0)).unwrap();
        let from_rust = local_day_ago_at(0, now_unix(), offset);
        assert_eq!(
            from_sql, from_rust,
            "SQL bucketing and Rust labelling disagree about today"
        );
    }

    #[test]
    fn streaks_use_local_days() {
        // Three consecutive local days, newest first, as `local_day_sql`
        // would return them.
        let days = vec![local_day_ago(0), local_day_ago(1), local_day_ago(2)];
        let (current, longest) = streaks(&days);
        assert_eq!(current, 3, "three consecutive days read is a 3-day streak");
        assert_eq!(longest, 3);
    }

    #[test]
    fn hinnant_date_math_roundtrips_accurately() {
        let test_cases = [
            (1970, 1, 1, 0i64),
            (1969, 12, 31, -1i64),
            (2000, 1, 1, 10957i64),
            (2024, 2, 29, 19782i64),  // Leap day
            (1900, 2, 28, -25509i64), // Non-leap year century
            (2000, 2, 29, 11016i64),  // Leap year century
        ];

        for &(y, m, d, expected_days) in &test_cases {
            let calculated_days = days_from_civil(y as i64, m as i64, d as i64);
            assert_eq!(
                calculated_days, expected_days,
                "days_from_civil failed for {y:04}-{m:02}-{d:02}"
            );

            let (cy, cm, cd) = civil_from_days(calculated_days);
            assert_eq!(
                (cy, cm, cd),
                (y, m, d),
                "civil_from_days failed for days={calculated_days}"
            );
        }
    }

    #[test]
    fn format_unix_utc_formats_timestamps() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1704067200), "2024-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1709210999), "2024-02-29T12:49:59Z");
    }

    #[test]
    fn days_from_iso_handles_valid_and_invalid_inputs() {
        assert_eq!(days_from_iso("1970-01-01"), Some(0));
        assert_eq!(days_from_iso("2024-02-29"), Some(19782));
        assert_eq!(days_from_iso("invalid"), None);
        assert_eq!(days_from_iso("2024-01"), None);
    }
}
