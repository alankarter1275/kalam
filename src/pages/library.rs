//! My Library: one long composed page (§53, B43).
//!
//! The dashboard this replaces — Now reading, stat sparklines, the
//! yearly goal, the continue strip, the quote card and the history
//! feed — retired by the owner's ruling at the head of this unit: the
//! board has no place for it, Now reading lives on Home, the quotes
//! return as the Highlights row and the feed stays on the History
//! page. The reading timeline (§51) and the saved-words sphere (§52)
//! are absent by the same ruling — both are saved for a later unit,
//! and the order below records their slots so that unit drops them
//! in without reflowing what stands here: the timeline between the
//! masthead and Recently added, the sphere beside Recently added.

use crate::db::{Annotation, Catalog, QuoteRef, ReadingListEntry};
use crate::models::{Book, ComicSeries, LibrarySection};
use crate::pages::history::pretty_day;
use crate::service::{LibraryService, MyLibraryShelf, MyLibrarySnapshot};
use crate::widgets::book_row::cover_widget_deferred;
use crate::widgets::progress::{segmented_progress, SegmentState};
use crate::widgets::surface::state_card_with_action;
use gtk::prelude::*;
use relm4::prelude::*;
use std::sync::Arc;

/// Navigation requests from the page. Variants are named for their
/// destination rather than sharing an `Open` prefix (clippy::enum_variant_names).
#[derive(Debug)]
pub enum LibraryOut {
    Section(LibrarySection),
    /// The shelves grid (build-decisions B2): Shelves left the rail, and
    /// until the All books page carries its designed title dropdown this
    /// quick link is the door that replaces it.
    Shelves,
    /// One shelf's own page.
    Shelf {
        shelf_id: i64,
    },
    Book {
        book_id: i64,
    },
    ComicSeries {
        series_name: String,
    },
    /// The authors index (decision 117).
    Authors,
    /// The comics hub: every series the library follows.
    Comics,
    /// One author's page.
    Author {
        author: String,
    },
}

/// The page snapshot finished on its worker (7.1 step 2b) — the page
/// paints a loading skeleton in `init` and builds everything from
/// this. No library read, EPUB open or progress lookup happens on the
/// UI thread.
#[derive(Debug)]
pub enum LibraryMsg {
    Loaded(Box<MyLibrarySnapshot>),
}

pub struct LibraryPageModel {
    service: LibraryService,
}

#[relm4::component(pub)]
impl Component for LibraryPageModel {
    type Init = Arc<Catalog>;
    type Input = LibraryMsg;
    type Output = LibraryOut;
    type CommandOutput = ();

    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            // §53: one long page, margin 56. The narrow and wide
            // variants of this page are not drawn yet, so the margin
            // does not adapt.
            set_margin_start: 56,
            set_margin_end: 56,
            set_margin_top: 40,
            set_margin_bottom: 56,
            set_hexpand: true,

            #[name = "body"]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 0,
                set_hexpand: true,
            },
        }
    }

    fn init(
        catalog: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let model = LibraryPageModel {
            service: LibraryService::new(catalog),
        };
        let widgets = view_output!();

        // Skeleton only (7.1 step 2b): the loading face of §53, and
        // every read happens on the worker.
        widgets.body.append(&skeleton());

        request_snapshot(&model.service, &sender);

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        message: Self::Input,
        sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        match message {
            LibraryMsg::Loaded(snap) => {
                apply_snapshot(&widgets.body, snap, &sender);
            }
        }
        self.update_view(widgets, sender);
    }
}

/// Ask the worker for a fresh page snapshot (7.1 step 2b).
fn request_snapshot(service: &LibraryService, sender: &ComponentSender<LibraryPageModel>) {
    let service = LibraryService::new(service.catalog().clone());
    let s = sender.input_sender().clone();
    crate::tasks::spawn_internal(
        "Reading your library",
        move |_reporter| service.my_library(),
        |_| {},
        move |snap| {
            let _ = s.send(LibraryMsg::Loaded(Box::new(snap)));
        },
    );
}

/// Surface read failures instead of rendering them as an empty page.
/// The service collects them; deciding what the user sees stays with the UI.
fn report_errors(errors: &[String]) {
    for err in errors {
        crate::notify::error("Could not read your library", err);
    }
}

/// Build the page from an owned snapshot the worker already read —
/// the apply half of the skeleton/worker/apply recipe (7.1 step 2b).
/// Every value the sections show arrived resolved: no catalog access,
/// no EPUB open, no progress read below.
fn apply_snapshot(
    body: &gtk::Box,
    snap: Box<MyLibrarySnapshot>,
    sender: &ComponentSender<LibraryPageModel>,
) {
    let _t = crate::timing::measure("library_fill");
    let _a = crate::timing::activity("library_fill");
    let snap = *snap;
    report_errors(&snap.errors);

    // The skeleton (and any previous page).
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }

    body.append(&masthead(&snap, sender));

    if snap.stats.total_books == 0 {
        // §53's empty face: zeros in the numerals above, one dashed
        // card below. The door in is the All books page, which owns
        // the importer.
        let empty = state_card_with_action(
            "Your library is empty",
            "Import your first book and this page fills up with your \
             reading life: what you added lately, your shelves, your \
             queue, your highlights and the authors you return to.",
            "All books",
            {
                let s = sender.clone();
                move || {
                    let _ = s.output(LibraryOut::Section(LibrarySection::AllBooks));
                }
            },
        );
        empty.set_hexpand(true);
        empty.set_size_request(-1, 300);
        // The masthead's analytics chip hangs below its numerals;
        // without air the dashed card's edge lands on the chip.
        empty.set_margin_top(48);
        body.append(&empty);
        return;
    }

    // Recently added. The reading timeline (§51) and the saved-words
    // sphere (§52) join above and beside this section when the later
    // unit builds them; until then the list takes the row alone.
    if !snap.recently_added.is_empty() {
        let (section, list) = plain_section(
            "Recently added",
            "All books ›",
            LibraryOut::Section(LibrarySection::AllBooks),
            sender,
        );
        for (i, book) in snap.recently_added.iter().enumerate() {
            if i > 0 {
                list.append(&hairline());
            }
            list.append(&recent_row(book));
        }
        list.append(&hairline());
        body.append(&section);
    }

    // Shelves: one sliding line of cards (§53).
    if !snap.shelves.is_empty() {
        let (section, row) = sliding_section(
            "Shelves",
            "All shelves ›",
            LibraryOut::Shelves,
            sender,
            SHELF_CARD_W + ROW_GAP,
        );
        for shelf in &snap.shelves {
            row.append(&shelf_card(shelf, sender));
        }
        row.append(&row_spacer());
        body.append(&section);
        // The fans ask for a size no other surface asks for; without
        // this the covers stay placeholders for the life of the page
        // (pitfalls §53).
        let fan_books: Vec<Book> = snap
            .shelves
            .iter()
            .flat_map(|s| s.covers.clone())
            .collect();
        crate::preload::warm_books(&fan_books, 0, FAN_COVER_W, FAN_COVER_H);
    }

    // Reading list: the queue as numbered covers.
    if !snap.reading_list.is_empty() {
        let (section, row) = sliding_section(
            "Reading list",
            "The whole queue ›",
            LibraryOut::Section(LibrarySection::ReadingList),
            sender,
            READING_COVER_W + ROW_GAP,
        );
        for (i, entry) in snap.reading_list.iter().enumerate() {
            row.append(&reading_tile(entry, i, sender));
        }
        row.append(&row_spacer());
        body.append(&section);
        // Deferred covers need their own decode (pitfalls §53): no
        // other surface asks for this size, so without this the row
        // stays placeholder-coloured for the life of the page.
        let books: Vec<Book> = snap.reading_list.iter().map(|e| e.book.clone()).collect();
        crate::preload::warm_books(&books, 0, READING_COVER_W, READING_COVER_H);
    }

    // Series you follow: two columns of rows (§53).
    if !snap.series.is_empty() {
        let (section, host) = plain_section(
            "Series you follow",
            "All series ›",
            LibraryOut::Comics,
            sender,
        );
        let grid = gtk::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(24);
        grid.set_row_spacing(16);
        grid.set_hexpand(true);
        for (i, series) in snap.series.iter().enumerate() {
            let segments = snap.series_segments.get(i).cloned().unwrap_or_default();
            grid.attach(
                &series_row(series, &segments, sender),
                (i % 2) as i32,
                (i / 2) as i32,
                1,
                1,
            );
        }
        host.append(&grid);
        body.append(&section);
    }

    // Highlights: the sliding row of saved quotes.
    if !snap.highlights.is_empty() {
        let (section, row) = sliding_section(
            "Highlights",
            "All highlights ›",
            LibraryOut::Section(LibrarySection::SavedQuotes),
            sender,
            HIGHLIGHT_W + ROW_GAP,
        );
        for (annotation, qref) in &snap.highlights {
            row.append(&highlight_card(annotation, qref, sender));
        }
        row.append(&row_spacer());
        body.append(&section);
    }

    // Authors you read most.
    if !snap.authors.is_empty() {
        let (section, row) = sliding_section(
            "Authors you read most",
            "All authors ›",
            LibraryOut::Authors,
            sender,
            AUTHOR_W + ROW_GAP,
        );
        for entry in &snap.authors {
            row.append(&author_tile(entry, sender));
        }
        row.append(&row_spacer());
        body.append(&section);
    }
}

// ── measures (§53, design-system v0.9) ────────────────────────────────
const SHELF_CARD_W: i32 = 380;
const SHELF_CARD_H: i32 = 124;
const READING_COVER_W: i32 = 132;
const READING_COVER_H: i32 = 211;
const HIGHLIGHT_W: i32 = 340;
const AUTHOR_W: i32 = 146;
const ROW_GAP: i32 = 16;
const FAN_COVER_W: i32 = 44;
const FAN_COVER_H: i32 = 66;
const FAN_STEP: i32 = 18;

/// The §53 loading face: numeral blocks, list rows and shelf cards in
/// the `border` fill. The timeline lines and the sphere disc join when
/// those widgets do.
fn skeleton() -> gtk::Box {
    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 28);
    let nums = gtk::Box::new(gtk::Orientation::Horizontal, 48);
    for _ in 0..3 {
        let block = gtk::Box::new(gtk::Orientation::Vertical, 0);
        block.set_size_request(90, 46);
        block.add_css_class("kalam-mylibrary-skeleton");
        nums.append(&block);
    }
    wrap.append(&nums);
    let rows = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for _ in 0..5 {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
        row.set_size_request(-1, 18);
        row.add_css_class("kalam-mylibrary-skeleton");
        rows.append(&row);
    }
    wrap.append(&rows);
    let cards = gtk::Box::new(gtk::Orientation::Horizontal, ROW_GAP);
    for _ in 0..3 {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.set_size_request(SHELF_CARD_W, SHELF_CARD_H);
        card.add_css_class("kalam-mylibrary-skeleton");
        cards.append(&card);
    }
    wrap.append(&cards);
    wrap
}

/// Masthead: the Display title at the left, three caption-over-numeral
/// blocks at the right with the analytics link beneath them (§53).
/// The three numerals are my pick from the stats the store keeps —
/// books owned, finished, hours read — reported to the owner with
/// this unit's report.
fn masthead(snap: &MyLibrarySnapshot, sender: &ComponentSender<LibraryPageModel>) -> gtk::Box {
    let stats = &snap.stats;
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 16);

    let title = gtk::Label::new(Some("My Library"));
    title.add_css_class("kalam-mylibrary-title");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    head.append(&title);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 12);
    right.set_halign(gtk::Align::End);

    let numerals = gtk::Box::new(gtk::Orientation::Horizontal, 48);
    let hours = stats.total_seconds / 3600;
    for (caption, value, unit) in [
        (
            "Books",
            stats.total_books.to_string(),
            if stats.total_books == 1 {
                "book"
            } else {
                "books"
            },
        ),
        (
            "Finished",
            stats.finished.to_string(),
            if stats.finished == 1 { "book" } else { "books" },
        ),
        (
            "Time read",
            hours.to_string(),
            if hours == 1 { "hour" } else { "hours" },
        ),
    ] {
        numerals.append(&numeral_block(caption, &value, unit));
    }
    right.append(&numerals);

    let link = link_button(
        "All analytics ›",
        LibraryOut::Section(LibrarySection::Analytics),
        sender,
    );
    link.set_halign(gtk::Align::End);
    right.append(&link);
    head.append(&right);
    head
}

fn numeral_block(caption: &str, value: &str, unit: &str) -> gtk::Box {
    let block = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let cap = gtk::Label::new(Some(caption));
    cap.add_css_class("kalam-section-label");
    cap.set_halign(gtk::Align::Start);
    // kalam-section-label carries margins for its old homes; the
    // masthead spaces itself.
    cap.set_margin_bottom(0);
    cap.set_margin_top(0);
    block.append(&cap);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.set_halign(gtk::Align::Start);
    let num = gtk::Label::new(Some(value));
    num.add_css_class("kalam-mylibrary-numeral");
    line.append(&num);
    let unit = gtk::Label::new(Some(unit));
    unit.add_css_class("kalam-mylibrary-unit");
    unit.set_valign(gtk::Align::End);
    unit.set_margin_bottom(6);
    line.append(&unit);
    block.append(&line);
    block
}

/// A section head row (§53): the Section-style title at the left, the
/// accent link at the right. Returns the wrapper and the box the
/// section's content goes into.
fn plain_section(
    title: &str,
    link_label: &str,
    out: LibraryOut,
    sender: &ComponentSender<LibraryPageModel>,
) -> (gtk::Box, gtk::Box) {
    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 16);
    wrap.add_css_class("kalam-mylibrary-head");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("kalam-section-label");
    label.set_margin_bottom(0);
    label.set_margin_top(0);
    label.set_halign(gtk::Align::Start);
    head.append(&label);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    head.append(&spacer);
    head.append(&link_button(link_label, out, sender));
    wrap.append(&head);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_hexpand(true);
    wrap.append(&content);
    (wrap, content)
}

/// A section head with the two arrow buttons of §53 over a sliding
/// row: the row bleeds off the right edge and scrolls sideways with
/// no visible scrollbar; the arrows step it one card at a time.
fn sliding_section(
    title: &str,
    link_label: &str,
    out: LibraryOut,
    sender: &ComponentSender<LibraryPageModel>,
    step: i32,
) -> (gtk::Box, gtk::Box) {
    let scroller = gtk::ScrolledWindow::new();
    // Automatic, not Never: a Never policy tells GTK this direction
    // cannot scroll, and the scroller then hands its child's natural
    // width to the page -- one sliding row would widen the whole
    // window (the B40 lesson, sideways). The bar stays unseen the
    // way every scrollbar in this app is: overlay, and the sheet's
    // edge-pill rules.
    scroller.set_hscrollbar_policy(gtk::PolicyType::Automatic);
    scroller.set_overlay_scrolling(true);
    scroller.set_vscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_hexpand(true);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, ROW_GAP);
    scroller.set_child(Some(&row));

    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 16);
    wrap.add_css_class("kalam-mylibrary-head");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("kalam-section-label");
    label.set_margin_bottom(0);
    label.set_margin_top(0);
    label.set_halign(gtk::Align::Start);
    head.append(&label);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    head.append(&spacer);
    head.append(&link_button(link_label, out, sender));

    let left = arrow_button("‹");
    let right = arrow_button("›");
    wire_arrows(&scroller, &left, &right, step);
    head.append(&left);
    head.append(&right);
    wrap.append(&head);
    wrap.append(&scroller);
    (wrap, row)
}

fn arrow_button(glyph: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.set_label(glyph);
    btn.add_css_class("kalam-mylibrary-arrow");
    btn.set_tooltip_text(Some("Scroll by one card"));
    btn
}

/// The arrows step the row one card at a time and grey out at the
/// ends (§53: the left one stands at 40% at the start).
fn wire_arrows(scroller: &gtk::ScrolledWindow, left: &gtk::Button, right: &gtk::Button, step: i32) {
    let hadj = scroller.hadjustment();
    // B58 PROBE (one cycle, removed once read): the highlight cards
    // measure their quote instead of the board's 340 and no label
    // cap moved them. Print what the row and every card actually
    // allocate and request, straight into the app log CI publishes.
    {
        let hadj = hadj.clone();
        scroller.connect_map(move |sc| {
            let Some(row) = sc.child() else { return };
            eprintln!(
                "[probe-mylib] step={step} scroller w={} hadj upper={} page={}",
                sc.width(),
                hadj.upper(),
                hadj.page_size()
            );
            let (rmin, rnat, _, _) = row.measure(gtk::Orientation::Horizontal, -1);
            eprintln!("[probe-mylib] step={step} row w={} min={rmin} nat={rnat}", row.width());
            let mut idx = 0;
            let mut child = row.first_child();
            while let Some(c) = child {
                let (mn, nt, _, _) = c.measure(gtk::Orientation::Horizontal, -1);
                eprintln!(
                    "[probe-mylib] step={step} child[{idx}] w={} min={mn} nat={nt}",
                    c.width()
                );
                let mut jdx = 0;
                let mut grand = c.first_child();
                while let Some(g) = grand {
                    let (gmn, gnt, _, _) = g.measure(gtk::Orientation::Horizontal, -1);
                    let txt = g
                        .downcast_ref::<gtk::Label>()
                        .map(|l| l.text().chars().take(18).collect::<String>())
                        .unwrap_or_default();
                    eprintln!(
                        "[probe-mylib] step={step} child[{idx}].sub[{jdx}] w={} min={gmn} nat={gnt} text={txt}",
                        g.width()
                    );
                    grand = g.next_sibling();
                    jdx += 1;
                }
                child = c.next_sibling();
                idx += 1;
            }
        });
    }
    // One judge closure per hook: the sensitivity refresh needs the
    // adjustment and both arrows, and neither gtk hook can share a
    // single non-Clone closure.
    let mk = {
        let hadj = hadj.clone();
        let l = left.clone();
        let r = right.clone();
        move || {
            let hadj = hadj.clone();
            let l = l.clone();
            let r = r.clone();
            move || {
                let max = (hadj.upper() - hadj.page_size()).max(0.0);
                l.set_sensitive(hadj.value() > 0.5);
                r.set_sensitive(hadj.value() < max - 0.5);
            }
        }
    };
    let step = step as f64;
    let hl = hadj.clone();
    left.connect_clicked(move |_| {
        hl.set_value((hl.value() - step).max(0.0));
    });
    let hr = hadj.clone();
    right.connect_clicked(move |_| {
        let max = (hr.upper() - hr.page_size()).max(0.0);
        hr.set_value((hr.value() + step).min(max));
    });
    let judge = mk();
    hadj.connect_changed(move |_| judge());
    // The first allocation sets page_size and upper; re-judge the
    // arrows when the row maps.
    let judge = mk();
    scroller.connect_map(move |_| judge());
    mk()();
}

fn link_button(
    label: &str,
    out: LibraryOut,
    sender: &ComponentSender<LibraryPageModel>,
) -> gtk::Button {
    let btn = gtk::Button::with_label(label);
    btn.add_css_class("kalam-search-link");
    let s = sender.clone();
    btn.connect_clicked(move |_| {
        let _ = s.output(link_out(&out));
    });
    btn
}

/// Outputs carry no clone; the link closure asks for a fresh one.
fn link_out(out: &LibraryOut) -> LibraryOut {
    match out {
        LibraryOut::Section(s) => LibraryOut::Section(*s),
        LibraryOut::Shelves => LibraryOut::Shelves,
        LibraryOut::Shelf { shelf_id } => LibraryOut::Shelf {
            shelf_id: *shelf_id,
        },
        LibraryOut::Book { book_id } => LibraryOut::Book { book_id: *book_id },
        LibraryOut::ComicSeries { series_name } => LibraryOut::ComicSeries {
            series_name: series_name.clone(),
        },
        LibraryOut::Authors => LibraryOut::Authors,
        LibraryOut::Comics => LibraryOut::Comics,
        LibraryOut::Author { author } => LibraryOut::Author {
            author: author.clone(),
        },
    }
}

/// A sliding row with fewer cards than the window is wide would see
/// GTK's box hand the spare width to every child -- cards stretched
/// to fill the glass. One expanding spacer at the end takes it
/// instead, and collapses to nothing once the row overflows.
fn row_spacer() -> gtk::Box {
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    spacer
}

fn hairline() -> gtk::Separator {
    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    sep.add_css_class("kalam-mylibrary-hairline");
    sep
}

/// One Recently added row: the title in Playfair with the added date
/// at the right (§53).
fn recent_row(book: &Book) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("kalam-mylibrary-row");
    let title = gtk::Label::new(Some(&book.title));
    title.add_css_class("kalam-mylibrary-row-title");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    row.append(&title);
    let day = pretty_day(book.added_at.get(..10).unwrap_or(&book.added_at));
    let date = gtk::Label::new(Some(&day));
    date.add_css_class("kalam-mylibrary-meta");
    row.append(&date);
    row
}

/// One shelf card (§53): title, count and the cover fan of §26 at the
/// right; the whole card opens the shelf.
fn shelf_card(row: &MyLibraryShelf, sender: &ComponentSender<LibraryPageModel>) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    card.add_css_class("kalam-mylibrary-shelf-card");
    card.set_size_request(SHELF_CARD_W, SHELF_CARD_H);
    // The text column expands inside the card to push the fan right;
    // without this explicit false that inner expand would compute
    // through the card and let the sliding row hand it spare width,
    // stretching every card past 380.
    card.set_hexpand(false);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 6);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some(&row.shelf.name));
    title.add_css_class("kalam-mylibrary-shelf-title");
    title.set_halign(gtk::Align::Start);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&title);
    let count = gtk::Label::new(Some(&format!(
        "{} {}",
        row.shelf.book_count,
        if row.shelf.book_count == 1 {
            "book"
        } else {
            "books"
        }
    )));
    count.add_css_class("kalam-mylibrary-meta");
    count.set_halign(gtk::Align::Start);
    text.append(&count);
    card.append(&text);

    if !row.covers.is_empty() {
        card.append(&cover_fan(&row.covers));
    }

    let out = LibraryOut::Shelf {
        shelf_id: row.shelf.id,
    };
    let s = sender.clone();
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.connect_released(move |_, _, _, _| {
        let _ = s.output(link_out(&out));
    });
    card.add_controller(click);
    card
}

/// The §26 fan: covers laid back-to-front in an overlay, each stepped
/// FAN_STEP to the right, the first on top.
fn cover_fan(books: &[Book]) -> gtk::Overlay {
    let fan = gtk::Overlay::new();
    let n = books.len().min(4);
    let width = FAN_COVER_W + FAN_STEP * (n as i32 - 1);
    fan.set_size_request(width, FAN_COVER_H);
    fan.set_valign(gtk::Align::Center);
    let make = |book: &Book, offset: i32| -> gtk::Widget {
        let w = cover_widget_deferred(book.cover_path.as_deref(), FAN_COVER_W, FAN_COVER_H);
        w.set_halign(gtk::Align::Start);
        w.set_valign(gtk::Align::Start);
        w.set_margin_start(offset);
        w.set_size_request(FAN_COVER_W, FAN_COVER_H);
        w
    };
    let last = n - 1;
    fan.set_child(Some(&make(&books[last], FAN_STEP * last as i32)));
    for i in (0..last).rev() {
        fan.add_overlay(&make(&books[i], FAN_STEP * i as i32));
    }
    fan
}

/// One reading-list tile: the queue number over a 132×211 cover (§53).
fn reading_tile(
    entry: &ReadingListEntry,
    index: usize,
    sender: &ComponentSender<LibraryPageModel>,
) -> gtk::Box {
    let tile = gtk::Box::new(gtk::Orientation::Vertical, 8);
    tile.set_valign(gtk::Align::Start);
    let num = gtk::Label::new(Some(&format!("{:02}", index + 1)));
    num.add_css_class("kalam-mylibrary-index");
    num.set_halign(gtk::Align::Start);
    tile.append(&num);

    let book = entry.book.clone();
    let btn = gtk::Button::new();
    btn.add_css_class("kalam-mylibrary-cover-btn");
    btn.set_child(Some(&cover_widget_deferred(
        book.cover_path.as_deref(),
        READING_COVER_W,
        READING_COVER_H,
    )));
    btn.set_tooltip_text(Some(&book.title));
    let comic_series = comic_series_of(&book);
    let s = sender.clone();
    btn.connect_clicked(move |_| {
        let out = match &comic_series {
            Some(name) => LibraryOut::ComicSeries {
                series_name: name.clone(),
            },
            None => LibraryOut::Book { book_id: book.id },
        };
        let _ = s.output(out);
    });
    tile.append(&btn);
    tile
}

/// A comic card opens its series page — the same rule every list obeys.
fn comic_series_of(book: &Book) -> Option<String> {
    if matches!(
        book.format,
        crate::models::BookFormat::Cbz | crate::models::BookFormat::Cbr
    ) {
        book.series.clone()
    } else {
        None
    }
}

/// One series row (§53): thumbnail, bold title, the segmented bar of
/// §19 across the chapters this library owns, and a Meta line.
fn series_row(
    series: &ComicSeries,
    segments: &[SegmentState],
    sender: &ComponentSender<LibraryPageModel>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.set_hexpand(true);
    let thumb = cover_widget_deferred(series.cover_path.as_deref(), 36, 50);
    row.append(&thumb);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 6);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some(&series.title));
    title.add_css_class("kalam-mylibrary-series-title");
    title.set_halign(gtk::Align::Start);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&title);
    if !segments.is_empty() {
        text.append(&segmented_progress(segments, 220));
    }
    let read = segments
        .iter()
        .filter(|s| **s == SegmentState::Read)
        .count();
    let meta = gtk::Label::new(Some(&format!("{} of {} chapters", read, segments.len())));
    meta.add_css_class("kalam-mylibrary-meta");
    meta.set_halign(gtk::Align::Start);
    text.append(&meta);
    row.append(&text);

    let out = LibraryOut::ComicSeries {
        series_name: series.title.clone(),
    };
    let s = sender.clone();
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.connect_released(move |_, _, _, _| {
        let _ = s.output(link_out(&out));
    });
    row.add_controller(click);
    row
}

/// One highlight card: the quote in Quote style, its book and a
/// relative day (§53's sliding Highlights row).
fn highlight_card(
    annotation: &Annotation,
    qref: &QuoteRef,
    sender: &ComponentSender<LibraryPageModel>,
) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("kalam-mylibrary-highlight-card");
    card.set_size_request(HIGHLIGHT_W, -1);
    card.set_valign(gtk::Align::Start);
    // Same law as the shelf card: nothing inside may compute the card
    // expandable, or the row stretches it past 340.
    card.set_hexpand(false);

    let text = gtk::Label::new(Some(&annotation.text_excerpt));
    text.add_css_class("kalam-mylibrary-highlight-text");
    text.set_wrap(true);
    text.set_lines(3);
    // No ellipsize here: on a wrapping label it overrides the
    // character cap and the label then asks the row for its whole
    // quote in one line, which is how the card grew past 340. The
    // cap plus three lines is the pair GTK honours; a quote longer
    // than three lines simply stops at the third.
    text.set_halign(gtk::Align::Start);
    // A wrapping label answers "how wide do you want to be" with the
    // longest line of its last layout, clipped by this character cap
    // — a fixed point, which is why caps of 38, 30 and 26 characters
    // all measured the same in CI frames: each landed above the
    // wrapped line and changed nothing. The cap only has to keep the
    // request under the card's own 340 so the sliding row measures
    // the card, not the quote; the visible wrap follows the width
    // the card allocates, never the cap. Hence a cap deliberately
    // far below any visible line. (CSS max-width is not a lever:
    // GTK's parser has no such property — guardrails, pitfalls §58.)
    // Every label-side cap (max-width-chars, width-chars, ellipsize
    // on or off) left the card measuring its own sentence: the row's
    // allocation re-wraps the quote and the label then asks for the
    // line it wrapped to. The one request GTK cannot argue with is a
    // ScrolledWindow's content-width bounds, so the quote lives in a
    // clipping window exactly as wide as the card's content box: the
    // card asks for 340, the quote wraps at 306, and a quote longer
    // than three lines stops at the third.
    let clip = gtk::ScrolledWindow::new();
    clip.set_hscrollbar_policy(gtk::PolicyType::Never);
    clip.set_vscrollbar_policy(gtk::PolicyType::Never);
    clip.set_min_content_width(HIGHLIGHT_W - 34);
    clip.set_max_content_width(HIGHLIGHT_W - 34);
    clip.set_child(Some(&text));
    card.append(&clip);

    let title = gtk::Label::new(Some(&qref.title));
    title.add_css_class("kalam-mylibrary-series-title");
    title.set_halign(gtk::Align::Start);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_max_width_chars(22);
    title.set_width_chars(22);
    card.append(&title);

    let day = pretty_day(
        annotation
            .created_at
            .get(..10)
            .unwrap_or(&annotation.created_at),
    );
    let meta = gtk::Label::new(Some(&day));
    meta.add_css_class("kalam-mylibrary-meta");
    meta.set_halign(gtk::Align::Start);
    card.append(&meta);

    let s = sender.clone();
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.connect_released(move |_, _, _, _| {
        let _ = s.output(LibraryOut::Section(LibrarySection::SavedQuotes));
    });
    card.add_controller(click);
    card
}

/// One author tile (§53): a 64 circle of initials, the name and a
/// count, 146 wide.
fn author_tile(
    entry: &crate::service::AuthorIndexEntry,
    sender: &ComponentSender<LibraryPageModel>,
) -> gtk::Box {
    let tile = gtk::Box::new(gtk::Orientation::Vertical, 6);
    tile.set_size_request(AUTHOR_W, -1);
    tile.set_valign(gtk::Align::Start);

    let circle = gtk::Label::new(Some(&initials(&entry.name)));
    circle.add_css_class("kalam-mylibrary-author-circle");
    circle.set_halign(gtk::Align::Center);
    tile.append(&circle);

    let name = gtk::Label::new(Some(&entry.name));
    name.add_css_class("kalam-mylibrary-series-title");
    name.set_halign(gtk::Align::Center);
    name.set_justify(gtk::Justification::Center);
    name.set_lines(2);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    tile.append(&name);

    let meta = gtk::Label::new(Some(&format!(
        "{} {}",
        entry.book_count,
        if entry.book_count == 1 {
            "book"
        } else {
            "books"
        }
    )));
    meta.add_css_class("kalam-mylibrary-meta");
    meta.set_halign(gtk::Align::Center);
    tile.append(&meta);

    let out = LibraryOut::Author {
        author: entry.name.clone(),
    };
    let s = sender.clone();
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.connect_released(move |_, _, _, _| {
        let _ = s.output(link_out(&out));
    });
    tile.add_controller(click);
    tile
}

/// "Ursula K. Le Guin" -> "UK": the first letters of the first two
/// words the name carries.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}
