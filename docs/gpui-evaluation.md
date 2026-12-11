# Toolkit evaluation: gpui against the relm4/GTK stack we ship

> **Status:** settled 2026-10-29, raised by the owner right after B71 closed
> §50's list view. The question: would moving kalam's view layer from relm4
> over GTK4 to gpui — Zed's framework, pure Rust rather than a wrapper around
> C — fix the pains we hit building custom widgets, and is it better for this
> project? The verdict: **no, not now; stay on relm4/GTK4 and watch gpui from
> afar**, with the triggers that reopen the question listed at the end. This
> file exists so future-us re-litigates from evidence, not from memory or from
> gossip, which around gpui runs about a year stale in both directions.
> Re-checked against gpui 0.3.0 in the addendum at the foot: two of the five
> reopen triggers have moved, and the verdict stands on narrower ground.
> The standing re-check plan agreed with the owner lives in "The watch
> contract" below it.

## What our pains actually were

Seventy build cycles of custom-widget work sort into four buckets, and only
one of them belongs to the wrapper. The first is the styling tax: the CSS
subset and the box model — `min-height` measuring the content box so padding
rides on top, a bare label inside a horizontal box ignoring its size request,
a non-expanding child taking its natural width and moving every column after
it, `max-width` refused outright. That tax is what any opinionated toolkit
charges for dressing a bespoke design system in its own styling language; it
is not a GTK defect and it does not refund on migration. The second is
environment gaps: CI's icon theme never inking `view-column-symbolic`,
headless sway parking the UI thread when a popover rises before the toplevel's
first commit, focus-visible rings standing where no mouse would put them. The
third, the only relm4-shaped one, is API gaps — `Sender` without
`send_after` — and the house pattern (`glib::timeout_add_local_once`, the same
shape the reader's proof popovers use) closed it. The fourth was our own
harness: the `set -u` abort that spent four runs failing smoke jobs at their
first step while we re-measured a stale black PNG. A migration refunds none of
these. It resets the ledger to zero and hands us a new, longer list of
unknowns, and the ledger we already paid is written down, measured in pixels,
in `docs/build-decisions.md`.

## What gpui actually is, as of October 2026

The official crates.io release is 0.2.2 of 2025-10-22 and has not moved
since, while real development lives inside the Zed monorepo under an explicit
pre-1.0 policy of breaking changes between versions and no published
changelog; Zed stated that 2026 is for business-relevant work and
community-facing gpui work is deprioritized, which is why outside consumers
ride git pins, snapshot republications such as `gpui-pre`, or the community
fork `gpui-ce`. The crate itself is Apache-2.0, but it is low-level elements
only — styled divs, `uniform_list` virtualization, text layout — while Zed's
widget kit and its editor are GPL-3.0-or-later, unpublished, and welded to
Zed's project model. The editor everyone cites is therefore not in the crate;
you get the primitives and rebuild the editor yourself. On Linux, text shapes
through cosmic-text rather than Pango; released gpui exposes no accessibility
tree at all (AccessKit plumbing landed on main in 2026, is in no release, and
Zed itself currently opts out); BiDi caret and selection geometry inside
reordered runs is known broken; Wayland edge cases — fractional scaling,
clipboard — remain unresolved and Linux text quality is the loudest standing
complaint; and a headless Linux build without the wayland/x11 features gets a
no-op text system and no windows.

## Pain by pain, and the two that settle it

Concede the real win: styling as code and explicit layout dissolve the first
bucket's CSS-subset half and replace its box-model half with something
predictable. The second bucket partly flips into a plus — gpui has no system
icon theme at all, so CI would be deterministic — at the price of shipping
every glyph ourselves, which we already partly do. But the trade that decides
it is our proof pipeline: sway plus cairo plus grim frames, pixel probes,
MIN_SETTLE contracts and navigation proofs are the most valuable asset this
branch owns, and gpui's weakest ground is exactly Linux text and headless
Linux; we would be rebuilding our best asset on our least certain territory.
And two facts settle the question outright for a reading app. Accessibility:
GTK gives us AT-SPI today, released gpui gives us nothing, and kalam is an
app people read with. Shaping: Pango and HarfBuzz are the stack to trust with
Indic conjuncts and BiDi — the owner sits in West Bengal and the app is named
kalam — against a text system two years old with known broken caret geometry
in reordered runs. The "pure Rust versus C wrapper" framing inverts on
inspection: GTK being old C is precisely why IME, Wayland protocols,
fontconfig and printing are solved problems, and relm4 is safe Rust standing
on that decade of edge cases, while gpui re-earns them with a team whose
stated priority is Zed itself.

What gpui would give that we would actually feel — GPU rendering at 120 fps,
virtualized uniform lists — answers a pain we do not have: GTK's ListView and
GridView already virtualize, and our settled frames arrive in eight seconds.

## The verdict, and what reopens it

Stay on relm4/GTK4. Watch gpui. Reopen when: a gpui release train exists
outside the monorepo with a changelog and a stability promise; Linux text
reaches parity and the Wayland edge cases close; accessibility ships in a
released version; kalam's centre of gravity moves to an editor-grade
annotation surface where GtkSourceView and TextView genuinely fight us — and
even then evaluate gtksource5 before any toolkit migration; or a need appears
for 120 fps custom rendering that cairo cannot give, cover-flow-class motion
rather than scrolls we already settle in eight seconds.

If a migration ever does happen, note the asymmetry that makes this
evaluation cheap to repeat and the migration expensive: the design system's
tokens and measures, the proof culture, and this decision ledger all survive
any toolkit, while every GTK CSS rule, every widget subclass and the harness's
sway-and-cairo assumptions die with this one. Portable knowledge, disposable
code.

One thread left open from the conversation: which itch started the question —
the widget fights or editor plans — was never answered. If it is the editor,
that evaluation is its own unit (gtksource5 against a custom Pango layout) and
not a toolkit migration.

## Addendum: gpui 0.3.0, checked at the tag (published 2026-12-09)

The owner pointed at the December release and asked whether the verdict
moves. It was checked at the tag and at the crates.io record, not at the
landing page, because the landing page and the tag disagree in two places
worth knowing about. What landed is real: gpui now has its own home at
zed-industries/gpui with its own `v0.3.0` tag; crates.io shows 0.3.0 published
2026-12-09, Apache-2.0, edition 2024; the crate family is split (gpui,
gpui_platform, per-OS platform crates, gpui_renderer_wgpu and _d3d11,
gpui_scheduler and friends); there is a docs site at gpui.rs with per-platform
pages and an accessibility page; there is a RELEASE_NOTES.md with a written
entry discipline in which breaking changes must say how to migrate; and the
awesome-gpui list now carries a spread of real applications — Cap, Quiet.md,
Sonora, DBDelve, GitComet, Delta, OpenLogi — beside Zed itself, so the October
line about single-vendor evidence is superseded and should be read as of its
date.

Two of the five reopen triggers moved. The release train outside the monorepo
now exists in form, with two honest caveats: one tag has left the new home so
a train still needs a second departure, and the 0.3.0 cut left its entries
standing under "Unreleased" instead of a renamed version section, with no
GitHub release object beside the tag — the notes file is, for now, the whole
changelog. The README at the tag still says pre-1.0, breaking changes
expected, no MSRV guarantee; that is the same honesty relm4 offers, except
that under relm4 sits GTK's stable C ABI and under gpui sits gpui. And
accessibility now ships as plumbing: at the tag, accesskit is a dependency of
gpui core and accesskit_unix rides behind the Linux wayland and x11 features,
with the element-level API (role, aria_label, tab_stop) documented. What does
not ship is coverage — Zed itself was opting out in October and component aria
work lay ahead — so a kalam on gpui would author its own roles exactly as a
kalam on GTK authors its own labels; the difference is that GTK hands over the
bus and its own widgets' coverage for free, while gpui hands over the bus
plumbing only.

Three triggers did not move, and they are the ones that carry the decision.
Linux text still shapes through cosmic-text — 0.19, sitting inside
gpui_renderer_wgpu at the tag, because the extraction into a standalone text
crate that would give headless Linux text without a GPU renderer had not
landed by 0.3.0 — so the no-op-text-system trap and the standing Linux
text-quality complaint are both released reality, and nothing in the tag's
fixed-entries touches the reordered-run BiDi caret geometry. The editor and
the widget kit remain GPL inside the Zed monorepo, unpublished. And our proof
pipeline still has no counterpart here: sway plus cairo plus grim pixel frames
against a stack whose headless story wants wgpu or their test harness, on the
least-proven ground we have ever surveyed, for the price of seventy cycles of
measured GTK knowledge dying with the migration.

So the verdict stands, on narrower ground: stay on relm4/GTK4 this cycle. Of
the five triggers, two moved in form and plumbing, three did not, and the two
that decide it for a reading app — shaping parity for Indic and BiDi text, and
the proof-pipeline rebuild — are precisely the two the release did not touch.
Two consequences for the watch itself. Re-checking gpui is now an hour of
reading a tag, a notes file and a docs page rather than a research project, so
this addendum is the shape future re-checks should take; and if either
product-side trigger trips — the editor-grade turn or a 120 fps need — the
spike, one kalam page in a scratch crate on 0.3.0, graduates from curiosity to
first step.

### Sources for the addendum

- The standalone repository and the v0.3.0 tag:
  https://github.com/zed-industries/gpui
- The crates.io record for 0.3.0 (published 2026-12-09, Apache-2.0):
  https://crates.io/crates/gpui
- The docs site, including the accessibility page:
  https://gpui.rs/ and https://gpui.rs/docs/app/accessibility/
- The release-notes discipline, read at the tag:
  https://github.com/zed-industries/gpui/blob/v0.3.0/RELEASE_NOTES.md
- The application list:
  https://github.com/zed-industries/awesome-gpui
- The flagship widget kit's record (0.13.0 of 2026-12-07, defaulting to the
  gpui-pre snapshot rather than the official crate):
  https://crates.io/crates/gpui-component
- gpui's reverse dependencies (=0.3.0 pins appearing within days of the cut,
  beside a long tail still on ^0.2.x):
  https://crates.io/crates/gpui/reverse_dependencies

## The watch contract

The owner's standing instruction after the 0.3.0 addendum: once gpui becomes
stable — months or a year out — check again whether migrating is the better
call then. This section turns "stable" into observable tests so the re-check
is a measurement rather than a mood, and "check again" into a cadence rather
than a memory.

**Skim, per tag.** Every new tag on zed-industries/gpui earns one hour of
reading: whether the release-notes section was renamed at the cut and what it
carries; how many crates on crates.io have republished against the new major,
which the reverse-dependencies page shows at a glance; and whether
gpui-component and the icon and bridge crates followed on the official crate
rather than on a snapshot republication. Findings land as a dated paragraph in
the addendum above. Nothing about gpui lives in chat memory.

**Re-evaluate, at the first of these.** A 1.0 tag, or a written stability
promise short of one — a semver guarantee, an MSRV policy, an LTS branch. Or
twelve months from the 0.3.0 cut, around December 2027, provided at least
three releases have left the standalone home by then; a train that has
departed once in a year is not yet a train.

**What "stable" must carry for the answer to be migrate-then.** The proven
cadence above. The ecosystem on the then-current major — at 0.3.0 the flagship
kit's newest release predates the official crate by two days and defaults to
the gpui-pre snapshot, and a kit riding a snapshot is a churn tax wearing an
ecosystem's coat. The standalone text crate released, so headless Linux has
text without the GPU renderer, plus our own probe measuring Indic and BiDi
shaping against Pango on identical strings, because for this app shaping is
the product and parity is a measurement, not a reputation. Accessibility grown
past plumbing: Zed no longer opting out, and the kits' own components carrying
roles and labels. And no product-side trigger fired meanwhile in a way that
would make migration urgent rather than chosen — urgency is how rewrites get
written at night.

**First step when any of it trips.** The spike: kalam's all-books list with
its columns menu — the face with the most measured knowledge behind it — in a
scratch crate outside this repository, on the then-current tag, ending in one
sway frame through our own grim-and-pixel-probe harness, so the new stack is
judged by the old stack's standards. If the frame measures and the ledger
still says migrate, the migration enters the backlog as scoped B-numbered
units with their own photographs, never as a rewrite.

**What the ecosystem changes meanwhile, honestly recorded.** It lowers the
floor of any future migration: commodity controls — inputs, tables, docks,
charts — now have an Apache-2.0 kit past a million downloads, and 0.3.0 drew
exact-pin adopters within days of publication. It does not shrink the ledger,
because the seventy cycles live in the bespoke faces — cover cards, progress
cells, the columns menu, the bulk bar — which no kit on any toolkit writes for
us. And the kit's own look is not §0: theming someone else's sixty components
into Playfair and terracotta is its own project, and belongs in the spike's
estimate if the spike ever runs.

## Addendum 2: the question behind the question — look and motion

After the watch contract the owner said the plain thing: they never chose GTK
knowingly. The project began vibe-coded, the stack was whatever was suggested
when they said "Linux only", and what they actually dislike is the GNOME look.
That separates two things this file had been blurring. The GNOME feel is
libadwaita's house style, not GTK4's: GTK4 is the toolbox of controls and
drawing, libadwaita is GNOME's own look laid over it, and relm4 is only the
wiring between buttons and code, silent on appearance. The seventy cycles were
not a fight with GTK; they were surgery removing a house style we never
wanted, worn over §0 from day one. The measured frames — terracotta wall,
Playfair header, the 300-wide columns menu — are the proof the surgery worked:
kalam on GTK4 does not look like GNOME.

What gpui genuinely owns on this axis is two things. It carries no house style
at all, so nothing must be removed and every app's design stands alone, which
is most of what reads as "clean" in the applications the owner admired. And it
draws every frame on the GPU the way a game does, so motion is cheap and
everywhere; the fluidity is architectural, not decorative. GTK4 can move — its
frame clock and CSS transitions are real — but every motion is hand-made, and
§0's frozen 120/180 ms durations have never been given a unit of their own.
The honest reading: the remaining distance between kalam and the apps the
owner envies is a motion pass, not a toolkit.

The counterfactual, answered frankly: at the project's start gpui was further
from ready than it is today — Linux support younger, no crates.io release
until October 2025, no accessibility at all — so for a Linux-only reading app
the suggested stack was the defensible default, and the one early misfit was
pairing a bespoke design system with somebody else's house style. gpui would
not clearly have been better then. It is better at exactly the two things
named above, and the first of those we have already paid for and won.

Recorded candidate unit, for the owner to order: a motion pass on GTK4 —
view-switch and menu transitions, hover and press response at §0's durations —
priced against the watch contract's spike and preferred until the contract's
triggers trip.

## Sources, checked 2026-10-29

- Ecosystem state report on gpui (release stall, license split, AccessKit,
  RTL, widget layer):
  https://github.com/GoldStrikeArch/rust-gui-desktop-ecosystem-state/blob/main/report/03-gpui.md
- gpui history and the 2026 deprioritization:
  https://github.com/intendednull/buiy/blob/main/docs/prior-art/gpui/history.md
- gpui distribution and governance, platform matrix:
  https://github.com/intendednull/buiy/blob/main/docs/prior-art/gpui/distribution-and-governance.md
- Community notes on the crates.io stall and the fork landscape:
  https://64p.org/notes/gpui.html
- Headless Linux without the wayland/x11 features (no-op text system):
  https://github.com/anaremore/lines/pull/171
