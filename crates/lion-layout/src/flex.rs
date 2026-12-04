//! Flexbox layout algorithm (subset).

use lion_css::{ComputedStyle, Display, FlexDirection, JustifyContent, AlignItems};
use lion_dom::tree::Node;
use lion_dom::Border;

use crate::geometry::{LayoutBox, LayoutPoint, LayoutRect, LayoutSize, BorderWidths};

/// Flexbox layout context.
pub struct FlexLayout {
    pub containing_block: LayoutRect,
    pub cursor: LayoutPoint,
}

impl FlexLayout {
    pub fn new(containing_block: LayoutRect) -> Self {
        Self {
            containing_block,
            cursor: LayoutPoint::new(containing_block.origin.x, containing_block.origin.y),
        }
    }

    /// Layout a flex container and its children.
    pub fn layout_flex_container(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        // Apply margin-top
        self.cursor.y += style.margin.top;

        let direction = style.flex_direction;
        let justify = style.justify_content;
        let align = style.align_items;
        let gap = style.gap;

        // Calculate available space
        let available_width = self.containing_block.size.width
            - style.padding.sum_horizontal()
            - style.margin.sum_horizontal();
        let available_height = self.containing_block.size.height
            - style.padding.sum_vertical()
            - style.margin.sum_vertical();

        // Layout children first to get their sizes
        let mut child_boxes = Vec::new();
        let mut total_main_size = 0.0f32;
        let mut max_cross_size = 0.0f32;

        for child in node.children() {
            let child_style = ComputedStyle::default(); // In real impl, get from cascade
            let child_box = self.layout_flex_item(&child, &child_style, direction);
            let main_size = match direction {
                FlexDirection::Row | FlexDirection::RowReverse => child_box.margin_box().size.width,
                FlexDirection::Column | FlexDirection::ColumnReverse => child_box.margin_box().size.height,
            };
            let cross_size = match direction {
                FlexDirection::Row | FlexDirection::RowReverse => child_box.margin_box().size.height,
                FlexDirection::Column | FlexDirection::ColumnReverse => child_box.margin_box().size.width,
            };
            total_main_size += main_size;
            max_cross_size = max_cross_size.max(cross_size);
            child_boxes.push((child_box, main_size, cross_size));
        }

        // Add gaps
        if child_boxes.len() > 1 {
            total_main_size += gap * (child_boxes.len() - 1) as f32;
        }

        // Calculate main-axis start position based on justify-content
        let main_start = match justify {
            JustifyContent::FlexStart => 0.0,
            JustifyContent::FlexEnd => available_width - total_main_size,
            JustifyContent::Center => (available_width - total_main_size) / 2.0,
            JustifyContent::SpaceBetween => {
                if child_boxes.len() <= 1 { 0.0 } else { 0.0 } // handled in distribution
            }
            JustifyContent::SpaceAround => {
                if child_boxes.is_empty() { 0.0 } else { (available_width - total_main_size) / (child_boxes.len() * 2) as f32 }
            }
            JustifyContent::SpaceEvenly => {
                if child_boxes.is_empty() { 0.0 } else { (available_width - total_main_size) / (child_boxes.len() + 1) as f32 }
            }
        };

        // Position children
        let mut main_pos = main_start;
        let cross_start = match align {
            AlignItems::FlexStart => 0.0,
            AlignItems::FlexEnd => available_height - max_cross_size,
            AlignItems::Center => (available_height - max_cross_size) / 2.0,
            AlignItems::Stretch => 0.0,
            AlignItems::Baseline => 0.0, // simplified
        };

        for (mut child_box, main_size, cross_size) in child_boxes {
            let child_main_pos = main_pos;
            let child_cross_pos = cross_start;

            match direction {
                FlexDirection::Row | FlexDirection::RowReverse => {
                    let x = if matches!(direction, FlexDirection::RowReverse) {
                        available_width - main_pos - main_size
                    } else {
                        self.containing_block.origin.x + style.margin.left + style.padding.left + main_pos
                    };
                    let y = self.containing_block.origin.y + style.margin.top + style.padding.top + child_cross_pos;
                    child_box.content.origin = LayoutPoint::new(x, y);
                }
                FlexDirection::Column | FlexDirection::ColumnReverse => {
                    let x = self.containing_block.origin.x + style.margin.left + style.padding.left + child_cross_pos;
                    let y = if matches!(direction, FlexDirection::ColumnReverse) {
                        available_height - main_pos - main_size
                    } else {
                        self.containing_block.origin.y + style.margin.top + style.padding.top + main_pos
                    };
                    child_box.content.origin = LayoutPoint::new(x, y);
                }
            }

            main_pos += main_size + gap;
        }

        // Return container box
        let container_height = match direction {
            FlexDirection::Row | FlexDirection::RowReverse => max_cross_size,
            FlexDirection::Column | FlexDirection::ColumnReverse => total_main_size,
        };

        let mut container = LayoutBox::new(LayoutRect::new(
            self.containing_block.origin.x + style.margin.left,
            self.containing_block.origin.y + style.margin.top,
            available_width,
            container_height,
        ));
        container.padding = style.padding;
        container.margin = style.margin;
        if let Some(css_border) = &style.border {
            container.set_border_from_css(css_border);
        }

        container
    }

    fn layout_flex_item(&mut self, node: &Node, style: &ComputedStyle, direction: FlexDirection) -> LayoutBox {
        // Simplified: just create a box for the item
        let size = match direction {
            FlexDirection::Row | FlexDirection::RowReverse => LayoutSize::new(100.0, 50.0),
            FlexDirection::Column | FlexDirection::ColumnReverse => LayoutSize::new(50.0, 100.0),
        };

        let mut box_ = LayoutBox::new(LayoutRect::new(0.0, 0.0, size.width, size.height));
        box_.margin = style.margin;
        box_.padding = style.padding;
        if let Some(css_border) = &style.border {
            box_.set_border_from_css(css_border);
        }

        box_
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::parse::parse_html;
    use lion_css::computed::ComputedStyle;

    #[test]
    fn flex_layout_row() {
        let html = r#"<div style="display: flex; flex-direction: row;"><span>1</span><span>2</span></div>"#;
        let doc = parse_html(html).expect("parse");
        let mut flex = FlexLayout::new(crate::geometry::LayoutRect::new(0.0, 0.0, 800.0, 600.0));
        let style = ComputedStyle { display: Display::Flex, flex_direction: FlexDirection::Row, ..Default::default() };
        let box_ = flex.layout_flex_container(&doc.root, &style);
        assert!(box_.content.size.width > 0.0);
    }

    #[test]
    fn flex_layout_column() {
        let html = r#"<div style="display: flex; flex-direction: column;"><span>1</span><span>2</span></div>"#;
        let doc = parse_html(html).expect("parse");
        let mut flex = FlexLayout::new(crate::geometry::LayoutRect::new(0.0, 0.0, 800.0, 600.0));
        let style = ComputedStyle { display: Display::Flex, flex_direction: FlexDirection::Column, ..Default::default() };
        let box_ = flex.layout_flex_container(&doc.root, &style);
        assert!(box_.content.size.height > 0.0);
    }
}