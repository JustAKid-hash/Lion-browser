//! HTML rendering pipeline: parse -> style -> layout -> paint.

use lion_dom::{parse_html, tree::Node};
use lion_css::{cascade_styles, ComputedStyle, StyleResolver};
use lion_layout::{BlockLayout, geometry::{LayoutPoint, LayoutRect, LayoutSize}};
use lion_paint::{DisplayList, Item, Color, TextStyle, Point, Rect, Radius, Size};

/// Render an HTML document to a display list at the given design size.
pub fn render_html(html: &str, size: Size, palette: &crate::theme::Palette) -> DisplayList {
    let document = match parse_html(html) {
        Ok(doc) => doc,
        Err(_) => return build_error_page(size, palette, "Failed to parse HTML"),
    };

    // Cascade styles through the DOM
    let cascade = cascade_styles(&document.root);

    // Build style resolver
    let resolver = StyleResolver::new(16.0);

    // Layout the document
    let containing_block = LayoutRect::new(0.0, 0.0, size.w, size.h);
    let mut block_layout = BlockLayout::new(containing_block);

    let root_style = resolver.resolve(&document.root, None);
    let _root_box = block_layout.layout_node(&document.root, &root_style);

    // Paint the layout tree to a display list
    let mut display_list = DisplayList::new(size, palette.bg);
    paint_node(&document.root, &root_style, &mut display_list, palette, 0.0, 0.0);

    display_list
}

fn paint_node(
    node: &Node,
    style: &ComputedStyle,
    list: &mut DisplayList,
    palette: &crate::theme::Palette,
    x: f32,
    y: f32,
) {
    // Paint text content
    if node.is_text() {
        if let Some(text) = node.text_content() {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let font_size = style.font_size.unwrap_or(16.0);
                let color = style.color.unwrap_or(palette.text);
                let weight = style.font_weight;
                let text_style = TextStyle::new(font_size, color).weight(weight);
                list.push(Item::text(x, y, trimmed, text_style));
            }
        }
    }

    // Recurse into children
    let mut child_y = y;
    for child in node.children() {
        let child_style = style.clone(); // In real impl, get from cascade
        paint_node(&child, &child_style, list, palette, x, child_y);
        child_y += 20.0; // rough line height
    }
}

fn build_error_page(size: Size, palette: &crate::theme::Palette, message: &str) -> DisplayList {
    let mut list = DisplayList::new(size, palette.bg);
    let style = TextStyle::new(16.0, palette.text);
    list.push(Item::text(50.0, 50.0, message, style));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::DARK;

    #[test]
    fn renders_simple_html() {
        let html = "<html><body><h1>Hello</h1></body></html>";
        let list = render_html(html, Size::new(800.0, 600.0), &DARK);
        assert!(!list.is_empty());
    }
}