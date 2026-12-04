//! Geometry primitives for layout.

use std::ops::{Add, Sub, Mul};

use lion_dom::Spacing as LionSpacing;
use lion_dom::Border as LionBorder;

/// A point in layout space (CSS pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutPoint {
    pub x: f32,
    pub y: f32,
}

impl LayoutPoint {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
}

impl Add for LayoutPoint {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for LayoutPoint {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for LayoutPoint {
    type Output = Self;
    fn mul(self, scalar: f32) -> Self {
        Self::new(self.x * scalar, self.y * scalar)
    }
}

/// A size in layout space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutSize {
    pub width: f32,
    pub height: f32,
}

impl LayoutSize {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
    pub fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
}

/// A rectangle in layout space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutRect {
    pub origin: LayoutPoint,
    pub size: LayoutSize,
}

impl LayoutRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: LayoutPoint::new(x, y),
            size: LayoutSize::new(width, height),
        }
    }
    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
    pub fn max_x(&self) -> f32 {
        self.origin.x + self.size.width
    }
    pub fn max_y(&self) -> f32 {
        self.origin.y + self.size.height
    }
    pub fn contains(&self, point: LayoutPoint) -> bool {
        point.x >= self.origin.x
            && point.x < self.max_x()
            && point.y >= self.origin.y
            && point.y < self.max_y()
    }
    pub fn intersect(&self, other: &LayoutRect) -> Option<LayoutRect> {
        let x1 = self.origin.x.max(other.origin.x);
        let y1 = self.origin.y.max(other.origin.y);
        let x2 = self.max_x().min(other.max_x());
        let y2 = self.max_y().min(other.max_y());
        if x1 < x2 && y1 < y2 {
            Some(LayoutRect::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

/// Border widths for each side (layout-specific, more detailed than CSS Border).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BorderWidths {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// A layout box with content, padding, border, margin.
#[derive(Clone, Debug, Default)]
pub struct LayoutBox {
    pub content: LayoutRect,
    pub padding: LionSpacing,
    pub border: BorderWidths,
    pub margin: LionSpacing,
}

impl LayoutBox {
    pub fn new(content: LayoutRect) -> Self {
        Self { content, ..Default::default() }
    }

    pub fn padding_box(&self) -> LayoutRect {
        LayoutRect::new(
            self.content.origin.x - self.padding.left,
            self.content.origin.y - self.padding.top,
            self.content.size.width + self.padding.sum_horizontal(),
            self.content.size.height + self.padding.sum_vertical(),
        )
    }

    pub fn border_box(&self) -> LayoutRect {
        let pb = self.padding_box();
        LayoutRect::new(
            pb.origin.x - self.border.left,
            pb.origin.y - self.border.top,
            pb.size.width + self.border.left + self.border.right,
            pb.size.height + self.border.top + self.border.bottom,
        )
    }

    pub fn margin_box(&self) -> LayoutRect {
        let bb = self.border_box();
        LayoutRect::new(
            bb.origin.x - self.margin.left,
            bb.origin.y - self.margin.top,
            bb.size.width + self.margin.sum_horizontal(),
            bb.size.height + self.margin.sum_vertical(),
        )
    }

    /// Set padding from CSS Border (single width) to layout BorderWidths (per-side).
    pub fn set_border_from_css(&mut self, css_border: &LionBorder) {
        self.border = BorderWidths {
            top: css_border.width,
            right: css_border.width,
            bottom: css_border.width,
            left: css_border.width,
        };
    }
}

// Re-export lion_dom types for convenience
pub use lion_dom::Spacing;
pub use lion_dom::Border;

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::Spacing;

    #[test]
    fn box_model_calculations() {
        let content = LayoutRect::new(10.0, 10.0, 100.0, 50.0);
        let mut box_ = LayoutBox::new(content);
        box_.padding = Spacing::uniform(8.0);
        box_.border = BorderWidths { top: 1.0, right: 2.0, bottom: 1.0, left: 2.0 };
        box_.margin = Spacing::uniform(4.0);

        let pb = box_.padding_box();
        assert_eq!(pb.origin.x, 2.0);
        assert_eq!(pb.origin.y, 2.0);
        assert_eq!(pb.size.width, 116.0);
        assert_eq!(pb.size.height, 66.0);

        let bb = box_.border_box();
        assert_eq!(bb.origin.x, 0.0);
        assert_eq!(bb.origin.y, 1.0);
        assert_eq!(bb.size.width, 120.0);
        assert_eq!(bb.size.height, 68.0);

        let mb = box_.margin_box();
        assert_eq!(mb.origin.x, -4.0);
        assert_eq!(mb.origin.y, -3.0);
        assert_eq!(mb.size.width, 128.0);
        assert_eq!(mb.size.height, 76.0);
    }
}