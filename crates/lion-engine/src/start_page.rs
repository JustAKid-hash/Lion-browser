//! Lion's start page.
//!
//! It is deliberately a real page built from the same display list a document
//! will use in M3: a hero, a spec strip, a short index. Nothing here is a
//! screenshot or a bundled image, so it scales with the window and will keep
//! working when the layout engine replaces this hand placement.

use lion_paint::{DisplayList, Item, Rect, Size};

use crate::theme::Palette;
use crate::typography::{
    approx_width, bold, frame, mono, mono_width, section_label, semibold, text, wrap_words,
};

struct Spec {
    label: &'static str,
    value: &'static str,
    detail: &'static str,
}

const SPECS: [Spec; 4] = [
    Spec {
        label: "PROTOCOL",
        value: "LION/1.0",
        detail: "hello · 101 · tls 1.3",
    },
    Spec {
        label: "NAMES",
        value: "LIONDNS",
        detail: "signed .lion zone",
    },
    Spec {
        label: "TRUST",
        value: "LIONCA R1",
        detail: "ed25519 · key pinned",
    },
    Spec {
        label: "PORT",
        value: "5466",
        detail: "tcp · clear until 101",
    },
];

const ENTRIES: [(&str, &str); 3] = [
    (
        "Register a domain",
        "claim yourname.lion with a keypair and a challenge record",
    ),
    (
        "Browse the network",
        "search.lion indexes only what lives on this network",
    ),
    (
        "Build a site",
        "html, lioncss, lua and node backends, served by liond",
    ),
];

pub fn build(size: Size, c: &Palette) -> DisplayList {
    let w = size.w.max(360.0);
    let h = size.h.max(420.0);
    let (gutter, content_w) = frame(w);
    let mut list = DisplayList::new(Size::new(w, h), c.bg);

    let narrow = content_w < 620.0;
    let headline = if narrow {
        38.0
    } else if content_w < 900.0 {
        52.0
    } else {
        62.0
    };
    let head_lh = headline * 1.04;

    // --- Eyebrow -----------------------------------------------------------
    let eyebrow_y = 62.0;
    let brand = "LION/1.0";
    list.push(Item::text(gutter, eyebrow_y, brand, mono(10.0, c.accent)));
    let mut x = gutter + mono_width(brand, 10.0) + 14.0;
    list.push(Item::fill(Rect::new(x, eyebrow_y - 3.0, 3.0, 3.0), c.faint));
    x += 14.0;
    list.push(Item::text(
        x,
        eyebrow_y,
        "PORT 5466   ·   TLS 1.3   ·   LIONCA R1",
        mono(10.0, c.muted),
    ));

    // --- Hero --------------------------------------------------------------
    let head_top = eyebrow_y + 30.0;
    list.push(Item::fill(Rect::new(gutter, head_top, 34.0, 3.0), c.accent));

    let mut line_top = head_top + 32.0;
    let baseline = line_top + headline * 0.80;
    list.push(Item::text(
        gutter,
        baseline,
        "The web,",
        bold(text(headline, c.text)),
    ));
    line_top += head_lh;
    list.push(Item::text(
        gutter,
        line_top + headline * 0.80,
        "rebuilt.",
        bold(text(headline, c.text)),
    ));

    let tag_top = line_top + head_lh + 20.0;
    let body = text(16.5, c.text.with_alpha(0.80));
    let tagline = "A browser, protocol, name service and certificate authority that belong to the Lion network — and to you.";
    let mut baseline = tag_top + 16.0;
    for line in wrap_words(tagline, content_w.min(620.0), 16.5) {
        list.push(Item::text(gutter, baseline, line, body.clone()));
        baseline += 26.0;
    }

    // --- Right rail --------------------------------------------------------
    if content_w >= 760.0 {
        let rail = [
            "LION NETWORK",
            "root key · ed25519",
            ".lion zone · signed",
            "5466 browser · 5467 names",
        ];
        let right = gutter + content_w;
        let mut rail_y = head_top + 12.0;
        for (i, line) in rail.iter().enumerate() {
            let style = if i == 0 {
                mono(9.5, c.faint)
            } else {
                mono(10.5, c.muted)
            };
            let width = mono_width(line, style.size);
            list.push(Item::text(right - width, rail_y, *line, style));
            rail_y += 20.0;
        }
    }

    // --- Spec strip --------------------------------------------------------
    let rule_y = baseline + 18.0;
    list.push(Item::hairline(gutter, gutter + content_w, rule_y, c.line));

    let cols = if narrow { 2 } else { 4 };
    let col_w = content_w / cols as f32;
    let row_h = 92.0;
    let spec_top = rule_y + 26.0;
    for (i, spec) in SPECS.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = gutter + col as f32 * col_w;
        let top = spec_top + row as f32 * row_h;
        list.push(Item::text(x, top + 10.0, spec.label, mono(9.5, c.faint)));
        list.push(Item::text(
            x,
            top + 38.0,
            spec.value,
            semibold(text(21.0, c.text)),
        ));
        list.push(Item::text(x, top + 58.0, spec.detail, mono(10.0, c.faint)));
    }
    let spec_rows = SPECS.len().div_ceil(cols);
    let mut y = spec_top + spec_rows as f32 * row_h + 6.0;

    // --- Start here --------------------------------------------------------
    y = section_label(
        &mut list,
        gutter,
        y + 22.0,
        content_w,
        "START HERE",
        c.accent,
        c.line,
    );
    y += 18.0;

    for (title, detail) in ENTRIES {
        list.push(Item::text(
            gutter,
            y + 22.0,
            title,
            semibold(text(15.5, c.text)),
        ));

        let mut detail_y = y + 42.0;
        for line in wrap_words(detail, content_w - 28.0, 13.0) {
            list.push(Item::text(
                gutter,
                detail_y,
                line,
                text(13.0, c.text.with_alpha(0.66)),
            ));
            detail_y += 18.0;
        }

        let arrow_w = approx_width("→", 16.0);
        list.push(Item::text(
            gutter + content_w - arrow_w,
            y + 24.0,
            "→",
            text(16.0, c.accent),
        ));
        y = detail_y + 10.0;
        list.push(Item::hairline(gutter, gutter + content_w, y, c.line));
        y += 14.0;
    }

    // --- Footer ------------------------------------------------------------
    let footer_baseline = (y + 26.0).max(h - 30.0);
    list.push(Item::text(
        gutter,
        footer_baseline,
        "no google  ·  no third-party resolvers  ·  one stack",
        mono(10.0, c.faint),
    ));
    list.ensure_height(footer_baseline + 28.0);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::DARK;

    #[test]
    fn builds_a_page_that_fills_the_viewport() {
        let list = build(Size::new(1440.0, 900.0), &DARK);
        assert_eq!(list.size.w, 1440.0);
        assert!(list.size.h >= 900.0);
        assert!(!list.is_empty());
        assert_eq!(list.background, DARK.bg);
    }

    #[test]
    fn survives_absurdly_narrow_viewports() {
        let list = build(Size::new(280.0, 320.0), &DARK);
        assert!(list.size.w >= 360.0);
        assert!(!list.is_empty());
    }

    #[test]
    fn every_text_item_sits_inside_the_page_horizontally() {
        let size = Size::new(1024.0, 760.0);
        let list = build(size, &DARK);
        for item in &list.items {
            if let Item::Text {
                origin,
                text,
                style,
            } = item
            {
                let right = origin.x + approx_width(text, style.size);
                assert!(
                    right <= list.size.w + 1.0,
                    "text {text:?} overflows: right edge {right} > {}",
                    list.size.w
                );
            }
        }
    }
}
