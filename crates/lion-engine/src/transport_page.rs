//! Pages for the transport states: connecting, live, and failed.
//!
//! These are still hand-laid-out placeholder pages. What matters in M1 is that
//! the middle one is built from bytes that really crossed a TLS connection,
//! and that failure is a page with a reason instead of a blank view.

use lion_paint::{Border, DisplayList, Item, Radius, Rect, Size};

use crate::theme::Palette;
use crate::typography::{
    approx_width, bold, frame, mono, mono_width, section_label, text, wrap_words,
};
use crate::FetchedPage;

const PREVIEW_MAX_LINES: usize = 72;

pub fn loading(size: Size, c: &Palette, url: &str) -> DisplayList {
    let mut page = Scaffold::new(size, c, url);
    page.eyebrow("TLS 1.3 · CONNECTING", c.accent);
    page.title("Connecting");

    let host = host_of(url);
    let mut y = page.chip_bottom() + 34.0;
    let body = format!(
        "The shell is opening a socket to {host}, sending a cleartext HELLO, and waiting for the server to accept the TLS 1.3 upgrade. Nothing is being guessed: if the key in the certificate does not match the key announced in HELLO-ACK, the connection is refused."
    );
    y = page.paragraph(&body, y);

    y += 22.0;
    section_label(
        &mut page.list,
        page.gutter,
        y,
        page.content_w,
        "NEGOTIATION",
        c.faint,
        c.line,
    );
    y += 34.0;

    let steps = [
        ("01", "HELLO", "sent in the clear with the host and capabilities"),
        ("02", "HELLO-ACK", "the server answers 101 and names its cert key"),
        ("03", "TLS 1.3", "the same socket becomes encrypted, ALPN lion/1"),
    ];
    let narrow = page.content_w < 620.0;
    let row_h = if narrow { 58.0 } else { 34.0 };
    page.list.push(Item::panel(
        Rect::new(
            page.gutter,
            y - 14.0,
            page.content_w,
            row_h * steps.len() as f32 + 18.0,
        ),
        c.surface,
        Radius::all(8.0),
        Some(Border::new(1.0, c.line)),
        None,
    ));
    for (i, (number, label, detail)) in steps.iter().enumerate() {
        let row = y + i as f32 * row_h;
        page.list
            .push(Item::text(page.gutter + 16.0, row, *number, mono(10.0, c.faint)));
        page.list.push(Item::text(
            page.gutter + 52.0,
            row,
            *label,
            mono(11.0, c.accent),
        ));
        if narrow {
            for (n, line) in wrap_words(detail, page.content_w - 68.0, 12.5)
                .into_iter()
                .enumerate()
            {
                page.list.push(Item::text(
                    page.gutter + 52.0,
                    row + 17.0 + n as f32 * 15.0,
                    line,
                    text(12.5, c.muted),
                ));
            }
        } else {
            page.list.push(Item::text(
                page.gutter + 152.0,
                row,
                *detail,
                text(13.0, c.muted),
            ));
        }
    }
    y += row_h * steps.len() as f32 + 26.0;

    page.finish(y, "waiting for the first encrypted byte")
}

pub fn fetched(size: Size, c: &Palette, url: &str, page_data: &FetchedPage) -> DisplayList {
    let mut page = Scaffold::new(size, c, url);
    page.eyebrow("TLS 1.3 · LIVE DOCUMENT", c.accent);
    page.title(&page_data.title());

    let mut y = page.chip_bottom() + 30.0;
    y = metrics(&mut page, y, page_data);

    y += 26.0;
    section_label(
        &mut page.list,
        page.gutter,
        y,
        page.content_w,
        "BODY PREVIEW",
        c.faint,
        c.line,
    );
    y += 30.0;

    let preview = match &page_data.text {
        Some(text) if !text.trim().is_empty() => text.as_str(),
        Some(_) => "(the server sent an empty document)",
        None => "(binary document — the text preview is not available)",
    };
    let max_chars = ((page.content_w - 32.0) / (12.5 * 0.60)).floor().max(20.0) as usize;
    let lines = wrap_mono(preview, max_chars);
    let shown = lines.len().min(PREVIEW_MAX_LINES);
    let line_h = 19.0;
    let panel_h = shown as f32 * line_h + 26.0;
    page.list.push(Item::panel(
        Rect::new(page.gutter, y - 16.0, page.content_w, panel_h),
        c.surface,
        Radius::all(8.0),
        Some(Border::new(1.0, c.line)),
        None,
    ));
    for (i, line) in lines.iter().take(shown).enumerate() {
        page.list.push(Item::text(
            page.gutter + 16.0,
            y + i as f32 * line_h,
            line.clone(),
            mono(12.5, if i == 0 { c.text } else { c.muted }),
        ));
    }
    y += panel_h + 6.0;
    if lines.len() > shown {
        page.list.push(Item::text(
            page.gutter,
            y,
            format!("preview ends here · {} more lines", lines.len() - shown),
            mono(10.0, c.faint),
        ));
        y += 22.0;
    }

    let footer = format!(
        "fetched over lion:// · {} · {}",
        page_data.status,
        format_bytes(page_data.bytes)
    );
    page.finish(y + 20.0, &footer)
}

pub fn failed(size: Size, c: &Palette, url: &str, message: &str) -> DisplayList {
    let mut page = Scaffold::new(size, c, url);
    page.eyebrow("FETCH FAILED", c.danger);
    page.title("The connection failed");

    let host = host_of(url);
    let mut y = page.chip_bottom() + 34.0;
    y = page.paragraph(
        &format!("Lion could not get a document from {host}. Nothing was rendered from a partial response."),
        y,
    );

    y += 18.0;
    let max_chars = ((page.content_w - 32.0) / (12.5 * 0.60)).floor().max(20.0) as usize;
    let lines = wrap_mono(message, max_chars);
    let panel_h = lines.len() as f32 * 19.0 + 28.0;
    page.list.push(Item::panel(
        Rect::new(page.gutter, y - 16.0, page.content_w, panel_h),
        c.surface,
        Radius::all(8.0),
        Some(Border::new(1.0, c.danger.with_alpha(0.35))),
        None,
    ));
    for (i, line) in lines.iter().enumerate() {
        page.list.push(Item::text(
            page.gutter + 16.0,
            y + i as f32 * 19.0,
            line.clone(),
            mono(12.5, c.text.with_alpha(0.85)),
        ));
    }
    y += panel_h + 26.0;

    section_label(
        &mut page.list,
        page.gutter,
        y,
        page.content_w,
        "THINGS TO CHECK",
        c.faint,
        c.line,
    );
    y += 32.0;
    let hints = [
        "liond is running: cargo run -p liond",
        "the LIONCA root exists in the Lion home (ca.pem)",
        "the address uses the port liond printed when it started",
        "the certificate covers the name you typed",
    ];
    for hint in hints {
        page.list
            .push(Item::fill(Rect::new(page.gutter, y - 4.0, 3.0, 3.0), c.accent));
        for line in wrap_words(hint, page.content_w - 18.0, 14.0) {
            page.list.push(Item::text(
                page.gutter + 18.0,
                y,
                line,
                text(14.0, c.muted),
            ));
            y += 21.0;
        }
        y += 8.0;
    }

    page.finish(y + 10.0, "no bytes were rendered from the network")
}

fn metrics(page: &mut Scaffold<'_>, y: f32, data: &FetchedPage) -> f32 {
    let c = page.palette;
    let rows: [(&str, String); 5] = [
        ("STATUS", data.status.clone()),
        ("TYPE", data.content_type.clone()),
        ("SIZE", format_bytes(data.bytes)),
        ("LATENCY", format!("{} ms", data.elapsed_ms)),
        (
            "CERT",
            short_key(&data.cert_key).unwrap_or_else(|| "not reported".into()),
        ),
    ];

    let two_columns = page.content_w >= 760.0;
    let row_h = 25.0;
    let rows_count = if two_columns { 3 } else { rows.len() };
    let panel_h = rows_count as f32 * row_h + 18.0;
    page.list.push(Item::panel(
        Rect::new(page.gutter, y - 14.0, page.content_w, panel_h),
        c.surface,
        Radius::all(8.0),
        Some(Border::new(1.0, c.line)),
        None,
    ));

    let value_color = c.text;
    if two_columns {
        let col_w = page.content_w / 2.0;
        for (i, (label, value)) in rows.iter().enumerate() {
            let col = i % 2;
            let row = i / 2;
            let x = page.gutter + 16.0 + col as f32 * col_w;
            let baseline = y + row as f32 * row_h;
            page.list.push(Item::text(x, baseline, *label, mono(9.0, c.faint)));
            let value_x = x + 72.0;
            let max = col_w - 88.0;
            page.list.push(Item::text(
                value_x,
                baseline,
                truncate(value, mono(11.5, value_color).size, max),
                mono(11.5, value_color),
            ));
        }
    } else {
        for (i, (label, value)) in rows.iter().enumerate() {
            let baseline = y + i as f32 * row_h;
            page.list
                .push(Item::text(page.gutter + 16.0, baseline, *label, mono(9.0, c.faint)));
            page.list.push(Item::text(
                page.gutter + 96.0,
                baseline,
                truncate(value, mono(11.5, value_color).size, page.content_w - 112.0),
                mono(11.5, value_color),
            ));
        }
    }
    y + panel_h
}

struct Scaffold<'a> {
    list: DisplayList,
    palette: &'a Palette,
    gutter: f32,
    content_w: f32,
    h: f32,
    url: String,
    chip_bottom: f32,
}

impl<'a> Scaffold<'a> {
    fn new(size: Size, palette: &'a Palette, url: &str) -> Self {
        let w = size.w.max(360.0);
        let h = size.h.max(420.0);
        let (gutter, content_w) = frame(w);
        let mut list = DisplayList::new(Size::new(w, h), palette.bg);
        list.ensure_height(h);
        Self {
            list,
            palette,
            gutter,
            content_w,
            h,
            url: url.to_owned(),
            chip_bottom: 0.0,
        }
    }

    fn eyebrow(&mut self, status: &str, dot: lion_paint::Color) {
        let y = 62.0;
        self.list
            .push(Item::text(self.gutter, y, "LION/1.0", mono(10.0, self.palette.accent)));
        let mut x = self.gutter + mono_width("LION/1.0", 10.0) + 14.0;
        self.list
            .push(Item::fill(Rect::new(x, y - 3.0, 3.0, 3.0), dot));
        x += 14.0;
        self.list
            .push(Item::text(x, y, status, mono(10.0, self.palette.faint)));
    }

    fn title(&mut self, title: &str) {
        let narrow = self.content_w < 620.0;
        let size = if narrow { 30.0 } else { 40.0 };
        let head_top = 62.0 + 30.0;
        self.list.push(Item::fill(
            Rect::new(self.gutter, head_top, 34.0, 3.0),
            self.palette.accent,
        ));
        let baseline = head_top + 32.0 + size * 0.80;
        self.list.push(Item::text(
            self.gutter,
            baseline,
            truncate(title, size, self.content_w),
            bold(text(size, self.palette.text)),
        ));

        // The address chip sits under the title, whatever the title's height.
        let chip_top = baseline + 22.0;
        let shown = truncate(&self.url, 12.0, self.content_w - 26.0);
        let chip_w = (mono_width(&shown, 12.0) + 26.0).min(self.content_w);
        self.list.push(Item::panel(
            Rect::new(self.gutter, chip_top, chip_w, 32.0),
            self.palette.surface,
            Radius::all(7.0),
            Some(Border::new(1.0, self.palette.line)),
            None,
        ));
        self.list.push(Item::text(
            self.gutter + 13.0,
            chip_top + 21.0,
            shown,
            mono(12.0, self.palette.accent),
        ));
        self.chip_bottom = chip_top + 32.0;
    }

    fn chip_bottom(&self) -> f32 {
        self.chip_bottom
    }

    fn paragraph(&mut self, body: &str, y: f32) -> f32 {
        let mut baseline = y;
        for line in wrap_words(body, self.content_w.min(680.0), 15.5) {
            self.list.push(Item::text(
                self.gutter,
                baseline,
                line,
                text(15.5, self.palette.text.with_alpha(0.80)),
            ));
            baseline += 24.0;
        }
        baseline
    }

    fn finish(mut self, bottom: f32, footer: &str) -> DisplayList {
        let footer_baseline = (bottom + 22.0).max(self.h - 30.0);
        self.list.push(Item::text(
            self.gutter,
            footer_baseline,
            truncate(footer, 10.0, self.content_w),
            mono(10.0, self.palette.faint),
        ));
        self.list.ensure_height(footer_baseline + 28.0);
        self.list
    }
}

fn host_of(url: &str) -> String {
    let rest = url
        .strip_prefix("lion+tls://")
        .or_else(|| url.strip_prefix("lion://"))
        .unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_owned()
}

fn short_key(key: &str) -> Option<String> {
    let hex = key.strip_prefix("sha256:")?;
    if hex.len() <= 16 {
        return Some(key.to_owned());
    }
    Some(format!("sha256:{}…{}", &hex[..8], &hex[hex.len() - 8..]))
}

fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else {
        format!("{:.1} kB", bytes as f32 / 1024.0)
    }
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

/// Wraps preformatted text to a character budget, preserving line breaks.
fn wrap_mono(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut blank = false;
    for raw in text.lines() {
        let trimmed = raw.trim_end();
        if trimmed.trim().is_empty() {
            if !blank && !out.is_empty() {
                out.push(String::new());
            }
            blank = true;
            continue;
        }
        blank = false;
        let mut rest = trimmed;
        while rest.chars().count() > max_chars {
            let mut cut = max_chars;
            // Prefer a space so markup stays readable.
            if let Some(space) = rest
                .char_indices()
                .take(max_chars)
                .filter(|(_, ch)| *ch == ' ')
                .map(|(i, _)| i)
                .last()
            {
                cut = rest[..space].chars().count().max(1);
            }
            let byte = rest
                .char_indices()
                .nth(cut)
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            out.push(rest[..byte].trim_end().to_owned());
            rest = rest[byte..].trim_start();
        }
        out.push(rest.to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::DARK;

    fn page(text: &str) -> FetchedPage {
        FetchedPage {
            status: "200 OK".into(),
            content_type: "text/lion-html; charset=utf-8".into(),
            cert_key: "sha256:0123456789abcdef0123456789abcdef".into(),
            bytes: text.len(),
            text: Some(text.into()),
            elapsed_ms: 12,
        }
    }

    #[test]
    fn live_document_uses_its_title_and_body() {
        let doc = page("<!doctype lion><title>Hello from liond</title><h1>Hello</h1>");
        let list = fetched(Size::new(1200.0, 800.0), &DARK, "lion://localhost:5466/", &doc);
        let joined = list
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Hello from liond"));
        assert!(joined.contains("BODY PREVIEW"));
        assert!(joined.contains("200 OK"));
        // The live page must not claim the network is missing.
        assert!(!joined.contains("NO TRANSPORT"));
    }

    #[test]
    fn failure_page_names_the_reason() {
        let list = failed(
            Size::new(900.0, 700.0),
            &DARK,
            "lion://localhost:5466/",
            "no LIONCA root at C:\\Users\\x\\.lion\\ca.pem",
        );
        let joined = list
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("ca.pem"));
        assert!(joined.contains("THINGS TO CHECK"));
    }

    #[test]
    fn preview_keeps_lines_inside_the_page() {
        let body = format!("<title>Long</title>\n{}", "x".repeat(5000));
        let doc = page(&body);
        let list = fetched(Size::new(800.0, 600.0), &DARK, "lion://x.lion/", &doc);
        for item in &list.items {
            if let Item::Text { origin, text, style } = item {
                assert!(
                    origin.x + approx_width(text, style.size) <= list.size.w + 1.0,
                    "text {text:?} overflows"
                );
            }
        }
    }

    #[test]
    fn titles_are_read_case_insensitively() {
        let doc = page("<TITLE>  A   B  </TITLE>");
        assert_eq!(doc.document_title().as_deref(), Some("A B"));
    }
}
