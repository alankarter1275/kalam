//! Filter chips, key chips and count badges (design-system §§10, 13, 17).

use gtk::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipSize {
    Standard,
    Search,
}

/// A toggleable filter chip. GTK's checked state carries the selection, so
/// keyboard and assistive-technology behaviour come from the toolkit.
pub fn filter_chip(
    label: &str,
    active: bool,
    size: ChipSize,
    on_toggled: impl Fn(bool) + 'static,
) -> gtk::ToggleButton {
    // A trailing " ×" in the label becomes a drawn symbolic icon:
    // a text glyph wearing an icon's clothes is a defect (§0).
    let (text, closable) = match label.strip_suffix(" ×") {
        Some(t) => (t.to_string(), true),
        None => (label.to_string(), false),
    };
    let chip = gtk::ToggleButton::new();
    chip.add_css_class("kalam-ui-chip");
    if closable {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let lbl = gtk::Label::new(Some(&text));
        row.append(&lbl);
        let x = gtk::Image::from_icon_name("window-close-symbolic");
        x.set_pixel_size(10);
        row.append(&x);
        chip.set_child(Some(&row));
        chip.set_tooltip_text(Some(&format!("Remove the {text} filter")));
    } else {
        chip.set_label(&text);
    }
    if size == ChipSize::Search {
        chip.add_css_class("search");
    }
    chip.set_active(active);
    chip.connect_toggled(move |chip| on_toggled(chip.is_active()));
    chip
}

/// A non-interactive chip used for tags and metadata.
pub fn chip_label(label: &str, active: bool) -> gtk::Label {
    let chip = gtk::Label::new(Some(label));
    chip.add_css_class("kalam-ui-chip-label");
    if active {
        chip.add_css_class("active");
    }
    // Content-sized: without this the label fills its parent and the pill
    // background stretches with it (seen in the §7.4 gallery captures).
    chip.set_halign(gtk::Align::Start);
    chip.set_valign(gtk::Align::Center);
    chip
}

/// A keyboard-shortcut chip; `recording` is the capture-in-progress state.
pub fn key_chip(label: &str, recording: bool) -> gtk::Label {
    let chip = gtk::Label::new(Some(label));
    chip.add_css_class("kalam-ui-key-chip");
    if recording {
        chip.add_css_class("recording");
    }
    chip.set_halign(gtk::Align::Start);
    chip.set_valign(gtk::Align::Center);
    chip
}

/// The small outlined accent count used by menus and drag ghosts.
pub fn count_badge(count: usize) -> gtk::Label {
    let badge = gtk::Label::new(Some(&count.to_string()));
    badge.add_css_class("kalam-ui-count-badge");
    badge.set_halign(gtk::Align::Start);
    badge.set_valign(gtk::Align::Center);
    badge
}
