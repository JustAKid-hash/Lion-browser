//! Colour and type tokens for Lion's own surfaces.
//!
//! These are the same values the browser chrome uses (see
//! `godot/ui/lion_theme.tres`), so a page and the frame around it share one
//! palette. Values are Tailwind's zinc and amber ramps, which keeps them
//! familiar and makes the eventual LionCSS token table a direct mapping.

use lion_paint::Color;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Page background, zinc-950.
    pub bg: Color,
    /// Bar and card background, zinc-900.
    pub surface: Color,
    /// Raised surface, zinc-800.
    pub surface_alt: Color,
    /// Primary text, zinc-100.
    pub text: Color,
    /// Secondary text, zinc-400.
    pub muted: Color,
    /// Tertiary text, zinc-500.
    pub faint: Color,
    /// Hairlines, zinc-800.
    pub line: Color,
    /// Accent, amber-400.
    pub accent: Color,
    /// Failure, rose-500.
    pub danger: Color,
}

/// Lion's dark palette. The product has one look, and it is this one.
pub const DARK: Palette = Palette {
    bg: Color::rgb(0.039, 0.039, 0.043),
    surface: Color::rgb(0.071, 0.071, 0.082),
    surface_alt: Color::rgb(0.110, 0.110, 0.125),
    text: Color::rgb(0.957, 0.957, 0.961),
    muted: Color::rgb(0.631, 0.631, 0.667),
    faint: Color::rgb(0.443, 0.443, 0.478),
    line: Color::rgb(0.149, 0.149, 0.173),
    accent: Color::rgb(0.984, 0.749, 0.141),
    danger: Color::rgb(0.957, 0.247, 0.369),
};

impl Palette {
    pub fn dark() -> Self {
        DARK
    }
}
