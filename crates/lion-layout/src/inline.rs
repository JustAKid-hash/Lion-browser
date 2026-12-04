//! Inline layout algorithm (text and inline elements).

use lion_css::computed::ComputedStyle;
use lion_dom::tree::Node;
use lion_dom::TextAlign;

use crate::geometry::{LayoutBox, LayoutPoint, LayoutRect, LayoutSize, Spacing, BorderWidths};
use crate::text::TextShaper;

/// Inline layout context for a single line.
pub struct InlineLayout {
    pub max_width: f32,
    pub x: f32,
    pub y: f32,
    pub line_height: f32,
    pub baseline: f32,
    pub items: Vec<InlineItem>,
    pub shaper: Option<TextShaper>,
}

#[derive(Clone, Debug)]
pub enum InlineItem {
    Text {
        text: String,
        style: ComputedStyle,
        rect: LayoutRect,
        baseline: f32,
    },
    Box {
        box_: LayoutBox,
        baseline: f32,
    },
    AtomicInline {
        box_: LayoutBox,
        baseline: f32,
    },
}

impl InlineLayout {
    pub fn new(max_width: f32) -> Self {
        Self {
            max_width,
            x: 0.0,
            y: 0.0,
            line_height: 0.0,
            baseline: 0.0,
            items: Vec::new(),
            shaper: None,
        }
    }

    pub fn set_shaper(&mut self, shaper: TextShaper) {
        self.shaper = Some(shaper);
    }

    /// Add an inline-level node to the line.
    pub fn add_inline(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        if node.is_text() {
            self.add_text(node.text_content().unwrap_or_default(), style)
        } else {
            self.add_inline_box(node, style)
        }
    }

    fn add_text(&mut self, text: String, style: &ComputedStyle) -> LayoutBox {
        if text.trim().is_empty() {
            return LayoutBox::new(LayoutRect::zero());
        }

        let font_size = style.font_size.unwrap_or(16.0);
        let font_family = style.font_family.clone().unwrap_or_else(|| "system-ui".into());

        // Use simple measurement for now (HarfBuzz integration would go here)
        let advance = text.chars().count() as f32 * font_size * 0.6;
        let ascent = font_size * 0.8;
        let descent = font_size * 0.2;
        let line_h = ascent + descent;

        self.line_height = self.line_height.max(line_h);
        self.baseline = self.baseline.max(ascent);

        let rect = LayoutRect::new(self.x, self.y - ascent, advance, line_h);
        self.items.push(InlineItem::Text {
            text,
            style: style.clone(),
            rect,
            baseline: ascent,
        });

        self.x += advance;

        LayoutBox::new(rect)
    }

    fn add_inline_box(&mut self, node: &Node, style: &ComputedStyle) -> LayoutBox {
        let box_ = LayoutBox::new(LayoutRect::new(self.x, self.y, 0.0, 0.0));
        // For inline-block, we'd layout children here
        self.x += 0.0; // placeholder
        self.items.push(InlineItem::Box {
            box_: box_.clone(),
            baseline: 0.0,
        });
        box_
    }

    /// Finish the line, returning the line box.
    pub fn finish(mut self, container_width: f32) -> LayoutBox {
        // Align items vertically based on vertical-align (simplified)
        let max_ascent = self.items.iter().filter_map(|item| match item {
            InlineItem::Text { baseline, .. } => Some(*baseline),
            InlineItem::Box { baseline, .. } => Some(*baseline),
            InlineItem::AtomicInline { baseline, .. } => Some(*baseline),
        }).fold(0.0f32, f32::max);

        let max_descent = self.line_height - max_ascent;

        // Position items on baseline
        let line_y = self.y;
        let mut line_box = LayoutBox::new(LayoutRect::new(
            0.0,
            line_y - max_ascent,
            self.x,
            max_ascent + max_descent,
        ));

        // Apply text-align
        let text_align = self.items.first().and_then(|item| match item {
            InlineItem::Text { style, .. } => Some(style.text_align),
            InlineItem::Box { .. } => None,
            InlineItem::AtomicInline { .. } => None,
        }).unwrap_or(TextAlign::Left);

        let x_offset = match text_align {
            TextAlign::Center => (container_width - self.x) / 2.0,
            TextAlign::Right => container_width - self.x,
            TextAlign::Justify => 0.0, // would need word spacing
            _ => 0.0,
        };

        // Adjust item positions
        for item in &mut self.items {
            match item {
                InlineItem::Text { rect, baseline, .. } => {
                    // Simplified: just shift all by x_offset
                    rect.origin.x += x_offset;
                }
                InlineItem::Box { box_, .. } => {
                    box_.content.origin.x += x_offset;
                }
                InlineItem::AtomicInline { box_, .. } => {
                    box_.content.origin.x += x_offset;
                }
            }
        }

        line_box.content.origin.x += x_offset;
        line_box
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::parse::parse_html;
    use lion_css::computed::ComputedStyle;

    #[test]
    fn inline_layout_simple_text() {
        let style = ComputedStyle::default();
        let mut layout = InlineLayout::new(800.0);
        let box_ = layout.add_text("Hello".into(), &style);
        assert!(box_.content.size.width > 0.0);
    }

    #[test]
    fn inline_layout_finish() {
        let style = ComputedStyle::default();
        let mut layout = InlineLayout::new(800.0);
        layout.add_text("Hello".into(), &style);
        layout.add_text(" world".into(), &style);
        let line = layout.finish(800.0);
        assert!(line.content.size.width > 0.0);
        assert!(line.content.size.height > 0.0);
    }
}