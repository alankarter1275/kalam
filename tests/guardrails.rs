//! App-level guardrails, written as **ratchets**.
//!
//! `crates/kalam-reader` inherits strict boundaries from upstream, which is a
//! large part of why that code stayed clean. `src/` had no equivalent, and the
//! rules that did exist lived in `docs/WORKING.md` as prose. Prose does not
//! constrain anyone — least of all an agent. The engine's own archived
//! `RESTRICTIONS.md` is the proof: it banned `stylo` while the workspace
//! pinned five stylo crates, and mandated `lol_html` as the CSS sanitizer when
//! no such dependency existed anywhere. Two of its four rules were false and
//! nothing noticed, because nothing checked.
//!
//! So these are tests, and they are ratchets rather than ideals:
//!
//! 1. Count today's violations.
//! 2. Assert the count is **no greater than** that number.
//! 3. Fix some, then lower the constant.
//!
//! The number can never go up. That is the whole mechanism, and it is what
//! makes a rule practical in a codebase where most of the code is written by
//! an agent and most of the rules are already broken in a few places.
//!
//! Deliberately crude: the shapes being looked for are string literals, and a
//! syntax tree would buy nothing. Same reasoning as
//! `crates/chapbook-core/tests/fixture_discipline.rs`.

use std::path::{Path, PathBuf};

/// Production `.unwrap()` and `.expect()` calls across `src/`.
///
/// `docs/WORKING.md` §1 states this as zero. It is not zero, and a test that
/// asserted zero would fail on the day it was written and then be deleted. A
/// ratchet at the real number does the useful job: it stops the count growing,
/// and every fix lowers it. Where the 12 were, as of 2026-09-19: `perf.rs` 4
/// (a headless measurement harness with no production callers), `db/
/// dictionaries.rs` 3, `timing.rs` 2, `pages/browse.rs` 1,
/// `pages/shelf_editor.rs` 1, `service.rs` 1.
const MAX_PROD_PANICS: usize = 8;
// Was 12 until 2026-10-04: four of those were perf.rs test helpers
// miscounted as production (the scanner cannot see the file's
// `#![cfg(test)]`); they now carry item-level `#[cfg(test)]`, and the
// ratchet drops to the true production count.

/// Occurrences of `Arc<Catalog>` in `src/pages/`.
///
/// The rule behind it: pages ask `LibraryService`, they do not hold the
/// database handle. That is what made moving queries off the UI thread a
/// change in one place (roadmap 1.2b) rather than a sweep through every page.
/// 46 across 21 files today — this counts occurrences, not files, so a page
/// that stops holding a handle lowers it by however many it mentioned.
/// The book details page took a `LibraryService` in its redesign; the
/// one mention left in its file is the shelves floating-panel builder
/// the app still hosts, which leaves when that panel goes. The series
/// page's redesign retired the float's six mentions.
const MAX_ARC_CATALOG_IN_PAGES: usize = 44;

/// Literal hex colours in `resources/style.css`.
///
/// Colours are meant to live in `theme.rs`, with the stylesheet holding shape
/// only, so that a theme change is one file. The redesign's token phase cut
/// the stylesheet's literal colours from 184, and every redesigned surface
/// since has held the line; the shell phase took it to 147. The EPUB T2
/// tranche took the reader's highlight hues into `kalam_hl_*` tokens and
/// deleted the theme-dot rules, landing at 121. The remaining literals
/// live on pages the redesign has not rebuilt yet and leave with them,
/// page by page.
///
/// Lowered 121 -> 100 on 2026-10-30. The real count had already fallen below
/// the constant and nobody had ratcheted it down, which is the one failure
/// mode this file's header warns about: slack above the real number means the
/// ratchet quietly permits that many new literals before it says anything.
const MAX_HEX_IN_CSS: usize = 100;

/// CSS properties GTK's parser does not have — each one backed by a warning
/// somebody actually saw, not by web-CSS memory.
///
/// `docs/pitfalls.md` §58 records the owner's field log of 2026-10-04:
///
/// ```text
/// Gtk-WARNING **: Theme parser error: <data>:725:5-14: No property named "max-width"
/// ```
///
/// GTK CSS has `min-width` and `min-height` but no `max-width` and no
/// `max-height`, in any GTK 4 release up to the one CI runs against. The cap
/// that used them was a silent no-op for as long as it shipped.
///
/// Add a name here only with that kind of evidence attached. The two dialects
/// share a syntax and only part of a vocabulary, and guessing which half is the
/// mistake §58 exists to record.
const GTK_REJECTED_CSS_PROPERTIES: &[&str] = &["max-width", "max-height"];

/// The dimmest a *settled* screenshot may be and still count as drawn.
///
/// Measured, not invented, which is what `docs/ci/check-shot.py` asked for
/// before it would enforce anything: across the 552 frames committed before the
/// Actions incident of 30 October, every settled frame was at least 64.8% lit.
/// Settled frames only: all 26 black frames in that set are first frames,
/// captured before the window drew, and checking those would fail every run.
///
/// 20% sits well below the observed floor and well above the 0.0% a window that
/// never drew produces.
const MIN_SETTLED_LIT_PCT: f64 = 20.0;

/// How many settled frames the reports must hold for the check to mean
/// anything. There are 138 today. The floor is lower so the capture list can be
/// trimmed without a fight, but not so low that an empty or clobbered
/// `ci-logs/` passes silently — that is the failure mode that matters.
const MIN_SETTLED_FRAMES: usize = 100;

/// §0's one motion: the single step every colour and opacity transition in
/// `resources/style.css` is allowed to carry.
const MOTION_STEP: &str = "120ms ease-out";

/// §0's other step. It belongs to the fold cue and to nothing else, so the
/// check counts it rather than merely allowing it.
const MOTION_FOLD_CUE: &str = "180ms ease-out";

/// The properties a transition may name. §0's vocabulary is colour and
/// opacity, which leaves `all` as the shape that escapes it: `all` also
/// animates padding, radius and font-weight, and a box-shadow is not a colour
/// as GTK's parser treats one.
const MOTION_PROPERTIES: &[&str] = &[
    "background",
    "background-color",
    "border-color",
    "color",
    "opacity",
];

// ---------------------------------------------------------------------------
// The checks
// ---------------------------------------------------------------------------

#[test]
fn production_code_panics_do_not_grow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut per_file: Vec<(String, usize)> = Vec::new();

    for (path, text) in sources_under(&root) {
        let n = count_prod_panics(&text);
        if n > 0 {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            per_file.push((format!("src/{rel}"), n));
        }
    }

    per_file.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let total: usize = per_file.iter().map(|(_, n)| n).sum();

    assert!(
        total <= MAX_PROD_PANICS,
        "\n\
         Production `.unwrap()`/`.expect()` grew from {MAX_PROD_PANICS} to {total}.\n\
         \n\
         WORKING.md §1 forbids them outright: an unhandled panic crashes the\n\
         app and can corrupt data mid-write. Handle the error with `?`, a\n\
         `match`, or `unwrap_or`.\n\
         \n\
         If you genuinely removed some and the count is now lower, lower\n\
         MAX_PROD_PANICS in tests/guardrails.rs — that is the ratchet, and\n\
         leaving it loose wastes the work.\n\
         \n\
         Per file:\n{}\
         ",
        per_file
            .iter()
            .map(|(f, n)| format!("    {n:>3}  {f}\n"))
            .collect::<String>()
    );
}

#[test]
fn pages_do_not_gain_catalog_handles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages");
    let mut per_file: Vec<(String, usize)> = Vec::new();

    for (path, text) in sources_under(&root) {
        let n = text.matches("Arc<Catalog>").count();
        if n > 0 {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            per_file.push((format!("src/pages/{rel}"), n));
        }
    }

    per_file.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let total: usize = per_file.iter().map(|(_, n)| n).sum();

    assert!(
        total <= MAX_ARC_CATALOG_IN_PAGES,
        "\n\
         `Arc<Catalog>` in src/pages/ grew from {MAX_ARC_CATALOG_IN_PAGES} to {total}.\n\
         \n\
         A page should ask `LibraryService` for a snapshot rather than hold\n\
         the database handle. That separation is what let roadmap 1.2b move\n\
         queries onto worker threads in one place; a page holding `Catalog`\n\
         can query on the UI thread and nothing stops it.\n\
         \n\
         New pages take a `LibraryService`. Lower MAX_ARC_CATALOG_IN_PAGES\n\
         when you convert one.\n\
         \n\
         Per file:\n{}\
         ",
        per_file
            .iter()
            .map(|(f, n)| format!("    {n:>3}  {f}\n"))
            .collect::<String>()
    );
}

#[test]
fn stylesheet_does_not_gain_hex_colours() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let total = count_hex_literals(&text);

    assert!(
        total <= MAX_HEX_IN_CSS,
        "\n\
         Literal hex colours in resources/style.css grew from \
         {MAX_HEX_IN_CSS} to {total}.\n\
         \n\
         Colours belong in theme.rs so a theme change is one file. Use a CSS\n\
         variable the theme sets (@define-color / var(--…)) instead of a hex\n\
         literal.\n\
         \n\
         Lower MAX_HEX_IN_CSS when you move one.\n\
         "
    );
}

#[test]
fn stylesheet_declares_no_property_gtk_rejects() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let hits = find_css_declarations(&text, GTK_REJECTED_CSS_PROPERTIES);

    assert!(
        hits.is_empty(),
        "\n\
         resources/style.css declares a property GTK's CSS parser does not have.\n\
         \n\
         {}\
         \n\
         A rejected declaration fails nothing, and that is the whole problem:\n\
         the parser drops the one property, keeps the rest of the rule, prints\n\
         a single warning at startup, and the app runs fine. Compilation, the\n\
         tests and the smoke test all stay green while the rule silently does\n\
         nothing. docs/pitfalls.md §58 is the record of a width cap that was a\n\
         no-op for as long as it shipped.\n\
         \n\
         Put the constraint where it can be measured instead. `min-width` and\n\
         `min-height` do exist, and a widget's own size request — a label's\n\
         width in characters, a row's natural width — is the reliable lever.\n\
         \n\
         Then grep CI's smoke logs for `Theme parser error`. The evidence is\n\
         already collected; the failure mode is not looking at it.\n\
         ",
        hits.iter()
            .map(|(prop, line)| format!("    line {line:>5}: {prop}\n"))
            .collect::<String>()
    );
}

#[test]
fn bare_buttons_carry_the_drawn_focus_ring() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    // home-spec §7 and design system §12: a 2px accent ring at 2px
    // offset, for the buttons that carry only a page class (B37).
    // :focus-visible since the owner's ruling on the recording:
    // the ring is the keyboard's alone, never the mouse's.
    assert!(
        text.contains("button:focus-visible,"),
        "the generic focus ring rule is gone; bare buttons lose their ring"
    );
    assert!(
        text.contains("outline-offset: 2px"),
        "the ring's 2px offset is gone; §12 draws it standing clear"
    );
}

#[test]
fn settled_screenshots_are_not_black() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("ci-logs");
    let mut frames: Vec<(String, f64, String)> = Vec::new();

    let opened = std::fs::read_dir(&dir);
    let entries = match opened {
        Ok(entries) => entries,
        Err(e) => panic!("could not read {}: {e}", dir.display()),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension();
        let ext = match ext {
            Some(x) => x.to_string_lossy().into_owned(),
            None => String::new(),
        };
        if ext != "txt" {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let fname = path.file_name();
        let fname = match fname {
            Some(n) => n.to_string_lossy().into_owned(),
            None => String::new(),
        };
        for pair in settled_frame_lit(&text) {
            frames.push((pair.0, pair.1, fname.clone()));
        }
    }

    assert!(
        frames.len() >= MIN_SETTLED_FRAMES,
        "only {} settled screenshot frames under ci-logs/, below the floor of \
         {MIN_SETTLED_FRAMES}; either the capture list shrank, lower the floor \
         deliberately, or the reports stopped being published, which is what \
         the floor exists to catch",
        frames.len()
    );

    let mut black: Vec<&(String, f64, String)> = Vec::new();
    for frame in frames.iter() {
        if frame.1 < MIN_SETTLED_LIT_PCT {
            black.push(frame);
        }
    }
    black.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut list = String::new();
    for (name, lit, file) in black.iter() {
        list.push_str(&format!("    {lit:>5.1}%  {name}  ({file})\n"));
    }

    assert!(
        black.is_empty(),
        "{} settled screenshot frames are essentially black, under \
         {MIN_SETTLED_LIT_PCT}% lit against a floor observed at 64.8% across \
         138 good runs; a settled frame that never lit up means the window did \
         not draw. check-shot.py has always said so in its output but was \
         written to report numbers rather than fail. Note the lag: build runs \
         before publish-screenshots commits, so this reads the previous run's \
         reports. Offending frames:\n{list}",
        black.len()
    );
}

/// Deferred covers without their warming call — the My Library bug of
/// 2026-10-03, as a rule.
///
/// `cover_widget_deferred` parks a placeholder and fills it only when a
/// texture for its exact (path, w, h) key lands in the cache — and the only
/// thing that produces those textures is a `warm_books`/`warm_covers` call at
/// that same size. Step 2b converted the dashboard's three covers to deferred
/// without the warm calls, and the page showed placeholders for the life of
/// the page on every launch, cold or warm. The rule: a file that builds
/// deferred covers warms them itself, at the size it asked for. Zero
/// offenders today; the bug itself would have been this test's first failure.
#[test]
fn deferred_covers_are_warmed_by_the_page_that_builds_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut offenders: Vec<String> = Vec::new();

    for (path, text) in sources_under(&root) {
        // Call sites only — the paren keeps `use` imports out of the match.
        if text.contains("cover_widget_deferred(")
            && !text.contains("warm_books(")
            && !text.contains("warm_covers(")
        {
            offenders.push(path.display().to_string());
        }
    }

    assert!(
        offenders.is_empty(),
        "\n\
         These files build deferred covers but never warm them:\n{}\
         \n\
         `cover_widget_deferred` fills only when a texture for its exact\n\
         (path, w, h) key is decoded — and nothing decodes it unless the page\n\
         that built the cards calls warm_books/warm_covers at that size.\n\
         My Library shipped blank covers for a day because step 2b skipped\n\
         this half of the contract (pitfalls §53).\n\
         ",
        offenders
            .iter()
            .map(|f| format!("    {f}\n"))
            .collect::<String>()
    );
}

// ---------------------------------------------------------------------------
// Scanners
// ---------------------------------------------------------------------------

/// Every `.rs` file under `dir`, with its contents.
fn sources_under(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    out.push((path, text));
                }
            }
        }
    }
    walk(dir, &mut out);
    out
}

/// Count `.unwrap()` and `.expect(` that are **not** inside a test item.
///
/// Tracking the attribute is not enough on its own: `#[cfg(test)]` is applied
/// to whole `mod tests` blocks in most files, but `db.rs` also applies it to a
/// single `open_in_memory` function. Cutting a file off at the first attribute
/// would silently skip the rest of that file, so this walks brace depth and
/// suppresses exactly the annotated item — whether that is a module or one
/// function.
fn count_prod_panics(text: &str) -> usize {
    let mut depth: i32 = 0;
    // A STACK of depths at which a test item (mod or fn) opened. While the
    // stack is non-empty and `depth >= top`, we are inside test code. It
    // must be a stack, not a single level: a `#[test]` fn inside a
    // `#[cfg(test)]` mod replaces the mod's level while it is open, and
    // when the fn closes the mod's level must be RESTORED — a single slot
    // cleared instead, so an unannotated helper after the first inner test
    // leaked into the count. It only ever worked because helpers happened
    // to sit before the first test in every file (found 2026-10-04, when
    // a new test was inserted above one; pitfalls §62).
    let mut suppress: Vec<i32> = Vec::new();
    // A test attribute was seen; the next opening brace starts the item it
    // annotates.
    let mut pending = false;
    let mut n = 0;

    for line in text.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("#[cfg(test)]")
            || trimmed.starts_with("#[test]")
            || trimmed.starts_with("#[tokio::test]")
        {
            pending = true;
        }

        let opens = line.matches('{').count() as i32;
        let closes = line.matches('}').count() as i32;

        // This has to be decided *before* counting, not after. A single-line
        // item such as `pub fn helper() { x.unwrap(); }` opens and closes on
        // the same line, so setting suppression afterwards cleared it again
        // before the line was ever looked at — and the first version of this
        // counted it. The test below caught that on its first run in CI.
        let starts_test_item = pending && opens > 0;
        if starts_test_item {
            suppress.push(depth + 1);
            pending = false;
        }

        // `depth` is still the pre-line depth here, which is why a line that
        // starts the item needs the explicit `|| starts_test_item`.
        let in_test = suppress.last().is_some_and(|d| depth >= *d) || starts_test_item;
        if !in_test && !trimmed.starts_with("//") {
            n += line.matches(".unwrap()").count();
            n += line.matches(".expect(").count();
        }

        depth += opens - closes;
        while suppress.last().is_some_and(|top| depth < *top) {
            suppress.pop();
        }
    }

    n
}

/// Count `#rgb` / `#rrggbb` / longer hex colour literals.
///
/// Hand-rolled because `regex` is not a dependency and adding one to count
/// hashes would be a poor trade. Matches the same shapes as
/// `#[0-9a-fA-F]{3,8}` followed by a non-hex character: a run of nine or more
/// hex digits is not a colour, and is not counted.
fn count_hex_literals(text: &str) -> usize {
    let b = text.as_bytes();
    let mut n = 0;
    let mut i = 0;

    while i < b.len() {
        if b[i] == b'#' {
            let start = i + 1;
            let mut j = start;
            while j < b.len() && b[j].is_ascii_hexdigit() {
                j += 1;
            }
            if (3..=8).contains(&(j - start)) {
                n += 1;
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }

    n
}

/// Remove `/* … */` comments, keeping every newline so line numbers in the
/// result still mean what they meant in the input.
///
/// Needed because `resources/style.css` documents the GTK property gap in a
/// comment that names the properties. That comment is the reason the rule
/// exists, not a violation of it.
fn strip_css_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_comment = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_comment {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                in_comment = false;
            } else if c == '\n' {
                out.push('\n');
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            in_comment = true;
        } else {
            out.push(c);
        }
    }

    out
}

/// Find declarations of any property in `props`, as `(property, 1-based line)`.
///
/// Splitting on `;`, `{` and `}` puts every declaration at the start of a
/// fragment, and that is what separates a declaration from a selector that
/// happens to contain the same word. (Written as a char array rather than a
/// closure predicate: clippy's `manual_pattern_char_comparison` rejects the
/// long form, and CI runs clippy with `-D warnings`.) The stylesheet uses all three shapes this
/// has to survive: one indented declaration per line, a compact
/// `.a:hover { prop: value; }` on a single line, and a value that runs over
/// several lines. In each, the property name lands at a fragment start.
fn find_css_declarations(text: &str, props: &[&str]) -> Vec<(String, usize)> {
    let stripped = strip_css_comments(text);
    let mut hits = Vec::new();

    for (index, line) in stripped.lines().enumerate() {
        for fragment in line.split([';', '{', '}']) {
            let fragment = fragment.trim();
            for prop in props {
                let after = match fragment.strip_prefix(prop) {
                    Some(after) => after,
                    None => continue,
                };
                if after.trim_start().starts_with(':') {
                    hits.push(((*prop).to_string(), index + 1));
                }
            }
        }
    }

    hits
}

// ---------------------------------------------------------------------------
// The scanners are fiddly enough to be worth testing in their own right: a
// ratchet that counts wrong is worse than no ratchet, because it looks like
// enforcement.
// ---------------------------------------------------------------------------

#[test]
fn panic_scanner_skips_annotated_items_whether_mod_or_fn() {
    let prod = "fn a() { let x = y.unwrap(); }\nfn b() { z.expect(\"why\"); }\n";
    assert_eq!(count_prod_panics(prod), 2);

    let test_mod = "fn a() { y.unwrap(); }\n#[cfg(test)]\nmod tests {\n    fn t() { y.unwrap(); y.unwrap(); }\n}\n";
    assert_eq!(
        count_prod_panics(test_mod),
        1,
        "the mod's unwraps must not count"
    );

    let test_fn = "fn a() { y.unwrap(); }\n#[cfg(test)]\npub fn helper() { y.unwrap(); }\nfn b() { z.unwrap(); }\n";
    assert_eq!(
        count_prod_panics(test_fn),
        2,
        "an annotated fn is skipped, but code after it is still production"
    );

    let attr_fn = "#[test]\nfn t() { y.unwrap(); }\n";
    assert_eq!(count_prod_panics(attr_fn), 0);

    // The regression that made suppression a stack (pitfalls §62): an
    // unannotated helper AFTER an inner test, inside a test mod. The single-
    // level version cleared suppression when the inner test closed, so the
    // helper's panics leaked into the count. It surfaced when a new test
    // was inserted above a helper that had always sat before the first one.
    let nested = concat!(
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    #[test]\n",
        "    fn t() { y.unwrap(); }\n",
        "    fn helper() { z.unwrap(); w.expect(\"why\"); }\n",
        "    #[test]\n",
        "    fn u() { v.unwrap(); }\n",
        "}\n",
        "fn b() { q.unwrap(); }\n",
    );
    assert_eq!(
        count_prod_panics(nested),
        1,
        "everything inside the test mod is skipped, production after it counts"
    );
}

#[test]
fn hex_scanner_counts_colours_and_ignores_longer_runs() {
    assert_eq!(count_hex_literals("#000"), 1);
    assert_eq!(count_hex_literals("alpha(#000, 0.28)"), 1);
    assert_eq!(count_hex_literals("#61afef #343842"), 2);
    assert_eq!(count_hex_literals("#ab"), 0, "two digits is not a colour");
    assert_eq!(
        count_hex_literals("#0123456789"),
        0,
        "ten digits is not a colour"
    );
    assert_eq!(
        count_hex_literals("#01234567"),
        1,
        "eight is the longest colour"
    );
}

/// Pull `(frame name, lit percentage)` out of a screenshot report, looking only
/// at settled frames. Hand-parsed for the same reason as `count_hex_literals`:
/// `regex` is not a dependency and adding one to read a fixed format is a poor
/// trade. Written as plain statements with no method chains, so the formatter
/// has nothing to rearrange.
fn settled_frame_lit(text: &str) -> Vec<(String, f64)> {
    const MARKER: &str = "-settled.png:";
    let mut out: Vec<(String, f64)> = Vec::new();

    for line in text.lines() {
        let found = line.find(MARKER);
        let at = match found {
            Some(at) => at,
            None => continue,
        };
        let tail = &line[at + MARKER.len()..];
        let lit_found = tail.find("lit=");
        let lit_at = match lit_found {
            Some(p) => p,
            None => continue,
        };
        let digits = &tail[lit_at + 4..];
        let mut end = digits.len();
        for (i, c) in digits.char_indices() {
            if !c.is_ascii_digit() && c != '.' {
                end = i;
                break;
            }
        }
        let parsed = digits[..end].parse::<f64>();
        if let Ok(value) = parsed {
            let head = line[..at].trim();
            let name = format!("{}-settled.png", head);
            out.push((name, value));
        }
    }

    out
}

#[test]
fn settled_frame_parser_reads_the_report_format() {
    let report = "  some preamble\n";
    let report = format!("{report}  01-home.png: 1600x1200  coloured=19.4%  lit=0.0%\n");
    let report = format!("{report}  02-home-settling.png: 1600x1200  lit=41.2%\n");
    let report = format!("{report}  03-home-settled.png: 1600x1200  lit=100.0%\n");
    let report = format!("{report}  04-book-1-settled.png: 1600x1200  lit=64.8%\n");

    let got = settled_frame_lit(&report);
    assert_eq!(got.len(), 2, "settled frames only");
    assert_eq!(got[0].0, "03-home-settled.png");
    assert_eq!(got[0].1, 100.0);
    assert_eq!(got[1].0, "04-book-1-settled.png");
    assert_eq!(got[1].1, 64.8);

    assert_eq!(settled_frame_lit("no captures here\n").len(), 0);
    // A settled line missing its lit= is skipped, not read as zero: a truncated
    // report must not fail a build.
    let truncated = "03-x-settled.png: 1600x1200 coloured=1%\n";
    assert_eq!(settled_frame_lit(truncated).len(), 0);
}

#[test]
fn css_declaration_scanner_sees_declarations_not_comments_or_selectors() {
    let props = &["max-width"];
    let n = |css: &str| find_css_declarations(css, props).len();

    // The stylesheet's ordinary shape: one indented declaration per line.
    assert_eq!(n(".a {\n  max-width: 100px;\n}\n"), 1);
    // The compact shape the file also uses.
    assert_eq!(n(".a:hover { max-width: 1px; color: red; }\n"), 1);
    // No space before the colon still counts.
    assert_eq!(n(".a {\n  max-width:1px;\n}\n"), 1);
    // A value running over several lines is caught where the name is.
    assert_eq!(n(".a {\n  max-width: calc(100px\n      + 2px);\n}\n"), 1);

    // A comment naming the property is documentation, not a declaration.
    assert_eq!(
        n("/* GTK CSS has no max-width property */\n.a { color: red; }\n"),
        0
    );
    // A selector containing the word is not a declaration.
    assert_eq!(n(".max-width-panel { color: red; }\n"), 0);
    assert_eq!(n("entry.kalam-max-width-filter:focus { color: red; }\n"), 0);
    // min-width is a real GTK property and must not be swept up.
    assert_eq!(n(".a {\n  min-width: 700px;\n}\n"), 0);

    // Line numbers survive comment stripping, so a hit points somewhere real.
    let hits = find_css_declarations("/* one\n   two */\n.a {\n  max-width: 1px;\n}\n", props);
    assert_eq!(hits, vec![("max-width".to_string(), 4)]);
}

// ---------------------------------------------------------------------------
// 7.7 — the static boundary check: the UI thread never touches disk,
// database or parsing (ARCH.md). The database leg of that rule is enforced
// by `pages_do_not_gain_catalog_handles` above and the per-screen statement
// budgets in `src/perf.rs`; this check owns the disk and document legs.
// ---------------------------------------------------------------------------

/// Files wholly excluded: the readers. The owner excluded the readers from
/// the async campaign (2026-10-02) — they own their documents and run their
/// engines on service threads (ARCH.md's threading model). Everything else
/// under `src/pages/` is in scope.
const READER_PATH_PREFIXES: &[&str] = &[
    "src/pages/reader/",
    "src/pages/pdf_reader.rs",
    "src/pages/pdf_reader/",
    "src/pages/comics_reader/",
];

/// Surviving UI-thread sites, each with its written reason — the 7.7
/// arbitration. A site is `(file, needle)`: the entry covers every line in
/// that file containing the needle. A new entry needs a reason a reviewer
/// can check; the default answer is to move the work into a
/// `crate::tasks::spawn` worker, not to grow this list.
const ALLOWED_UI_THREAD_SITES: &[(&str, &str, &str)] = &[
    (
        "src/pages/all_books.rs",
        "if cover_path.exists() {",
        "micro-op stat: does this row's cover file exist before the widget shows it",
    ),
    (
        "src/pages/comics.rs",
        "fn expand_comic_paths(paths",
        "expansion helper definition; it runs only from the scanning task",
    ),
    (
        "src/pages/comics.rs",
        "std::fs::read_dir(&p)",
        "the expansion helper's body — see above; a synchronous call site is still caught",
    ),
    (
        "src/pages/metadata_editor.rs",
        "match std::fs::read(&path) {",
        "file-dialog callback reads the chosen cover; recorded follow-up — the editor's save flow is its own migration",
    ),
    (
        "src/pages/metadata_editor.rs",
        "crate::epub::replace_cover_bytes(&catalog, &fresh, &bytes)",
        "save handler writes the cover into the EPUB; same recorded follow-up",
    ),
    // The needle stops at the open paren on purpose. This call has two sites in
    // the file and rustfmt breaks the argument list across lines at one of them
    // but not the other, so a needle naming the arguments matched only one --
    // and the test reports that twice over, as a new UI-thread violation and as
    // an allowlist entry that matched nothing. `OpenBook::open(` occurs nowhere
    // else in remote_detail.rs, so the shorter needle pins exactly the same two
    // lines and holds whichever way the call is wrapped.
    (
        "src/pages/remote_detail.rs",
        "OpenBook::open(",
        "ReadChapter checks its EPUB cache synchronously in the handler; recorded follow-up with the metadata editor",
    ),
    (
        "src/pages/remote_detail.rs",
        "std::fs::remove_dir_all(&cache_dir)",
        "same ReadChapter flow: stale cache removal; same follow-up",
    ),
    (
        "src/pages/saved_quotes.rs",
        "pub fn export_all_quotes_markdown(",
        "export helper definition; it runs only from task workers now",
    ),
    (
        "src/pages/saved_quotes.rs",
        "std::fs::write(&out_path, markdown)",
        "the export helper's body — see above; a synchronous call is still caught",
    ),
    (
        "src/pages/saved_words.rs",
        "pub fn export_saved_words_csv(",
        "export helper definition; it runs only from task workers now",
    ),
    (
        "src/pages/saved_words.rs",
        "pub fn export_saved_words_anki(",
        "export helper definition; it runs only from task workers now",
    ),
    (
        "src/pages/saved_words.rs",
        "std::fs::write(&out_path, csv)",
        "the export helper's body — see above; a synchronous call is still caught",
    ),
    (
        "src/pages/saved_words.rs",
        "std::fs::write(&out_path, tsv)",
        "the export helper's body — see above; a synchronous call is still caught",
    ),
];

/// Lines that touch the disk or open/parse a document while NOT inside a
/// `crate::tasks::spawn` **worker** closure — i.e. on the UI thread.
///
/// Semantics, deliberately narrow: a line containing `tasks::spawn` arms a
/// pending flag, and the **first** `{` after it opens the suppression (the
/// worker closure — the second argument is always a label string in this
/// codebase). The progress and done callbacks after it run on the main
/// thread and stay scanned: disk work in them is a real violation. Comment
/// stripping is a crude `split("//")` — good enough for this codebase's
/// tidy lines. A tripwire, not a proof (roadmap 7.7): what it catches is
/// the honest mistake, a disk or document call typed straight into a
/// handler.
fn ui_thread_disk_or_parser_touches(text: &str) -> Vec<(usize, &'static str)> {
    const PATTERNS: &[&str] = &[
        "std::fs::",
        "fs::read",
        "fs::write",
        "fs::remove",
        "fs::create",
        "fs::rename",
        "fs::metadata",
        "fs::read_dir",
        "File::open",
        "File::create",
        ".exists()",
        ".is_file()",
        "read_to_string",
        "write_all",
        "import_epub(",
        "EpubBook::open",
        "OpenBook::open",
        "PdfDocument::open",
        "replace_cover_bytes(",
        "Pixbuf::from_file",
        "Pixbuf::from_stream",
        "Pixbuf::from_bytes",
        "expand_comic_paths(",
        "export_reading_data_markdown(",
        "export_saved_words_csv(",
        "export_saved_words_anki(",
        "export_all_quotes_markdown(",
    ];
    let mut hits = Vec::new();
    let mut depth: i32 = 0;
    let mut suppress: Vec<i32> = Vec::new();
    let mut pending = false;
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.split("//").next().unwrap_or("");
        if line.contains("tasks::spawn") {
            pending = true;
        }
        for ch in line.chars() {
            match ch {
                '{' => {
                    depth += 1;
                    if pending {
                        suppress.push(depth);
                        pending = false;
                    }
                }
                '}' => {
                    while let Some(&top) = suppress.last() {
                        if depth <= top {
                            suppress.pop();
                        } else {
                            break;
                        }
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        if suppress.is_empty() && !pending {
            if let Some(pat) = PATTERNS.iter().find(|p| line.contains(*p)) {
                hits.push((idx + 1, *pat));
            }
        }
    }
    hits
}

#[test]
fn pages_touch_disk_or_documents_only_inside_tasks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages");
    let mut violations = Vec::new();
    let mut allowed_seen = vec![false; ALLOWED_UI_THREAD_SITES.len()];

    for (path, text) in sources_under(&root) {
        let rel = format!(
            "src/pages/{}",
            path.strip_prefix(&root).unwrap_or(&path).display()
        );
        if READER_PATH_PREFIXES.iter().any(|p| rel.starts_with(p)) {
            continue;
        }
        for (lineno, pat) in ui_thread_disk_or_parser_touches(&text) {
            let line = text.lines().nth(lineno - 1).unwrap_or("");
            match ALLOWED_UI_THREAD_SITES
                .iter()
                .position(|(f, needle, _)| rel == *f && line.contains(needle))
            {
                Some(i) => allowed_seen[i] = true,
                None => violations.push(format!("{rel}:{lineno}  [{pat}]  {}", line.trim())),
            }
        }
    }

    // An allowlist entry that matched nothing is dead text — the line moved
    // or was renamed, and the entry must go with it, or the list silently
    // rots into decoration.
    let stale: Vec<&str> = ALLOWED_UI_THREAD_SITES
        .iter()
        .enumerate()
        .filter(|(i, _)| !allowed_seen[*i])
        .map(|(_, (f, _, _))| *f)
        .collect();

    assert!(
        violations.is_empty() && stale.is_empty(),
        "\n\
         The UI thread never touches disk, database or parsing (ARCH.md).\n\
         \n\
         New violations — move the work into a crate::tasks::spawn worker:\n\
         {}\n\
         {}\
         Stale allowlist entries (matched nothing — delete them):\n\
         {}",
        if violations.is_empty() {
            "    (none)\n".to_string()
        } else {
            violations
                .iter()
                .map(|v| format!("    {v}\n"))
                .collect::<String>()
        },
        if stale.is_empty() { "" } else { "\n" },
        if stale.is_empty() {
            "    (none)".to_string()
        } else {
            stale
                .iter()
                .map(|f| format!("    {f}\n"))
                .collect::<String>()
        },
    );
}

#[test]
fn reader_page_click_claims_only_mapped_panels() {
    // Regression pin (2026-10-27): the reader's capture-phase page
    // click asked a shut GtkRevealer's child `is_visible()`, which
    // stays true while the revealer conceals it — so the click was
    // claimed on every press and neither the Back button nor the
    // page view's selection drag ever saw the sequence. The claim
    // must key on what is actually mapped, and must leave the press
    // entirely alone when no panel stands.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages/reader/mod.rs");
    let text = std::fs::read_to_string(&path).expect("reader mod.rs is readable");
    let start = text
        .find("A click on the page while a panel stands")
        .expect("the panel click block is still findable by its comment");
    let block = &text[start..];
    let end = block
        .find("root.add_controller(click);")
        .expect("the panel click controller is still installed on the root");
    let block = &block[..end];

    assert!(
        block.contains("panel.is_mapped()"),
        "the panel claim must test mapped panels:\n{block}"
    );
    assert!(
        !block.contains("panel.is_visible()"),
        "a concealed GtkRevealer child still reports visible; asking \
         is_visible() here re-breaks Back and text selection:\n{block}"
    );
    assert!(
        block.contains("if !any_open"),
        "with no panel open the press must pass through untouched:\n{block}"
    );
}

#[test]
fn author_series_panel_anchors_to_card_border_box() {
    // Regression pin (2026-10-27): the open-series panel anchored to
    // its card with compute_point + width()/height(), which speak in
    // the CSS content box — 20px inside the card's outline on every
    // side with this card's padding — so the panel floated inset
    // instead of joining the card flush (§27). It must anchor to
    // compute_bounds (the border area), and only the revealer may
    // take the width request: one on the padded panel box is counted
    // in its content box and inflates the panel past its allocation.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages/author.rs");
    let text = std::fs::read_to_string(&path).expect("author.rs is readable");
    let start = text
        .find("fn update_panel(")
        .expect("the open-series panel builder is still findable");
    let block = &text[start..];
    let end = block
        .find("fn scroll_highlights(")
        .expect("the panel builder still ends before scroll_highlights");
    let block = &block[..end];

    assert!(
        block.contains("compute_bounds(&overlay)"),
        "the panel must anchor to the card's border area:\n{block}"
    );
    assert!(
        !block.contains("compute_point("),
        "compute_point anchors to the content box and insets the panel:\n{block}"
    );
    assert!(
        !block.contains("panel_box.set_size_request"),
        "a width request on the padded panel box inflates the panel:\n{block}"
    );
}

#[test]
fn boundary_scanner_suppresses_workers_not_done_callbacks() {
    // The worker closure is the task layer; the progress and done
    // callbacks run on the main thread and must stay scanned.
    let code = concat!(
        "fn a() { std::fs::write(&p, x); }\n",
        "crate::tasks::spawn(\"t\", move |_| {\n",
        "    std::fs::write(&q, y);\n",
        "    if p.exists() {}\n",
        "}, |_| {}, move |r| {\n",
        "    crate::epub::import_epub(&c, &z);\n",
        "});\n",
        "fn c() { crate::epub_book::OpenBook::open(&f, &d); }\n",
    );
    let hits = ui_thread_disk_or_parser_touches(code);
    let lines: Vec<usize> = hits.iter().map(|(l, _)| *l).collect();
    assert_eq!(
        lines,
        vec![1, 6, 8],
        "line 1 = plain fn, line 6 = done callback (main thread), \
         line 8 = plain fn; the worker body (3-4) is suppressed: {hits:?}"
    );
}

// ---------------------------------------------------------------------------
// The workflow's shell
// ---------------------------------------------------------------------------

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Extract every `run: |` shell block from a workflow, as
/// (line of the `run:` key, step name, dedented script).
///
/// Hand-rolled because there is no YAML parser in the dependency tree, and
/// adding one in order to check shell syntax would be a poor trade. A `run:`
/// block is a literal scalar: its content is every following line indented
/// further than the key, and the block's own indentation is that of its first
/// non-empty line. The step name is the nearest `- name:` above the key, which
/// is what lets a failure point at a step instead of at a line number in a
/// 2,000-line file.
fn workflow_shell_blocks(text: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<(usize, String, String)> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let key = lines[i].trim();
        if key != "run: |" && key != "run: |-" {
            i += 1;
            continue;
        }

        let key_indent = indent_of(lines[i]);
        let mut end = i + 1;
        while end < lines.len()
            && (lines[end].trim().is_empty() || indent_of(lines[end]) > key_indent)
        {
            end += 1;
        }

        let body = &lines[i + 1..end];
        let content = body
            .iter()
            .find(|l| !l.trim().is_empty())
            .map_or(key_indent + 2, |l| indent_of(l));
        let script = body
            .iter()
            .map(|l| {
                // A line indented less than the block is exactly the mistake
                // this catches, so the slice has to be boundary-checked rather
                // than assumed.
                if l.is_char_boundary(content) && l.len() > content {
                    l[content..].to_string()
                } else {
                    l.trim_start().to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let name = lines[..i]
            .iter()
            .rev()
            .find_map(|l| l.trim().strip_prefix("- name: ").map(str::to_string))
            .unwrap_or_else(|| "(unnamed step)".to_string());

        out.push((i + 1, name, script));
        i = end;
    }

    out
}

/// Run `bash -n` over a script, returning its stderr when the script does not
/// parse.
///
/// Written to a file rather than passed to `bash -nc`: these blocks run to 600
/// lines, and bash's own line numbers then refer to the block, which is what a
/// failure message needs in order to be actionable.
fn shell_syntax_error(script: &str) -> Option<String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SEQ: AtomicUsize = AtomicUsize::new(0);

    let path = std::env::temp_dir().join(format!(
        "kalam-guardrail-{}-{}.sh",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, script).expect("the temporary script is writable");
    let ran = std::process::Command::new("bash")
        .arg("-n")
        .arg(&path)
        .output();
    let _ = std::fs::remove_file(&path);

    match ran {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(String::from_utf8_lossy(&out.stderr).trim().to_string()),
        // Deliberately a panic and not a skip. If bash cannot run then no block
        // has been checked, and a test that passes without checking anything is
        // the precise failure mode this test exists to stop.
        Err(err) => panic!("bash could not be run, so no shell block was checked: {err}"),
    }
}

/// Every shell block in every workflow must parse.
///
/// A block that does not parse never runs a single line: bash rejects the whole
/// script before executing any of it, so the step fails in the same second it
/// starts and publishes nothing. If its job also carries `continue-on-error:
/// true`, the run still reports success — which is how one misplaced quote in
/// the screenshot publisher survived four consecutive runs on `main`, freezing
/// 135 committed reports at the last run that predated the typo (pitfalls §99).
///
/// This lives in the build job's test suite on purpose. That job is not allowed
/// to fail quietly, so a broken block is caught by a job that reports honestly
/// rather than by the job that is broken.
#[test]
fn workflow_shell_blocks_parse() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) => panic!(
            "{} is not readable, so nothing was checked: {err}",
            dir.display()
        ),
    };

    let mut checked = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| e == "yml") {
            let text = std::fs::read_to_string(&path).expect("the workflow is readable");
            for (line, step, script) in workflow_shell_blocks(&text) {
                checked += 1;
                if let Some(err) = shell_syntax_error(&script) {
                    failures.push(format!(
                        "{}:{}  step \"{step}\"\n        {err}",
                        path.display(),
                        line
                    ));
                }
            }
        }
    }

    // A floor, not a formality: if the extraction above ever stops matching the
    // workflow's shape, `failures` would be empty and the test would pass while
    // checking nothing.
    assert!(
        checked >= 100,
        "only {checked} `run:` blocks were found under {}, which is far fewer \
         than this workflow has. The extractor has stopped matching the file's \
         shape, so nothing has really been checked.",
        dir.display()
    );
    assert!(
        failures.is_empty(),
        "\n\
         {checked} workflow shell blocks were checked and {} do not parse.\n\
         \n\
         A block that does not parse runs no lines at all, so its step fails\n\
         instantly and publishes nothing. Fix the shell, not the test.\n\
         \n\
         {}\
         ",
        failures.len(),
        failures
            .iter()
            .map(|f| format!("    {f}\n"))
            .collect::<String>()
    );
}

/// The check above is only worth anything if it can fail.
#[test]
fn the_shell_syntax_check_itself_can_fail() {
    // The bug this exists for, verbatim: the string closes after `-latest.txt`,
    // so `this run;` and the closing paren land outside the quotes and the
    // paren is an unexpected token.
    let broken = "echo \"  (no new $shot-latest.txt\" this run; keeping one)\";\n";
    assert!(
        shell_syntax_error(broken).is_some(),
        "bash -n accepted a script with a misplaced quote, so \
         workflow_shell_blocks_parse is decoration"
    );

    let fixed = "echo \"  (no new $shot-latest.txt this run; keeping one)\";\n";
    assert_eq!(
        shell_syntax_error(fixed),
        None,
        "bash -n rejected the corrected line"
    );

    // And the extractor has to find blocks at all, or both tests above are
    // reading an empty list.
    let wf = "jobs:\n  x:\n    steps:\n      - name: a step\n        run: |\n          echo hi\n";
    let found = workflow_shell_blocks(wf);
    assert_eq!(
        found.len(),
        1,
        "one `run:` block should be found: {found:?}"
    );
    assert_eq!(found[0].1, "a step", "the step name should be carried");
    assert_eq!(found[0].2, "echo hi", "the script should be dedented");
}

// ---------------------------------------------------------------------------
// The catalog's one connection lock
// ---------------------------------------------------------------------------

/// The receivers a `Catalog` handle goes by in this tree.
///
/// Crude on purpose, like the rest of this file: the scan is a tripwire for
/// the honest mistake — a guard typed at the top of a method, another
/// `Catalog` call typed below it — not a proof about every way a handle can be
/// spelled (pitfalls §106).
const CATALOG_RECEIVERS: &[&str] = &["self", "cat", "catalog", "c"];

/// Every method name whose body takes the catalog's connection lock.
///
/// Derived from the source rather than listed by hand, because the rule has to
/// keep holding as methods are added: a hand-written list is a ratchet nobody
/// remembers to turn, and the method that froze startup was a new one.
fn catalog_locking_methods(files: &[(PathBuf, String)]) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for (_path, text) in files {
        let lines: Vec<&str> = text.lines().collect();
        for (start, line) in lines.iter().enumerate() {
            let Some(name) = signature_name(line) else {
                continue;
            };
            let end = body_end(&lines, start);
            if lines[start..=end].join("\n").contains(".conn()") {
                out.insert(name);
            }
        }
    }
    out
}

/// The name on a `fn` signature line, if the line is one.
///
/// Visibility and qualifier prefixes are skipped rather than matched exactly —
/// `pub`, `pub(super)`, `pub(crate)`, `async`, `const` — because the scan only
/// needs the name, and every spelling of the prefix ends in `fn `.
fn signature_name(line: &str) -> Option<String> {
    let mut s = line.trim_start();
    loop {
        if let Some(rest) = s.strip_prefix("pub") {
            let rest = rest.trim_start();
            s = match rest.strip_prefix('(') {
                Some(inner) => match inner.find(')') {
                    Some(close) => inner[close + 1..].trim_start(),
                    None => rest,
                },
                None => rest,
            };
            continue;
        }
        let mut moved = false;
        for kw in ["async ", "const ", "unsafe ", "default "] {
            if let Some(rest) = s.strip_prefix(kw) {
                s = rest.trim_start();
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let rest = s.strip_prefix("fn ")?;
    let end = rest.find(['(', '<'])?;
    let name = rest[..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// The line that closes the body opening at `start`, or the last line.
fn body_end(lines: &[&str], start: usize) -> usize {
    let mut depth: i32 = 0;
    let mut opened = false;
    let mut idx = start;
    while idx < lines.len() {
        let code = code_part(lines[idx]);
        depth += code.matches('{').count() as i32;
        depth -= code.matches('}').count() as i32;
        if code.contains('{') {
            opened = true;
        }
        if opened && depth <= 0 {
            return idx;
        }
        idx += 1;
    }
    lines.len().saturating_sub(1).max(start)
}

/// One line, minus its comment and minus the braces that are *data*: `'{'` in
/// `src/comics.rs` is a character being searched for, not a block opening.
/// Comment stripping is the same crude `split("//")` the neighbouring scanners
/// use.
fn code_part(line: &str) -> String {
    let code = line.split("//").next().unwrap_or("");
    code.replace("'{'", " ").replace("'}'", " ")
}

/// The `receiver.method(` calls on one line, for the receivers a catalog goes
/// by. Method calls that are not followed by `(` on the same line are missed,
/// which is fine: the shape being looked for is a call.
fn catalog_calls(code: &str) -> Vec<String> {
    let chars: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    for (i, ch) in chars.iter().enumerate() {
        if *ch != '.' || i == 0 {
            continue;
        }
        let mut s = i;
        while s > 0 && (chars[s - 1].is_alphanumeric() || chars[s - 1] == '_') {
            s -= 1;
        }
        let recv: String = chars[s..i].iter().copied().collect();
        if !CATALOG_RECEIVERS.contains(&recv.as_str()) {
            continue;
        }
        let mut e = i + 1;
        while e < chars.len() && (chars[e].is_alphanumeric() || chars[e] == '_') {
            e += 1;
        }
        if e == i + 1 {
            continue;
        }
        let mut p = e;
        while p < chars.len() && chars[p].is_whitespace() {
            p += 1;
        }
        if p < chars.len() && chars[p] == '(' {
            out.push(chars[i + 1..e].iter().copied().collect());
        }
    }
    out
}

/// The variable a line binds a `.conn()` guard to.
///
/// A guard taken without a binding — `self.conn().execute(…)` — is a temporary
/// that dies with its statement and cannot outlive a later call, so those lines
/// report nothing.
fn guard_var(code: &str) -> Option<String> {
    if !code.contains(".conn()") {
        return None;
    }
    let after = code.split("let ").nth(1)?;
    let mut words = after.split_whitespace();
    let mut name = words.next()?;
    if name == "mut" {
        name = words.next()?;
    }
    let name = name.split(':').next()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// The variable a `drop(x)` on this line releases.
fn drop_target(code: &str) -> Option<String> {
    let at = code.find("drop(")?;
    let rest = &code[at + "drop(".len()..];
    let end = rest.find(')')?;
    let name = rest[..end].trim();
    if name.is_empty() || name.contains('(') {
        None
    } else {
        Some(name.to_string())
    }
}

/// `(line, method, callee)` for every place a connection guard is still live
/// when another locking method is called on the same handle.
///
/// A guard lives from the line that binds it until the block that bound it
/// closes, or until `drop` names it. Those are not concessions to the scan —
/// they are the two ways the rest of the tree already keeps the rule
/// (`delete_comic_series_keeping`, `auto_finish_if_complete` and
/// `get_comic_series_by_title` scope theirs; `add_book_tag` drops by name).
fn nested_catalog_lock_hits(
    text: &str,
    lockers: &std::collections::HashSet<String>,
) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut hits = Vec::new();
    for (start, line) in lines.iter().enumerate() {
        let Some(name) = signature_name(line) else {
            continue;
        };
        let end = body_end(&lines, start);
        let mut depth: i32 = 0;
        let mut live: Vec<(String, i32)> = Vec::new();
        for (offset, body_line) in lines[start..=end].iter().enumerate() {
            let number = start + offset + 1;
            let code = code_part(body_line);
            if !live.is_empty() {
                for callee in catalog_calls(&code) {
                    if callee != "conn" && lockers.contains(&callee) {
                        hits.push((number, name.clone(), callee));
                    }
                }
            }
            if let Some(var) = drop_target(&code) {
                live.retain(|(held, _)| *held != var);
            }
            if let Some(var) = guard_var(&code) {
                live.push((var, depth));
            }
            depth += code.matches('{').count() as i32;
            depth -= code.matches('}').count() as i32;
            live.retain(|(_, taken)| *taken <= depth);
        }
    }
    hits
}

#[test]
fn the_connection_guard_is_never_held_across_another_catalog_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = sources_under(&root);
    let lockers = catalog_locking_methods(&files);

    // The locker pass has to have recognised the lock-taking methods at all,
    // or an empty result below would mean "the scanner saw nothing" rather
    // than "nothing breaks the rule" — the failure mode §99 exists for.
    assert!(
        lockers.contains("get_book") && lockers.contains("books_by_ids"),
        "the locker pass found {} methods and missed the two it is checked \
         against",
        lockers.len()
    );

    let mut hits = Vec::new();
    for (path, text) in &files {
        for (line, func, callee) in nested_catalog_lock_hits(text, &lockers) {
            hits.push(format!(
                "{}:{} — {}() holds the guard across {}()",
                path.display(),
                line,
                func,
                callee
            ));
        }
    }
    assert!(
        hits.is_empty(),
        "{} method(s) take the catalog's one connection lock while already \
         holding it. That mutex is not reentrant, so the thread waits for \
         itself forever and every later reader of the catalog — starting with \
         the first page build — waits behind it: the startup freeze of pitfalls \
         §106. End the guard's scope, or `drop` it, before the call:\n{}",
        hits.len(),
        hits.join("\n")
    );
}

/// The scanner has to see the shape it exists for, and has to accept the two
/// shapes that fix it — otherwise the empty result above proves nothing.
#[test]
fn nested_lock_scanner_sees_the_shape_that_froze_startup() {
    // pitfalls §106 in miniature: the guard at the top of the method, another
    // locking method called below it.
    let bad = r#"
impl Catalog {
    pub fn books_in_progress(&self, limit: usize) -> Result<Vec<(Book, usize)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached("SELECT book_id FROM reading_progress")?;
        let books = self.books_by_ids(&ids)?;
        Ok(vec![])
    }

    pub fn books_by_ids(&self, ids: &[i64]) -> Result<HashMap<i64, Book>> {
        let conn = self.conn();
        Ok(HashMap::new())
    }
}
"#;
    // A guard whose block ends before the next call.
    let scoped = r#"
impl Catalog {
    pub fn series_by_title(&self, title: &str) -> Result<Option<ComicSeries>> {
        let id: Option<i64> = {
            let conn = self.conn();
            conn.query_row("SELECT id FROM comic_series", [], |r| r.get(0)).optional()?
        };
        match id {
            Some(id) => self.get_comic_series(id),
            None => Ok(None),
        }
    }

    pub fn get_comic_series(&self, id: i64) -> Result<Option<ComicSeries>> {
        let conn = self.conn();
        Ok(None)
    }
}
"#;
    // And a guard released by name.
    let dropped = r#"
impl Catalog {
    pub fn add_book_tag(&self, book_id: i64, tag: &str) -> Result<()> {
        let conn = self.conn();
        conn.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", params![tag])?;
        drop(conn);
        self.prune_orphan_tags()?;
        Ok(())
    }

    pub fn prune_orphan_tags(&self) -> Result<()> {
        let conn = self.conn();
        Ok(())
    }
}
"#;
    let path = PathBuf::from("src/db.rs");
    let files = vec![
        (path.clone(), bad.to_string()),
        (path.clone(), scoped.to_string()),
        (path, dropped.to_string()),
    ];
    let lockers = catalog_locking_methods(&files);

    let found = nested_catalog_lock_hits(bad, &lockers);
    assert_eq!(
        found.len(),
        1,
        "the deadlock shape must be caught exactly once: {found:?}"
    );
    assert_eq!(found[0].1, "books_in_progress", "named by its method");
    assert_eq!(found[0].2, "books_by_ids", "named by the call it waits on");

    assert!(
        nested_catalog_lock_hits(scoped, &lockers).is_empty(),
        "a scoped guard is the fix, not a violation"
    );
    assert!(
        nested_catalog_lock_hits(dropped, &lockers).is_empty(),
        "`drop(conn)` releases the guard before the next call"
    );
}

// ---------------------------------------------------------------------------
// Motion. §0 freezes one step for colour and opacity and one for the fold cue,
// and says nothing scales. The stylesheet is where the app's motion lives, so
// that is where the vocabulary is enforced; the readers' revealer durations
// are §9's business and belong to a separate pass.
// ---------------------------------------------------------------------------

/// Every `transition:` declaration, as `(1-based line, declaration text)`.
///
/// Comments go first, because this stylesheet documents the motion rule in
/// prose that quotes declarations, and a comment is the reason a rule exists
/// rather than a violation of it. Walking `;`/`{`/`}` fragments instead of
/// lines is what lets a declaration wrapped over two lines be read whole: a
/// scanner that saw only the first half would silently pass whatever the
/// second half said.
fn css_transitions(text: &str) -> Vec<(usize, String)> {
    let stripped = strip_css_comments(text);
    let mut hits = Vec::new();
    let mut line = 1usize;

    for fragment in stripped.split([';', '{', '}']) {
        let lead = fragment.len() - fragment.trim_start().len();
        if let Some(decl) = fragment.trim_start().strip_prefix("transition:") {
            let at = line + fragment[..lead].matches('\n').count();
            hits.push((at, decl.trim().to_string()));
        }
        line += fragment.matches('\n').count();
    }

    hits
}

/// The 1-based lines of every `transform:` declaration that scales something.
///
/// `text-transform` is not caught, and neither is a static translate: splitting
/// on `;`/`{`/`}` puts a declaration at a fragment start, so the fragment
/// carries its whole property name, and only `scale` is motion.
fn css_scale_transforms(text: &str) -> Vec<usize> {
    let stripped = strip_css_comments(text);
    let mut hits = Vec::new();
    let mut line = 1usize;

    for fragment in stripped.split([';', '{', '}']) {
        let lead = fragment.len() - fragment.trim_start().len();
        let body = fragment.trim_start();
        if body.starts_with("transform:") && body.contains("scale") {
            hits.push(line + fragment[..lead].matches('\n').count());
        }
        line += fragment.matches('\n').count();
    }

    hits
}

#[test]
fn stylesheet_motion_stays_inside_the_frozen_vocabulary() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let decls = css_transitions(&text);

    // A floor, not a formality: the stylesheet carries three dozen transitions
    // today. An empty list would satisfy every assertion below while checking
    // nothing, which is the failure mode the workflow check guards against.
    assert!(
        decls.len() >= 30,
        "only {} `transition:` declarations were found in resources/style.css, \
         far fewer than it has. The scanner has stopped matching the file's \
         shape, so nothing has really been checked.",
        decls.len()
    );

    let mut offenders: Vec<String> = Vec::new();
    let mut fold_cues = 0usize;

    for (line, decl) in &decls {
        for part in decl.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let tokens: Vec<&str> = part.split_whitespace().collect();
            if tokens.len() != 3 {
                offenders.push(format!(
                    "    line {line:>5}: `{part}` is not a property, a duration and an easing\n"
                ));
                continue;
            }
            if !MOTION_PROPERTIES.contains(&tokens[0]) {
                offenders.push(format!(
                    "    line {line:>5}: `{}` is neither colour nor opacity\n",
                    tokens[0]
                ));
            }
            let step = format!("{} {}", tokens[1], tokens[2]);
            if step == MOTION_FOLD_CUE {
                fold_cues += 1;
            } else if step != MOTION_STEP {
                offenders.push(format!(
                    "    line {line:>5}: `{step}` is not the frozen {MOTION_STEP}\n"
                ));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "\n\
         resources/style.css animates something §0 does not allow.\n\
         \n\
         {}\n\
         §0 freezes one motion: {MOTION_STEP} on colour and opacity, and \
         {MOTION_FOLD_CUE} for the fold cue alone. Nothing scales, nothing \
         loops. `all` is the worst shape here because it also animates \
         padding, radius and font-weight, and a duration off the list is a \
         second motion the system does not have.\n\
         \n\
         Reduce motion needs no rule of its own: appearance.rs sets \
         gtk-enable-animations, and GTK stops every transition in this file \
         when that is off.\n\
         ",
        offenders.concat()
    );

    assert_eq!(
        fold_cues, 1,
        "{MOTION_FOLD_CUE} is the fold cue's step alone (.kalam-fold-cue); \
         {fold_cues} declarations claim it"
    );
}

#[test]
fn stylesheet_scales_nothing() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let hits = css_scale_transforms(&text);

    assert!(
        hits.is_empty(),
        "\n\
         resources/style.css scales something, and §0 says nothing scales.\n\
         \n\
         {}\n\
         Three hover cues used to grow: the library card's play button (0.8 to \
         1), the annotation colour dots (1.22) and the bubble bar's inactive \
         circle (1.06). Each now fades or warms its border on the one step \
         instead. A static transform is not motion and stays: the author page's \
         more-button host is lifted into the back-pill band with a translateY, \
         because GTK4 clamps away the negative margin that would otherwise \
         place it.\n\
         ",
        hits.iter()
            .map(|line| format!("    line {line:>5}: a transform scales\n"))
            .collect::<String>()
    );
}

#[test]
fn transition_scanner_reads_declarations_not_comments_or_selectors() {
    let css = "/* prose that quotes `transition: all 900ms linear;` */\n\
               .a { transition: background 120ms ease-out; }\n\
               .transition-shaped { color: red; }\n\
               .b {\n    transition: opacity 180ms ease-out,\n        color 120ms ease-out;\n}\n";

    let found = css_transitions(css);
    assert_eq!(
        found.len(),
        2,
        "the comment's quotation and the .transition-shaped selector are not \
         declarations: {found:?}"
    );
    assert_eq!(found[0].0, 2, "line numbers survive comment stripping");
    assert_eq!(found[0].1, "background 120ms ease-out");
    assert_eq!(
        found[1].0, 5,
        "a wrapped declaration is reported at the line it starts on"
    );
    assert_eq!(
        found[1].1, "opacity 180ms ease-out,\n        color 120ms ease-out",
        "and it is read whole, so nothing can hide on the second line"
    );

    // The scanner reports shape, not verdict: an `all` at an off-list duration
    // is still exactly one declaration, and the ratchet above is what rejects
    // it. A scanner that pre-judged would hide the violation it exists to
    // report.
    let bad = css_transitions(".c { transition: all 200ms ease; }");
    assert_eq!(bad.len(), 1, "a violating declaration is still a declaration");
    assert_eq!(bad[0].1, "all 200ms ease");

    assert_eq!(
        css_scale_transforms(".d:hover { transform: scale(1.2); }"),
        vec![1],
        "a hover scale is the defect §0 names"
    );
    assert!(
        css_scale_transforms(
            ".e { text-transform: uppercase; transform: translateY(-60px); }"
        )
        .is_empty(),
        "text-transform is not a transform, and a static translate is not a scale"
    );
}

#[test]
fn stylesheet_loops_nothing() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/style.css");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));
    let stripped = strip_css_comments(&text);

    // §0's other shape clause. The only `animation:` declaration in the app
    // lives in appearance.rs, and it is the reduce-motion kill sheet switching
    // animations off; this file has never had one to switch off.
    let loops = stripped.matches("animation").count() + stripped.matches("@keyframes").count();
    assert_eq!(
        loops,
        0,
        "resources/style.css carries {loops} animation or keyframe rules, and §0 \
         says nothing loops. A transition ends; a keyframe does not, which is \
         the difference between the fold cue fading once and something running \
         for as long as the window is open."
    );
}

#[test]
fn reduce_motion_stops_every_transition_the_sheet_declares() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/appearance.rs");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("could not read {}: {e}", path.display()));

    // §0's last clause, and the one a user asks for by name. Two layers, both
    // in appearance.rs rather than in the stylesheet: the setting, and the
    // one-rule provider that switches transitions and animations off for the
    // display, so a window opened later inherits it (B37).
    for needle in [
        "set_gtk_enable_animations(false)",
        "transition: none; animation: none;",
    ] {
        assert!(
            text.contains(needle),
            "src/appearance.rs no longer carries `{needle}`. Without it every \
             transition in resources/style.css keeps running under Reduce \
             motion, and the stylesheet cannot defend itself: gtk-enable-\
             animations is what makes GTK drop them."
        );
    }
}
