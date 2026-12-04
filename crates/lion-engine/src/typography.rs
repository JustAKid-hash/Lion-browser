//! Shared typographic helpers for the hand-built pages.
//!
//! Once the layout engine lands (M3) documents stop being positioned by hand.
//! Until then these helpers keep the two placeholder pages honest about sizes,
//! baselines and spacing instead of scattering magic numbers.

use lion_paint::{Color, DisplayList, Item, TextStyle};

pub fn text(size: f32, color: Color) -> TextStyle {
    TextStyle::new(size, color)
}

pub fn mono(size: f32, color: Color) -> TextStyle {
    TextStyle::new(size, color).mono()
}

pub fn semibold(style: TextStyle) -> TextStyle {
    style.weight(600)
}

pub fn bold(style: TextStyle) -> TextStyle {
    style.weight(700)
}

/// Rough advance width for a monospaced line, used to right-align labels
/// before we have real text measurement.
pub fn mono_width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.60
}

/// Rough advance width for proportional text. Only used by placeholder pages,
/// which are laid out before the real shaper exists (M3).
pub fn approx_width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.52
}

/// Greedy word wrap by measured width, returning lines. Placeholder only.
pub fn wrap_words(text: &str, max_width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if approx_width(&candidate, size) > max_width && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Draws a section label in mono caps, followed by a hairline.
pub fn section_label(
    list: &mut DisplayList,
    x: f32,
    baseline: f32,
    width: f32,
    label: &str,
    accent: Color,
    line: Color,
) -> f32 {
    list.push(Item::text(x, baseline, label, mono(10.0, accent)));
    list.push(Item::hairline(x, x + width, baseline + 10.0, line));
    baseline + 10.0
}

/// The window width the hand-built pages are designed for.
pub const DESIGN_WIDTH: f32 = 1440.0;

/// The widest a text column grows, in design pixels.
pub const MAX_CONTENT_WIDTH: f32 = 1040.0;

/// How much a page grows relative to its design, given a window width.
///
/// A browser normally shows more of a page when the window grows. Lion's
/// hand-built pages are single compositions, so they grow with the window
/// instead: type, spacing and panels all scale together and the column stays
/// centred. Growth is damped and clamped so an ultrawide monitor does not turn
/// the page into a billboard, and narrow windows keep the design size.
pub fn page_scale(width: f32) -> f32 {
    let growth = 1.0 + (width / DESIGN_WIDTH - 1.0) * 0.6;
    growth.clamp(1.0, 1.5)
}

/// Horizontal framing for a page: symmetric gutters and a readable column.
///
/// Returns `(gutter, content_width)`. Once the window is wider than the
/// measure, the column is centred rather than pinned to the left edge.
pub fn frame(width: f32) -> (f32, f32) {
    let w = width.max(360.0);
    let base = if w < 640.0 {
        24.0
    } else if w < 1100.0 {
        48.0
    } else {
        80.0
    };
    let content_w = (w - base * 2.0).min(MAX_CONTENT_WIDTH);
    let gutter = ((w - content_w) / 2.0).max(base);
    (gutter, content_w)
}
