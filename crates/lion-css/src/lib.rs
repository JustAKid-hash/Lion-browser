//! LionCSS — style attribute engine for Lion.
//!
//! No classes, no selectors. All styling lives in `style` attributes
//! using Tailwind-inspired tokens.

#![forbid(unsafe_code)]

pub mod computed;
pub mod cascade;

pub use computed::{ComputedStyle, StyleResolver};
pub use cascade::cascade_styles;

// Re-export CSS types from lion-dom
pub use lion_dom::{FontSize, FontStyle, TextAlign, Display, FlexDirection, JustifyContent, AlignItems, Spacing, Border, BorderStyle, Dimension, Position, Overflow, WhiteSpace, TextOverflow};

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::style_attr::{parse_style_attribute, FontSize, Spacing};
    use lion_paint::Color;

    #[test]
    fn computed_style_from_decls() {
        let decls = parse_style_attribute("color: amber-400; font-size: text-xl;", 16.0);
        let style = ComputedStyle::from_decls(&decls, 16.0);
        assert_eq!(style.color, Some(Color::rgba(1.0, 0.73, 0.14, 1.0)));
        assert_eq!(style.font_size, Some(20.0)); // text-xl = 1.25 * 16
    }
}