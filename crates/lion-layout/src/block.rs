//! Block layout algorithm.

use lion_css::computed::ComputedStyle;
use lion_dom::tree::Node;
use lion_dom::{Dimension, Spacing, Border};

use crate::geometry::{LayoutBox, LayoutPoint, LayoutRect, LayoutSize, BorderWidths};
use crate::inline::InlineLayout;
use crate::flex::FlexLayout;

/// Block layout context.
pub struct BlockLayout {
    pub containing_block: LayoutRect,
    pub cursor: LayoutPoint,
    pub current_line: Option<InlineLayout>,
}

impl BlockLayout {
    pub fn new(containing_block: LayoutRect) -> Self {
        Self {
            containing_block,
            cursor: LayoutPoint::new(containing_block.origin.x, containing_block.origin.y),
            current_line: None,
        }
    }

    /// Layout a block-level node and its descendants.
    pub fn layout_node(
        &mut self,
        node: &Node,
        style: &ComputedStyle,
    ) -> LayoutBox {
        if style.display.is_block() {
            self.layout_block(node, style)
        } else if style.display.is_inline() {
            self.layout_inline(node, style)
        } else {
            self.layout_flex(node, style)
        }
    }

    fn layout_block(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        // Move to next line if we have a pending inline layout
        if let Some(mut inline) = self.current_line.take() {
            let line_box = inline.finish(self.containing_block.size.width);
            self.cursor.y += line_box.content.size.height;
            self.cursor.x = self.containing_block.origin.x;
        }

        // Apply margin-top
        self.cursor.y += style.margin.top;

        // Calculate content width
        let available_width = self.containing_block.size.width
            - style.padding.sum_horizontal()
            - style.border_left_width().unwrap_or(0.0)
            - style.border_right_width().unwrap_or(0.0)
            - style.margin.sum_horizontal();

        let content_width = style.width.resolve(available_width).min(available_width);

        // Position the box
        let box_origin = LayoutPoint::new(
            self.containing_block.origin.x + style.margin.left + style.padding.left + style.border_left_width().unwrap_or(0.0),
            self.cursor.y,
        );

        let mut box_ = LayoutBox::new(LayoutRect::new(
            box_origin.x,
            box_origin.y,
            content_width,
            0.0, // height determined by children
        ));
        box_.padding = style.padding;
        box_.margin = style.margin;
        if let Some(css_border) = &style.border {
            box_.set_border_from_css(css_border);
        }

        // Layout children
        let mut max_child_bottom = box_origin.y;
        for child in node.children() {
            let child_style = style.clone(); // In real impl, get from cascade
            let child_box = self.layout_node(&child, &child_style);
            max_child_bottom = max_child_bottom.max(child_box.margin_box().max_y());
        }

        // Box height from children
        let content_height = max_child_bottom - box_origin.y;
        box_.content.size.height = content_height;

        // Apply margin-bottom
        self.cursor.y = max_child_bottom + style.margin.bottom;
        self.cursor.x = self.containing_block.origin.x;

        box_
    }

    fn layout_inline(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        let line = self.current_line.get_or_insert_with(|| InlineLayout::new(self.containing_block.size.width));
        let box_ = line.add_inline(node, style);
        box_
    }

    fn layout_flex(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        // Finish any pending inline layout
        if let Some(mut inline) = self.current_line.take() {
            let line_box = inline.finish(self.containing_block.size.width);
            self.cursor.y += line_box.content.size.height;
            self.cursor.x = self.containing_block.origin.x;
        }

        let mut flex = FlexLayout::new(self.containing_block);
        let box_ = flex.layout_flex_container(node, style);
        self.cursor.y = box_.margin_box().max_y() + style.margin.bottom;
        box_
    }
}