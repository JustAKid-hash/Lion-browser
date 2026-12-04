//! Style attribute parsing for LionCSS.
//!
//! LionCSS uses style attributes only (no classes), with Tailwind-style tokens:
//! - Colors: `amber-400`, `zinc-950`, `rose-500`, etc.
//! - Font sizes: `text-xs` … `text-2xl`
//! - Font: `font-(name)=(bold italic)`
//! - Spacing, borders, etc. using Tailwind tokens

use std::collections::HashMap;

use lion_paint::Color;

/// Parsed style declarations from a style attribute.
#[derive(Clone, Debug, Default)]
pub struct StyleDecls {
    pub color: Option<Color>,
    pub background_color: Option<Color>,
    pub font_size: Option<FontSize>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    pub font_style: Option<FontStyle>,
    pub line_height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub text_align: Option<TextAlign>,
    pub display: Option<Display>,
    pub flex_direction: Option<FlexDirection>,
    pub justify_content: Option<JustifyContent>,
    pub align_items: Option<AlignItems>,
    pub gap: Option<f32>,
    pub padding: Option<Spacing>,
    pub margin: Option<Spacing>,
    pub border: Option<Border>,
    pub border_radius: Option<f32>,
    pub width: Option<Dimension>,
    pub height: Option<Dimension>,
    pub max_width: Option<Dimension>,
    pub max_height: Option<Dimension>,
    pub min_width: Option<Dimension>,
    pub min_height: Option<Dimension>,
    pub position: Option<Position>,
    pub top: Option<Dimension>,
    pub right: Option<Dimension>,
    pub bottom: Option<Dimension>,
    pub left: Option<Dimension>,
    pub z_index: Option<i32>,
    pub opacity: Option<f32>,
    pub overflow: Option<Overflow>,
    pub white_space: Option<WhiteSpace>,
    pub text_overflow: Option<TextOverflow>,
    pub custom: HashMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FontSize {
    Xs,      // 0.75rem = 12px
    Sm,      // 0.875rem = 14px
    #[default]
    Base,    // 1rem = 16px
    Lg,      // 1.125rem = 18px
    Xl,      // 1.25rem = 20px
    X2l,     // 1.5rem = 24px
    X3l,     // 1.875rem = 30px
    X4l,     // 2.25rem = 36px
    X5l,     // 3rem = 48px
    X6l,     // 3.75rem = 60px
    X7l,     // 4.5rem = 72px
    X8l,     // 6rem = 96px
    X9l,     // 8rem = 128px
    /// Exact pixel value.
    Px(f32),
    /// Exact rem value.
    Rem(f32),
}

impl FontSize {
    pub fn to_px(&self, base: f32) -> f32 {
        match self {
            FontSize::Xs => base * 0.75,
            FontSize::Sm => base * 0.875,
            FontSize::Base => base,
            FontSize::Lg => base * 1.125,
            FontSize::Xl => base * 1.25,
            FontSize::X2l => base * 1.5,
            FontSize::X3l => base * 1.875,
            FontSize::X4l => base * 2.25,
            FontSize::X5l => base * 3.0,
            FontSize::X6l => base * 3.75,
            FontSize::X7l => base * 4.5,
            FontSize::X8l => base * 6.0,
            FontSize::X9l => base * 8.0,
            FontSize::Px(v) => *v,
            FontSize::Rem(v) => base * v,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Display {
    #[default]
    Block,
    Inline,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    None,
}

impl Display {
    pub fn is_block(&self) -> bool {
        matches!(self, Display::Block | Display::Flex | Display::Grid)
    }

    pub fn is_inline(&self) -> bool {
        matches!(self, Display::Inline | Display::InlineBlock | Display::InlineFlex)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum JustifyContent {
    #[default]
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum AlignItems {
    #[default]
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Spacing {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Spacing {
    pub fn uniform(v: f32) -> Self {
        Self { top: v, right: v, bottom: v, left: v }
    }
    pub fn vertical(v: f32) -> Self {
        Self { top: v, right: 0.0, bottom: v, left: 0.0 }
    }
    pub fn horizontal(v: f32) -> Self {
        Self { top: 0.0, right: v, bottom: 0.0, left: v }
    }
    pub fn sum_horizontal(&self) -> f32 {
        self.left + self.right
    }
    pub fn sum_vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
    pub style: BorderStyle,
}

impl Default for Border {
    fn default() -> Self {
        Self { width: 1.0, color: Color::rgba(0.0, 0.0, 0.0, 0.0), style: BorderStyle::None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Dimension {
    #[default]
    Auto,
    Px(f32),
    Percent(f32),
    Rem(f32),
    Em(f32),
    Vw(f32),
    Vh(f32),
}

impl Dimension {
    pub fn resolve(&self, available: f32) -> f32 {
        match self {
            Dimension::Auto => available,
            Dimension::Px(v) => *v,
            Dimension::Percent(p) => available * p / 100.0,
            Dimension::Rem(v) => v * 16.0,
            Dimension::Em(v) => v * 16.0,
            Dimension::Vw(v) => v / 100.0 * available,
            Dimension::Vh(v) => v / 100.0 * available,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum WhiteSpace {
    #[default]
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum TextOverflow {
    #[default]
    Clip,
    Ellipsis,
}

/// Tailwind color palette (zinc, amber, rose, etc.)
pub fn parse_tailwind_color(token: &str) -> Option<Color> {
    // Format: {color}-{shade} where shade is 50-950
    // Colors: zinc, amber, rose, slate, gray, neutral, stone, red, orange, yellow, lime, green, emerald, teal, cyan, sky, blue, indigo, violet, purple, fuchsia, pink
    let parts: Vec<&str> = token.split('-').collect();
    if parts.len() != 2 {
        return None;
    }
    let (color_name, shade_str) = (parts[0], parts[1]);
    let shade: u16 = shade_str.parse().ok()?;
    if !(50..=950).contains(&shade) || shade % 50 != 0 {
        return None;
    }

    // Simplified: map a few key colors. In reality, we'd have the full palette.
    // For now, return a reasonable approximation.
    let (r, g, b) = match color_name {
        "zinc" => zinc(shade),
        "amber" => amber(shade),
        "rose" => rose(shade),
        "slate" => slate(shade),
        "gray" | "grey" => gray(shade),
        "neutral" => neutral(shade),
        "stone" => stone(shade),
        "red" => red(shade),
        "orange" => orange(shade),
        "yellow" => yellow(shade),
        "lime" => lime(shade),
        "green" => green(shade),
        "emerald" => emerald(shade),
        "teal" => teal(shade),
        "cyan" => cyan(shade),
        "sky" => sky(shade),
        "blue" => blue(shade),
        "indigo" => indigo(shade),
        "violet" => violet(shade),
        "purple" => purple(shade),
        "fuchsia" => fuchsia(shade),
        "pink" => pink(shade),
        _ => return None,
    };
    Some(Color::rgba(r, g, b, 1.0))
}

fn zinc(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.98, 0.98, 0.98),
        100 => (0.94, 0.94, 0.95),
        200 => (0.84, 0.84, 0.86),
        300 => (0.68, 0.68, 0.71),
        400 => (0.44, 0.44, 0.48),
        500 => (0.28, 0.28, 0.31),
        600 => (0.20, 0.20, 0.24),
        700 => (0.14, 0.14, 0.17),
        800 => (0.09, 0.09, 0.10),
        900 => (0.06, 0.06, 0.07),
        950 => (0.04, 0.04, 0.04),
        _ => (0.5, 0.5, 0.5),
    }
}

fn amber(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (1.0, 0.98, 0.90),
        100 => (1.0, 0.95, 0.77),
        200 => (1.0, 0.89, 0.56),
        300 => (1.0, 0.81, 0.32),
        400 => (1.0, 0.73, 0.14),
        500 => (0.97, 0.62, 0.06),
        600 => (0.85, 0.48, 0.04),
        700 => (0.70, 0.34, 0.03),
        800 => (0.57, 0.26, 0.03),
        900 => (0.47, 0.21, 0.03),
        950 => (0.27, 0.11, 0.01),
        _ => (1.0, 0.7, 0.1),
    }
}

fn rose(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (1.0, 0.93, 0.94),
        100 => (1.0, 0.84, 0.87),
        200 => (1.0, 0.68, 0.74),
        300 => (1.0, 0.49, 0.59),
        400 => (1.0, 0.28, 0.43),
        500 => (0.96, 0.15, 0.37),
        600 => (0.83, 0.09, 0.27),
        700 => (0.69, 0.06, 0.22),
        800 => (0.57, 0.05, 0.19),
        900 => (0.49, 0.04, 0.18),
        950 => (0.28, 0.02, 0.10),
        _ => (1.0, 0.2, 0.4),
    }
}

fn slate(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.96, 0.97, 0.98),
        100 => (0.90, 0.92, 0.94),
        200 => (0.79, 0.82, 0.86),
        300 => (0.63, 0.67, 0.73),
        400 => (0.45, 0.50, 0.58),
        500 => (0.30, 0.35, 0.43),
        600 => (0.20, 0.25, 0.32),
        700 => (0.13, 0.17, 0.22),
        800 => (0.09, 0.11, 0.15),
        900 => (0.06, 0.08, 0.10),
        950 => (0.02, 0.03, 0.05),
        _ => (0.5, 0.55, 0.6),
    }
}

fn gray(shade: u16) -> (f32, f32, f32) {
    let v = match shade {
        50 => 0.98,
        100 => 0.93,
        200 => 0.83,
        300 => 0.71,
        400 => 0.56,
        500 => 0.40,
        600 => 0.31,
        700 => 0.22,
        800 => 0.16,
        900 => 0.11,
        950 => 0.06,
        _ => 0.5,
    };
    (v, v, v)
}

fn neutral(shade: u16) -> (f32, f32, f32) {
    gray(shade)
}

fn stone(shade: u16) -> (f32, f32, f32) {
    let v = match shade {
        50 => 0.98,
        100 => 0.94,
        200 => 0.85,
        300 => 0.71,
        400 => 0.56,
        500 => 0.41,
        600 => 0.29,
        700 => 0.20,
        800 => 0.15,
        900 => 0.09,
        950 => 0.04,
        _ => 0.5,
    };
    (v, v * 0.98, v * 0.95)
}

fn red(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (1.0, 0.93, 0.93),
        100 => (1.0, 0.83, 0.83),
        200 => (1.0, 0.65, 0.65),
        300 => (1.0, 0.44, 0.44),
        400 => (1.0, 0.26, 0.26),
        500 => (0.97, 0.13, 0.13),
        600 => (0.87, 0.08, 0.08),
        700 => (0.74, 0.06, 0.06),
        800 => (0.61, 0.05, 0.05),
        900 => (0.54, 0.04, 0.04),
        950 => (0.32, 0.02, 0.02),
        _ => (1.0, 0.2, 0.2),
    }
}

fn orange(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (1.0, 0.97, 0.91),
        100 => (1.0, 0.92, 0.77),
        200 => (1.0, 0.82, 0.56),
        300 => (1.0, 0.70, 0.33),
        400 => (1.0, 0.56, 0.11),
        500 => (0.99, 0.42, 0.03),
        600 => (0.90, 0.29, 0.02),
        700 => (0.77, 0.19, 0.02),
        800 => (0.64, 0.14, 0.02),
        900 => (0.53, 0.11, 0.02),
        950 => (0.31, 0.06, 0.01),
        _ => (1.0, 0.5, 0.1),
    }
}

fn yellow(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.99, 0.99, 0.89),
        100 => (1.0, 0.98, 0.70),
        200 => (1.0, 0.95, 0.42),
        300 => (1.0, 0.91, 0.12),
        400 => (1.0, 0.87, 0.01),
        500 => (0.96, 0.80, 0.01),
        600 => (0.82, 0.65, 0.01),
        700 => (0.68, 0.49, 0.01),
        800 => (0.54, 0.36, 0.01),
        900 => (0.44, 0.27, 0.01),
        950 => (0.26, 0.15, 0.00),
        _ => (1.0, 0.8, 0.0),
    }
}

fn lime(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.97, 0.99, 0.88),
        100 => (0.92, 0.98, 0.66),
        200 => (0.81, 0.95, 0.37),
        300 => (0.69, 0.91, 0.12),
        400 => (0.54, 0.85, 0.01),
        500 => (0.40, 0.77, 0.01),
        600 => (0.30, 0.65, 0.01),
        700 => (0.23, 0.53, 0.01),
        800 => (0.18, 0.41, 0.01),
        900 => (0.15, 0.32, 0.01),
        950 => (0.08, 0.18, 0.00),
        _ => (0.5, 0.8, 0.1),
    }
}

fn green(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.93, 0.99, 0.93),
        100 => (0.79, 0.95, 0.79),
        200 => (0.59, 0.88, 0.59),
        300 => (0.38, 0.78, 0.38),
        400 => (0.22, 0.66, 0.22),
        500 => (0.13, 0.55, 0.13),
        600 => (0.09, 0.44, 0.09),
        700 => (0.07, 0.34, 0.07),
        800 => (0.05, 0.27, 0.05),
        900 => (0.04, 0.21, 0.04),
        950 => (0.01, 0.11, 0.01),
        _ => (0.2, 0.6, 0.2),
    }
}

fn emerald(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.91, 0.99, 0.94),
        100 => (0.73, 0.96, 0.85),
        200 => (0.47, 0.91, 0.71),
        300 => (0.27, 0.83, 0.59),
        400 => (0.13, 0.72, 0.46),
        500 => (0.06, 0.60, 0.37),
        600 => (0.04, 0.48, 0.29),
        700 => (0.03, 0.38, 0.23),
        800 => (0.02, 0.30, 0.19),
        900 => (0.02, 0.25, 0.15),
        950 => (0.00, 0.13, 0.08),
        _ => (0.1, 0.6, 0.4),
    }
}

fn teal(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.91, 0.99, 0.98),
        100 => (0.69, 0.95, 0.93),
        200 => (0.40, 0.87, 0.84),
        300 => (0.20, 0.76, 0.73),
        400 => (0.09, 0.62, 0.60),
        500 => (0.05, 0.49, 0.47),
        600 => (0.04, 0.38, 0.37),
        700 => (0.03, 0.30, 0.29),
        800 => (0.02, 0.24, 0.23),
        900 => (0.02, 0.19, 0.18),
        950 => (0.01, 0.11, 0.11),
        _ => (0.1, 0.5, 0.5),
    }
}

fn cyan(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.89, 0.99, 0.99),
        100 => (0.65, 0.95, 0.95),
        200 => (0.36, 0.88, 0.89),
        300 => (0.16, 0.78, 0.82),
        400 => (0.04, 0.65, 0.72),
        500 => (0.02, 0.51, 0.59),
        600 => (0.01, 0.39, 0.47),
        700 => (0.01, 0.31, 0.37),
        800 => (0.01, 0.24, 0.29),
        900 => (0.01, 0.19, 0.23),
        950 => (0.00, 0.10, 0.12),
        _ => (0.0, 0.6, 0.7),
    }
}

fn sky(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.94, 0.98, 1.0),
        100 => (0.81, 0.93, 1.0),
        200 => (0.57, 0.84, 0.98),
        300 => (0.33, 0.71, 0.94),
        400 => (0.12, 0.56, 0.88),
        500 => (0.04, 0.42, 0.81),
        600 => (0.02, 0.31, 0.68),
        700 => (0.02, 0.24, 0.55),
        800 => (0.01, 0.19, 0.43),
        900 => (0.01, 0.15, 0.34),
        950 => (0.00, 0.08, 0.19),
        _ => (0.1, 0.5, 0.9),
    }
}

fn blue(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.92, 0.95, 1.0),
        100 => (0.77, 0.85, 0.98),
        200 => (0.54, 0.70, 0.94),
        300 => (0.33, 0.53, 0.88),
        400 => (0.18, 0.38, 0.80),
        500 => (0.12, 0.28, 0.71),
        600 => (0.09, 0.20, 0.59),
        700 => (0.08, 0.16, 0.47),
        800 => (0.07, 0.13, 0.37),
        900 => (0.06, 0.11, 0.30),
        950 => (0.03, 0.05, 0.16),
        _ => (0.2, 0.3, 0.8),
    }
}

fn indigo(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.94, 0.93, 1.0),
        100 => (0.81, 0.79, 0.98),
        200 => (0.60, 0.56, 0.94),
        300 => (0.42, 0.36, 0.88),
        400 => (0.27, 0.20, 0.81),
        500 => (0.20, 0.12, 0.71),
        600 => (0.16, 0.09, 0.59),
        700 => (0.13, 0.07, 0.47),
        800 => (0.11, 0.06, 0.38),
        900 => (0.09, 0.05, 0.30),
        950 => (0.04, 0.02, 0.16),
        _ => (0.3, 0.2, 0.7),
    }
}

fn violet(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.96, 0.93, 1.0),
        100 => (0.87, 0.81, 0.98),
        200 => (0.71, 0.60, 0.94),
        300 => (0.53, 0.37, 0.88),
        400 => (0.38, 0.20, 0.81),
        500 => (0.29, 0.11, 0.71),
        600 => (0.22, 0.08, 0.59),
        700 => (0.18, 0.06, 0.47),
        800 => (0.14, 0.05, 0.37),
        900 => (0.11, 0.04, 0.30),
        950 => (0.06, 0.02, 0.16),
        _ => (0.4, 0.2, 0.7),
    }
}

fn purple(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.98, 0.93, 1.0),
        100 => (0.91, 0.81, 0.98),
        200 => (0.80, 0.60, 0.94),
        300 => (0.66, 0.40, 0.88),
        400 => (0.51, 0.23, 0.81),
        500 => (0.40, 0.13, 0.71),
        600 => (0.33, 0.10, 0.59),
        700 => (0.26, 0.08, 0.47),
        800 => (0.21, 0.06, 0.37),
        900 => (0.17, 0.05, 0.30),
        950 => (0.09, 0.02, 0.16),
        _ => (0.5, 0.2, 0.7),
    }
}

fn fuchsia(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.98, 0.91, 0.98),
        100 => (0.91, 0.77, 0.91),
        200 => (0.80, 0.56, 0.80),
        300 => (0.66, 0.37, 0.66),
        400 => (0.52, 0.20, 0.52),
        500 => (0.42, 0.12, 0.42),
        600 => (0.33, 0.09, 0.33),
        700 => (0.26, 0.07, 0.26),
        800 => (0.21, 0.05, 0.21),
        900 => (0.17, 0.04, 0.17),
        950 => (0.09, 0.02, 0.09),
        _ => (0.5, 0.2, 0.5),
    }
}

fn pink(shade: u16) -> (f32, f32, f32) {
    match shade {
        50 => (0.99, 0.91, 0.96),
        100 => (0.97, 0.78, 0.88),
        200 => (0.92, 0.56, 0.73),
        300 => (0.85, 0.37, 0.59),
        400 => (0.76, 0.20, 0.43),
        500 => (0.67, 0.11, 0.37),
        600 => (0.57, 0.08, 0.27),
        700 => (0.47, 0.06, 0.22),
        800 => (0.38, 0.05, 0.19),
        900 => (0.31, 0.04, 0.18),
        950 => (0.18, 0.02, 0.10),
        _ => (0.7, 0.2, 0.4),
    }
}

/// Parse a font size token like `text-xl`, `text-2xl`, etc.
pub fn parse_font_size(token: &str) -> Option<FontSize> {
    if let Some(size_str) = token.strip_prefix("text-") {
        return match size_str {
            "xs" => Some(FontSize::Xs),
            "sm" => Some(FontSize::Sm),
            "base" => Some(FontSize::Base),
            "lg" => Some(FontSize::Lg),
            "xl" => Some(FontSize::Xl),
            "2xl" => Some(FontSize::X2l),
            "3xl" => Some(FontSize::X3l),
            "4xl" => Some(FontSize::X4l),
            "5xl" => Some(FontSize::X5l),
            "6xl" => Some(FontSize::X6l),
            "7xl" => Some(FontSize::X7l),
            "8xl" => Some(FontSize::X8l),
            "9xl" => Some(FontSize::X9l),
            _ => {
                // Try to parse as pixel value: text-[14px] or text-14
                if size_str.ends_with("px") {
                    size_str.strip_suffix("px").and_then(|s| s.parse().ok()).map(FontSize::Px)
                } else if size_str.ends_with("rem") {
                    size_str.strip_suffix("rem").and_then(|s| s.parse().ok()).map(FontSize::Rem)
                } else {
                    size_str.parse().ok().map(FontSize::Px)
                }
            }
        };
    }
    None
}

/// Parse a font token like `font-sans`, `font-mono`, `font-serif`, or `font-(name)=(bold italic)`
pub fn parse_font_family(token: &str) -> Option<(String, Option<u16>, Option<FontStyle>)> {
    if let Some(family) = token.strip_prefix("font-") {
        // Check for font-(name)=(bold italic) syntax
        if let Some(paren_start) = family.find('(') {
            if let Some(paren_end) = family.find(')') {
                let mut name = family[..paren_start].to_string();
                // Strip trailing '=' if present (font-(name)=(...) syntax)
                if name.ends_with('=') {
                    name = name[..name.len()-1].to_string();
                }
                let modifiers = &family[paren_start + 1..paren_end];
                let mut weight = None;
                let mut style = None;
                for m in modifiers.split_whitespace() {
                    match m {
                        "bold" => weight = Some(700),
                        "medium" => weight = Some(500),
                        "semibold" => weight = Some(600),
                        "light" => weight = Some(300),
                        "italic" => style = Some(FontStyle::Italic),
                        "oblique" => style = Some(FontStyle::Oblique),
                        _ => {}
                    }
                }
                return Some((name, weight, style));
            }
        }
        // Simple family name
        return Some((family.to_string(), None, None));
    }
    None
}

/// Parse a spacing token like `p-4`, `px-2`, `py-3`, `m-4`, `mx-auto`, etc.
pub fn parse_spacing(token: &str, base: f32) -> Option<Spacing> {
    // Tailwind spacing scale: 0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 72, 80, 96
    let spacing_scale = |n: u32| -> f32 {
        (match n {
            0 => 0.0,
            1 => 0.25,
            2 => 0.5,
            3 => 0.75,
            4 => 1.0,
            5 => 1.25,
            6 => 1.5,
            8 => 2.0,
            10 => 2.5,
            12 => 3.0,
            14 => 3.5,
            16 => 4.0,
            20 => 5.0,
            24 => 6.0,
            28 => 7.0,
            32 => 8.0,
            36 => 9.0,
            40 => 10.0,
            44 => 11.0,
            48 => 12.0,
            52 => 13.0,
            56 => 14.0,
            60 => 15.0,
            64 => 16.0,
            72 => 18.0,
            80 => 20.0,
            96 => 24.0,
            _ => n as f32 * 0.25,
        }) * base
    };

    if let Some(rest) = token.strip_prefix("p-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::uniform(v));
    }
    if let Some(rest) = token.strip_prefix("px-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::horizontal(v));
    }
    if let Some(rest) = token.strip_prefix("py-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::vertical(v));
    }
    if let Some(rest) = token.strip_prefix("pt-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: v, right: 0.0, bottom: 0.0, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("pr-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: v, bottom: 0.0, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("pb-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: 0.0, bottom: v, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("pl-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: 0.0, bottom: 0.0, left: v });
    }
    if let Some(rest) = token.strip_prefix("m-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::uniform(v));
    }
    if let Some(rest) = token.strip_prefix("mx-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::horizontal(v));
    }
    if let Some(rest) = token.strip_prefix("my-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing::vertical(v));
    }
    if let Some(rest) = token.strip_prefix("mt-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: v, right: 0.0, bottom: 0.0, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("mr-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: v, bottom: 0.0, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("mb-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: 0.0, bottom: v, left: 0.0 });
    }
    if let Some(rest) = token.strip_prefix("ml-") {
        let n: u32 = rest.parse().ok()?;
        let v = spacing_scale(n);
        return Some(Spacing { top: 0.0, right: 0.0, bottom: 0.0, left: v });
    }
    if token == "mx-auto" {
        return Some(Spacing::horizontal(f32::NAN)); // special value for auto
    }
    None
}

/// Parse the style attribute string into StyleDecls.
pub fn parse_style_attribute(style: &str, base_font_size: f32) -> StyleDecls {
    let mut decls = StyleDecls::default();
    let mut custom = HashMap::new();

    for decl in style.split(';') {
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        let parts: Vec<&str> = decl.splitn(2, ':').collect();
        if parts.len() != 2 {
            continue;
        }
        let prop = parts[0].trim();
        let value = parts[1].trim();

        // Try Tailwind-style tokens first
        if let Some(color) = parse_tailwind_color(value) {
            match prop {
                "color" | "text-color" => decls.color = Some(color),
                "background-color" | "bg" | "background" => decls.background_color = Some(color),
                "border-color" => {
                    if let Some(mut border) = decls.border {
                        border.color = color;
                        decls.border = Some(border);
                    } else {
                        decls.border = Some(Border { width: 1.0, color, style: BorderStyle::Solid });
                    }
                }
                _ => {}
            }
            continue;
        }

        if let Some(fs) = parse_font_size(value) {
            if prop == "font-size" || prop == "text" {
                decls.font_size = Some(fs);
                continue;
            }
        }

        if let Some((family, weight, style)) = parse_font_family(value) {
            if prop == "font-family" || prop == "font" {
                decls.font_family = Some(family);
                if let Some(w) = weight { decls.font_weight = Some(w); }
                if let Some(s) = style { decls.font_style = Some(s); }
                continue;
            }
        }

        if let Some(spacing) = parse_spacing(value, base_font_size) {
            match prop {
                "padding" => decls.padding = Some(spacing),
                "margin" => decls.margin = Some(spacing),
                _ => {}
            }
            continue;
        }

        // Standard CSS properties
        match prop {
            "font-size" => {
                if let Ok(px) = value.strip_suffix("px").unwrap_or(value).parse::<f32>() {
                    decls.font_size = Some(FontSize::Px(px));
                } else if let Ok(rem) = value.strip_suffix("rem").unwrap_or(value).parse::<f32>() {
                    decls.font_size = Some(FontSize::Rem(rem));
                }
            }
            "font-weight" => {
                if let Ok(w) = value.parse::<u16>() {
                    decls.font_weight = Some(w);
                } else {
                    decls.font_weight = Some(match value {
                        "normal" => 400,
                        "bold" => 700,
                        "bolder" => 800,
                        "lighter" => 300,
                        "medium" => 500,
                        "semibold" => 600,
                        _ => 400,
                    });
                }
            }
            "font-style" => {
                decls.font_style = Some(match value {
                    "italic" => FontStyle::Italic,
                    "oblique" => FontStyle::Oblique,
                    _ => FontStyle::Normal,
                });
            }
            "font-family" => decls.font_family = Some(value.trim_matches('"').trim_matches('\'').to_string()),
            "line-height" => {
                if let Ok(v) = value.parse::<f32>() {
                    decls.line_height = Some(v);
                }
            }
            "letter-spacing" => {
                if let Ok(px) = value.strip_suffix("px").unwrap_or(value).parse::<f32>() {
                    decls.letter_spacing = Some(px);
                }
            }
            "text-align" => {
                decls.text_align = Some(match value {
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    "justify" => TextAlign::Justify,
                    _ => TextAlign::Left,
                });
            }
            "display" => {
                decls.display = Some(match value {
                    "flex" => Display::Flex,
                    "inline-flex" => Display::InlineFlex,
                    "grid" => Display::Grid,
                    "inline-block" => Display::InlineBlock,
                    "inline" => Display::Inline,
                    "none" => Display::None,
                    _ => Display::Block,
                });
            }
            "flex-direction" => {
                decls.flex_direction = Some(match value {
                    "row-reverse" => FlexDirection::RowReverse,
                    "column" => FlexDirection::Column,
                    "column-reverse" => FlexDirection::ColumnReverse,
                    _ => FlexDirection::Row,
                });
            }
            "justify-content" => {
                decls.justify_content = Some(match value {
                    "flex-end" => JustifyContent::FlexEnd,
                    "center" => JustifyContent::Center,
                    "space-between" => JustifyContent::SpaceBetween,
                    "space-around" => JustifyContent::SpaceAround,
                    "space-evenly" => JustifyContent::SpaceEvenly,
                    _ => JustifyContent::FlexStart,
                });
            }
            "align-items" => {
                decls.align_items = Some(match value {
                    "flex-end" => AlignItems::FlexEnd,
                    "center" => AlignItems::Center,
                    "baseline" => AlignItems::Baseline,
                    "stretch" => AlignItems::Stretch,
                    _ => AlignItems::FlexStart,
                });
            }
            "gap" => {
                if let Ok(px) = value.strip_suffix("px").unwrap_or(value).parse::<f32>() {
                    decls.gap = Some(px);
                }
            }
            "border" => {
                // Simplified: "1px solid amber-400"
                let parts: Vec<&str> = value.split_whitespace().collect();
                let mut border = Border { width: 1.0, color: Color::rgba(1.0, 1.0, 1.0, 1.0), style: BorderStyle::Solid };
                for part in parts {
                    if let Ok(px) = part.strip_suffix("px").unwrap_or(part).parse::<f32>() {
                        border.width = px;
                    } else if let Some(color) = parse_tailwind_color(part) {
                        border.color = color;
                    } else {
                        border.style = match part {
                            "dashed" => BorderStyle::Dashed,
                            "dotted" => BorderStyle::Dotted,
                            "double" => BorderStyle::Double,
                            "none" => BorderStyle::None,
                            _ => BorderStyle::Solid,
                        };
                    }
                }
                decls.border = Some(border);
            }
            "border-radius" => {
                if let Ok(px) = value.strip_suffix("px").unwrap_or(value).parse::<f32>() {
                    decls.border_radius = Some(px);
                }
            }
            "width" => {
                decls.width = Some(parse_dimension(value));
            }
            "height" => {
                decls.height = Some(parse_dimension(value));
            }
            "max-width" => {
                decls.max_width = Some(parse_dimension(value));
            }
            "max-height" => {
                decls.max_height = Some(parse_dimension(value));
            }
            "position" => {
                decls.position = Some(match value {
                    "relative" => Position::Relative,
                    "absolute" => Position::Absolute,
                    "fixed" => Position::Fixed,
                    "sticky" => Position::Sticky,
                    _ => Position::Static,
                });
            }
            "top" => decls.top = Some(parse_dimension(value)),
            "right" => decls.right = Some(parse_dimension(value)),
            "bottom" => decls.bottom = Some(parse_dimension(value)),
            "left" => decls.left = Some(parse_dimension(value)),
            "z-index" => {
                if let Ok(v) = value.parse::<i32>() {
                    decls.z_index = Some(v);
                }
            }
            "opacity" => {
                if let Ok(v) = value.parse::<f32>() {
                    decls.opacity = Some(v.clamp(0.0, 1.0));
                }
            }
            "overflow" => {
                decls.overflow = Some(match value {
                    "hidden" => Overflow::Hidden,
                    "scroll" => Overflow::Scroll,
                    "auto" => Overflow::Auto,
                    _ => Overflow::Visible,
                });
            }
            "white-space" => {
                decls.white_space = Some(match value {
                    "nowrap" => WhiteSpace::NoWrap,
                    "pre" => WhiteSpace::Pre,
                    "pre-wrap" => WhiteSpace::PreWrap,
                    "pre-line" => WhiteSpace::PreLine,
                    _ => WhiteSpace::Normal,
                });
            }
            "text-overflow" => {
                decls.text_overflow = Some(match value {
                    "ellipsis" => TextOverflow::Ellipsis,
                    _ => TextOverflow::Clip,
                });
            }
            _ => {
                custom.insert(prop.to_string(), value.to_string());
            }
        }
    }

    decls.custom = custom;
    decls
}

fn parse_dimension(value: &str) -> Dimension {
    if value == "auto" {
        return Dimension::Auto;
    }
    if let Some(px) = value.strip_suffix("px") {
        return px.parse().map(Dimension::Px).unwrap_or(Dimension::Auto);
    }
    if let Some(rem) = value.strip_suffix("rem") {
        return rem.parse().map(Dimension::Rem).unwrap_or(Dimension::Auto);
    }
    if let Some(em) = value.strip_suffix("em") {
        return em.parse().map(Dimension::Em).unwrap_or(Dimension::Auto);
    }
    if let Some(vw) = value.strip_suffix("vw") {
        return vw.parse().map(Dimension::Vw).unwrap_or(Dimension::Auto);
    }
    if let Some(vh) = value.strip_suffix("vh") {
        return vh.parse().map(Dimension::Vh).unwrap_or(Dimension::Auto);
    }
    if let Some(pct) = value.strip_suffix("%") {
        return pct.parse().map(Dimension::Percent).unwrap_or(Dimension::Auto);
    }
    value.parse().map(Dimension::Px).unwrap_or(Dimension::Auto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lion_paint::Color;

    #[test]
    fn parses_tailwind_colors() {
        let style = "color: amber-400; background: zinc-950;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.color, Some(Color::rgba(1.0, 0.73, 0.14, 1.0)));
        assert_eq!(decls.background_color, Some(Color::rgba(0.04, 0.04, 0.04, 1.0)));
    }

    #[test]
    fn parses_font_size_tokens() {
        let style = "font-size: text-xl;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.font_size, Some(FontSize::Xl));
        assert!((decls.font_size.unwrap().to_px(16.0) - 20.0).abs() < 0.1);
    }

    #[test]
    fn parses_font_family_with_modifiers() {
        let style = "font-family: font-inter=(bold italic);";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.font_family, Some("inter".into()));
        assert_eq!(decls.font_weight, Some(700));
        assert_eq!(decls.font_style, Some(FontStyle::Italic));
    }

    #[test]
    fn parses_spacing() {
        let style = "padding: p-4; margin: m-2;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.padding, Some(Spacing::uniform(16.0))); // 4 * 0.25 * 16 = 16
        assert_eq!(decls.margin, Some(Spacing::uniform(8.0)));   // 2 * 0.25 * 16 = 8
    }

    #[test]
    fn parses_flexbox() {
        let style = "display: flex; flex-direction: column; justify-content: center; align-items: stretch; gap: 8px;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.display, Some(Display::Flex));
        assert_eq!(decls.flex_direction, Some(FlexDirection::Column));
        assert_eq!(decls.justify_content, Some(JustifyContent::Center));
        assert_eq!(decls.align_items, Some(AlignItems::Stretch));
        assert_eq!(decls.gap, Some(8.0));
    }

    #[test]
    fn parses_border() {
        let style = "border: 2px solid rose-500;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.border.unwrap().width, 2.0);
        assert_eq!(decls.border.unwrap().color, Color::rgba(0.96, 0.15, 0.37, 1.0));
    }

    #[test]
    fn parses_standard_css() {
        let style = "color: #ff0000; font-size: 14px; font-weight: 600;";
        let decls = parse_style_attribute(style, 16.0);
        assert_eq!(decls.font_size, Some(FontSize::Px(14.0)));
        assert_eq!(decls.font_weight, Some(600));
        // Note: hex colors not parsed in this test, would fall to custom
    }
}