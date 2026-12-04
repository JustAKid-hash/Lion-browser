//! The Lion display list.
//!
//! Layout never touches a GPU, and a renderer never touches the DOM. The
//! engine's job ends by producing this list; a backend (today Godot, later
//! anything else) walks it. That boundary is why Lion's text metrics stay
//! identical everywhere: the engine shapes and positions glyphs, and the
//! renderer only fills the boxes it is told about.
//!
//! Coordinates are CSS pixels with the origin at the page's top-left corner.
//! Text `origin` is the **baseline**, not the top of the line box.

#![forbid(unsafe_code)]

/// An RGBA colour in the 0..=1 range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    /// Parses `#rgb`, `#rrggbb`, `#rrggbbaa`, or the same without `#`.
    ///
    /// Invalid input returns transparent black rather than panicking: a bad
    /// colour in a stylesheet must never take the page down.
    pub fn hex(text: &str) -> Self {
        let hex = text.trim().trim_start_matches('#');
        let nibble = |s: &str| u8::from_str_radix(s, 16).ok();
        let (r, g, b, a) = match hex.len() {
            3 => {
                let (r, g, b) = (nibble(&hex[0..1]), nibble(&hex[1..2]), nibble(&hex[2..3]));
                match (r, g, b) {
                    (Some(r), Some(g), Some(b)) => (r * 17, g * 17, b * 17, 255),
                    _ => return Self::TRANSPARENT,
                }
            }
            6 => {
                let (r, g, b) = (nibble(&hex[0..2]), nibble(&hex[2..4]), nibble(&hex[4..6]));
                match (r, g, b) {
                    (Some(r), Some(g), Some(b)) => (r, g, b, 255),
                    _ => return Self::TRANSPARENT,
                }
            }
            8 => {
                let (r, g, b, a) = (
                    nibble(&hex[0..2]),
                    nibble(&hex[2..4]),
                    nibble(&hex[4..6]),
                    nibble(&hex[6..8]),
                );
                match (r, g, b, a) {
                    (Some(r), Some(g), Some(b), Some(a)) => (r, g, b, a),
                    _ => return Self::TRANSPARENT,
                }
            }
            _ => return Self::TRANSPARENT,
        };
        Self::rgba(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Multiplies alpha, used when a group is painted at reduced opacity.
    pub fn fade(self, factor: f32) -> Self {
        self.with_alpha(self.a * factor)
    }

    pub fn is_visible(self) -> bool {
        self.a > 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

impl Size {
    pub const fn new(w: f32, h: f32) -> Self {
        Self { w, h }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn at(x: f32, y: f32, size: Size) -> Self {
        Self::new(x, y, size.w, size.h)
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - by * 2.0).max(0.0),
            (self.h - by * 2.0).max(0.0),
        )
    }
}

/// Per-corner radii, clockwise from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radius {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Radius {
    pub const ZERO: Radius = Radius::all(0.0);

    pub const fn all(r: f32) -> Self {
        Self {
            top_left: r,
            top_right: r,
            bottom_right: r,
            bottom_left: r,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.top_left == 0.0
            && self.top_right == 0.0
            && self.bottom_right == 0.0
            && self.bottom_left == 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

impl Border {
    pub const fn new(width: f32, color: Color) -> Self {
        Self { width, color }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: Color,
}

impl Shadow {
    pub const fn new(dx: f32, dy: f32, blur: f32, color: Color) -> Self {
        Self {
            dx,
            dy,
            blur,
            color,
        }
    }
}

/// How a run of text is painted.
///
/// `size` is the font size in CSS pixels; `line_height` is only advisory for
/// the engine and is not used by renderers.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub color: Color,
    pub weight: u16,
    pub mono: bool,
    pub letter_spacing: f32,
}

impl TextStyle {
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            color,
            weight: 400,
            mono: false,
            letter_spacing: 0.0,
        }
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn tracking(mut self, letter_spacing: f32) -> Self {
        self.letter_spacing = letter_spacing;
        self
    }
}

/// One painting operation.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A filled rectangle, optionally rounded, bordered and shadowed.
    Fill {
        rect: Rect,
        color: Color,
        radius: Radius,
        border: Option<Border>,
        shadow: Option<Shadow>,
    },
    /// A single line of text, positioned by its baseline.
    Text {
        origin: Point,
        text: String,
        style: TextStyle,
    },
    /// An image drawn into `rect`. `texture` is a backend key.
    Image {
        rect: Rect,
        texture: String,
        tint: Color,
    },
    /// A nested list with its own offset, opacity and optional clip.
    Group {
        offset: Point,
        opacity: f32,
        clip: Option<Rect>,
        items: Vec<Item>,
    },
}

impl Item {
    pub fn fill(rect: Rect, color: Color) -> Self {
        Item::Fill {
            rect,
            color,
            radius: Radius::ZERO,
            border: None,
            shadow: None,
        }
    }

    pub fn rounded(rect: Rect, color: Color, radius: Radius) -> Self {
        Item::Fill {
            rect,
            color,
            radius,
            border: None,
            shadow: None,
        }
    }

    pub fn panel(
        rect: Rect,
        color: Color,
        radius: Radius,
        border: Option<Border>,
        shadow: Option<Shadow>,
    ) -> Self {
        Item::Fill {
            rect,
            color,
            radius,
            border,
            shadow,
        }
    }

    pub fn text(x: f32, baseline: f32, text: impl Into<String>, style: TextStyle) -> Self {
        Item::Text {
            origin: Point::new(x, baseline),
            text: text.into(),
            style,
        }
    }

    /// A horizontal 1px rule, expressed as a filled rect so every backend
    /// antialiases it the same way.
    pub fn hairline(x1: f32, x2: f32, y: f32, color: Color) -> Self {
        Item::fill(Rect::new(x1, y, (x2 - x1).max(0.0), 1.0), color)
    }

    /// Enlarges every geometric value by `factor`.
    ///
    /// Type is scaled through its font size rather than a renderer transform,
    /// so engine measurements (wrapping, truncation, baselines) stay exact at
    /// any factor. Used to keep a hand-built page proportional to a resized
    /// window instead of pinning it to a fixed design width.
    pub fn scaled(self, factor: f32) -> Self {
        if (factor - 1.0).abs() < f32::EPSILON {
            return self;
        }
        match self {
            Item::Fill {
                rect,
                color,
                radius,
                border,
                shadow,
            } => Item::Fill {
                rect: scale_rect(rect, factor),
                color,
                radius: Radius {
                    top_left: radius.top_left * factor,
                    top_right: radius.top_right * factor,
                    bottom_right: radius.bottom_right * factor,
                    bottom_left: radius.bottom_left * factor,
                },
                border: border.map(|border| Border {
                    width: border.width * factor,
                    color: border.color,
                }),
                shadow: shadow.map(|shadow| Shadow {
                    dx: shadow.dx * factor,
                    dy: shadow.dy * factor,
                    blur: shadow.blur * factor,
                    color: shadow.color,
                }),
            },
            Item::Text {
                origin,
                text,
                mut style,
            } => {
                style.size *= factor;
                style.letter_spacing *= factor;
                Item::Text {
                    origin: Point::new(origin.x * factor, origin.y * factor),
                    text,
                    style,
                }
            }
            Item::Image {
                rect,
                texture,
                tint,
            } => Item::Image {
                rect: scale_rect(rect, factor),
                texture,
                tint,
            },
            Item::Group {
                offset,
                opacity,
                clip,
                items,
            } => Item::Group {
                offset: Point::new(offset.x * factor, offset.y * factor),
                opacity,
                clip: clip.map(|clip| scale_rect(clip, factor)),
                items: items
                    .into_iter()
                    .map(|item| item.scaled(factor))
                    .collect(),
            },
        }
    }
}

fn scale_rect(rect: Rect, factor: f32) -> Rect {
    Rect::new(
        rect.x * factor,
        rect.y * factor,
        rect.w * factor,
        rect.h * factor,
    )
}

/// The ordered paint list for one page.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    pub size: Size,
    pub background: Color,
    pub items: Vec<Item>,
}

impl DisplayList {
    pub fn new(size: Size, background: Color) -> Self {
        Self {
            size,
            background,
            items: Vec::new(),
        }
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn extend(&mut self, items: impl IntoIterator<Item = Item>) {
        self.items.extend(items);
    }

    /// Paints `lines` one under the other, returning the next baseline.
    ///
    /// This is a convenience for chrome and hand-built pages. Real documents
    /// get their line boxes from the layout engine, not from here.
    pub fn text_lines(
        &mut self,
        x: f32,
        first_baseline: f32,
        line_height: f32,
        lines: impl IntoIterator<Item = impl Into<String>>,
        style: &TextStyle,
    ) -> f32 {
        let mut baseline = first_baseline;
        for line in lines {
            self.push(Item::text(x, baseline, line, style.clone()));
            baseline += line_height;
        }
        baseline
    }

    /// Grows the list to fit content that ended at `bottom`.
    pub fn ensure_height(&mut self, bottom: f32) {
        if bottom > self.size.h {
            self.size.h = bottom;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the list enlarged by `factor`.
    ///
    /// The engine lays a page out in design pixels, then scales it so a wider
    /// window gets a proportionally larger page rather than a small column
    /// stranded against one edge.
    pub fn scaled(mut self, factor: f32) -> Self {
        if (factor - 1.0).abs() < f32::EPSILON || factor <= 0.0 {
            return self;
        }
        self.size = Size::new(self.size.w * factor, self.size.h * factor);
        self.items = self
            .items
            .into_iter()
            .map(|item| item.scaled(factor))
            .collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_in_three_lengths() {
        assert_eq!(Color::hex("#fff"), Color::rgb(1.0, 1.0, 1.0));
        assert_eq!(
            Color::hex("#fbbf24"),
            Color::rgba(251.0 / 255.0, 191.0 / 255.0, 36.0 / 255.0, 1.0)
        );
        let translucent = Color::hex("00000080");
        assert!((translucent.a - 128.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn bad_hex_never_panics() {
        assert_eq!(Color::hex("nope"), Color::TRANSPARENT);
        assert_eq!(Color::hex(""), Color::TRANSPARENT);
        assert_eq!(Color::hex("#12345"), Color::TRANSPARENT);
    }

    #[test]
    fn hairline_is_one_pixel_and_never_negative() {
        let Item::Fill { rect, .. } = Item::hairline(10.0, 4.0, 20.0, Color::WHITE) else {
            panic!("hairline must be a fill");
        };
        assert_eq!(rect.w, 0.0);
        assert_eq!(rect.h, 1.0);
    }

    #[test]
    fn text_lines_returns_next_baseline() {
        let mut list = DisplayList::new(Size::new(400.0, 300.0), Color::BLACK);
        let style = TextStyle::new(14.0, Color::WHITE);
        let next = list.text_lines(10.0, 20.0, 18.0, ["one", "two"], &style);
        assert_eq!(next, 56.0);
        assert_eq!(list.items.len(), 2);
    }

    #[test]
    fn height_only_grows() {
        let mut list = DisplayList::new(Size::new(400.0, 300.0), Color::BLACK);
        list.ensure_height(100.0);
        assert_eq!(list.size.h, 300.0);
        list.ensure_height(900.0);
        assert_eq!(list.size.h, 900.0);
    }

    #[test]
    fn scaling_moves_geometry_and_type_together() {
        let mut list = DisplayList::new(Size::new(400.0, 300.0), Color::BLACK);
        list.push(Item::text(
            10.0,
            40.0,
            "Lion",
            TextStyle::new(12.0, Color::WHITE),
        ));
        list.push(Item::hairline(10.0, 390.0, 50.0, Color::WHITE));
        list.ensure_height(600.0);

        let scaled = list.scaled(2.0);
        assert_eq!(scaled.size, Size::new(800.0, 1200.0));
        match &scaled.items[0] {
            Item::Text {
                origin, style, ..
            } => {
                assert_eq!(origin.x, 20.0);
                assert_eq!(origin.y, 80.0);
                assert_eq!(style.size, 24.0);
            }
            other => panic!("expected text, got {other:?}"),
        }
        match &scaled.items[1] {
            Item::Fill { rect, .. } => {
                assert_eq!(rect.x, 20.0);
                assert_eq!(rect.w, 760.0);
                assert_eq!(rect.h, 2.0);
            }
            other => panic!("expected fill, got {other:?}"),
        }
    }
}
