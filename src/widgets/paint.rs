//! Small Cairo helpers shared by the custom-drawn components.
//!
//! Colours still come from CSS, but not through `StyleContext`: GTK has
//! deprecated its named-colour lookup and this workspace builds with
//! warnings denied. A hidden label carrying a token class is the GTK4-safe
//! probe, and [`probe_color`] turns that class back into the house token
//! it names — read from the applied Rust theme, which is the source the
//! stylesheet's `@define-color`s are generated from (B76). Probes whose
//! class is not a theme token (the editor's diff colours) still fall back
//! to the label's computed foreground, the mechanism `charts.rs` uses.

use gtk::prelude::*;

/// Build an invisible label whose foreground colour resolves a CSS token.
/// The caller must put the probe in the same widget tree as the drawing it
/// feeds; otherwise GTK has no reason to style it.
pub fn color_probe(css_class: &str) -> gtk::Label {
    let probe = gtk::Label::new(None);
    probe.add_css_class(css_class);
    probe.set_visible(false);
    probe
}

/// Read a probe's token colour from the applied theme, not from the
/// label's computed CSS. GTK recomputes an invisible widget's style
/// lazily, so a probe read in the same frame as a theme swap returns
/// the *previous* palette's colour: the Appearance picker's ring and
/// tick kept the old accent until the next focus change or page
/// rebuild restyled the probe (B76, the owner's tick that lagged).
/// The CSS tokens are generated from this same Rust theme, so reading
/// the theme reads the token's definition at the source, fresh in the
/// very frame the swap lands. The probe stays in the tree as the
/// carrier of the token's name; an unrecognised class falls back to
/// the old computed read rather than failing silent.
pub fn probe_color(probe: &gtk::Label) -> gtk::gdk::RGBA {
    let theme = crate::theme::applied_theme();
    // `kalam-ui-token-search-match` is deliberately absent: CSS defines it
    // as `alpha(text, …)` and the theme has no field of its own for it, so
    // it stays on the computed read below.
    let tokens: [(&str, &'static str); 6] = [
        ("kalam-ui-token-accent", theme.accent),
        ("kalam-ui-token-accent-fill", theme.accent_fill),
        ("kalam-ui-token-text-dim", theme.text_dim),
        ("kalam-ui-token-border", theme.border),
        ("kalam-ui-token-text", theme.text),
        ("kalam-ui-token-bg", theme.bg),
    ];
    tokens
        .into_iter()
        .find(|(class, _)| probe.has_css_class(class))
        .map_or_else(|| probe.color(), |(_, hex)| rgba(hex))
}

/// Parse a house `#rrggbb` hex at full alpha.
fn rgba(hex: &str) -> gtk::gdk::RGBA {
    let b = hex.trim_start_matches('#');
    let ch = |i: usize| u8::from_str_radix(&b[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
    gtk::gdk::RGBA::new(ch(0), ch(2), ch(4), 1.0)
}

/// Set a Cairo source from a GDK colour, replacing its alpha.
pub fn set_source(cr: &gtk::cairo::Context, colour: gtk::gdk::RGBA, alpha: f64) {
    cr.set_source_rgba(
        colour.red() as f64,
        colour.green() as f64,
        colour.blue() as f64,
        alpha.clamp(0.0, 1.0),
    );
}

/// Add a rounded-rectangle path. Negative dimensions are clamped away so a
/// draw callback during an intermediate tiny allocation cannot hand Cairo an
/// inverted rectangle.
pub fn rounded_rect(
    cr: &gtk::cairo::Context,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
) {
    let width = width.max(0.0);
    let height = height.max(0.0);
    if width == 0.0 || height == 0.0 {
        return;
    }
    let radius = radius.clamp(0.0, width.min(height) / 2.0);
    let right = x + width;
    let bottom = y + height;

    cr.new_sub_path();
    cr.arc(
        right - radius,
        y + radius,
        radius,
        -std::f64::consts::FRAC_PI_2,
        0.0,
    );
    cr.arc(
        right - radius,
        bottom - radius,
        radius,
        0.0,
        std::f64::consts::FRAC_PI_2,
    );
    cr.arc(
        x + radius,
        bottom - radius,
        radius,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + radius,
        y + radius,
        radius,
        std::f64::consts::PI,
        std::f64::consts::PI * 1.5,
    );
    cr.close_path();
}
