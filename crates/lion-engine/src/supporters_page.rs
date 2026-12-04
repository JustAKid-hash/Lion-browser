use lion_paint::{DisplayList, Item, Rect, Size};

use crate::theme::Palette;
use crate::typography::{
    bold, frame, mono, mono_width, section_label, text, wrap_words,
};

/// A supporter entry as it would come from LIONDNS.
/// In M1 this is hand-written; M2 reads it from the signed zone.
#[derive(Clone, Debug)]
pub struct Supporter {
    pub domain: String,
    pub username: String,
    pub uptime_pct: f32,
    pub last_seen: String,
}

/// Demo data until LIONDNS integration lands (M2).
pub fn demo_supporters() -> Vec<Supporter> {
    vec![
        Supporter {
            domain: "blog.lion".into(),
            username: "alex".into(),
            uptime_pct: 99.7,
            last_seen: "2 minutes ago".into(),
        },
        Supporter {
            domain: "search.lion".into(),
            username: "anonymous".into(),
            uptime_pct: 98.2,
            last_seen: "1 hour ago".into(),
        },
        Supporter {
            domain: "wiki.lion".into(),
            username: "mara".into(),
            uptime_pct: 95.4,
            last_seen: "3 hours ago".into(),
        },
        Supporter {
            domain: "code.lion".into(),
            username: "dev_joe".into(),
            uptime_pct: 99.9,
            last_seen: "just now".into(),
        },
        Supporter {
            domain: "art.lion".into(),
            username: "anonymous".into(),
            uptime_pct: 87.1,
            last_seen: "6 hours ago".into(),
        },
    ]
}

pub fn build(size: Size, c: &Palette) -> DisplayList {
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
        c.accent,
    ));
    x += 14.0;
    list.push(Item::text(
        x,
        eyebrow_y,
        "SUPPORTERS · VOLUNTEER NODES",
        mono(10.0, c.muted),
    ));

    // --- Title -------------------------------------------------------------
    let head_top = eyebrow_y + 30.0;
    list.push(Item::fill(Rect::new(gutter, head_top, 34.0, 3.0), c.accent));

    let mut line_top = head_top + 32.0;
    let baseline = line_top + headline * 0.80;
    list.push(Item::text(
        gutter,
        baseline,
        "Supporters",
        bold(text(headline, c.text)),
    ));

    line_top += headline * 1.04 + 18.0;
    let body = text(15.5, c.text.with_alpha(0.80));
    let mut baseline = line_top;
    for line in "These are the people running liond nodes that keep the Lion network alive. Each entry comes from a signed LIONDNS record the operator chose to publish. Want to join? Run `liond --register-supporter --username \"yourname\" --domain \"yours.lion\"`.".split('\n') {
        for wrapped in wrap_words(line, content_w, 15.5) {
            list.push(Item::text(gutter, baseline, wrapped, body.clone()));
            baseline += 24.0;
        }
    }

    // --- Table -------------------------------------------------------------
    baseline += 18.0;
    let supporters = demo_supporters();

    // Column widths (design pixels)
    let col_domain = if narrow { content_w * 0.35 } else { 220.0 };
    let col_user = if narrow { content_w * 0.25 } else { 160.0 };
    let col_uptime = 110.0;
    let _col_seen = content_w - col_domain - col_user - col_uptime - 48.0;

    let headers = ["DOMAIN", "OPERATOR", "UPTIME", "LAST SEEN"];
    let col_starts = [
        gutter,
        gutter + col_domain + 16.0,
        gutter + col_domain + col_user + 32.0,
        gutter + col_domain + col_user + col_uptime + 48.0,
    ];

    // Header row
    let header_y = baseline + 14.0;
    list.push(Item::panel(
        Rect::new(gutter, header_y - 6.0, content_w, 28.0),
        c.surface,
        Default::default(),
        Some(lion_paint::Border::new(1.0, c.line)),
        None,
    ));
    for (i, header) in headers.iter().enumerate() {
        list.push(Item::text(
            col_starts[i],
            header_y + 18.0,
            *header,
            mono(9.0, c.faint),
        ));
    }
    baseline = header_y + 28.0 + 8.0;

    // Data rows
    for (row_i, s) in supporters.iter().enumerate() {
        let row_y = baseline + 2.0;
        let row_bg = if row_i % 2 == 0 {
            c.surface
        } else {
            c.surface_alt
        };
        list.push(Item::panel(
            Rect::new(gutter, row_y - 4.0, content_w, 28.0),
            row_bg,
            Default::default(),
            Some(lion_paint::Border::new(1.0, c.line)),
            None,
        ));

        let values = [
            s.domain.as_str(),
            s.username.as_str(),
            &format!("{:.1}%", s.uptime_pct),
            s.last_seen.as_str(),
        ];
        for (i, val) in values.iter().enumerate() {
            let style = if i == 0 {
                mono(12.0, c.text)
            } else if i == 1 {
                mono(12.0, c.muted)
            } else {
                mono(11.0, c.faint)
            };
            list.push(Item::text(col_starts[i], row_y + 17.0, *val, style));
        }

        // Uptime color
        let uptime_x = col_starts[2];
        let uptime_color = if s.uptime_pct >= 99.0 {
            c.accent
        } else if s.uptime_pct >= 95.0 {
            c.text
        } else {
            c.danger
        };
        list.push(Item::text(
            uptime_x,
            row_y + 17.0,
            &format!("{:.1}%", s.uptime_pct),
            mono(11.0, uptime_color),
        ));

        baseline = row_y + 28.0 + 4.0;
    }

    // --- How to join -------------------------------------------------------
    baseline += 22.0;
    section_label(
        &mut list,
        gutter,
        baseline,
        content_w,
        "HOW TO JOIN",
        c.accent,
        c.line,
    );
    baseline += 28.0;

    let steps = [
        "1. Run liond on a device you control (home server, VPS, laptop).",
        "2. Point a .lion domain to it via LIONDNS.",
        "3. Add the supporter flag:",
        "   liond --register-supporter --username \"yourname\" --domain \"yours.lion\"",
        "4. The record is signed and published. The browser picks it up automatically.",
        "5. Omit --username to appear as \"anonymous\".",
    ];
    for step in steps {
        for wrapped in wrap_words(step, content_w - 16.0, 13.5) {
            list.push(Item::text(
                gutter + 16.0,
                baseline,
                wrapped,
                mono(13.5, c.muted),
            ));
            baseline += 20.0;
        }
    }

    // --- Support the project -----------------------------------------------
    baseline += 22.0;
    section_label(
        &mut list,
        gutter,
        baseline,
        content_w,
        "SUPPORT THE PROJECT",
        c.accent,
        c.line,
    );
    baseline += 28.0;

    let support_lines = [
        "Lion is built by volunteers and runs on volunteer nodes. If you want to help",
        "keep the network alive but cannot run a node yourself, you can donate:",
        "",
        "  https://sociabuzz.com/zerobyte/tribe",
        "",
        "Every contribution goes toward domain costs, infrastructure, and keeping",
        "the Lion network independent — no companies, no investors, just people.",
    ];
    for line in support_lines {
        for wrapped in wrap_words(line, content_w - 16.0, 13.5) {
            let style = if line.starts_with("  https") {
                mono(13.5, c.accent)
            } else {
                mono(13.5, c.muted)
            };
            list.push(Item::text(
                gutter + 16.0,
                baseline,
                wrapped,
                style,
            ));
            baseline += 20.0;
        }
    }

    // --- Footer ------------------------------------------------------------
    let footer_baseline = (baseline + 26.0).max(h - 30.0);
    list.push(Item::text(
        gutter,
        footer_baseline,
        "lion://supporters · data from LIONDNS · refreshed on navigate",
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
    fn shows_all_demo_supporters() {
        let list = build(Size::new(1200.0, 800.0), &DARK);
        let joined = list
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("blog.lion"));
        assert!(joined.contains("alex"));
        assert!(joined.contains("search.lion"));
        assert!(joined.contains("HOW TO JOIN"));
    }

    #[test]
    fn survives_absurdly_narrow_viewports() {
        let list = build(Size::new(280.0, 320.0), &DARK);
        assert!(list.size.w >= 360.0);
        assert!(!list.is_empty());
    }
}