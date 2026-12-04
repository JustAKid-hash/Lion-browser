use lion_paint::{DisplayList, Item, Rect, Size};

use crate::theme::Palette;
use crate::typography::{
    bold, frame, mono, mono_width, section_label, text, wrap_words,
};

/// The canonical Lion Terms of Service / Community Agreement.
///
/// This lives in the engine so every browser build shows the same text.
/// Translations and versions are handled by appending `?v=2` etc. to the URL.
pub const TOS_TEXT: &str = r#"LION NETWORK — TERMS OF SERVICE

Effective: 2025-01-01
Version: 1.0

1. What Lion Is
Lion is a self-contained network: a protocol (LION/1.0), a name service (LIONDNS),
a certificate authority (LIONCA), and a browser. It does not use Google, Cloudflare,
or any third-party resolvers. Every piece runs on devices people choose to run it on.

2. Volunteer Hosting
Anyone may run a Lion node (liond) and offer it to the network. When you do:
  • Your device serves content for one or more .lion domains you control.
  • Your IP address becomes visible to clients resolving those names.
  • You choose which domains you host; the network does not assign content to you.
  • You may stop at any time — the zone re-signs without you.

3. Supporters Tab
The browser includes a Supporters tab listing every volunteer node that has
opted in. Each entry shows:
  • The domain(s) the node serves.
  • The operator's chosen username (or "anonymous").
  • The node's uptime and last-seen timestamp from LIONDNS.
No personal data is collected beyond what the operator publishes.

4. Adding Yourself
To appear in the Supporters tab:
  1. Run `liond --register-supporter --username "yourname" --domain "yours.lion"`.
  2. The signed record is published to LIONDNS.
  3. The browser picks it up on its next refresh.

You may omit `--username` to appear as "anonymous". You may register multiple
domains; each appears as a separate line.

5. No Guarantees
Lion is experimental software. Nodes go offline. Certificates expire. Names
expire. The network makes no uptime, integrity, or availability promises.
Use at your own risk.

6. No Central Authority
There is no company, foundation, or legal entity behind Lion. The protocol,
the code, and the network belong to the people running it. Disputes are
resolved by forking, not by courts.

7. Changes
Future versions of these terms will be published at lion://tos with an
incremented version number. Continued use of the network constitutes
acceptance of the current version.

— The Lion Network"#;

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
        "TERMS OF SERVICE · v1.0",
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
        "Terms of Service",
        bold(text(headline, c.text)),
    ));

    line_top += headline * 1.04 + 18.0;
    let body_style = text(14.5, c.text.with_alpha(0.80));
    let mut baseline = line_top;
    for line in TOS_TEXT.lines() {
        if line.trim().is_empty() {
            baseline += 12.0;
            continue;
        }
        let indent = if line.starts_with("  •") { 24.0 } else if line.starts_with("  ") { 16.0 } else { 0.0 };
        for wrapped in wrap_words(line, content_w - indent, 14.5) {
            list.push(Item::text(
                gutter + indent,
                baseline,
                wrapped,
                body_style.clone(),
            ));
            baseline += 20.0;
        }
    }

    // --- Support -----------------------------------------------------------
    baseline += 22.0;
    section_label(
        &mut list,
        gutter,
        baseline,
        content_w,
        "SUPPORT LION",
        c.accent,
        c.line,
    );
    baseline += 28.0;

    let support_lines = [
        "Lion is built by volunteers. No company, no investors, no tracking.",
        "If you want to help keep the network independent:",
        "",
        "  https://sociabuzz.com/zerobyte/tribe",
        "",
        "Thank you for being part of the Lion network.",
    ];
    for line in support_lines {
        for wrapped in wrap_words(line, content_w, 14.5) {
            let style = if line.starts_with("  https") {
                text(14.5, c.accent)
            } else {
                text(14.5, c.text.with_alpha(0.80))
            };
            list.push(Item::text(gutter, baseline, wrapped, style));
            baseline += 20.0;
        }
    }

    // --- Footer ------------------------------------------------------------
    let footer_baseline = (baseline + 26.0).max(h - 30.0);
    list.push(Item::text(
        gutter,
        footer_baseline,
        "lion://tos · this page is local · no tracking",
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
    fn contains_key_sections() {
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
        assert!(joined.contains("Volunteer Hosting"));
        assert!(joined.contains("Supporters Tab"));
        assert!(joined.contains("Adding Yourself"));
        assert!(joined.contains("No Central Authority"));
    }

    #[test]
    fn survives_absurdly_narrow_viewports() {
        let list = build(Size::new(280.0, 320.0), &DARK);
        assert!(list.size.w >= 360.0);
        assert!(!list.is_empty());
    }
}