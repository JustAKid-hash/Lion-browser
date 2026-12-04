//! The Lion page engine.
//!
//! Today it routes `lion://start` to a hand-built page and everything else to
//! a page that explains the missing transport. In M3 this module grows the
//! real pipeline — HTML, LionCSS, layout, paint — behind the same
//! [`Engine::display_list`] surface, so the Godot shell will not need to
//! change when documents start coming off the network.

pub mod message_page;
pub mod render;
pub mod start_page;
pub mod supporters_page;
pub mod theme;
pub mod tos_page;
pub mod transport_page;
pub mod typography;

use lion_paint::{DisplayList, Size};
use theme::{Palette, DARK};
use render::render_html;

/// The address the browser opens with.
pub const START_URL: &str = "lion://start";
/// Local page: Terms of Service.
pub const TOS_URL: &str = "lion://tos";
/// Local page: Supporters / volunteer nodes.
pub const SUPPORTERS_URL: &str = "lion://supporters";

const UNFETCHED_TITLE: &str = "Not connected yet";

const UNFETCHED_BODY: &str = "This address is valid, and the shell around it is real: the address bar, the display list and the renderer all work. What is missing is the network — there is no socket, certificate or DNS answer behind this page yet.";

const LOADING_TITLE: &str = "Connecting";
const FAILED_TITLE: &str = "The connection failed";

/// What came back from `liond`, already decoded for display.
///
/// The engine deliberately does not know about sockets or rustls: the shell
/// hands it a finished document and the page builder turns it into a display
/// list. M3 replaces the raw preview with a parsed document behind this same
/// boundary.
#[derive(Clone, Debug)]
pub struct FetchedPage {
    /// The status line, e.g. `200 OK`.
    pub status: String,
    pub content_type: String,
    pub cert_key: String,
    pub bytes: usize,
    /// UTF-8 body when the response is textual.
    pub text: Option<String>,
    pub elapsed_ms: u64,
}

impl FetchedPage {
    /// The document's `<title>`, if it has one.
    ///
    /// A tiny tag scan, not a parser: M3 owns real HTML. It is enough to name
    /// the tab with what the server said instead of the URL.
    pub fn document_title(&self) -> Option<String> {
        let text = self.text.as_deref()?;
        let lower = text.to_ascii_lowercase();
        let open = lower.find("<title")?;
        let start = open + lower[open..].find('>')? + 1;
        let close = lower[start..].find("</title>")? + start;
        let title = text[start..close]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        (!title.is_empty()).then_some(title)
    }

    pub fn title(&self) -> String {
        self.document_title().unwrap_or_else(|| "Fetched document".into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    Start,
    Tos,
    Supporters,
    Loading { url: String },
    Fetched,
    Failed { url: String, message: String },
    Unfetched { url: String },
}

pub struct Engine {
    viewport: Size,
    list: DisplayList,
    route: Route,
    url: String,
    title: String,
    scroll: f32,
    palette: Palette,
    page: Option<FetchedPage>,
}

impl Engine {
    pub fn new() -> Self {
        let viewport = Size::new(1200.0, 800.0);
        let palette = DARK;
        let route = Route::Start;
        let url = START_URL.to_owned();
        let title = "New Tab".to_owned();
        let list = start_page::build(viewport, &palette).scaled(typography::page_scale(viewport.w));
        Self {
            viewport,
            list,
            route,
            url,
            title,
            scroll: 0.0,
            palette,
            page: None,
        }
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }

    /// Resizes the engine's canvas. Rebuilds only when the size actually
    /// changed, so the renderer can call this every frame without cost.
    pub fn set_viewport(&mut self, w: f32, h: f32) {
        let size = Size::new(w.max(1.0), h.max(1.0));
        if (size.w - self.viewport.w).abs() < 0.5 && (size.h - self.viewport.h).abs() < 0.5 {
            return;
        }
        self.viewport = size;
        self.rebuild();
    }

    pub fn display_list(&self) -> &DisplayList {
        &self.list
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    pub fn scroll_max(&self) -> f32 {
        (self.list.size.h - self.viewport.h).max(0.0)
    }

    /// Scrolls by `dy` pixels and reports whether the position changed.
    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let target = (self.scroll + dy).clamp(0.0, self.scroll_max());
        let changed = (target - self.scroll).abs() > 0.01;
        self.scroll = target;
        changed
    }

    pub fn scroll_to(&mut self, y: f32) -> bool {
        let target = y.clamp(0.0, self.scroll_max());
        let changed = (target - self.scroll).abs() > 0.01;
        self.scroll = target;
        changed
    }

    /// Loads an address locally.
    ///
    /// Remote `lion://` addresses go through [`Engine::begin_fetch`] instead,
    /// because only the shell owns a socket. This method still handles the
    /// start page, ToS, supporters, and explains schemes Lion does not speak yet.
    pub fn navigate(&mut self, input: &str) -> bool {
        let url = normalize_address(input);
        let changed = url != self.url;
        self.url = url.clone();
        self.page = None;
        self.route = if url == START_URL {
            self.title = "New Tab".to_owned();
            Route::Start
        } else if url == TOS_URL {
            self.title = "Terms of Service".to_owned();
            Route::Tos
        } else if url == SUPPORTERS_URL {
            self.title = "Supporters".to_owned();
            Route::Supporters
        } else {
            self.title = UNFETCHED_TITLE.to_owned();
            Route::Unfetched { url }
        };
        self.scroll = 0.0;
        self.rebuild();
        changed
    }

    /// Starts a remote navigation: the page says it is connecting until the
    /// shell calls [`Engine::finish_fetch`] or [`Engine::fail_fetch`].
    pub fn begin_fetch(&mut self, input: &str) -> bool {
        let url = normalize_address(input);
        let changed = url != self.url;
        self.url = url.clone();
        self.page = None;
        self.title = LOADING_TITLE.to_owned();
        self.route = Route::Loading { url };
        self.scroll = 0.0;
        self.rebuild();
        changed
    }

    /// Applies a fetched document. Ignored when the user has moved on.
    pub fn finish_fetch(&mut self, url: &str, page: FetchedPage) -> bool {
        if self.url != url {
            return false;
        }
        self.title = page.title();
        self.page = Some(page);
        self.route = Route::Fetched;
        self.rebuild();
        true
    }

    /// Shows a transport failure for `url`. Ignored when the user moved on.
    pub fn fail_fetch(&mut self, url: &str, message: impl Into<String>) -> bool {
        if self.url != url {
            return false;
        }
        self.page = None;
        self.title = FAILED_TITLE.to_owned();
        self.route = Route::Failed {
            url: url.to_owned(),
            message: message.into(),
        };
        self.rebuild();
        true
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.route, Route::Loading { .. })
    }

    /// The fetched page, when the current route is a live document.
    pub fn page(&self) -> Option<&FetchedPage> {
        self.page.as_ref()
    }

    pub fn reload(&mut self) {
        self.rebuild();
    }

    pub fn palette(&self) -> Palette {
        self.palette
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.clamp(0.0, self.scroll_max());
    }

    fn rebuild(&mut self) {
        // Lay the page out at its design size for this width, then enlarge it.
        // A wider window therefore gets a proportionally larger page instead
        // of the same small column in the corner.
        let scale = typography::page_scale(self.viewport.w);
        let size = Size::new(self.viewport.w / scale, self.viewport.h / scale);
        let list = match &self.route {
            Route::Start => start_page::build(size, &self.palette),
            Route::Tos => tos_page::build(size, &self.palette),
            Route::Supporters => supporters_page::build(size, &self.palette),
            Route::Loading { url } => transport_page::loading(size, &self.palette, url),
            Route::Fetched => match &self.page {
                Some(page) => {
                    // Use the new HTML rendering pipeline for textual documents
                    if let Some(text) = &page.text {
                        if !text.trim().is_empty() {
                            render_html(text, size, &self.palette)
                        } else {
                            transport_page::fetched(size, &self.palette, &self.url, page)
                        }
                    } else {
                        transport_page::fetched(size, &self.palette, &self.url, page)
                    }
                }
                None => transport_page::loading(size, &self.palette, &self.url),
            },
            Route::Failed { url, message } => {
                transport_page::failed(size, &self.palette, url, message)
            }
            Route::Unfetched { url } => {
                message_page::build(size, &self.palette, url, UNFETCHED_TITLE, UNFETCHED_BODY)
            }
        };
        self.list = list.scaled(scale);
        self.clamp_scroll();
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// Turns whatever was typed into a Lion address.
///
/// `start` becomes `lion://start`, an explicit scheme is left alone, and an
/// empty bar returns to the start page.
pub fn normalize_address(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return START_URL.to_owned();
    }
    if trimmed.eq_ignore_ascii_case("lion://") {
        return START_URL.to_owned();
    }
    if trimmed.contains("://") {
        return trimmed.to_owned();
    }
    if let Some(rest) = trimmed.strip_prefix("lion:") {
        let host = rest.trim_start_matches('/');
        if host.is_empty() {
            return START_URL.to_owned();
        }
        return format!("lion://{host}");
    }
    format!("lion://{trimmed}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_the_start_page() {
        let engine = Engine::new();
        assert_eq!(engine.url(), START_URL);
        assert_eq!(engine.title(), "New Tab");
        assert!(!engine.display_list().is_empty());
        assert_eq!(engine.scroll(), 0.0);
    }

    #[test]
    fn navigation_is_local_and_explains_the_gap() {
        let mut engine = Engine::new();
        assert!(engine.navigate("lion://blog.lion"));
        assert_eq!(engine.url(), "lion://blog.lion");
        assert_eq!(engine.title(), UNFETCHED_TITLE);
        let has_url = engine.display_list().items.iter().any(|item| {
            matches!(item, lion_paint::Item::Text { text, .. } if text.contains("blog.lion"))
        });
        assert!(has_url);
    }

    #[test]
    fn navigating_to_the_same_place_reports_no_change() {
        let mut engine = Engine::new();
        engine.navigate("lion://blog.lion");
        assert!(!engine.navigate("lion://blog.lion"));
    }

    #[test]
    fn address_normalisation_handles_what_people_type() {
        assert_eq!(normalize_address(""), START_URL);
        assert_eq!(normalize_address("lion://"), START_URL);
        assert_eq!(normalize_address("start"), START_URL);
        assert_eq!(normalize_address("lion:blog.lion"), "lion://blog.lion");
        assert_eq!(normalize_address("blog.lion"), "lion://blog.lion");
        assert_eq!(
            normalize_address("https://example.com/x"),
            "https://example.com/x"
        );
    }

    #[test]
    fn a_fetch_moves_through_connecting_live_and_failed() {
        let mut engine = Engine::new();
        engine.begin_fetch("localhost:5466");
        assert_eq!(engine.url(), "lion://localhost:5466");
        assert_eq!(engine.title(), "Connecting");
        assert!(engine.is_loading());

        let page = FetchedPage {
            status: "200 OK".into(),
            content_type: "text/lion-html".into(),
            cert_key: "sha256:0123456789abcdef".into(),
            bytes: 42,
            text: Some("<title>Hello from liond</title><h1>Hi</h1>".into()),
            elapsed_ms: 9,
        };
        assert!(engine.finish_fetch("lion://localhost:5466", page));
        assert_eq!(engine.title(), "Hello from liond");
        assert!(!engine.is_loading());
        assert!(engine.page().is_some());

        assert!(engine.fail_fetch("lion://localhost:5466", "root missing"));
        assert_eq!(engine.title(), FAILED_TITLE);
        assert!(engine.page().is_none());
    }

    #[test]
    fn a_late_fetch_does_not_replace_a_newer_page() {
        let mut engine = Engine::new();
        engine.begin_fetch("lion://a.lion");
        engine.begin_fetch("lion://b.lion");
        let page = FetchedPage {
            status: "200 OK".into(),
            content_type: "text/lion-html".into(),
            cert_key: "sha256:00".into(),
            bytes: 1,
            text: Some("old".into()),
            elapsed_ms: 1,
        };
        assert!(!engine.finish_fetch("lion://a.lion", page));
        assert_eq!(engine.url(), "lion://b.lion");
        assert!(engine.is_loading());
    }

    #[test]
    fn document_titles_come_from_the_fetched_bytes() {
        let page = FetchedPage {
            status: "200 OK".into(),
            content_type: "text/lion-html".into(),
            cert_key: "sha256:00".into(),
            bytes: 1,
            text: Some("<html><TITLE>  Hello   Lion </TITLE></html>".into()),
            elapsed_ms: 1,
        };
        assert_eq!(page.title(), "Hello Lion");
        let untitled = FetchedPage {
            text: Some("<h1>no title</h1>".into()),
            ..page
        };
        assert_eq!(untitled.title(), "Fetched document");
    }

    #[test]
    fn a_fetch_keeps_the_start_page_reachable() {
        let mut engine = Engine::new();
        engine.begin_fetch("lion://localhost:5466/");
        engine.navigate(START_URL);
        assert_eq!(engine.title(), "New Tab");
        assert!(!engine.is_loading());
    }    #[test]
    fn scrolling_clamps_at_both_ends() {
        let mut engine = Engine::new();
        engine.set_viewport(800.0, 300.0);
        engine.navigate("lion://blog.lion");
        assert!(engine.scroll_max() > 0.0);
        engine.scroll_by(-100.0);
        assert_eq!(engine.scroll(), 0.0);
        engine.scroll_by(1_000_000.0);
        assert!((engine.scroll() - engine.scroll_max()).abs() < 0.01);
    }

    #[test]
    fn shrinking_the_viewport_keeps_scroll_in_range() {
        let mut engine = Engine::new();
        engine.set_viewport(700.0, 400.0);
        engine.navigate("lion://blog.lion");
        engine.scroll_by(1_000_000.0);
        engine.set_viewport(700.0, 900.0);
        assert!(engine.scroll() <= engine.scroll_max());
    }

    #[test]
    fn resizing_rebuilds_to_the_new_width() {
        let mut engine = Engine::new();
        engine.set_viewport(640.0, 700.0);
        assert_eq!(engine.display_list().size.w, 640.0);
    }

    fn largest_text(engine: &Engine) -> f32 {
        engine
            .display_list()
            .items
            .iter()
            .filter_map(|item| match item {
                lion_paint::Item::Text { style, .. } => Some(style.size),
                _ => None,
            })
            .fold(0.0_f32, f32::max)
    }

    #[test]
    fn a_wider_window_enlarges_the_page_instead_of_stranding_it() {
        let mut engine = Engine::new();
        engine.set_viewport(1440.0, 900.0);
        let at_design = largest_text(&engine);
        engine.set_viewport(1920.0, 1080.0);
        let wider = largest_text(&engine);
        assert!(
            wider > at_design * 1.1,
            "text should grow with the window: {wider} vs {at_design}"
        );
        assert!(
            (engine.display_list().size.w - 1920.0).abs() < 0.01,
            "list width: {}",
            engine.display_list().size.w
        );
        assert!(engine.display_list().size.h >= 1080.0);

        // The column is centred, so both margins match.
        let (mut left, mut right) = (f32::MAX, 0.0_f32);
        for item in &engine.display_list().items {
            if let lion_paint::Item::Text {
                origin,
                text,
                style,
            } = item
            {
                left = left.min(origin.x);
                right = right.max(origin.x + typography::approx_width(text, style.size));
            }
        }
        let left_gap = left;
        let right_gap = engine.display_list().size.w - right;
        assert!(
            (left_gap - right_gap).abs() < engine.display_list().size.w * 0.06,
            "page should not hug one edge: left gap {left_gap}, right gap {right_gap}"
        );
    }

    #[test]
    fn text_stays_inside_the_page_at_every_window_size() {
        for (w, h) in [(900.0, 600.0), (1440.0, 900.0), (2560.0, 1440.0)] {
            let mut engine = Engine::new();
            engine.set_viewport(w, h);
            engine.begin_fetch("lion://localhost:5466/");
            let doc = FetchedPage {
                status: "200 OK".into(),
                content_type: "text/lion-html".into(),
                cert_key: "sha256:00".into(),
                bytes: 20,
                text: Some("<title>Wide</title><h1>Wide</h1>".into()),
                elapsed_ms: 4,
            };
            assert!(engine.finish_fetch("lion://localhost:5466/", doc));
            for item in &engine.display_list().items {
                if let lion_paint::Item::Text {
                    origin,
                    text,
                    style,
                } = item
                {
                    let right = origin.x + typography::approx_width(text, style.size);
                    assert!(
                        right <= engine.display_list().size.w + 1.0,
                        "{text:?} overflows at {w}x{h}: {right} > {}",
                        engine.display_list().size.w
                    );
                }
            }
        }
    }
}
