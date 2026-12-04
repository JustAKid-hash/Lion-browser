//! The page Lion shows before it has a transport.
//!
//! Instead of a blank rectangle or a fake "loading" spinner, an address that
//! cannot be fetched yet explains exactly what is missing and what M1 adds.

use lion_paint::{DisplayList, Item, Radius, Rect, Size};

use crate::theme::Palette;
use crate::typography::{approx_width, bold, frame, mono, mono_width, text, wrap_words};

const NEXT_STEPS: [&str; 4] = [
    "LIONCA issues a root and a leaf certificate",
    "liond listens on 5466 and answers HELLO",
    "the 101 upgrade hands the socket to TLS 1.3",
    "the display list is painted from real bytes",
];

pub fn build(size: Size, c: &Palette, url: &str, title: &str, body: &str) -> DisplayList {
    let w = size.w.max(360.0);
    let h = size.h.max(420.0);
    let (gutter, content_w) = frame(w);
    let mut list = DisplayList::new(Size::new(w, h), c.bg);

    let narrow = content_w < 620.0;
    let headline = if narrow { 30.0 } else { 40.0 };

    // --- Eyebrow -----------------------------------------------------------
    let eyebrow_y = 62.0;
    list.push(Item::text(
        gutter,
        eyebrow_y,
        "LION/1.0",
        mono(10.0, c.accent),
    ));
    let mut x = gutter + mono_width("LION/1.0", 10.0) + 14.0;
    list.push(Item::fill(
        Rect::new(x, eyebrow_y - 3.0, 3.0, 3.0),
        c.danger,
    ));
    x += 14.0;
    list.push(Item::text(
        x,
        eyebrow_y,
        "M0 · NO TRANSPORT YET",
        mono(10.0, c.faint),
    ));

    // --- Title -------------------------------------------------------------
    let head_top = eyebrow_y + 30.0;
    list.push(Item::fill(Rect::new(gutter, head_top, 34.0, 3.0), c.accent));
    let title_baseline = head_top + 32.0 + headline * 0.80;
    list.push(Item::text(
        gutter,
        title_baseline,
        title,
        bold(text(headline, c.text)),
    ));

    // --- Address chip ------------------------------------------------------
    let chip_top = title_baseline + 22.0;
    let shown_url = truncate(url, mono(12.0, c.accent).size, content_w - 26.0);
    let chip_w = (mono_width(&shown_url, 12.0) + 26.0).min(content_w);
    list.push(Item::panel(
        Rect::new(gutter, chip_top, chip_w, 32.0),
        c.surface,
        Radius::all(7.0),
        Some(lion_paint::Border::new(1.0, c.line)),
        None,
    ));
    list.push(Item::text(
        gutter + 13.0,
        chip_top + 21.0,
        shown_url,
        mono(12.0, c.accent),
    ));

    // --- Body --------------------------------------------------------------
    let mut y = chip_top + 32.0 + 34.0;
    for line in wrap_words(body, content_w.min(680.0), 15.5) {
        list.push(Item::text(
            gutter,
            y,
            line,
            text(15.5, c.text.with_alpha(0.80)),
        ));
        y += 24.0;
    }

    // --- Next steps --------------------------------------------------------
    y += 18.0;
    list.push(Item::text(gutter, y, "WHAT M1 ADDS", mono(9.5, c.faint)));
    list.push(Item::hairline(gutter, gutter + content_w, y + 10.0, c.line));
    y += 36.0;
    for (i, step) in NEXT_STEPS.iter().enumerate() {
        list.push(Item::text(
            gutter,
            y,
            format!("{:02}", i + 1),
            mono(10.0, c.faint),
        ));
        let text_x = gutter + 42.0;
        for line in wrap_words(step, content_w - 42.0, 13.5) {
            list.push(Item::text(text_x, y, line, text(13.5, c.text)));
            y += 20.0;
        }
        y += 10.0;
    }

    // --- Footer ------------------------------------------------------------
    let footer_baseline = (y + 22.0).max(h - 30.0);
    list.push(Item::text(
        gutter,
        footer_baseline,
        "nothing was fetched · this page was built locally",
        mono(10.0, c.faint),
    ));
    list.ensure_height(footer_baseline + 28.0);
    list
}

fn truncate(text: &str, size: f32, max_width: f32) -> String {
    if approx_width(text, size) <= max_width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push('…');
        if approx_width(&candidate, size) > max_width {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::DARK;

    #[test]
    fn shows_the_requested_address() {
        let list = build(
            Size::new(1200.0, 800.0),
            &DARK,
            "lion://example.lion/a/very/long/path",
            "Not connected yet",
            "Lion cannot fetch anything yet.",
        );
        let joined: String = list
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("example.lion"));
        assert!(joined.contains("WHAT M1 ADDS"));
    }

    #[test]
    fn long_urls_are_truncated_inside_the_page() {
        let long = format!("lion://x.lion/{}", "a".repeat(400));
        let list = build(Size::new(800.0, 600.0), &DARK, &long, "Nope", "body");
        for item in &list.items {
            if let Item::Text {
                origin,
                text,
                style,
            } = item
            {
                assert!(
                    origin.x + approx_width(text, style.size) <= list.size.w + 1.0,
                    "text {text:?} overflows"
                );
            }
        }
    }
}
