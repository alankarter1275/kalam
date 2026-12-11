# Toolkit evaluation: gpui against the relm4/GTK stack we ship

> **Status:** settled 2026-10-29, raised by the owner right after B71 closed
> §50's list view. The question: would moving kalam's view layer from relm4
> over GTK4 to gpui — Zed's framework, pure Rust rather than a wrapper around
> C — fix the pains we hit building custom widgets, and is it better for this
> project? The verdict: **no, not now; stay on relm4/GTK4 and watch gpui from
> afar**, with the triggers that reopen the question listed at the end. This
> file exists so future-us re-litigates from evidence, not from memory or from
> gossip, which around gpui runs about a year stale in both directions.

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
