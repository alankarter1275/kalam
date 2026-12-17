# Build-side decisions

**This file exists because `docs/design/` is read-only here.**

The design set — `docs/design/decisions.md`, `design-system.md`,
`kalam-screens.md` and the screen specs — belongs to the design chats and is
maintained outside this repository's build work. New and corrected versions
arrive as uploads from the design side. Nothing in the build ever writes to
those files, and no decision is ever appended to `docs/design/decisions.md`.

Rulings given during build work are recorded here instead, numbered **B1**,
**B2** and so on, so they can never collide with the design set's own
numbering, which runs 1 to 207 and continues. Each entry names the design
decisions it supersedes or extends, so both sides can be read together.

**Which file wins.** For appearance — colour, type, shape, spacing, sizes —
the design set wins; that is owner ruling 1 in `docs/redesign-audit.md`. For
what the navigation rail holds, what opens what, and anything the owner ruled
on directly after that audit was written, this file is the newer word.

Entries are dated. A later entry supersedes an earlier one by saying so.

---

## B1 — the rail holds seven entries (2026-11-08)

Top group, top to bottom:

1. Home
2. My Library
3. All books
4. Authors
5. Comics
6. Online sources
7. Editor

Bottom group: the bell, then Settings.

*Supersedes* the five-entry group of design decision 179 (Home, My Library,
Shelves, Comics, Editor) and its ruling that "there is no Authors entry".
*Restores* the Authors entry of decision 117. *Adds* two entries the design
set does not have: All books and Online sources. Decision 179 anticipated
this — it records "more entries will be added later" as an owner ruling.

Nine discs in total. The rail's vertical centring has to hold with seven
entries in the top group rather than five.

**Confirmed by the owner (2026-11-08):** All books is third, between My
Library and Authors — it is the grid behind My Library, and shelves hang off
it. The owner added the entry without naming its position, then named it. The
label reads "My Library", the owner's own wording and decision 173's.

## B2 — Shelves has no rail entry (2026-11-08)

Shelves leaves the rail. It is reached two ways, both already in the design:

- from **All books**, whose title is a dropdown listing every shelf with its
  book count, plus "Manage shelves…" and "New shelf…" (design system §47,
  decisions 159 to 172);
- from **My Library**'s Shelves row (decision 173, design system §53).

The shelves pages themselves — the grid, the detail page and the two editors —
are unchanged by this. They lose a door and keep two.

## B3 — the Authors index page is built but was never designed (2026-11-08)

The owner remembered the page existing, and it does. The facts, checked
against the code:

- `src/pages/authors.rs` (617 lines) and `Route::AuthorsIndex` are real and
  reachable, fed by `LibraryService::authors`, with search and Name / Most
  books / Most read sorting;
- CI photographs it in Terracotta light and dark on every push;
- its own header comment says the page was **left undesigned** and follows the
  author page's language rather than a board of its own;
- the design set calls it not designed in four places: decision 117, decision
  179's supersession of it, the checklist line in `kalam-screens.md` §4, and
  open question 6.

**Ruling:** the rail entry stays (B1). The page as built is a stand-in. If a
design chat draws the Authors index later, the design wins and the page is
rebuilt to it — the same rule the audit already applies everywhere.

## B4 — Online sources is a placeholder entry for now (2026-11-08)

The entry appears in the rail and opens a placeholder page. It promises
nothing and fetches nothing.

The design's Part 2 boundary is untouched: online search stays disabled until
Part 2 (decision 8), and design chat 18 is what designs the real work — the
Downloads hub, the Browse client for AO3 and Royal Road, MangaDex browsing and
plugin management.

Today the app carries three separate hidden items — Downloads, Browse and
Fanfiction — each with a placeholder page and a working route. They collapse
into this one entry; the rail shows one door, and what is behind it is chat
18's to design.

## B5 — background tasks fold into the bell (2026-11-08)

The Tasks disc leaves the rail. It sits in the bottom group today, above the
bell, and shows what is running in the background.

Instead, the bell's notification panel gains a **nested box at the bottom**
holding running and recently finished tasks. One entry, two kinds of content:
what happened, above; what is happening, below.

Consequences to carry into the work:

- the task badge — a running count, or a failure — has to move onto the bell
  or into the panel, since it no longer has a disc of its own;
- design system §45 and decision 148 describe the bell and its panel and do
  not contain this box, so it needs drawing on the design side;
- design chat 17 owns progress and cancellable background work, and should be
  told the tasks list now lives inside the bell panel.

## B6 — the icon set ships with the app (2026-11-08)

Lucide, as design system §56 proposed. Checked before agreeing to ship it:

- **Licence:** ISC. Permissive; the copyright and permission notice must
  travel with the copies, so the vendored icons keep a licence file beside
  them. Some Lucide icons are derived from Feather, which the same file names.
- **Geometry:** Lucide draws on a 24 × 24 grid at stroke 2. Drawn at 22px, the
  stroke becomes 1.83 — which is the design's "icons 22 with stroke 1.8". The
  design's numbers already assume this set, so no icon has to be redrawn to
  match the board.

Nine glyphs are needed for the rail: Home, My Library, All books, Authors,
Comics, Online sources, Editor, bell and Settings. Only what the app uses is
vendored, not the whole set.

This closes open question 25 for the rail. Other screens inherit the same set.

## B7 — the rail's keys follow the rail's order (2026-11-08)

Alt plus the entry's position, top to bottom:

| Key | Entry |
|---|---|
| Alt+1 | Home |
| Alt+2 | My Library |
| Alt+3 | All books |
| Alt+4 | Authors |
| Alt+5 | Comics |
| Alt+6 | Online sources |
| Alt+7 | Editor |

The bottom group keeps the keys decision 155 gave it: Settings Ctrl+comma,
notification history Ctrl+Shift+N. Back stays Alt+Left.

This settles open question 13 — the Editor's Alt+3, which the drawn Shortcuts
list had lost. The Editor is Alt+7 now, because the order decides.

Consequences to carry into the work:

- the code has three navigation actions today (Go home, Go library, Go
  editor). Four more are needed: All books, Authors, Comics, Online sources.
- The Shortcuts pane's Navigation group (decision 155) lists five rows and
  must grow to nine.
- Saved bindings are stored per action, so a reader who rebound a key keeps
  their binding. Only the **defaults** move: "Go to Editor" changes from Alt+3
  to Alt+7, and Alt+3 becomes All books.

---

## B8 — the active rail glyph is the page colour (2026-11-08)

Design system §56 says the icon on the filled disc is the page colour, "so it
reads as cut out". §11 says anything on an `accent-fill` surface is white and
must reach 4.5 : 1. Both were measured on Terracotta and put to the owner:

| Glyph colour | Dark | Light |
|---|---|---|
| white | 4.64 : 1 | 5.12 : 1 |
| page colour (cut out) | 3.90 : 1 | 4.63 : 1 |

**Ruling: the cut-out.** The page colour, as §56 drew it. It clears the 3 : 1
an icon needs and misses the 4.5 : 1 text needs; the owner chose the board's
look over the stricter number.

This settles §56 against §11 **for the rail's active entry only**. §11 still
rules everywhere else, and §45 says explicitly that the bell while its panel is
open is `accent-fill` with a white icon — no ruling supersedes that. Two states
on the rail therefore look alike and are not the same: the active entry is cut
out, the open bell is white.

## B9 — the shelves door is a quick link on My Library, for now (2026-11-08)

B2 takes Shelves out of the rail and leaves it two doors, and when the work
started neither existed: the All books title dropdown is designed (§47,
decisions 159 to 172) but not built, and My Library's Shelves row is designed
(§53, decision 173) but not built either, because My Library is still the old
dashboard. Taking the disc out would have left shelves with no way in at all.

**Ruling:** My Library's quick-link row gains a Shelves link as a stopgap. It
is a third door, not a replacement for the other two, and it goes when the All
books page is built to its board.

## B10 — the bundled glyphs, and why they are textures (2026-11-08)

B6 agreed to ship Lucide. The thirteen glyphs bundled under `assets/icons/`,
with Lucide's ISC notice beside them:

| Entry | Glyph |
|---|---|
| Home | `house` |
| My Library | `library` |
| All books | `layout-grid` |
| Authors | `user-round` |
| Comics | `images` |
| Online sources | `globe` |
| Editor | `square-pen` |
| the bell | `bell` |
| Settings | `settings` |
| Shelves — no rail entry (B2) | `archive` |
| Downloads — hidden | `download` |
| Browse — hidden | `compass` |
| Fanfiction — hidden | `feather` |

The four without a rail entry are bundled anyway, so restoring one stays the
one-line change `NavItem::ALL`'s doc promises.

They are rasterized to textures with the colour substituted into the SVG, not
installed as symbolic theme icons. Two reasons, both measured here: the theme
rescan `icons::init` needs costs 493–505 ms and is deferred to idle while the
rail paints first, and GTK recolours a symbolic icon by its *fill*, which
erases a stroke-only drawing. The price is repainting by hand when the theme
changes, which the rail now does.

## B11 — the rail's tooltip is drawn by the shell (2026-11-08)

Decision 180 and §56 want a card, not a system tooltip: 32 high, `card` fill,
1px `border`, radius 10, the name at 13 and its shortcut at 11 in the Meta
style, to the right of the item after a short delay. GTK's tooltip is text
only, so the shell draws the card in its own root overlay.

It is an overlay card rather than a popover on purpose. A popover is its own
surface and takes a grab, which would put Alt+1 to Alt+7 (B7) behind that grab
for as long as a tip was showing.

Two consequences worth recording:

- the rail's native tooltips are gone, so anything a tooltip carried has to be
  on the card. The bell's background-work count — the badge B5 took off the
  tasks disc — is the card's third line, read when the card shows. That is the
  one place a rail card grows past 32;
- the shortcut on the card comes from the shared bindings table at show time,
  so a rebind in the Shortcuts pane is on the card the next time the pointer
  arrives.

---

## B12 — Home is rebuilt in four stages, and the old dashboard goes at the first (2026-11-08)

The Home board (`home-spec.md`, design system §60 to §66) is five pieces on one
page: the search bar and its box, the greeting, the quote, the Your-shelf
ruler, the open-book card with its pager, and the Updates timeline. A route
draws one page, so the old dashboard and the new Home cannot share the
address. **Owner's ruling:** the old dashboard goes the day stage 1 lands; the
board's own empty and loading states cover what stage 1 does not have yet.

The stages, in order:

1. the page's skeleton — two columns, greeting, quote, the open-book card and
   its pager, the state cards, and the window controls (§65), which the Home
   board draws and which this app still lacks entirely (see B16);
2. Your shelf — the ruler, one custom-drawn widget with its date maths, hover
   card and zoom (§61);
3. the search bar and its box (§57, decisions 196 to 201), including the
   inside-books switch, which the full-text index already makes real;
4. polish — motion, focus rings, the reduce-motion rules.

**Owner's ruling:** search is stage 3 of this unit, not a unit of its own. The
28px the bar occupies at the top is reserved from stage 1, so it drops in
later without moving the columns.

## B13 — the Home quote is a placeholder; its source is still to be settled (2026-11-08)

The spec's note says the quote is "a separate offline collection, not the
reader's highlights", and no such collection exists anywhere in the app.
**Owner's ruling:** keep a placeholder on the line for now, and settle the real
source in this session, later. The placeholder is drawn as the board draws the
element — Quote large with its accent rule and an attribution — so swapping the
source changes one function.

## B14 — the greeting's name waits on a Settings customization area (2026-11-08)

The greeting is the user's own name and no name is stored anywhere; first-run,
which would ask, is undesigned (decision 207). **Owner's ruling:** the name
becomes a setting in a customization area of Settings, to be discussed and
added later — and that area is meant to carry more than the name, so it is
worth designing as a small general home for dials rather than a one-row pane.
Until it exists the greeting has no name: the time of day, then the date.

## B15 — Updates is not drawn until something feeds it (2026-11-08)

§62's timeline "comes from background checks", and the spec's own rule is that
with no saved source Updates is not drawn. Online work stays off until Part 2
(B4), so nothing feeds it today and Home ships without it. Feeding it from
local events — imports, finishes, edits — is an open option the owner may pick
later; that would be a new entry here, not a quiet change.

## B16 — the window controls are built with Home (2026-11-08)

Decision 181 wants three 32 round buttons at the top right over the page, and
the Home board draws them. They were left open at the end of the rail work
(the window has no title bar, which the decision also wants, and no buttons, so
Alt+F4 is the only way out). They are shell-wide rather than Home's, but the
board that shows them is this one, so they are built in Home's stage 1 and sit
over every page.

**Superseded by B18** the day the owner saw them on his own machine: all three
are removed, and the compositor owns them.

## B17 — the card's chapter text waits for a store of its own (2026-11-09)

Stage 1 read the Home card's chapter name and first lines straight out of the
full-text index. That was wrong twice over. The index stores book and chapter
as *unindexed* columns — only words are indexed — so "one chapter of one
book" is not a lookup but a scan of every word of every indexed book, up to
five scans per Home visit. And the catalog is one connection behind one lock,
so a scan holds the whole app's database access: on the owner's real library
it froze startup at the splash screen. CI's seeded library is a few chapters
wide and hid it completely; every smoke test passed over the fault.

**Ruling:** Home never queries the FTS index by book or chapter again — the
scan is banned on principle, not on size. The chapter heads get their own
small table keyed (book, chapter), filled at index time and backfilled once
in the background, the shape the thumbnail backfill already set. Until that
lands the card shows "Where you left off" and a quiet line naming what will
stand there. The trap itself is recorded as pitfalls §105, because "just
read it from the FTS table" will sound reasonable again someday.

---

## B18 — the window's three buttons are gone; the compositor owns them (2026-11-09)

Owner ruling, on seeing §65's buttons for the first time on his own machine:
*"listen, I am using a tiling manager. sway. so two of those three buttons were
redundant anyway! remove those three buttons. they will not be missed! ALL
three."*

So they are removed rather than redrawn. On a tiling compositor minimize and
maximize have no meaning, and close is a keybinding; drawing three discs over
every page bought nothing and cost a strip of the design's edge-to-edge surface.
The window stays undecorated (`set_decorated: false`) and Kalam's own way out
stays Ctrl+Q, which the shortcuts pane lists and the close request already
honours by cancelling running jobs.

Removed with them: the overlay slot in the shell's view, the two button builders
in `app.rs`, the `.kalam-window-btn` rules, and the four Lucide glyphs bundled
for them (`minus`, `x`, `maximize-2`, `minimize-2`) along with their SVGs — all
recoverable from history if a decorated window ever comes back. The Home card's
`play` glyph stays: it is §60's, not §65's, and the glyph test that covered both
now covers it alone.

Superseded: B16. The design files are not touched (§65 still draws the buttons);
this entry is the record of why the build does not.

---

## B19 — catch the freeze before drawing anything else (2026-11-09)

Asked what to do next, with Home's stage 1 built and the two startup freezes
fixed, the owner chose *"Catch the freeze first"*: add the instrument that
names the job holding the database, before the chapter-head store (Step B) and
before stage 2's shelf ruler.

The reason is the log he sent. One block of 4657 ms, blamed on a task that the
same line said had ended 27 seconds earlier, and a final "still blocked" line
that never resolved. Three freezes had already been found and fixed by reading
his terminal (§105, §106, §107); a fourth was sitting in the same output and
could not be named, because the watchdog's activity labels describe what the
screen is *doing*, and a screen waiting for the database is doing nothing.

So `src/lockwatch.rs` records who holds the catalogue's one connection lock and
since when. A stall line printed during a block now ends with that lock's
state — a name and a duration, or `free`; a waiter made to wait over 100 ms
prints its own `[lock]` line naming both sides; a hold that runs past two
seconds is named once whether or not anything waited for it; and a block longer
than two seconds gets a fresh line every two seconds rather than one snapshot
at the start. The
CI smoke report prints `[lock]` beside `[stall]`, so contention on a seeded
library is visible without anybody's terminal. Pitfalls §109 carries the
reasoning and the costs.

The instrument was an instrument first, and it paid for itself in three runs.
The first named a holder at all. The second proved the screen's blocks really
were waits for the database rather than its own work — 427 to 1110 ms of a
block spent waiting, in one wait each. The third named the shape: half a second
of waiting behind holds of 0 to 4 ms, which is a queue rather than a slow job.
Linux hands an unfair mutex to whoever asks next, and the two housekeeping jobs
that start when the window is realized — the bundled-dictionary install and the
thumbnail backfill — asked a hundred times each while the screen asked once.

So the fix is that the screen asks to go first: `Catalog::conn` raises a flag
before it blocks, a worker about to take the lock sleeps two milliseconds at a
time while that flag is set, and the screen lowers it the instant the lock
lands. The sleep is capped at 50 ms per acquisition and the cap is pinned by a
test, because an unbounded one would turn a single stuck flag into a library
that never loads. This is the owner's principle from roadmap 7.1 applied to the
lock rather than to the work: the screen does not queue behind housekeeping.

The work B19 interrupted is queued and unchanged — Step B's chapter heads, then
stage 2.

## B20 — the screen goes first at the catalogue lock (2026-11-09)

The ruling: at the catalogue's one connection lock, the screen is served
first. A worker about to take the lock gives way while the screen is waiting —
two milliseconds of sleep per look at the flag — and stops giving way after
50 ms, cap pinned by a test, so that a flag left set by a bug costs the workers
a fiftieth of a second and not the session.

This is recorded as a decision rather than as a fix because the opposite was
never decided either. Nobody had written down who wins that lock, in any
document, at any time:

- The comment above the lock itself said the app is *single-threaded for the
  UI, and imports run sync on the UI* — a P1-era truth, and the reason an
  ordering rule looked like overhead. Under it there is nobody to queue behind.
  That comment is corrected now; it was still there this morning.
- Roadmap 1.2, *"move blocking SQLite off the UI thread"*, is marked done
  2026-09-19, and `docs/WORKING.md` carries it as a standing rule: catalog
  queries go to `tasks.rs` workers. From that day the screen and its workers
  have shared one lock.
- The same roadmap decided, deliberately and with reasons, which reads *stay*
  on the screen: *"a page asks and blocks for ~1 ms, which is invisible"*, so
  five bounded queries stay synchronous, and *"every page's first read in
  `init`"* stays synchronous because the page is not on screen yet. That entry
  ends with a standing invitation — *"revisit when a large library makes those
  reads measurable"*.
- What no document said is what happens when a read that stayed on the screen
  meets a worker holding the lock. Linux answered it by default: an unfair
  mutex goes to whoever asks next, not to whoever has waited longest.

So the queue was inherited, not designed. It was sighted once, in §105 — *"a
scan on a worker thread queues every UI-thread read behind it; at startup that
presents as 'the splash screen never goes away'"* — and the fix then was to
kill the slow query in front of it, which removed the evidence and left the
ordering untouched. §106 pinned a different shape entirely (a guard held across
a call that locks again). The queue had no rule and no instrument until §109
built one.

The numbers that settled it, from three CI runs and then the owner's machine.
Before: waits of 370 to 1110 ms per block, measured two ways — the accumulated
counter and then the waiter's own line — against holds of 0 to 4 ms, and 116
`[lock]` lines in a single run. Every hold polite; the total a freeze. After: a
10 ms worst case in CI and no `[lock]` lines at all; and in the owner's own log
not one line of reported waiting, with the eleven samples that caught the lock
occupied finding it empty eight times, held by the screen itself twice, and
held once by a worker for 2 ms.

**What this ruling does not say.** It makes the ordering fair; it does not make
holding fast. A long hold on the screen thread still freezes the screen — the
worker cap exists precisely so that it does not also starve the workers behind
it. The owner's log still carries one such hold, the startup schema pass in
`Catalog::open`, and it is Still open item 4, not something this settles.

Deliberately not adopted, with the reason, so the question is not re-litigated:

- **A connection pool, or a second read-only connection.** WAL would allow
  readers alongside a writer and `PRAGMA busy_timeout = 5000` would finally
  mean something — today it cannot help the screen at all, because SQLite's
  patience sits behind this mutex. Not adopted: the measured problem was
  ordering, not capacity. Holds were 0 to 4 ms and reads about 1 ms, so a pool
  would trade one named lock for SQLite's own, where nothing can say who is
  holding what; it would need its own PRAGMAs, statement cache and page cache
  per connection; and it would put the memoised `library_stats` cache and its
  `total_changes()` token behind a second view of the database. One connection
  is also what makes §106's nested-lock shape a single thing a scanner test can
  find. Revisit only on a measurement the flag does not explain.
- **A fair or ticketed mutex.** Not adopted: fairness is the wrong requirement.
  Two housekeeping jobs alternating politely in front of the screen would still
  keep it out for as long as they have work between them, which is exactly the
  half second that was measured.
- **Coarser yielding — workers pause between task items instead of before each
  acquisition.** Not adopted: an item can be a hundred covers, so the screen
  would wait for the whole of one. Yielding at the lock is the only place where
  the wait is bounded by somebody else's hold rather than by somebody else's
  batch.
- **Rewriting the two housekeeping jobs to take the lock less often.** Not
  adopted as the fix, though it remains good hygiene: it would shorten this
  queue and leave the next one, and the flag covers jobs that have not been
  written yet.

Cost, stated because it sits on the hot path: on the screen's path, a handful
of relaxed atomic loads and stores and two monotonic clock reads for the whole
acquisition, against a query that costs microseconds. A worker pays the same,
plus up to 50 ms of sleep when the screen happens to be waiting — the only part
of this that costs anything measurable, and the point of it. The cap and
the wait line's wording are both pinned by tests in `src/lockwatch.rs`, because
that line is the evidence and it has to stay readable.

## B21 — Home becomes a showcase, and the book card keeps the cover's ratio (2026-11-09)

Four owner rulings, given after an audit of the built Home against the design,
and one correction the audit turned up on the way.

**1. The card's sides are 1:1.6, equal — the ratio the rest of the app already
uses.** `book_row.rs` has a named `COVER_ASPECT = 1.6`; every shelf, grid and
list cover is 128 x 204, and the thumbnails written to disk are 256 x 408. Home
alone carried private constants of 280 x 360, which is 1:1.29, and the cover
decode is `resize_exact` into a picture set to `Fill` — so every cover on Home
was being squeezed into a shape no cover in the library actually has. That half
is a build bug and it is ours: §60 says the left page is 280 wide and the art
goes in it, and nothing says to stretch the art.

The other half is the design's own arithmetic. §60 and decision 188 fix the
card at 560 x 360, "two pages of 280", so each side is 1:1.29 by construction
and cannot show a 1.6 cover undistorted. Held to the design faithfully, the
build produced squashed covers. The owner's ruling changes the card, and the
height is the number that stays: **450 x 360, two pages of 225 x 360.** Costs
accepted with it: the reading page's text column narrows from 216 to 161, so
its padding goes from 40 32 to 32 24 to buy the excerpt room back; and about
130px of air opens to the book's left inside the right column. The column stays
600 wide rather than narrowing to 470 — the book is right-anchored, so
narrowing would not have moved it a pixel, and §64's state cards (600 x 360,
560 x 360) are keyed to the column's width.

**2. The card stays wired.** Real books in progress, real covers, click the
cover for Book details, play resumes in the reader, the pager switches between
up to five. The two things with no store behind them carry showcase content in
the real styles: the chapter name falls back to the book's title until Step B,
and the excerpt is a stand-in passage until the reader engine hands over text
at the saved position (home-spec §7). Both are marked where they are built.

**3. Home becomes the showcase.** Every element is drawn at the design's size
and shape with dummy content where no store exists — search, greeting, shelf,
timeline — so the composition can be judged as a whole instead of a season
late, which is how §105 and §106 were both found. The owner does not use the
app daily; it is under active development, so a front door that does nothing
costs nothing. Two things this supersedes: **B15** (the timeline is drawn as a
dummy even though decision 189 hides it when there are no saved sources, which
is the state the app is in), and **B14's** "no name in the greeting" for
display purposes — the second Display line shows the design's own placeholder
name until the customization area in Settings exists. B12's stages survive:
each still lands as a showcase first and is wired when its store does.

**4. Nothing is handed back to the design side.** The owner's word: do as he
says. `docs/design/` stays read-only and untouched, and the deviations from it
are recorded here instead — 560 x 360 becoming 450 x 360, the timeline drawn
while decision 189 hides it, the greeting's second line carrying a placeholder
name, and the shelf's caption, whose text is not written down anywhere in the
design and is therefore invented here.

**The correction the audit found.** Every number on the page was offset by the
shell. `.kalam-content` pads the page 20 top and 24 at the sides, and Home laid
its own margins on top of that, so the left column stood 80 from the rail
rather than the board's 56 and the search row 48 from the top rather than 28.
Home now owns its surface — flush padding, the external scrollbar policy of
decision 90, no back chip — and sets the board's own numbers, with the right
column's edge 32 from the window edge, which is the board's 56 margin nudged 24
past. At 1280 wide the page is now the board; wider windows keep the
composition and grow the air on the right.

The rest of the audit, all of it built in this unit: "Your shelf" was an 11px
uppercase caption where §3's Section style is Playfair 500 at 18, inverting the
page's hierarchy under a 46px greeting; the excerpt had no 1.85 line height,
the quote no 1.6, the greeting no 1.05; the reading page's first line carried
the book's title where §60 asks for a chapter line, and decision 188 allows no
text beside the book at all; the shelf was a dashed box although §61 says there
is no outline around the shelf and §64's empty state is the base line with the
Today ring; the Arrange-by chip was a static label rather than a button opening
§43's list; and the shelf's caption was missing.

## B22 — Home's field takes Ctrl+F on Home, and the shelf waits for a picture (2026-11-10)

Three owner rulings, given while stage 2 of the Home build was landing.

**1. Home's search field wins Ctrl+F while Home is showing.** home-spec §7 asks
`/` or Ctrl+F to focus the field, and Ctrl+F was already taken: `shortcuts.rs`
binds it to `SearchLibrary` (decision 155), which jumps to All Books and focuses
the search there, and decision 24 refuses a taken key rather than stealing it.
The ruling splits the key by page — on Home it focuses Home's field, everywhere
else it keeps the old job. The build honours both without touching the shell:
the shell's handler is a bubble-phase controller on the window, and its own
comment gives page handlers first claim on the keys they own, so Home takes
Ctrl+F in a capture-phase controller of its own. `/` behaves the same way,
except that it types a slash once the field already has focus. This settles the
item that was queued under "Still open".

**2. The shelf ruler waits until it can be seen.** §61 gives every length,
thickness and opacity but never the arrangement: whether the ticks and their
11px labels run down the left of the axis or across the bars, and where the
"Today" ring's label goes. The boards sit behind a link the build cannot open,
and the CI photographs are stored where the build cannot download them, so a
wrong guess could not be corrected by looking. The ruling is to leave §64's
dashed card in the shelf's 340px band and build the elements the text does
settle. The shelf is deferred, not dropped: it wants a picture of the board.

**3. Stage 3 is the search box.** With the shelf waiting, the next element is
§57's second half, with decisions 197 to 200 as its behaviour: the recent
searches when the field is empty, decision 198's groups in their fixed order
with their top three and "See all N" expanding in place, the first result
highlighted, the match marked bold on the tint, "N results" capped at 999+,
§10's dashed card when nothing matches, and decision 200's option menu with its
dimmed online sites and the "Search inside books" switch. The rows stay
invented: Home never touches the full-text index (B17), so the box filters a
short list the page hands it by plain case-insensitive substring, and nothing in
it navigates. What the switch, the delete crosses, the expand link, the count
and the skeleton lines do is real.

## B23. The photographs get published where the build can read them

The smoke test has always taken photographs, and the owner has always been
able to click them in a run's summary. The builder could not. A shard uploads
its settled frames as an Actions artifact, and the sandbox has no route to the
artifact host — it answers with a redirect to a storage domain that is
blocked — so for every unit so far the visual evidence existed only where the
one worker who needed it could not go. The reports were readable because they
are text committed to the branch; the pictures were not, because nobody
committed them on a branch.

The owner's complaint was exactly right, and the second half of it was the
fixable half: a picture that has to be judged is only as good as the place it
is published. Anything committed to the branch can be opened and looked at;
an artifact cannot. So the photographs now travel with the text.

What changed, all in the CI workflow and its README:

- The smoke matrix photographs Home in both Terracotta modes at 1280×800,
  the design board's own size, because at that width home-spec.md's numbers
  are the page's numbers and a frame can be held against the board without
  rescaling.
- A branch run copies a short list of pictures into
  `ci-logs/branches/<branch>/`, next to its text reports: Home light, Home
  dark, Home with its search box open (staged by `KALAM_HOME_SEARCH`, see
  B24), Home whole in a taller window, and the keystroke probe's frame of
  Home after a real Ctrl+f. Names are stable and overwritten on
  every run, so a branch carries one copy of the current truth rather than a
  picture per commit, and main deletes the directory on its first run after a
  merge, so nothing accumulates.
- Main's canonical `ci-logs/` set gains the same two Home frames, and the two
  workflow comments that said the pictures are for humans only, and that the
  text report is the only thing the agent can see, are corrected: what the
  agent cannot reach is an artifact or a log, not an image in the tree.

The list is a decision, not a default. The figure that made images main-only
— 19.5 MB a run for the full set of 133 frames, against 1.21 MB of text — is
why the list is four pictures and not all of them. A stage that needs eyes on
a screen adds its frame to the publish step's list, and says so here.

The workflow comments that claimed otherwise were the reason this stayed
broken: they recorded a true fact (artifacts are unreachable) and drew a
false conclusion from it (therefore images are for humans), and the false
half was never revisited because nothing downstream of it ever failed.

## B24. The shortcut check now knows who owns Ctrl+F

B22 gave Home the Ctrl+F chord while Home is showing. The keystroke probe
still expected the old world: its sixth chord was sent from Home and waited
for the shell's jump to All Books, so the ruling itself read as a failure, and
the Back step behind it failed for want of a history entry the old sixth chord
used to push. Two runs carried those two FAILED lines before the photographs
made them visible (B23), which is their own argument for B23.

Three changes, owner-ruling "fix the check now":

- The app writes a witness when the page takes the chord: `home_search:ctrl_f`
  from the Ctrl+F half of the capture-phase handler, `home_search:slash` from
  the slash half. Both are `[timing]` labels in the shape every other probe
  witness uses, and like the rest of that module they are a no-op without
  KALAM_TIMING=1, so a normal launch writes nothing.
- The probe proves the two halves of the ruling separately. From Home it waits
  for the page's witness and for no page change at all — a `route_open` there
  would mean the shell ran on Home, which is the regression worth catching —
  and photographs the box the chord opens. It then leaves Home and proves the
  shell's binding from the library, where nobody claims the chord. Back's
  expected landing moved from Home to the library, because the library is
  where the chord now gets sent from.
- The two screens this unit is working on get photographs of their own rather
  than borrowing the probe's: Home with the results box open over invented
  rows, staged by a new launch variable `KALAM_HOME_SEARCH` that pre-fills the
  field on an idle tick, and Home in a 1280×1600 window so the Updates
  timeline and the quote card are not below the fold. The variable joins the
  family of staging levers documented in docs/ci/README-screenshots.md;
  nothing else in the app reads it.

## B25. What the first four photographs showed

The first run that committed frames (B23) committed four, and they caught
three things no text report could have caught. All of it measured on
`home-terracotta-light.png` from run 42862494812 with a pixel probe, not
eyeballed, because two of the three are invisible at a glance and one of them
I first mis-saw in the other direction:

1. **The left column was 518 wide, not 470.** home-spec §1 says 470 and the
   view requests 470 — but a width request is a floor, and the dashed shelf
   card's wrapping labels carry the natural width of their unwrapped text,
   so the column stretched to fit them. The greeting, quote and chip all sat
   48px wider than the board. `surface::state_card_narrow` now caps the two
   labels where the column is narrow; wider columns wrap at their allocation
   either way and keep the plain card.
2. **The open book card was 473 wide, not 450**, for the same reason one level
   down: the excerpt wraps, and a wrapping label's natural width is the whole
   passage on one line, so an expanding reading page let that width stretch
   the card. The page is now fixed at one cover width and the card is exactly
   two pages again. The "Continue reading" kicker, which the stretched frame
   showed ellipsized, loses its ellipsis — it is one fixed string that fits
   the 177px text column, so an ellipsis on it can only mean the column
   shrank, and that is worth seeing as overflow rather than hiding. The
   chapter title keeps its ellipsis, because real chapter names do overflow.
3. **The launch state of the search bar was a coin toss.** One launch painted
   the bar focused with no box under it — the one combination §57 does not
   describe — and another painted it at rest, and no log line said which had
   happened. GTK gives a new window's first focus to its first focusable
   widget, which on Home is the field; a popup asked for before the bar is
   mapped is a no-op, so the box never followed. Home now hands that first
   focus back on an unstaged launch, the box re-checks focus once the bar
   maps, and three `[timing]` witnesses (`home_focus:staged`,
   `home_focus:cleared`, `home_focus:resting`) say which path ran.

What the frames also settled: the right column's 24px overhang past the page
margin and the pager standing right of the card are the board's own numbers
(home-spec §1, "nudged 24 past the right margin", "560 x 360 plus the pager"
at B21's 450), measured correct to the pixel. They looked wrong at a glance
and are not. That is the argument for measuring: half of what a first look
reports is a guess about which side of a line a pixel sits on.

## B26. The claim moves to the window, and two small silent deaths

The second photograph round caught what the first could not: chord 6 of the
keystroke probe navigated to All Books from Home. The page-root capture
controller B24 described is blind to the common case — with no widget
focused, a key event's target is the window itself, so the propagation path
never walks the page and the shell's bubble-phase handler takes the chord
untouched. The claim now sits on the window in the capture phase, ahead of
the shell, gated on a flag that is true while Home is mapped and false while
it is cached but hidden, so every other page reaches the shell exactly as
before and a hidden Home claims nothing.

Two silent deaths beside it, both found in the app's own stderr inside the
committed report, both present since stage 2 and invisible in every text
witness:

- `border-radius: 0 0 14 14;` — unitless lengths, which GTK's parser rejects
  ("Theme parser error: Unit is missing"), so §57's rounded bottom corners on
  the result box and its fade never rendered at all. Now `14px`. The older
  sheets carry unitless `line-height` values and parse clean, so line-height
  takes a bare ratio and was left alone; an earlier bulk conversion to `em`
  was reverted before it could re-lead every approved page.
- The staged capture queried `dune`, which matches nothing in the showcase
  rows, so its frame would have shown the no-match card and been read as a
  broken box. The query is `ursula` now: two book rows, an author row and a
  series row, three groups in one frame.

## B27. The box never opened because headless sway never holds focus

The probe round the owner ordered (run 42890371025) answered in one
cycle what seven rounds of fixes could not: every focus handler fired
-- `home_box:enter` for both Home instances, the bar's enter too -- and
every one of them then consulted `has_focus()`, which was false, and
skipped the open. The same run shows `home_claim:grabbed 0` straight
after the chord handler's `grab_focus()`, and notify lines only for
focus *loss*. The composition is exact: under headless sway the window
never holds seat-level keyboard focus, so GTK sets the focus *widget*
-- which is what draws the outline every photograph showed as a ring,
and what fires EventControllerFocus enter -- while the `has-focus`
property, which needs the toplevel to be focused, never arrives.

So the open no longer asks. Enter opens the box unconditionally, the
staged launch opens it directly after filling the field, and the bar's
focused class rides the same unguarded enter. The notify handler stays
as a witness only, because in this environment it speaks on the way
out, not on the way in. The entry's own focus outline, which §57 does
not want, is switched off for `:focus-visible` as well as `:focus`,
since keyboard focus is exactly the state that arrives.

The general lesson joins §110's family: a guard on a property that the
environment never sets is not a guard, it is a switch wired to nothing,
and it fails silent. The witness table that found it -- instance tags
plus before/after lines around the single suspect call -- is the shape
worth repeating: one cycle, every hypothesis distinguishable.

## B28. The panel's first photograph, and what it corrected

The rebuild worked on the first run: run 42901986709's staged frame
shows §57's box open under the bar -- groups, tinted match row,
highlighted matches, gutter and fade -- after nine rounds in which no
box ever appeared. Two things in that photograph were wrong, and both
were the photograph's doing to find:

- The quote row's glyph tops and the whole "Saved quotes" heading are
  absent from the frame along a straight horizontal line, while the
  Updates block's fade -- the same gradient syntax -- paints exactly
  as written, so the fade stops stay as they are and the cut is a
  layout fault, not a gradient one. The next probe carries the box
  panel's allocated size, because a panel allocated no height of its
  own would look precisely like this: GTK boxes do not clip, so the
  content paints through while the panel's own border, fill and
  radius paint nothing -- and none of the three appears in any frame.
- The salmon ring around the field is not a focus state. It is there
  in unfocused launches too, and it survived `:focus` and
  `:focus-visible` both, so the base rule now carries `outline: none`
  with a transparent colour as well, and the focus rule adds
  `:focus-within` and a transparent colour for whatever node and
  state turn out to paint it.

The box's own border read on the left edge only. The allocation probe
(run 42907346209: panel 520 x 262, the other Home instance 0 x 0) ruled
out a zero-size panel and pointed at the child instead: the shell's
width request is a floor, so it overflows a bordered parent by exactly
the border's two pixels and paints over it, GTK boxes not clipping.
§57's shape therefore rides the shell, and the shell's request shrinks
by the border so the outside measure stays 520.

The leak's own witness table (runs 42907346209 to 42930000000-ish,
dumps in the log as [searchbox]): at render the whole chain measures
263 high with seven rows; four hundred milliseconds later, with no
second render, the settled layout holds 221 -- a row shorter -- and
the row left over draws below the closed outline from a zero-sized
slot, past the shell's clip and past the scroll's own. The history
state photographs pixel-clean in the same frames, and the one widget
the two states do not share is the box chain's nested GtkOverlay,
whose fade child never painted at all. The overlay is therefore out
of the box: the scroll sits in the shell directly, and §57's fade
goes without inside the box -- the one design line this rebuild
drops, kept everywhere else the list scrolls. If the grouped state
still leaks with the overlay gone, the next witness is the row's own
parent chain at settle.

## B29. The ghost was the page, and the box was right

The italic quote line and its attribution that read as a row leaking
below the closed outline are Home's own showcase quote block in the
left column. The box is opaque and hangs over the page, so a tall box
(history state, 254 high) covers the block and every history frame is
clean, while the shorter grouped box (220 high) leaves the block
peeking out below its bottom edge -- the top of its first line cut by
exactly that edge. The "missing Saved-quotes heading" is the same
misreading: the staged query is "ursula", the showcase quote is Emily
Dickinson's, the group has no hits and is correctly absent; the dump's
rows=7 (five content rows plus the two colour probes) said so all
along, and the settled grant of 221 is the committed group sum plus
the border, to the pixel. The render-time measure of 263 was the only
wrong number in the whole table.

What the probe era leaves behind, and why: fit-and-stop as ruled --
rows join while their fixed heights fit §57's 320 and the chain is
pinned to the committed sum, so render and settle cannot disagree;
fixed heights on every row; the shell and the scroll both clip, which
costs nothing now; §57's outline painted as a fill rather than a
border, because the probe frame did show a border repainting per side
across allocations; and no fade inside the box, the one design line
dropped. The diagnostic scaffolding -- instance tags, allocation and
class dumps, the settle timeout, the home_box and home_bar notes -- is
out again; the witnesses that stay are the chord's home_search:ctrl_f
and home_search:slash, and home_focus:staged, cleared and resting.

The lesson for the next visual hunt: compare states before inventing
faults. The difference between the clean frames and the "leaking" one
was the box's height over unchanged page content, not the box's chain.

## B30. The owner's five card and Updates corrections

From the owner's own photographs and chat ruling (2026-10-29), all
five now in the build and verified in both themes' frames:

- Updates carries ten dummy updates, which is §62's ten nodes: four
  show at 56 each, the rest scroll under the 48 fade with no bar of
  their own. With four dummies the fade had nothing to fade and the
  block read as static.
- The card cannot change size per book any more. The chapter title
  caps its natural width at the 177px text column (an ellipsised
  label's natural width is still its whole text, which is what
  stretched the card in the owner's photos), and the excerpt caps at
  nine wrapped lines, which is where §60's 96 fade takes over. Both
  pages stay 225 x 360, the card 450 x 360, for every book.
- The ribbon is decision 16's bookmark at last: 18 x 36, accent, 32
  from the right, hanging from the top edge, with the V cut into its
  bottom drawn in Cairo -- CSS has no clip path, and the rounded
  rectangle that stood in for it is what the owner rightly called a
  rectangle.
- A scroll or two-finger swipe anywhere over the book steps the
  in-progress books: down next, up previous, wrapping at both ends,
  one book per gesture under a 250 ms cooldown so a trackpad fling
  cannot spend three books at once. Decision 188 said exactly this;
  the owner re-ruled it in chat and the pager dots repaint through
  the same Switch message.
- The card's top stays at §1's 52 below the search row. Held at 360
  high, the card no longer pushes Updates under the window fold: the
  frames show all four rows and the fade inside an 800-high board.

Also recorded: CI's clippy grew stricter between runs and began
denying index-by-loop-variable in three pre-existing loops -- the
chapbook-layout table, pdf column selection, and the OCR
reading-order test. None are Home's code; all are enumerate now,
because CI is the compiler and the branch must build.

## B31. The card rises to the window's own margin, and the scroll detents

Three more from the owner's hand on the running app (2026-10-29):

- The card's top gap equals its right gap. The owner's measure: the
  distance from the card's right edge to the window's right edge is
  some fixed number -- 54 in every frame, the column's 32 margin plus
  the 22 the pager dots take beside the card -- and the distance from
  the card's top edge to the window's top edge should be the same
  number. §1's rule (the column's top 52 below the search row, i.e.
  y=120) cannot reach that high, because a flow child never rises
  above the row ahead of it; so the search row leaves the flow
  instead -- it hangs off the root overlay at its usual 28 and 56,
  start-anchored like the result box that has hung there since B27 --
  and the two columns become the first things in the flow, the right
  one top-anchored at the card's whole 54 and end-anchored at §1's 32
  as before. Hanging the column itself off the overlay was tried
  first and refused to keep its width: an overlay child is offered
  the whole board and the column took it, marching Updates off to the
  window's left edge; the flow sizes it correctly. This supersedes
  §1's 52 and B30's "the top stays where the spec puts it"; the
  deviation is the owner's own ruler.
- Updates rises with the card, which falls out of the same move: it
  rides inside the column, 36 below the card as §1 has it, so both
  moved up by the same 66 pixels and nothing between them changed.
- The scroll over the book detents instead of cooling down. The
  owner's words: a lock that stops at the books, not a smooth scroll
  -- one gesture reaches the next or previous book and then waits for
  the next gesture. The 250 ms cooldown let a long trackpad fling
  spend two or three books; now the first stroke past a one-unit
  threshold spends exactly one, and a lock holds until the scroll
  stream has been quiet for 200 ms, each incoming stroke pushing that
  quiet moment further off. A held mouse wheel behaves the same way:
  one book per burst of scrolling.

## B32. The card's size becomes a hard bound, the detent calms down

Three from the owner's hand on the running app again (2026-10-29):

- The card is one size for every book, enforced at both ends of
  size negotiation. The 450 x 360 request was only a floor: GTK
  takes the largest natural width inside a widget when it exceeds
  the request, and the excerpt's natural width is its ideal wrap
  under the nine-line cap -- one long line for a short passage, a
  narrow column for a long one -- so the reading page, and the card
  with it, changed size per book (473 wide in the Dune frame and in
  the owner's Pines photograph alike; the cover page, measured in
  that same photograph, never moved off 225 even with a real
  texture, so the leak was the reading page alone). The ceiling is
  now a 22-character cap on the excerpt's natural width, matching
  the chapter line's, so the page's natural width is the 177px text
  column and the card is exactly two 225px pages; the floor is CSS
  min-width and min-height at 452 x 362 -- the board's 450 x 360
  plus the 1px border each side -- because GTK's CSS has no
  max-width at all, which the guardrail test already knew (§58's
  lesson, listed there). A new CI photograph opens the card at its
  third book (KALAM_HOME_BOOK, a launch lever in the same family as
  KALAM_HOME_SEARCH) so two frames, first book and third, can be
  measured against each other.
- The scroll over the book is less eager: one book now costs four
  gathered scroll units instead of one (SCROLL_STEP), and the quiet
  that opens the detent again is 350 ms instead of 200
  (SCROLL_QUIET_MS), so a hesitant mid-swipe pause stays one gesture.
  A deliberate swipe still answers at once; a resting finger or a
  stray flick spends nothing.
- The terminal's `gdk_frame_timings_submitted() called on submitted
  frame` is GTK's, not kalam's. The warning lives in GDK's own
  gdkframetimings.c; it reproduces in gtk4-demo and gnome-calculator
  (GNOME Discourse, July 2026, where the maintainer asked for a GTK
  issue rather than an app change), and unrelated GTK4 apps report
  the same line on Wayland sessions. Nothing in this codebase touches
  frame timings -- no call path leads to gdk_frame_timings_submitted
  -- so it is recorded as harmless compositor-side noise and left
  alone; a future GTK release is the only fix anywhere.

## B33. The bottom edge, and two equal pages

From the owner's photograph of the fourth book (2026-10-29): the
card's bottom edge was not the cover's bottom edge. A strip of card
background showed under the cover, of a different height per book,
and the two pages did not look like one fixed rectangle.

The widths were already exact -- both CI frames measure 225 and
225 -- and the strip was a height leak: the card's 360 is a floor,
and the reading page's natural height is however many wrapped lines
its excerpt holds, at the rendered 36px line pitch. Seven lines made
the page 383 high, so the card followed to 385 and the cover, which
is exactly 360, stopped short of the bottom edge by 23. The excerpt
caps at six wrapped lines now (set_lines 6, was 9): six lines keep
the page's natural height inside the cover's 360 at the observed
pitch, so the card is 360 high for every book, both pages meet the
bottom edge together, and the 96 fade still crosses the last two
lines. The width cap of B32 still holds the other axis: 22
characters on both labels, so the page's natural width stays under
its 225 and the body box is two equal pages at exactly 450.

Measured in ci-logs/branches/.../home-terracotta-dark.png and
home-book3-terracotta-light.png before the fix: card y 54..438
(385), cover y 55..414 (360), strip 23, pages 225 and 225.

First attempt (six lines alone) changed nothing, and the property
documentation says why: GtkLabel:lines caps a wrapping label's
height request, but its natural height -- the number the card's
size negotiation follows -- stays the whole wrapped passage unless
the label also ellipsizes. So the excerpt ellipsizes at the end of
its sixth line now; the ellipsis sits under the opaque tail of the
96 fade, which is what the eye reads there. With both, the page's
natural height is six lines at the rendered 36px pitch, inside the
cover's 360.

That still left the width: an ellipsized label with a line cap
reports its six-line wrap as its natural width, 198, which stretched
the page past 225 once more. The excerpt therefore hangs over a
fixed slot as an overlay child aligned to fill -- such a child
contributes nothing to the overlay's measured size, which is how
the cover has carried real cover textures without stretching all
along -- and the chapter cap dropped to twenty characters, the
number that is actually the 177px text column (twenty-two measured
198). The page's natural size is now the slot's, for every book.

Confirmed after the fix in all three CI frames (first book light
and dark, third book light): card content 450 x 360, cover page
225 x 360 flush to the bottom border, reading page 225 wide, six
excerpt lines with the end ellipsis under the fade. The two pages
are equal dimensions and fixed, which is what the owner asked for
twice.

## B34. The page becomes a slot; no text measure reaches the card

The owner's next photograph (a DK cover, long title) showed the card
wide again on their machine, and narrow again on a book with a short
title. The chapter cap of B33 counts characters, and characters are
only as wide as the machine's fonts: without the design's Playfair
faces, twenty capped characters measured past the 177px text column,
the page's preferred width followed, and the card followed the page.
Every fix so far had capped one text measure at a time; the caps are
in characters or lines, and both are font-relative, so a different
machine reopens the door.

The page is therefore an overlay whose main child is an empty slot
of exactly 225 x 360, with the whole reading page -- kicker, chapter
line, excerpt and its fade -- hanging over it as one fill-aligned
child. A fill-aligned overlay child contributes nothing to the
overlay's measured size; that is how the cover page has carried real
cover textures at 225 all along, and how the excerpt slot of B33
worked. With every text measure out of the negotiation, the card's
minimums -- CSS 452 x 362, the board's 450 x 360 plus its border --
are the only sizes left, on every machine, every font, every book.
The page's padding stays on the overlay, so the flow inside still
gets the 177px column and the 296px height it had before. The first
cut of this sized the slot at the page's outer 225 x 360 and forgot
the padding sits on the overlay: the page reported 273 x 424 and CI
came back with a 496 x 426 card inside one run; the slot is the
content box, 177 x 296, and the page reports exactly one cover page.

Confirmed after the fix in all three CI frames (first book light and
dark, third book light): card content 450 x 360, cover page 225 x
360 flush to the bottom border, reading page 225, identical across
books, themes and -- because no font measure remains in the
negotiation -- machines.

## B35. The seam under the cover, and a wider reading page

Two from the owner's photograph of the fixed card (2026-10-29):

- The "slight gap" under the cover was the cover frame's own lift
  shadow. The frame carries box-shadow 0 2px 10px for the library
  grid, where a cover floats on the surface; in the Home card the
  cover page is flush with the card's bottom edge, so the shadow's
  2px offset fell inside the card as a dark seam between the cover
  and the border -- measured in the owner's photo: cover content
  ends at y 368, rows 369-370 are (28,23,20), darker than the card's
  (36,29,25), then the border row. The frame's 6px round left the
  card's 10px left corners showing behind it for the same reason.
  Inside .kalam-home-cover the frame now sits flat -- no shadow --
  and takes the card's left corners, frame, placeholder and picture
  alike. That removed the shadow but not the seam, and three more
  fixes (frame fills the button, underlay fills the frame) moved it
  without ending it, because none of them was its home: GTK measures
  min-width and min-height on the content box, not the border box
  the way web CSS does. The floors said 487 x 362 "border included",
  so the content box was 487 x 362 too, and the 485 x 360 body left
  a 2px rim of card background under the cover and beside the page
  -- exactly the seam in the owner's photograph. At 485 x 360 the
  content box is the card, the border sits outside it, and the
  frames confirm: the border row now follows the cover's last row
  with nothing between, in all three, both themes.
- The reading page is wider than the cover, by the owner's ruling:
  "keep the cover side fix, but make the details side wider." The
  page is 260 where §474 and B21 had two equal pages, the card 485 x
  360 instead of 450 x 360, the text column 212 instead of 177, and
  the chapter line's visual cap twenty-four characters instead of
  twenty. The cover stays 225 x 360 exactly. This is a deliberate
  deviation from §474's symmetric spread, recorded here because the
  design docs are read-only; the slot of B34 moves with the page, so
  the wider card is as fixed as the narrow one was.

## B36. Home's four state faces

§64 and decision 194 drawn and wired (2026-10-29, the owner's "go"):
the empty library, the loading skeletons, the failed read and the
nothing-in-progress face, each a dashed card at §64's sizes -- 600 x
360 for the column-wide faces, 560 x 360 for "Nothing in progress",
which stands a little narrower where the book would -- with the
Section's 18 for the title, the meta line under it, and forty-high
pills: Add books (primary) and Choose a folder on the empty face,
both opening the import chooser that already exists; Retry on the
error face, re-running the snapshot; Open My Library on the
nothing-in-progress face, walking to the Library page through a new
HomeOut. Loading is three skeletons in the border token with 6px
rounds -- book, shelf, Updates -- standing until the first snapshot
replaces them. The empty face hides Updates, as 194 draws it.

Two deviations, both carried from earlier rulings: the empty-shelf
face of §64 (the ruler's base line with the Today ring and a quote
line) lives inside the shelf ruler, which waits on the owner's board
picture, so the dashed "Your shelf" card still stands in for it in
every state; and 194 hides Updates in the nothing-in-progress face
only "when there are no saved sources" -- no source store exists and
the ten rows are the owner's approved showcase content, so Updates
stays visible there.

A launch lever, KALAM_HOME_STATE=empty|loading|error|none, holds a
face open however full the library is, in the same family as
KALAM_HOME_BOOK and KALAM_HOME_SEARCH, and four new CI frames --
home-empty, home-loading, home-error, home-none, all terracotta
light -- publish beside the existing Home frames so every face can
be seen without emptying a real library.

## B37. The focus ring everywhere, and reduced motion that reaches CSS

The polish stage the owner chose after the state cards (2026-10-29):
home-spec §7's "keyboard focus rings everywhere (2px accent, 2px
offset)" and "Reduce motion turns slides and fades off".

The ring: the shared control family (pills, icon buttons, chips,
segments) already drew exactly §12's ring on :focus, and the search
entry deliberately draws §57's underline instead (B27). What had no
ring was every button that carries only a page class -- Home's play
disc, pager dots, cover page, option picker -- so one generic rule
catches bare buttons, menubuttons and switches at plain :focus --
not :focus-visible, which stayed dark under a programmatic focus in
the first CI frame, and which the shared family never used either --
2px accent at 2px offset; the family rules stay more specific and
keep their own wording, and the entry stays out of the selector.
Three CI frames taught the rest, in order: :focus-visible stayed
dark under a programmatic grab; plain :focus stayed dark too,
because GTK's focus states also ask for a focused WINDOW and
headless sway never focuses one, so the ring also rides a
.kalam-focus-ring class toggled by the widget's own has-focus
notify, the same trick the search bar's focus face uses (B27); and
the third frame stayed dark because the grab ran before the paint
that builds the pill, so the paint threw the focused pill away --
the grab now follows the paint. On a real desktop the :focus half
is what the hand sees; the class half is what the photographs and
any focus-grabbing flow see. The fourth frame shows the ring: 2px
accent at 2px offset around the empty face's first pill,
home-focus-terracotta-light.png.
§12's primary hover (a 10% white veil over the accent fill) lands on
the play disc; the picker's border-fill hover and the family hovers
already existed. Disabled faces are the family's 40% opacity; Home
has no disabled controls, so nothing else was touched. A guardrail
test now fails if the generic ring rule or its offset disappears.

Reduced motion: the Settings pane already writes GTK's
gtk-enable-animations (appearance.rs, ReduceMotion On/Off/System),
and GTK's own animated widgets honour it -- but CSS transitions do
not, and most of the app's gentle fades are CSS. apply_motion now
also installs, for the display, a one-rule stylesheet -- `* {
transition: none; animation: none; }` at APPLICATION+2 -- whenever
animations are off, and removes it when they return; windows opened
later inherit it. One deviation on the record: the System variant
pins the OS value captured at startup, so flipping the desktop
setting mid-session waits for the next setting touch, as it has
since the setting was built.

A launch lever pair -- KALAM_HOME_STATE=empty with KALAM_HOME_FOCUS=1
-- hands the keyboard to the empty face's first pill the way a Tab
walk would, and the frame publishes as
home-focus-terracotta-light.png, so the ring is photographed rather
than asserted.

## B38. The shelf ruler, R1: the drawing and the zooms

The owner lifted the skip on §61 (2026-10-29: "let's complete the
shelf ruler"), and the written spec ruled: no board picture came
with the go, so §61 and decisions 190 to 193 are the ruler.

One drawn widget in the shelf's 340-high area, as the builder notes
demand: the 2px base line that is also the axis; bars in cover
colours with the 2px white band 8 from the left and 6 from the
right, radius 0 3 3 0, thickness and length from the page count;
accent dots on the axis (2px in Years); month ticks and names, day
and Monday ticks in Weeks, year ticks with Playfair labels in Years;
the Today ring at the foot with the shelf opened scrolled to it; the
top 40px melting into the page. The elastic date-to-position map is
one piecewise function shared by bars, dots and ticks: proportional
at the zoom's pixels-per-day, stretched wherever books crowd so each
keeps its minimum gap (17 in Months, 18 in Weeks, 6 in Years), with
a month of air above the oldest book and today pinned at the foot.
Plain scroll pans through time; Ctrl+scroll walks Weeks, Months and
Years with the readout pill shown for 900 ms after the last zoom.

The shelf is showcase content like Updates: the catalog keeps no
finish dates, page counts or cover colours, so fourteen invented
books across fifteen months stand in, crowded in pairs so the
elastic stretch has something to do. Two unit tests pin the map:
crowded books keep their gap while a quiet month keeps the scale,
and today stands at the bottom.

R2 arrived in the same unit: hovering a bar slides it out 14 with a
hairline leader to the 278-wide card (cover swatch, title, author,
accent stars with the number, finish date, Took and Pages as
Label-over-13px stats, an impression line in Quote style); clicking
a month label filters the shelf to it with the quarter-strength
rest, the accent month name, the 28-high pill with its cross and
the changed caption; Left and Right walk a drawn ring along the
bars through a key controller hung on the root at realize (the area
cannot hold focus, so a controller on it never saw a key), Enter
opens the card, Escape closes it. Years carries its Meta "N books"
line under each year label.

Three CI frames taught the hover card manners: a popover asked to
open before the window maps has no surface and wedges the frame
black; one asked to open inside the map cascade, before the first
draw has written any bar geometry, wedges the whole UI thread for
twenty seconds; so show_at refuses without a mapped area and a bar
rectangle, and the photograph lever waits a beat past map. The keys
photograph uses a lever of its own (KALAM_SHELF_KEYS) that selects a
bar and opens its card the way three Downs and an Enter would,
because the harness sends no arrows.

Still to come: R3 (Arrange by and its dropdown list, the colour
stack, the remaining states). The hover card omits Reading time
(Proposed in 192, needs a session log that does not exist) and the
reaction chips (no impressions store yet), both on the record here.

## B39. The shelf ruler closes: R3 and the photographs

R3 finished §61 (2026-10-29): the Arrange by chip is §43's dropdown
list wearing the chip's clothes, with the five orders of decision
193; choosing any but Date finished restacks the bars in that order
and hides the ruler -- no axis ticks, no month names, no Today ring,
the base line stays -- and Colour runs the stack round the hue
wheel, the rainbow of 193. The caption follows the arrangement
("Arranged by colour."), the month filter is a date idea and clears
itself under the others, and the empty face (base line, Today ring,
"Your first finished book stands here." in the Quote style) gained
a lever so CI can photograph it. A test pins every arrangement to a
permutation of the books and the rainbow to hue order.

The published frames, light theme: the default Months ruler with its
elastic stretch and Today at the foot; Weeks with titles inside the
fat bars and Monday numbers; Years with thin lines, Playfair year
labels and the Meta book counts; the hover card beside a slid bar;
the filtered October with its quarter-strength rest and accent
pill; the keyboard's selection ring with its card; the rainbow
stack; the empty face. Nine shelf frames in all, each held open by
a launch lever (zoom, hover, filter, keys, arrange, empty) because
a headless compositor has neither pointer nor arrow keys.

Three CI wounds taught the lever family its manners, all recorded
in B38: a popover before the window maps has no surface; a popover
inside the map cascade wedged the UI thread for twenty seconds; and
a lever that fires before the first draw finds no bar geometry --
open_later now retries until the geometry exists. The keyboard
itself hangs on the root at realize, because the drawn area cannot
hold focus and a controller on it never saw a key.

Two last wounds, both found by the keyboard photograph. The
dropdown announces its initial selection while it is being built,
so the page repainted the shelf a second time in the same load and
the levers ended up wired to a ruler that was immediately discarded
-- arranging to the order already in force is now a no-op, and one
ruler stands per load. And the shelf opens scrolled to Today, so the
oldest bars sit above the window with zero drawn length: the first
keyboard lever selected book 3, an offscreen bar, and its ring and
card photographed as nothing at all. Left and Right now pan the
selection into the window (scroll_to_show), and the photograph lever
selects a book that is already on screen. The final kbd frame shows
the ring around Dune's slid bar with the leader and the full card
above it.

Deviations carried: the hover card omits Reading time (Proposed in
192, no session log) and the reaction chips (no impressions store);
the accessible ListView alternative of §6 is not built (Proposed
there too); the scrub marker and drag on the ruler remain undesigned
(decisions.md "Not designed yet").

## B40. The fold cue: the page's bottom edge answers the owner's bars

The discussion the owner opened over the shelf photograph closed with
three rulings: the scroll-with-cue feel ("1 feels good"), the window's
opening left exactly as it is ("keep it as it is"), and a full-screen
photograph of Kalam as the owner actually runs it ("this is how it
looks"). The photograph measures the whole problem: a 1366x768 screen
whose top bar takes ~44px and whose bottom strip takes ~13 leaves a
tile of ~711px -- and Home as composed stands ~783.

Chasing the cue that would not stand found the deeper half first.
Decision 90's invisible scrollbar had been implemented as
`POLICY NEVER` on the shell scroller, and NEVER does not mean "hide
the bar": GTK reads it as "this direction never scrolls", and its
measure then passes the child's whole minimum size straight through
the scroller as the scroller's own. Home is a stack of fixed-height
blocks whose minimum equals its natural height, so the page's 783
became the window's minimum: on the owner's tile the window stood
783 tall with its bottom 72px off the screen, the scroller's viewport
was exactly as tall as the content, there was nothing to scroll and
no fold to cue. "Cut off at the bottom" was never a fold problem; it
was a window that could not fit and a page that could not move. The
readers and the editor keep NEVER, which is what it was always for --
they truly own their scrolling -- and Home takes `AUTOMATIC`, where
the invisible bar is the stylesheet's job exactly as decision 90
drew it: a transparent slider no wheel stroke ever paints. With the
policy split, the window fits the tile, the page scrolls, and the
fold the cue reports finally exists.

The cue itself is the second half of option 1, at the shell so every
page carries it, not just Home: a 64px box overlaid on the page
slot's bottom edge, painting the same gradient the excerpt already
fades into -- transparent to `@kalam_bg` -- under the class
`kalam-fold-cue`. The shell toggles `kalam-fold-on` from the page
scroller's vertical adjustment: `value-changed` for the scroll
itself, `changed` for the moments the fold moves without one (a
window resize, a page swap, late content), plus one sync at startup.
`more_below_fold` is the whole rule -- value plus page size short of
upper by 2px -- and a unit test pins its four cases: standing at the
top of a tall page, standing mid-scroll, gone at the bottom, gone on
a page shorter than its window. The box takes no events
(`set_can_target: false`), and its 180ms opacity transition is one of
the motions §12's reduce-motion kill sheet stops, so under reduced
motion the cue simply appears and leaves instead of fading. Routes
that keep NEVER leave the shell adjustment still, so the cue stays
hidden over the readers and the editor without being told to.

The window's opening is untouched, per the ruling: the default
1100x720 and the owner's own tiling stay the whole of how Kalam gets
its size. Two instruments rode the debug and are gone again: a
flip-probe that logged the adjustment on every change of the cue's
state, and three timed ticks that read it whether or not any signal
fired; between them and the fold step's published widget tree they
are what told the dead viewport from the silent signal from the
inflated window.

CI photographs the cue at the owner's real tile: a new step opens
Home at 1366x711, published as `home-fold-terracotta-light.png`,
because the default 1600x1000 frame is taller than Home and would
never show a fold at all.

Deviation carried: the cue is shell chrome no board draws. It speaks
the design's own language (the excerpt's gradient, §12's motion
rules) and exists only because the boards were composed for a bare
1366x768 while the owner's desktop keeps two bars of it.

## B41. Home becomes one fixed page, and learns to fit

The owner's hand on the B40 scroll settled it in a sentence: wheel
over the book card moved the whole page, because the page finally
could move, and the gesture that was meant to page books dragged the
room with it. The ruling that followed: Home is a non-scrollable
page, everything on one page, and when the dimensions change "we
have to do something for it". Three further rulings shaped the
something: the compression order (Updates' row window first, then the
ruler's band, then the quote's air and the greeting's second line,
the caption last), the floor (below the height Home can compress to,
the shell scroller and the fold cue return as an emergency exit),
and the wheel map (the card pages books one per gesture, the Updates
list keeps the inner scroll it has always had, the page itself never
moves).

The mechanism is a ladder of eight rungs, `Fit`, carried in the page
model and repainted through the same `paint_below` the Arrange
dropdown already uses. Updates' block takes a visible-row count and
narrows its row window -- 4, 3, 2 -- while §62's own invisible inner
scroll keeps the hidden rows reachable, so the rung loses pixels but
never content. The ruler takes a band height -- 340, 300, 260 -- and
redraws shorter, its caption toggleable as the last rung. The quote's
margins pull in, the greeting folds its two Display lines into one
with the name kept ("Good evening, Harvey"), and the caption goes.
A controller on the page's map signal reads the room from the shell
scroller's viewport, estimates the natural page by adding back what
the current rung already removed, and walks to the first rung that
fits; every repaint and every resize fires the adjustment's
"changed", so a missed prediction walks again on the next beat and
the Fit message's no-op guard absorbs the rest. The deltas it
predicts with are constants in one table; the truth it converges on
is a measure of the built page. Two unit tests pin the walk: the
owner's 783-in-711 stops at the second rung with the ruler untouched,
a tall window compresses nothing, and a room below the floor lands
on the last rung where the scroller takes over.

The controller outlives nothing, and that took three debug cycles to
learn. The shell scroller is shared by every route and outlives each
built page; the shell builds Home once at startup and again when the
route request lands, dropping the first controller while its eval
closure stays hooked to the live adjustment. A send from that orphan
reaches a shutdown relm4 runtime, which aborts the process, so eval
stands down when its root has no parent or its destroy has fired, the
idle send re-checks the same flag, and a mapped cell keeps one
connection per built page. The send itself rides an idle tick because
the adjustment's "changed" fires from inside gtk_widget_allocate, and
no repaint belongs in the allocation cascade. Observed in CI at the
owner's 711px tile: the walk goes 0, 1, 3, 4 in the first second while
the covers land and keep raising the natural height, then rests --
the deltas over-predict what each rung saves and the re-measure loop
is what actually lands the page in the room.

What this retires: B40's scrolling Home (the fold cue stays on every
page that genuinely scrolls, and returns on Home only below the
floor), and the last of the NEVER policy on Home -- the page is
fixed not by telling GTK it cannot move, which is what inflated the
window in the first place, but by being exactly as tall as the room
it is given. CI photographs both ends: the owner's 711px tile, where
the ladder's work stands and no cue exists to exist, and 520px,
below the floor, where the compressed page scrolls behind the cue
again.

Deviations carried: every rung is invented spacing the boards never
drew, accepted by the owner's ruling in this unit's discussion; the
greeting's one-line face and the caption's absence exist only on
windows the boards were never composed for.

## B42–B53. My Library becomes the §53 page, and the dashboard retires

The unit opened with four rulings: the rail's Library page rebuilds
to §53 first and the browsing page waits; the dashboard's pieces
(Now reading, stat sparklines, yearly goal, continue strip, quote
card, history feed) retire because the board has no place for them —
Now reading already lives on Home, the quotes return as the
Highlights row, the feed stays on the History page; the reading
timeline (§51) and the saved-words sphere (§52) are saved for a later
unit; and the masthead's three numerals are my pick, reported here:
books owned, finished, and hours read, the three the stats table
keeps without computation.

The page draws the board's order — masthead, Recently added, sliding
shelf cards with their §26 fans, the numbered reading-list covers,
two-column series rows with §19 bars per chapter, the Highlights row,
the most-read authors — from one worker snapshot, the same
skeleton/worker/apply recipe the dashboard followed. Sections with
nothing to show stand out rather than drawing an empty head.

Where the deferrals and the undrawn corners left gaps, the page
decides and says so here: Recently added takes its row alone at full
content width until the sphere arrives beside it (the list returns
to 608 when it does); the timeline's slot between masthead and list
stays open, recorded in the page's header comment; the arrow buttons
carry ‹ and › glyphs until §7's placeholder arrows are drawn; the
page margin is a fixed 56 because the narrow and wide My Library are
not drawn; "All series ›" opens the comics hub, the only door to the
series the library follows; a highlight card opens the saved-quotes
page, the board draws no nearer destination; the shelf fan's covers
are 44×66, a size the 124-high card has room for.

Two GTK laws this unit re-learned: a Never scrollbar policy in the
sliding direction hands the row's natural width to the whole page
(the B40 lesson, sideways), so the rows scroll automatically under
the app's overlay-bar rules; and expand computes through descendants
— one expanding text column inside a card made the card itself
expandable, so a half-filled sliding row handed its spare width to
every card until each card was declared non-expanding outright and a
trailing spacer took the spare. The highlight card's 340 is the one
measure this unit could not reach, and it is recorded here as a
carried deviation: the card measures its quote. Ten CI cycles tried
every lever a headless build can pull — character caps with and
without ellipsize, width-chars, a content-width-bounded clip window
(which made it wider), explicit non-expand on the card, a trailing
spacer in the row — and a one-cycle probe of the live widget tree
showed the cards requesting exactly 340 while the row's allocation
re-wrapped each quote and handed the card the line it wrapped to, a
fixed point no request-side cap touches. In the CI fixture the two
cards stand at 384 and 362 where the board says 340 uniform; the
quotes, titles and dates inside them are right, and the row still
slides and arrows when it overflows. The next unit with a live
inspector should settle it; the probe's method is in this entry so
it does not have to be invented again. The stylesheet, meanwhile,
was the wrong lever and the crate's own guardrail said so at test
time: GTK's CSS parser has no max-width, and a declaration it
rejects fails nothing at all (pitfalls §58). The shelf fans needed a warm_books call of their own:
44×66 is a size no other surface asks for, and unwarm covers stay
placeholders for the life of the page.

CI photographs the page at the board's own 1280×900 in both modes,
empty (a zero-book seed, its dashed card standing 48 clear of the
analytics chip), and once at 1900px tall to prove the sections below
the fold. The seed grew a My Library fixture — two
manual shelves with members, a four-book queue, two highlights —
because a bare catalog fills only Recently added and the authors
row; the fixture brings its own schema, as the Settings fixture does,
since the app's migration creates those tables long after the seeder
ran. The harness's seed check now reads PIPESTATUS: tee's success
used to mask a crashing seeder, and one cycle photographed a
half-built catalog while reporting nothing.

## B62. Home's first open stood mid-ladder and scrollable

The owner's own machine caught what CI's settled frames could not:
open the app cold and Home scrolls like an ordinary page, with the
Updates window squeezed to two rows; leave for My Library and come
back and the page stands pinned, one screen, as B41 built it. The
fit controller walks its compression ladder on the shell scroller's
every move, predicting what each rung removes; but a repaint the
page's height does not answer leaves the scroller silent, and
compressing the Updates column removes nothing from a page whose
taller column is the greeting, the quote and the ruler. The walk
predicted, repainted, heard nothing, and stood — mid-ladder,
scrollable — until the unmap and remap of a tab change shook the
fold and the walk resumed. Every ordered repaint now queues its own
re-measure beat a sixth of a second out, so a missed prediction
walks again on cold open exactly as it does after a shake; the
ladder, its order and its floor are untouched, and the beat stands
down once target and rung agree.

## B63. The six sort keys, their direction, and two more operators

The browsing boards name six ways to order the library and a
direction under them (decision 167), while the page carried four
hard-coded orders and no direction at all. `LibrarySort` now holds
Recently read, Recently added, Title A–Z, Author A–Z, Progress and
Rating, each with its own `ORDER BY` and an `asc` flag that flips it;
the old `SortKey` stays as a mapping so the eight other call sites
that ask for a shelf or a tag in some order did not have to move.
Recently read is `last_opened_at`, the column v4 added and nothing
had ever sorted by. Search gained the two operators the boards
assume and the parser did not have: `format:epub|pdf|comic`, where
comic is the pair `cbz`/`cbr` the model keeps separate, and
`shelf:<name>` with `shelf:none` for the books no shelf holds, which
is a `NOT IN` rather than a name match.

## B64. §47's header and toolbar replace the old row, and one field searches everything

The All books page still wore the row it was built with: a static
"All books" label, a search entry that swapped between two modes on
a toggle, and a box of radio buttons for grouping. §47 draws
something else, and decision 169 settles the question the two-mode
toggle was asking. The page now opens with the kicker Label over a
Display title that is a button with a chevron — the shelves menu of
decision 163 hangs off it, empty until B65 — and the filled Add
books pill at the right. Under it stands the 44-high search pill
with its `?` circle, and one field answers everything: the grid
takes titles, authors and operators as before, and matches inside
book text appear below it as their own "In book text · N matches"
section rather than replacing the grid, so the mode toggle is gone
and with it the state that decided which of two lists the page was
showing. The toolbar under that carries the ghost Filter button
with §17's count badge, the Meta count, Sort and Group as §43
dropdown fields with accent ticks on the current choice, the ghost
Select that becomes an accent Done (decision 165), and §22's small
view switch whose List side stands dimmed until §50 is built.
Filter picks live as operator tokens: a tick in the popover is a
token appended to the query, which is the same string the grid and
the content search read, and the tokens also appear as chips with
an × under the field, with an accent Clear filters beside them, so
what is applied and what is written down cannot disagree. Group
partitions the grid under headings without re-reading the library —
grouping is a property of the rows already on screen, not of the
query, and the groups are first-appearance rather than runs so an
author whose books do not sort together still gets one heading.

Four things on this page are deliberately not what the boards draw
yet, and each is a named slice rather than an oversight: the Shelves,
Filter and `?` popovers are empty until B65; the Add books pill
opens the file chooser, the one thing it has always done, instead of
decision 164's menu; the List side of the switch does nothing until
§50; and §48's cover grid itself is untouched, so the cards are the
ones B42 drew. The indexing notice survived the rewrite by moving:
its two buttons lived inside the old content-search status box, and
when that box went they left `TriggerIndexLibrary` and
`TriggerReindexLibrary` with nothing constructing them, which clippy
counts as dead code. Decision 169 wants that notice quiet and
counted rather than an error, so it is now its own line under the
list, rebuilt whenever the status lands. CI also learned to
photograph this page: every capture asked for `ROUTE=library`, which
is My Library, so the page the browsing spec is about had no frame
to be judged by. It has two now, light and dark at 1280x900, and the
first pair of them earned one more fix: a `MenuButton` keeps its own
toggle node inside the node a class lands on, and that inner node
paints the theme's button face over whatever the class drew — the
filled Add books pill carried a pale block exactly the size of its
content box, and the ghosts stood twice as solid as §47 wants. One
descendant reset strips the inner face from the four §47 menu
buttons. The line under the toolbar lost its count to the toolbar's
Meta face at the same time; it carries the gestures and the empty
states now, and nothing twice. The accent ring the frames show
around the title button is the harness focusing the window, which
lands GTK's default focus on the page's first focusable widget —
the same ring My Library's frames have worn on their analytics link
since B43.

## B66. One node carries a face and its states, or neither

The owner's own screen caught what settled CI frames could not: at
rest the new toolbar looked right, but hover and focus drew an
outline of one shape around a fill of another — on every item — and
the Add books pill stood near twice the 44px the board names. One
cause, three symptoms. A `MenuButton` is two nodes: the `menubutton`
wrapper and the real toggle `button` inside it, and the inner one is
what holds `:hover`, `:checked` and the focus ring. B64's faces
painted the wrapper, so the ring hugged the inner box while the fill
wore the outer one, and the inner node's own theme padding — never
reset — is what fattened the pill from within. The house already
knew the rule: §17's trigger and §43's dropdown both keep the wrapper
bare and let the inner button carry the field, and the dropdown's
CSS block says so in so many words. All four §47 faces moved onto
that rule, Sort and Group stopped being ghost text and became the
§43 field they were always named after — 36 high, 1px border, radius
10, value and 12px chevron — while keeping their decision-167 menus
with the accent ticks and the two directions. Auditing the rest of
the page's hover paths found one more halo of the same family: the
§17 trigger base rule tints the *wrapper* on hover, a 40-high round
pill standing around every 36-high dropdown field in the app,
Settings and the reader included; the field's own hover is now the
whole hover everywhere. Two smaller truths came out of the CI
report: GTK refuses to append a child that still has a parent, so
the named value labels and the count badge — named into the toolbar
so the widgets struct owns them — must `unparent()` before their
field takes them, and GTK's CSS has no `margin-start`, only
`margin-left`, which the parser drops with the single warning
docs/pitfalls.md §58 was written about.

## B65. The four popovers, and the row that stretched the pill

The empty stubs B64 left are now the menus the boards draw. The
title's shelves menu (163) leads with All books and its count under
a tick, lists every shelf with its count and its Manual or Smart
kind, and closes on Manage shelves… — which pushes the shelves grid
page, the one that owns shelf housekeeping — and an accent New
shelf… into the shelf editor. Picking a shelf is this same page
filtered by it, wearing 163's shelf face: the kicker reads Shelf,
the title is the shelf's name, an Edit shelf ghost stands beside
Add books and opens the editor for it, and the toolbar's meta line
reads Manual shelf · N books. Removing the shelf's chip — or Clear
filters — drops the face again, so the face and the filter cannot
disagree. Add books (164) offers Import files… and Import a folder…
with their §13 key chips, the folder row walking the chosen tree
the way the shell shortcut already did, and Find online… dimmed at
40% under its Not available yet chip until Part 2. Filter (168) is
the two tick-circle groups, the Shelf and Tag submenus with counts
— the tag one under a find field, scrolling beneath decision 90's
48px fade — and Clear filters carrying its count; every pick
applies at once and stands as a chip under the search field too,
and the popover rebuilds itself after a pick made elsewhere, but
never while it stands open. The ? opens 169's syntax card: 360
wide, 20 of padding, operators in accent over Meta descriptions,
closing with the line about bare words.

The owner's second look also ended the pill saga. Neither the
inner toggle node's padding nor the CSS minimum was ever the
culprit: a horizontal box fills its children to the tallest
sibling's height, and the title block stands 71 high, so the pill
in the title row stretched to 71 while every widget in a row of its
own kept its size — which is why the search pill beside it was
always right. Centered, the pill is 44 exactly, the ghosts 32, the
switch its own; the frame measures it now rather than trusting the
rule that named it. The Add books pill also became a plain Button
with its popover popped by hand, one node for face, hover and ring
alike, since a MenuButton was adding nothing it needed.

## B67. The recording: a shelf is a place, the ring is the keyboard's, hover speaks one language

The owner recorded forty-two seconds of the app under their own
cursor, and the recording convicted what sixty still photographs
could not: the app between states. Three rulings came of it, and
this unit is those three.

The focus ring belongs to the keyboard alone. With plain :focus
the ring sat on whichever control had been clicked last — title,
Filter, the ? circle — and stayed until the next click, reading as
an error box around healthy controls; opening a popover rang its
first row before the cursor arrived. Every ring selector now says
:focus-visible, the reader family's own choice since B44, so a
mouse click leaves no trace and Tab draws the ring, exactly as the
apps behave. Text entries keep caret and underline for the mouse,
as fields do everywhere. The guardrail test asserts the
keyboard-only selector, so the ruling cannot regress quietly. Head-
less CI has no focused window for any focus pseudo-state to match,
so the one photograph of the ring still rides the KALAM_HOME_FOCUS
walker's class, standing in for a Tab walk.

A shelf is a place, not a filter. Picking a shelf off the title
used to dress itself as a filter — chip, badge, Clear filters —
and clearing then unhinged the label from the contents: the title
said All books while the grid kept the shelf's books, because the
clear never reloaded and the shelf lived in a second field the
title no longer read. The recording shows three different answers
to "where am I" on one screen at 0:12. Now shelf_view is the single
source of where the page stands: the title face, the menu tick, the
meta line and the query's shelf token all derive from it, and every
toggle, pick and clear reloads, so none of them can drift. Filters
are status, format and tag only; they chip beside the Filter pill
in the toolbar row itself — a chip row of its own above the toolbar
jumped the whole page down by its height at 0:04. The Shelf submenu
board 168 drew is gone on this ruling: shelves are chosen off the
title, as places. The Filter pill keeps one ghost identity in both
states, accent-tinted with its badge while any filter stands,
instead of the bare text the idle state used to be.

Hover speaks one language. The recording caught five dialects in
ten seconds: border-grey on the ghosts and the ? circle, the app's
hover token on the dropdowns and segments, a veil on the filled
segment, and nothing at all on a cover. Everything unfilled on the
page now rises to the one @kalam_hover token; filled surfaces keep
the §12 white veil. Covers answer the pointer when §48 lands.

## B68. The cover grid and card of §48, and the death of the dead zone

The grid fills the page now. Eight columns at 1280, twelve at 1920,
four at 640, and a cover width that divides the width the list box
actually measured — through its own width notify — so the columns
end at the margin instead of leaving the dead zone the recording
showed at the right of every frame. The list box fills rather than
hugs, which was half the dead zone; the fixed six columns were the
other half. Covers stand at §48's 1.6:1 in 16 of gap, and each
carries its furniture on an overlay so none of it moves the cover
or the text: the format chip bottom-left (18 high, card fill, 11
bold), the 32 circle quick action appearing on hover, the finished
double tick bottom-right in accent with no background. Under the
cover the §10 3px bar stands in a slot reserved on every card, read
or not, so a row's height never depends on which books sit in it —
the windowed grid's fixed row pitch demands exactly that. Titles
speak Playfair 600 at 14 in two lines; the hover the recording
found missing is the one 2px text-2 ring B67 established. Selection
mode wears §48's 18 circle — white ring, then accent fill with a
white tick and a 2px accent outline standing clear of the cover —
instead of the badge that sat over the title. While the first query
runs the grid stands as skeleton cards in its own geometry.

The windowed grid's arithmetic moved onto a GridGeo value: columns,
cover, card and pitch travel together, the four page call sites
that do not measure themselves take the standard geometry, and the
arithmetic tests moved with it (250 rows of eight for 2,000 books,
where they said 334 of six).

Two documented deviations. The jump strip — §48's column of 26
letters at the right edge — waits for its own slice: it needs the
scroll position mapped to letters, which is a small machine of its
own. And §48's 72px bottom fade is served by the app-wide fold cue
B40 already draws at the viewport's bottom edge whenever more lies
below the fold, at §24's 48 height; one fade, one height, rather
than two competing gradients.

## Still open

1. **The tasks box needs drawing.** B5 puts running and failed tasks in a
   nested box at the bottom of the bell's panel. §45 and decision 148 describe
   a panel with no such box. It is built in the panel's own language — a group
   heading, hairline-separated rows, an Open link — until the design side draws
   it. Design chat 17 owns background work and should be told.

2. **The All books title dropdown.** §47 and decisions 159 to 172 design it and
   nothing builds it yet. Until it exists, B9's quick link is the shelves door
   the rail no longer provides.

3. **The Home quote's real source** (B13) and **the customization area in
   Settings** that will carry the greeting's name (B14). Both are to be
   discussed in this session; both have placeholders until then. B21 puts
   showcase content in both slots on Home — the design's own placeholder name
   and a stand-in quote — so the page can be judged whole; neither slot is
   wired, and both still need their real source.

4. **The startup database pass runs on the screen.** The owner's log from the
   build carrying B20 shows one long block per launch — 4.9 s, then 2.5 s —
   while the splash is up, and no freeze once the app is running (150 to
   250 ms hiccups opening Settings, a book, the reader, Home). The part the log
   can name is the screen opening the library itself: `Catalog::open` runs the
   whole startup schema pass on the UI thread holding the lock, at least
   1558 ms in the first launch and 109 ms in the second. The rest of the block
   has the lock empty, so it is the app being built and painted for the first
   time with the startup jobs competing for the machine — and the log cannot
   name it, because startup has no activity labels at all, so every line from
   that phase points at whatever finished last. Two small steps are on offer
   and neither is ruled on: label the startup phases, and record for each block
   how much was processor time and how much was waiting, which settles "busy"
   from "starved" in one number. Roadmap 1.2's own note — *revisit when a large
   library makes those reads measurable* — is the standing invitation this
   answers.

5. **The search box stands open at startup in CI frames.** Every Home
   frame since the B39 publish shows the §58 box dropped over the
   greeting and the quote from the very first shot, while the same
   build on the owner's machine opens with the bar closed. The
   headless harness focuses the window at startup and something in
   that focus lands on the search entry, whose focus face is the
   dropped box (B27). It veils the top of every Home frame CI
   publishes, so it deserves an answer before the next visual
   judgement; B40 found it pre-existing and left it untouched.

6. **The Highlights card's width.** §53 draws the sliding highlight
   cards at a uniform 340; the built card measures its quote instead
   (384 and 362 in the CI fixture), a fixed point of the row's
   allocation re-wrapping the label that ten headless cycles and a
   widget-tree probe could not move — every request-side cap asks
   for 340 and the allocation answers with the wrapped line. The
   B42–B53 entry carries the full record and the probe's method; a
   unit with a live inspector should settle it.

7. **The reading timeline (§51) and the saved-words sphere (§52).**
   The owner saved both hand-drawn widgets for a later unit when this
   one rebuilt My Library; their slots stand recorded in the page's
   header — the timeline between the masthead and Recently added, the
   sphere beside Recently added, which takes its row alone at full
   content width until the sphere arrives and returns it to 608. The
   sphere's word frequencies need a background fts5vocab count that
   nothing computes yet; the timeline's impressions do not exist in
   any store, and the boards draw a "no impression" card for exactly
   that.

Settled while the rail was built, and built: the entries and their order (B1),
the "My Library" label (B1, decision 173), the active glyph (B8), the rail's
fill and divider (§56: no fill, no border, a 2px rounded divider inset 28 from
the top and 24 from the bottom), the bell dot (§56: 8 from the top, 9 from the
right), the bundled glyphs (B6, B10) and the drawn tooltip (B11).

## B69. The pilot: the Library page wears the freeze, and the owner chose the quiet wall

Section 0 froze a system — four type steps, five heights, five radii,
one hover, one pressed step, one elevation, two motion numbers, a
keyboard-only ring, icons drawn or from the symbolic theme, and one
source of truth per state — and named the Library page as the place
the freeze is proved before it ripples anywhere else. Two composition
mocks were drawn for the recomposition: A, a quiet three-band wall
(identity, controls, content) with the cover grid as the hero; B, the
same wall wearing a continue-reading card and an A–Z jump strip.
The owner's ruling came back in three words: **pure A**. Mock B was
deleted from the repo rather than left to argue with the ruling, and
the continue-reading card — already built behind it in the first
pilot commit — was taken out again: model fields, snapshot field,
CSS and all. Resuming stays where the reader left off, on the Home
page's continue slot; the Library page keeps one job, browse.

What the pilot kept is the purge, and the 1280 frames are its
evidence. Every text glyph wearing an icon's clothes on this page is
gone: the Add books plus is the symbolic theme's `list-add` at §47's
18 in the 44 pill; the title chevron is `pan-down` at §47's 24 beside
the Display title; the submenu's "›" is `pan-end` at 12; the chips'
"×" is a drawn `window-close` at 10 inside the chip widget itself, so
every caller keeps speaking a plain label and gains a "Remove the X
filter" tooltip; the three tick circles (§17 menu rows, the book
page's tag rows, the Library's tag submenu) share one `check_tick`
helper drawing `object-select` at the 12 §48 asks for, hidden by the
circle's transparent colour while unchecked exactly as before; the
22 finished badge keeps its circle and trades its glyph for the same
drawn tick; and §48's finished mark on a cover is now a Cairo double
tick — 20px, stroke 1.8, accent taken from the token probe, no
background — because no symbolic icon in any theme is a double tick
and "✓✓" set as type was the worst offender on the page. The book
page's tag-remove chip trades its "×" label for the same drawn close.

The permanent hint sentence ("Click cover for float · Ctrl+click for
full page") left the page for good. The knowledge was never lost: it
is `CLICK_HINT_LIBRARY`, the last line of every card's tooltip, one
constant feeding both, so §0's "one source per fact" holds. The
status line now stands out of the layout entirely when it has nothing
to say — its label hides on the empty string — which also ends the
thin band of dead space under the toolbar that every earlier frame
carried. The two empty states stay, because they are data speaking,
not a control narrating itself.

Heights and radii were measured against the frozen set rather than
assumed: the page already stood on it. The 44 pill and search, the 36
dropdown field (a 34 box plus its two 1px borders), the 32 ghost and
help circles, the 28 chips, the 40 menu rows and the chrome's shared
trigger; radii 999 on the pills, 14 on cards and popovers, 10 on the
title button and fields, 6 on the format chips. The numbers outside
the set on this page — a 22 tick circle, an 18 format chip, a 3px
bar — belong to marks and bars, not controls, and §0 now says so
explicitly so the next reader does not "fix" them. Contrast needed no
token change: light `text-2` measures 4.76:1 on paper and dark 7.8:1
on ink, both past the 4.5 the freeze asks.

Three things were drafted for the pilot and cut, each with its reason
on the record. The first-run gesture cue — the one sentence §0 allows
— was built against `app_prefs` and then removed: on a fresh install
it would be the single line of narration in the very photograph that
proves narration is gone, and it needs a dismissal story of its own;
if the gestures prove undiscoverable in use, the cue returns as its
own unit with its own design. The continue-reading card was cut by
the owner's ruling, as above. The jump strip remains deferred to its
own slice, and §48's 72px bottom fade is still served by the app's
existing fold cue, both as B68 recorded.

Evidence: CI green on the first try at `9e535c9`; the 1280 frames
`allbooks-terracotta-light.png` and `-dark.png` show the quiet wall —
drawn chevron and plus, chips with drawn closes, the progress slot
under every cover, Playfair titles, eight columns edge to margin —
with no narration line anywhere; the console logs carry no
Gtk-CRITICAL and no theme-parser warning, only the headless harness's
standing a11y-bus notice. The repo-wide rustfmt drift that CI
publishes as a report (402 lines, none of it this unit's code) was
left where it stands: it predates B69 and a repo-wide sweep is its
own unit.

Still open after the pilot, in the owner's order: §49's bulk bar;
§50's list view, with drag-reorder and column resize as their own
unit with their own photographs; §54/§55's search states; and the
narrow ~640 face, which gets its own 640 CI frame when its unit runs.

## B70. §49's bulk bar floats, and the pill learned GTK's box model

The old selection bar sat in the page's flow between the toolbar and
the grid, so opening selection mode pushed the whole page down by a
row and the bar scrolled away with the very books it acted on. §49
draws a floating pill, bottom centre, 32 up — and floating is a
placement, not a style. The bar now rides the shell overlay one
ancestor up, the same layer the fold cue and the Back chip ride, so
it stands over whatever the page scrolls. A parent walk with a
downcast finds that overlay (four hops of `parent()`; `ancestor()`
wants a StaticType trait the gtk re-export does not carry at its
root). The page's own map and unmap mount and retire the pill:
leaving the page unparents its root, and a bar still parented to the
shell would outlive the page that owns it and greet the next one.

The pill wears §49's faces on §0's system: card fill, one border,
round ends, padding 6 8 6 20, 8 gap; the count in bold over
"selected" at 13; an accent "Select all" at 12.5 that is words, not a
filled pill; the ghost "Deselect all" and "Bulk edit…" at 32; the
accent "Remove" at 32 — its confirmation dialog stays, because
removing is the one selection action that cannot be undone, and §49
dresses it in the accent rather than the old danger outline; and the
32 circle with a drawn close that ends selection mode, beside the
toolbar's Select/Done which keeps its own job. Bulk edit and Remove
dim to 40% without a selection. The bar's flat surfaces take the one
hover, and this unit gave the freeze's pressed step its first single
source: theme.rs now emits `@kalam_pressed`, the hover veil six
percent deeper per mode, instead of a literal per rule. The bar's
elevation is the float's own shadow, moved onto a grouped rule so
`.kalam-float` and `.kalam-bulk-bar` cast one shadow and cannot
drift.

The numbers came from measurement, in three frames. The first
selection frame showed a 62-high pill: `min-height: 48` is a
content-box measure in GTK, and the 6+6 padding and 1+1 border ride
on top — the same arithmetic §43's 36 field does at 34, which the css
comment now states so the next reader does not re-measure it. The
second frame showed 56: the close circle was the tallest child,
because GTK's default button padding (5+5) sat on top of its 32
min-height, a rule that never zeroed padding. Zeroed, the third
frame measures the pill at 48 edge to edge (border rows 820 to 867 in
a 900-high window), its bottom edge exactly 32 up (868 to 900), and
its span 441..907 centred at 674 — the content column's own middle,
the sidebar aside. The 32-up offset was right from the first frame;
the height took two cycles to become what §49 draws, and both cycles
are cheaper than shipping a pill fourteen pixels fat.

CI gained the frame the unit needed: `KALAM_ALLBOOKS_ACTION=select`
opens the page in selection mode with the first three books picked,
so the pill stands with a count and two enabled actions to prove;
the pages group photographs it at 1280 in dark and publishes it as
`allbooks-select-terracotta-dark.png` beside its report, which
carries no Gtk-CRITICAL and no theme-parser warning. Nothing inside
the app sets that variable; it is a camera switch, not a feature
flag. The plain light and dark frames from the same run show the
quiet wall unchanged, no bar in sight, which is the other half of
the proof.

Still open after B70, in the owner's order: §50's list view, with
drag-reorder and column resize as their own unit with their own
photographs; §54/§55's search states; and the narrow ~640 face with
its own 640 frame. The pressed step now has a token but only the
bar's two flat surfaces wear it; the sweep across every control is
its own small unit when the next page lands.
## B71. §50's list view: the wall's other face, measured into place

The segmented switch's List side stood dimmed with a tooltip promising
the next unit; this is that unit, minus the two halves the owner split
off — drag-reorder and column resize keep their own unit and their own
photographs. What shipped is §50's base face: 64px rows with a hairline
above, a 36×50 thumbnail at radius 4, the flexible title over its author
in Meta, then the six fixed columns at their widths (Series 140, Format
64, Progress 120, Rating 70, Added 90, Last read 96) on the grid's own
16 gap, and the 32 ⋯ that raises the float. The header carries Label
captions in text-2 with 8 below; the caption of the sort in force wears
accent and an arrow, and clicking a sortable caption sorts by it, the
same key again turning the arrow. Series and Format captions are labels
rather than buttons because those columns group rather than order, and
a caption that cannot order should not dress as one.

Four decisions the spec left open. "Last read" reads
`books.last_opened_at`, the stamp the database already kept for sorting;
a book never opened shows an em dash, never a guess. Title is not a
toggleable column — the columns menu's locked row says "Always shown"
at 40%, because a list with no title column is a spreadsheet pretending
to be a library. The progress cell's three faces are §50's own: the 72×3
bar with its Meta percentage, the drawn accent double tick at 18 with
"Read" (the cover card's Cairo mark, now public and sized, so one
drawing serves both faces), or "Unread". And the columns menu is §17's
menu at 300, rebuilt from the model on every opening so its ticks can
never disagree with the columns on screen; a ghost Columns trigger with
a drawn glyph stands only while the list stands.

The unit's first frame caught four bugs, each measured before it was
touched. Row pitch was 86, not 64: `.kalam-list-row` already belonged to
the shelf-management strip — 10px of padding and a full border a side —
and §50's rows were wearing it, so the family is renamed `kalam-book-*`
and the row is 63 of content plus its 1px hairline, GTK's content-box
arithmetic again. The Added column printed
`2026-12-03T00:03:50.368350+00:00` verbatim because the date splitter
cut on spaces and ISO joins with a T; and that same 34-character stamp
was why the columns sat 200px off their captions, since a box gives a
non-expanding child its natural width — fixed cells now cap their label
at the column's own width, so long content ellipsises instead of moving
the wall. The switch opened on Grid over a list face because it was
built with a hardcoded 0 while the env hook had already set the view.
And `view-column-symbolic` did not survive CI's icon theme: the trigger
stood with a caption beside nothing, so the glyph is drawn — a table
outline with two dividers in text-dim, the house answer when a symbolic
name fails (§0 allows a drawn mark, and the double tick set the
precedent). A second frame caught the header's two label captions
sitting 50 and 11px left of their columns: a bare GtkLabel inside a
horizontal box does not hold a size request where boxes and buttons do,
so each caption stands in a slot box of its column's width.

The final frames measure what §50 draws: hairlines at a 64 pitch, the
thumbnail at exactly 36×50, row cells at 140/64/120/70/90/96 under their
captions, the star and its value, the tick and "Read", dates as
"2 Dec 26", and the menu at 300 wide with 40px tick rows, the locked
Title row and its chip, the 48 fade, the divider and the accent reset
with its Meta hint. Two things the frames cannot carry are recorded
instead: the row hover (`border` fill at radius 10) is CSS with no
headless pointer to prove it, and the menu frame's first row wears the
keyboard ring because a popover raised without a pointer takes
focus-visible — in mouse use GTK's heuristic withholds it, which is the
standing ruling from the recording.

CI gained two camera switches and one lesson. `SEED_LIST_FACES=1` gives
the last three seeded books a rating, finishes one and opens all three,
so the star, the tick and a Last read date stand in the frame instead of
dashes; `KALAM_ALLBOOKS_ACTION=list-menu` raises the menu four seconds
after map — the reader's proof popovers wait nine for the same reason,
because headless sway cannot take a popover surface before the toplevel's
first commit, and an earlier 900ms attempt parked the UI thread for
twenty seconds and photographed black — and the route holds MIN_SETTLE
at seven so stability is judged after the menu stands. The lesson:
screenshot.sh runs `set -u`, and ALLBOOKS_ACTION was the one harness
variable without a declared default; the first case arm that read it
aborted every step that never sets it, which spent four runs failing
smoke jobs at their first step while I re-measured a stale black PNG.
The variable now gets its default like every other, and the navigation
check gained `list_build`, the list face's own proof line, where
grid_build stands for the card face.

Still open after B71, in the owner's order: drag-reorder and column
resize as §50's second unit with their own photographs; §54/§55's search
states; and the narrow ~640 face with its own 640 frame.
## B72. The coat comes off: libadwaita out, the desktop's own preference in

The owner's dislike of the GNOME look was never a dislike of GTK; it was
libadwaita's house style worn over §0 from day one, and seventy cycles of
surgery had already cut most of it away. This unit removed the last of it:
the whole dependency turned out to be seven use sites in two files, two
types — `StyleManager` and `ColorScheme` — existing solely to ask Adwaita
which scheme the desktop prefers and to force that scheme back onto stock
widgets. The question now goes to the desktop itself: the XDG settings
portal first (`org.freedesktop.appearance/color-scheme`, the cross-desktop
answer GNOME and KDE and sway all honour), the GNOME schema behind it for
desktops without a portal, and light behind both — the freedesktop
convention for no preference anywhere, and exactly what Adwaita answered on
a portal-less sway. The first cut of this unit fell back to dark instead,
which quietly flipped a stored System choice to its dark variant on such a
desktop: the owner's plum went dark overnight, the frames came in, and the
fallback was corrected before the unit closed. The forcing goes through
GTK's own `gtk-application-prefer-dark-theme`, so the few widgets the
stylesheet does not paint still agree with the house colours. A stored System choice still follows the desktop while the app
runs: the portal's SignalChanged and the schema's `changed::` notify both
arrive on the connection's main context, so the re-apply needs no hop, only
an atomic dedupe against the last value seen.

The bindings taught the unit their current names the expensive way, and
the names were read from the crate sources afterwards rather than guessed
again: gio 0.22 has no `DBusConnection::get_sync` (`bus_get_sync` is the
free function), no `Variant::variant` (`get::<Variant>` unwraps the nest),
and `signal_subscribe` is deprecated in favour of `subscribe_to_signal`,
whose callback takes one `DBusSignalRef` with public fields; glib 0.22 has
no `MainContext::channel` at all, and the new signal bounds are plain `Fn`
except the object's raw `connect`, which wants `Send+Sync` — hence the
atomic, and hence the gnome closure re-opening its `gio::Settings` per
event because the wrapper holds a raw pointer and is neither; gio 0.22
keeps its typed `SettingsExt` crate-internal, so values come from
`SettingsExtManual::get`; and `Catalog` is not `Clone`, so the watcher
takes the `Arc` and clones that. A `use` line also learned, once, not to
stand inside a module's inner doc block.

The frames prove the surgery cosmetic. Against the last pre-coat run the
list frame keeps every measured rhythm — hairline pitch 64, thumbnail
36×50, columns under their captions, the Back chip at exactly 40 border
to border — and the two residues the coat left were measured before they
were judged: a one-pixel stock shadow row under button borders, which §0
forbids because shadows belong to floats alone, now pinned with a single
`button { box-shadow: none; }`; and a one-pixel translation of stock text
inside padded widgets (the search placeholder, pill labels), the rounding
of entry padding differing between Adwaita's sheet and GTK's built-in one.
That translation breaks no rhythm and sits below the design's measurable
grid; it is recorded here as the new baseline rather than chased. Cargo
lost the `libadwaita` crate and relm4's `libadwaita` and `gnome_45`
features; the lock lost `libadwaita`, `libadwaita-sys` and the two dep
lines that named them. The `KALAM_NO_CSS` escape hatch still runs with
stock GTK styling, now stock without the coat.

Still open after B72, in the owner's order: the motion pass — §0's frozen
120/180 ms durations have never had a unit of their own, and the owner
has wanted the fluidity for a while; then §50's drag-reorder and column
resize; then §54/§55's search states; then the narrow ~640 face.
## B73 — the terminal goes quiet

The owner's terminal grew three warnings with the coat's removal, and the
owner pasted all of them. Each got an answer of its own.

The deprecation line — "Use GtkSettings:gtk-interface-color-scheme
instead" — fired on every stock-variant set because B72 still asked for
dark through `gtk-application-prefer-dark-theme`, the switch GTK 4.20
retired. The set now goes to the new property, by name at runtime:
`find_property` guards both the pre-4.20 desktops and glib's panicking
setters, and GObject's int-to-enum transform supplies the exact type
glib's `set_property` demands (it accepts neither crosses-type values
nor a missing property). The typed binding was deliberately not used:
it sits behind gtk4-rs's `v4_20` feature, and the first attempt at
enabling it — commit `b5e2eaf` — turned every "deprecated since 4.20"
attribute in the crate into a deny-level error, including three
long-settled `Texture::for_pixbuf` sites in bubbles, reader and
book_row whose pixel behaviour is their own unit's business, not this
one's. The second attempt — `f3d920f` — reached for
`set_property_from_str`, which glib 0.22 does not have; the oracle
tarball says so plainly, and the compile agreed. The floor therefore
stays v4_12, with a Cargo comment naming the day it moves: the day
those three call sites move.

The gizmo line — "GtkGizmo (progress) reported min width -2" — was
GTK's stock progressbar CSS tucking the fill node under the trough's
rounded ends with a negative horizontal margin; measured bare, the
fill's minimum reads -2 and GTK logs it for every bar on the page. The
house bars define their own geometry — three to six pixels tall,
radius 999, fill flush — so one pin, `progressbar progress { margin: 0; }`,
ends the complaint without touching a single bar's look.

The third line — `gdk_frame_timings_submitted() called on submitted
frame` — is GTK's frame clock talking past the wlroots compositor. No
kalam code appears in it, no kalam setting influences it, and it is
left alone, named here so the next reader does not go hunting.

And because the whole plum-goes-dark affair (B72's fallback, corrected
in `ad19bcc`) turned on a question nobody could see being answered,
`apply_choice` now prints one plain line per install to the terminal
the app runs from: `kalam theme: terracotta-system -> light (system,
asked: no desktop preference)`. The portal, the GNOME schema and the
fallback each name themselves; resolve and report read the same answer,
so the line cannot disagree with the colours being installed. A
surprise variant is now a paste, not a mystery.

The frames prove the pin cosmetic. Fourteen of the thirty-three
published frames are pixel-identical to the last green run — every frame
without a progress bar. The rest differ only in the rows that carry a
bar: the fill no longer tucked, the row's content box loses the theme's
two margin pixels and its neighbours recentre by one, the same family
as B72's translation baseline — home's shelf rows at pitch 52 and
mylibrary's at pitch 40 keep both pitches and every column, and no
frame moves past 0.43 % of its pixels. That one-pixel recentering joins
the baseline rather than the chase list.

Still open after B73, in the owner's order: the motion pass — §0's
frozen 120/180 ms durations have never had a unit of their own, and the
owner has wanted the fluidity for a while; then §50's drag-reorder and
column resize; then §54/§55's search states; then the narrow ~640 face.
## B74 — the grey cards, and the page no camera ever saw

The owner marked three author cards in a screenshot and said the
backgrounds were fine, the boxes were not. They were right, and the
previous unit's shade story was aimed at a different question than the
one being asked. The boxes wore a neutral grey — (57,57,57) dark,
#fafafa light — that is not a house colour in any palette, while their
borders, radii and padding from the very same rule lived on in house
colours. A border alive beside a dead fill is the shape of a lost
layer, not a lost rule.

The hunt went through four wrong doors before the right one. The
personal-stylesheet door: a user gtk.css at USER priority can outrank
the house sheet, but CI's runner has none and CI showed the same grey.
The parse-error door: GTK logs every declaration it drops, and once the
reports carried the head of the app log instead of its tail, the log
showed no warnings at all. The cascade door: a probe rule appended
after the whole sheet, `button.kalam-authors-card { background:
#ff00ff; }` (the KALAM_CSS_PROBE channel, added for exactly this),
painted the card magenta — selector fine, priority fine. The second
probe then appended the same selector with the longhand,
`background-color: #00ffff`, and the card stayed grey. Shorthand
works, longhand does not, from the same place at the same priority.

That is a layer fact, not a cascade fact. Adwaita paints its buttons
with an opaque `background-image`; the cascade resolves per property,
so a `background-color` declaration wins the colour and is painted
*underneath* the theme's image — stock grey on top, house border
around it. The `background:` shorthand resets `background-image` to
none, which is what actually clears the layer. The house sheet had
754 shorthand fills and 22 longhands, and every one of the 22 sat on a
button created by the authors restyle at the base of this branch: the
authors index cards, the author page's series and highlight cards, the
merge rows, the initials disc. Every other button in the app had
always been shorthand, which is why the grey family looked like a
page-specific mystery instead of a sheet-wide rule. All fills are
shorthand now, and rule 6 in style.rs records why, in the same list as
the scrollbar and pixman lessons.

The reason no pixel check ever caught it is the plainest part: no
capture in the matrix ever opened the authors index. The route existed
in the app and in the harness; no workflow line asked for it. Both
modes join the pages group and the published frames from this unit on,
so the page has pixels to testify with. Two more instruments stay:
every report now carries GTK's own warnings from the head of the app
log, and KALAM_CSS_PROBE appends rules after the sheet for yes/no
questions to the engine in a live run.

The frames prove the fix and price the side effects. The authors cards
read (26,21,18) in dark and the light frame's neutrals are gone; the
two authors frames move 21.5 % and 14.4 % of their pixels, which is
the grey becoming house colour. Twenty of the thirty-three published
frames are pixel-identical. Of the rest, the home and library bands
are the scrollbar at rest finally honouring the sheet's own rule —
visible only with the pointer on the bar — because Adwaita's slider
image was leaking a faint thumb through the old longhand transparent;
one home-focus frame caught the search history popover open where the
older run caught it pre-animation, and one mylibrary-dark frame lost
the cover-landing race in its last row. Both are run variance of kinds
the harness already documents, and the dropdown frame gets judged
properly when §54/§55's search states arrive. The measured rhythms —
hairline pitch, thumbnail box, chip heights, the B69/B70 freeze — are
untouched, because none of them ever sat on a longhand.

Still open after B74, in the owner's order: the motion pass — §0's
frozen 120/180 ms durations have never had a unit of their own, and the
owner has wanted the fluidity for a while; then §50's drag-reorder and
column resize; then §54/§55's search states; then the narrow ~640 face.

## B75 — the mode no screen ever offered

The owner asked what the three theme modes meant. The honest answer
turned out to be that only two of them exist anywhere he can reach. The
Appearance pane writes concrete cards — Forest Light, Forest Dark, and
the same pair for each palette (decision 145) — and the reader's own
dropdown lists the same concrete pairs under "App theme". The factory
default is concrete too: Terracotta Dark. The third mode, "follow the
desktop", was never a choice on any screen. It lived entirely in the
plumbing: an id older builds could have stored, a portal listener, a
GNOME schema listener, and a fallback that guessed when both came back
empty.

And on this desktop both do come back empty. sway reports no
light/dark preference through the portal and there is no GNOME schema
to read, so the mode's whole working life was the guess. That guess is
what B72 had to coat over and B73 had to go quiet about: the shade
detours of the last few weeks were machinery for a mode nobody can
pick, and the open question of which way it should fall back on a
portal-less compositor disappeared the moment the mode did.

Gone: `ModePref::System`, `watch_system_pref` and its portal and GNOME
listeners, `system_is_dark`, `system_preference`, `portal_conn`,
`portal_dark`, `gnome_iface_settings`, `gnome_dark`,
`refresh_for_system_change`, `resolve_with`, and the `main.rs` call
that started the watch. `Palette::theme(dark: bool)` went with them —
it existed to turn a mode into a palette half, and `resolve` now
matches the two concrete modes onto `light()` and `dark()` directly,
which left the helper with only a test calling it and the bin build
seeing dead code. `set_stock_scheme` stays: GTK's own stock variant
should still follow the house colours, and it reaches GObject through
`find_property` and `set_property_from_value`, both `ObjectExt`
methods. The first import sweep took that trait for unused because it
looked only for `connect` calls, and CI said so in two lines.

A stored `"<palette>-system"` id from before this batch still starts
the app: it keeps its palette and lands on the house default's mode,
so an old pref can never fail a launch and never jumps family.
`choice_parsing_covers_legacy_system_and_palettes` pins that
(forest-system → Forest + Dark). B73's trace line used to name the
decider — `(system, asked: portal)` — because the decider was the
interesting part; with every choice concrete there is nothing to name,
so the line is now `kalam theme: <id> -> dark|light` and nothing else.

If kalam ever meets a desktop that does report a preference and the
owner wants it followed, the mode comes back as a visible toggle with
its own unit and its own frame. That is B74's rule wearing different
clothes: no page without a camera, and now no mode without a face.

## B76 — the tick that lagged

Clicking a theme card did everything except one thing: the toast and
the tooltip named the new theme, the page recoloured, and the selected
card's accent ring and tick badge kept the *previous* palette's green
until something else happened — a page switch, a workspace switch, a
focus lost and found. The owner's words were "very small thing but
it's kind of bugging me", with two frames: Forest Dark selected and
correctly green, then Terracotta Dark applied with the ring and tick
still green.

The ring and the badge are not CSS. They are Cairo, drawn in the card's
draw handler from colours read out of hidden probe labels — the
GTK4-safe replacement for the deprecated named-colour lookup, and the
mechanism every drawn widget in the house uses. `probe_color` asked the
label for its computed colour, and GTK validates the style of an
invisible widget lazily: in the very frame a theme swap lands, the
probe is still wearing the old accent. Any later event that forces a
restyle — focus moving, a page rebuilding, the workspace switching —
heals it, which is precisely why the owner's three workarounds all
worked and why the defect looked like a one-change lag rather than a
wrong colour.

The fix reads the token at its source. The stylesheet's `@define-color`
block is generated from the resolved Rust theme, so the theme already
holds the exact value the probe was asking CSS for. `probe_color` now
takes the probe's token class, looks that token up in
`theme::applied_theme()` — the choice `apply_choice` remembered, the
same process-wide record the Settings snapshot reads so a run-only
`KALAM_THEME` cannot make the pane lie — and parses the hex. The probe
label stays in the tree as the carrier of the token's *name*. The
signature did not move, so all eight probe users heal in one stroke:
the picker's ring and tick, the home ribbon, the list glyphs, the
segmented progress bar, the ratings, the selection chips, the timeline,
the search box's background. One token stays on the computed read and
says so in the code: `kalam-ui-token-search-match` is CSS's
`alpha(text, …)` and the theme has no field of its own for it, so there
is nothing at the source to read.

The frames prove the fix changed *when* a colour is right and not *what*
it is. Every published frame that is dense with probe drawing —
allbooks in both modes and in selection, authors in both, home fold,
search, tall, empty, book3 and loading, keys-home, keys-search,
mylibrary-empty — is byte-identical to the previous run. The frames
that moved are the variance families the harness already documents: the
scrollbar-at-rest band across the home and library lights, B22's
real-keystroke frame catching the search popover open and the cover
race differently, and 385 pixels of sub-pixel antialiasing on the
allbooks indexing line, where the text ("20 of 20") and its colour
(±1 on the darkest glyph pixel) are unchanged and the run simply
settled a second faster. What no still frame can show is the lag
itself: a capture happens after settle, when both the old path and the
new one agree. If the owner wants that instrument, it is a two-frame
capture — one in the click's own frame, one after a focus change — and
it needs a card-click action in the harness to drive it.

Still open after B76, in the owner's order: the motion pass — §0's
frozen 120/180 ms durations have never had a unit of their own; then
§50's drag-reorder and column resize; then §54/§55's search states;
then the narrow ~640 face.

## B77 — the switch wears the house

The owner's photograph of the Book files pane carried a red box around
the two toggles and one line: they are GTK's toggles, not the theme's.
He was right in the strictest sense. The house sheet styles switches
through two classes — `kalam-switch`, the 40×22 Material-You pill the
reader wears, and `kalam-ui-switch`, the 40×24 row switch of §§9–10 —
and six constructors never put either class on their widget: the
settings rows (Libraries, Data and export, Book files), Reading's
"ask for an impression", Integrations' not-yet switches, the author
page's follow switch and the PDF reader's cover, grayscale, trim and
paper switches. A bare `GtkSwitch` is Adwaita's to paint, so Adwaita
painted it: the blue checked track in the photograph is stock
`#3584e4`, the one colour in the app that no palette owns.

The sheet had thought about switches exactly once — the focus-ring
group names `switch:focus-visible` — and never given the element a
base paint. The base paint now sits in the coat-off block beside
`button` and `progressbar progress`: track `@kalam_border` at rest and
`@kalam_accent` when checked, knob `@kalam_text` at rest and white when
checked, and a disabled switch dimmed through alpha rather than
pretending to be live. Every declaration that fills a node uses the
`background:` shorthand, for B74's reason: GTK's own sheet paints the
track and the knob with opaque `background-image`s, and a per-property
`background-color` would sit underneath them. The two classed variants
keep their metrics — the class selectors out-rank the element rule,
and where specificity ties, their later position in the sheet wins —
so the reader's 22px white-knob pill is untouched. A future bare
`Switch::new()` now inherits the house instead of leaking stock blue.

The proof needed an instrument the branch did not have. The settings
frames live in two places: a top-level publish loop guarded by
`github.ref == 'refs/heads/main'`, and the branch-dir loop. On this
branch the top-level files have not moved since 8 November, which is
why a first comparison of "old and new" Book files frames compared a
stale file with itself and reported, confidently, no change at all.
The branch-dir loop runs every run and said the truth: the new dark
capture's report arrived while its picture had no `cp` line to travel
by. The matrix gains a plain dark Book files step (the pane had light
and delete-dialog dark but never the dark pane the owner
photographed), both settings slug loops gain its slug, and the
branch-dir publish list gains the pane in both modes.

The frames then say the fix in pixels. Light: the resting track reads
(216,212,206), the border token, with a (28,25,23) text knob; the
checked track (193,68,14), the accent, with a white knob. Dark:
(59,53,49) and (232,221,213) at rest, (212,85,42) and white checked.
Stock-blue pixels in both frames: zero. A sweep of all thirty-eight
branch frames for the stock blue finds it in exactly four — the all
books grid in three states and the tall library — where it is a
seeded cover's own blue field at the same coordinates in every frame,
cover art rather than chrome.

Still open after B77, in the owner's order: the motion pass — §0's
frozen 120/180 ms durations have never had a unit of their own; then
§50's drag-reorder and column resize; then §54/§55's search states;
then the narrow ~640 face.

## B78 — the motion pass, stylesheet half

§0 froze one motion in B69: 120 ms ease-out on colour and opacity, 180 ms
for the fold cue, nothing scales, nothing loops, all of it standing still
under Reduce motion. It had never had a unit of its own, and an unmeasured
rule drifts. Thirty-four `transition:` declarations carried five durations
between them — thirty-one steps at 120 ms, twenty-four at 150, four at 180,
one at 200, one at 130 — and three easings, bare `ease` where the spec says
`ease-out` and `ease-in-out` on two bubble rules. Three hover cues scaled:
the library card's play button popped from `scale(0.8)` to `scale(1)` as the
card was hovered, the annotation colour dots grew to 1.22, the bubble bar's
inactive circle to 1.06. Three declarations said `transition: all`, which is
the shape that escapes a vocabulary entirely, because `all` also animates
padding, radius and font-weight — none of them §0's to move.

Every colour and opacity step is now 120 ms ease-out, and the fold cue keeps
the only 180 ms in the file. The three scales are gone rather than re-timed:
the play button reveals on an opacity fade alone, and the two circles warm
their border, which was the half of each cue that read anyway. The three
`all`s name their properties. One cost is worth stating plainly:
`.k-bubble-pill-active` also faded its `box-shadow` on hover, and a shadow is
neither colour nor opacity as GTK's parser treats them, so it now steps
instead of fading over 180 ms. That is §0's vocabulary deciding, on the hover
state of a bubble pill.

The reader's search shell turned out to be a `gtk::Revealer` wearing a CSS
`transition: all 200ms ease`. A revealer's motion is its own SlideDown, timed
in Rust; the shell never changes a colour or an opacity, so that rule animated
nothing at all while promising exactly what §0 forbids. It is deleted rather
than re-timed, and the class stays on the widget carrying no paint. Reading it
led to the one Rust change in this batch: the EPUB reader's shell set no
duration and so ran on GTK's own 250 ms default, thirty milliseconds off the
PDF reader's identical shell — a duration nobody had ever chosen. Both are
220 ms now, which is §9's reveal.

The freeze is two scanners and four tests, in the shape the file already uses
for its ratchets. `css_transitions` walks `;`/`{`/`}` fragments rather than
lines, so a declaration wrapped over two lines is read whole; a scanner that
saw only the first half would silently pass whatever the second half said, and
the two wrapped declarations this batch briefly had are the reason that is not
hypothetical. The ratchet carries a floor of thirty declarations for the
usual reason — an empty list satisfies every assertion below it while checking
nothing. `stylesheet_scales_nothing` fails on `transform: …scale…` and leaves
the author page's static `translateY(-60px)` alone, because a lift into the
back-pill band is placement, not motion, and GTK4 clamps away the negative
margin that would otherwise do it. `stylesheet_loops_nothing` counts
`animation` and `@keyframes` after comment stripping. And
`reduce_motion_stops_every_transition_the_sheet_declares` holds the two layers
in appearance.rs: the setting, and the one-rule provider installed for the
display so a window opened later inherits it (B37). The app's only `animation:`
declaration is that kill sheet switching animations off.

One trap, recorded because it was nearly a silent one: the patch script wrote
`§` as a lone `0xa7` byte instead of UTF-8 `0xc2 0xa7`. GTK's parser might
have shrugged, but `read_to_string` in these very tests would have failed on
the file they exist to police, and the failure would have looked like a
missing stylesheet rather than an encoding. The file is decoded before it is
committed now.

Out of scope deliberately: the readers' revealer and panel durations. §9
numbers those separately — 220 ms slide ease-out to reveal, 180 to 220 ease-in
to hide, 300 ms grace before hiding, 250 ms hover delay before revealing, a
fade instead of a slide when reduced motion is on — and they live in Rust, not
in the sheet. The census for that unit: eleven 220s, two 180s, two 250s and
forty-five `transition_type` sites.

Still open after B78, in the owner's order: the readers' motion (§9's numbers,
in Rust); then §50's drag-reorder and column resize; then §54/§55's search
states; then the narrow ~640 face.
