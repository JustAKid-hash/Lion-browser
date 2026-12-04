//! Lion Layout Engine — block/inline flow, flexbox subset, text shaping.
//!
//! Takes a styled DOM tree and produces a `lion_paint::DisplayList`.

#![forbid(unsafe_code)]

pub mod block;
pub mod flex;
pub mod inline;
pub mod text;
pub mod geometry;

pub use block::BlockLayout;
pub use flex::FlexLayout;
pub use inline::InlineLayout;
pub use text::{TextShaper, ShapedLine};
pub use geometry::{LayoutBox, LayoutPoint, LayoutSize, LayoutRect};

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::parse::parse_html;
    use lion_css::cascade::cascade_styles;

    #[test]
    fn layouts_simple_block() {
        let html = r#"<div style="width: 200px; height: 100px; background: amber-400;"></div>"#;
        let doc = parse_html(html).expect("parse");
        let cascade = cascade_styles(&doc.root);
        // Just verify it doesn't panic
        assert!(!cascade.is_empty());
    }
}