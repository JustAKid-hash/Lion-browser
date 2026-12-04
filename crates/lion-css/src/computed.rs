//! Computed style values resolved from declarations.

use lion_dom::{parse_style_attribute, StyleDecls, FontSize, FontStyle, TextAlign, Display, FlexDirection, JustifyContent, AlignItems, Spacing, Border, BorderStyle, Dimension, Position, Overflow, WhiteSpace, TextOverflow};
use lion_paint::Color;

/// Fully resolved computed style for an element.
#[derive(Clone, Debug, Default)]
pub struct ComputedStyle {
    pub color: Option<Color>,
    pub background_color: Option<Color>,
    pub font_size: Option<f32>,
    pub font_family: Option<String>,
    pub font_weight: u16,
    pub font_style: FontStyle,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub text_align: TextAlign,
    pub display: Display,
    pub flex_direction: FlexDirection,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub gap: f32,
    pub padding: Spacing,
    pub margin: Spacing,
    pub border: Option<Border>,
    pub border_radius: f32,
    pub width: Dimension,
    pub height: Dimension,
    pub max_width: Dimension,
    pub max_height: Dimension,
    pub min_width: Dimension,
    pub min_height: Dimension,
    pub position: Position,
    pub top: Dimension,
    pub right: Dimension,
    pub bottom: Dimension,
    pub left: Dimension,
    pub z_index: i32,
    pub opacity: f32,
    pub overflow: Overflow,
    pub white_space: WhiteSpace,
    pub text_overflow: TextOverflow,
}

impl ComputedStyle {
    /// Create computed style from parsed declarations.
    pub fn from_decls(decls: &StyleDecls, base_font_size: f32) -> Self {
        let mut style = Self::default();

        style.color = decls.color;
        style.background_color = decls.background_color;

        style.font_size = decls.font_size.map(|fs| fs.to_px(base_font_size));
        style.font_family = decls.font_family.clone();
        style.font_weight = decls.font_weight.unwrap_or(400);
        style.font_style = decls.font_style.unwrap_or(FontStyle::Normal);
        style.line_height = decls.line_height.unwrap_or(1.5);
        style.letter_spacing = decls.letter_spacing.unwrap_or(0.0);
        style.text_align = decls.text_align.unwrap_or(TextAlign::Left);

        style.display = decls.display.unwrap_or(Display::Block);
        style.flex_direction = decls.flex_direction.unwrap_or(FlexDirection::Row);
        style.justify_content = decls.justify_content.unwrap_or(JustifyContent::FlexStart);
        style.align_items = decls.align_items.unwrap_or(AlignItems::FlexStart);
        style.gap = decls.gap.unwrap_or(0.0);

        style.padding = decls.padding.unwrap_or(Spacing::uniform(0.0));
        style.margin = decls.margin.unwrap_or(Spacing::uniform(0.0));

        style.border = decls.border;
        style.border_radius = decls.border_radius.unwrap_or(0.0);

        style.width = decls.width.unwrap_or(Dimension::Auto);
        style.height = decls.height.unwrap_or(Dimension::Auto);
        style.max_width = decls.max_width.unwrap_or(Dimension::Auto);
        style.max_height = decls.max_height.unwrap_or(Dimension::Auto);
        style.min_width = decls.min_width.unwrap_or(Dimension::Auto);
        style.min_height = decls.min_height.unwrap_or(Dimension::Auto);

        style.position = decls.position.unwrap_or(Position::Static);
        style.top = decls.top.unwrap_or(Dimension::Auto);
        style.right = decls.right.unwrap_or(Dimension::Auto);
        style.bottom = decls.bottom.unwrap_or(Dimension::Auto);
        style.left = decls.left.unwrap_or(Dimension::Auto);

        style.z_index = decls.z_index.unwrap_or(0);
        style.opacity = decls.opacity.unwrap_or(1.0);

        style.overflow = decls.overflow.unwrap_or(Overflow::Visible);
        style.white_space = decls.white_space.unwrap_or(WhiteSpace::Normal);
        style.text_overflow = decls.text_overflow.unwrap_or(TextOverflow::Clip);

        style
    }

    /// Get the effective line height in pixels.
    pub fn line_height_px(&self) -> f32 {
        self.font_size.unwrap_or(16.0) * self.line_height
    }

    /// Check if this element establishes a flex container.
    pub fn is_flex_container(&self) -> bool {
        matches!(self.display, Display::Flex | Display::InlineFlex)
    }

    /// Check if this element is a block-level box.
    pub fn is_block(&self) -> bool {
        matches!(self.display, Display::Block | Display::Flex | Display::Grid)
    }

    /// Check if this element is an inline-level box.
    pub fn is_inline(&self) -> bool {
        matches!(self.display, Display::Inline | Display::InlineBlock | Display::InlineFlex)
    }

    pub fn border_top_width(&self) -> Option<f32> {
        self.border.as_ref().map(|b| b.width)
    }
    pub fn border_right_width(&self) -> Option<f32> {
        self.border.as_ref().map(|b| b.width)
    }
    pub fn border_bottom_width(&self) -> Option<f32> {
        self.border.as_ref().map(|b| b.width)
    }
    pub fn border_left_width(&self) -> Option<f32> {
        self.border.as_ref().map(|b| b.width)
    }
}

/// Resolves styles for a DOM tree (cascade + inheritance).
pub struct StyleResolver {
    base_font_size: f32,
}

impl StyleResolver {
    pub fn new(base_font_size: f32) -> Self {
        Self { base_font_size }
    }

    /// Compute styles for a node and its descendants.
    pub fn resolve(&self, node: &lion_dom::tree::Node, parent_style: Option<&ComputedStyle>) -> ComputedStyle {
        let decls = node.get_attribute("style")
            .map(|s| parse_style_attribute(&s, self.base_font_size))
            .unwrap_or_default();

        let mut style = ComputedStyle::from_decls(&decls, self.base_font_size);

        // Inherit inheritable properties from parent
        if let Some(parent) = parent_style {
            if style.color.is_none() {
                style.color = parent.color;
            }
            if style.font_family.is_none() {
                style.font_family = parent.font_family.clone();
            }
            if style.font_size.is_none() {
                style.font_size = parent.font_size;
            }
            if style.line_height == 1.5 { // default, not explicitly set
                style.line_height = parent.line_height;
            }
            // text-align, etc. don't inherit by default
        }

        style
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lion_dom::style_attr::StyleDecls;

    #[test]
    fn default_computed_style() {
        let decls = StyleDecls::default();
        let style = ComputedStyle::from_decls(&decls, 16.0);
        assert_eq!(style.font_size, None); // Not set by default, inherited or defaulted later
        assert_eq!(style.font_weight, 400);
        assert_eq!(style.display, Display::Block);
    }

    #[test]
    fn inheritance() {
        let parent = ComputedStyle {
            color: Some(lion_paint::Color::rgb(1.0, 0.0, 0.0)),
            font_family: Some("serif".into()),
            font_size: Some(18.0),
            line_height: 1.6,
            ..Default::default()
        };
        let decls = StyleDecls::default();
        let mut style = ComputedStyle::from_decls(&decls, 16.0);
        // Simulate inheritance (like StyleResolver does)
        if style.color.is_none() {
            style.color = parent.color;
        }
        if style.font_family.is_none() {
            style.font_family = parent.font_family.clone();
        }
        if style.font_size.is_none() {
            style.font_size = parent.font_size;
        }

        assert_eq!(style.color, Some(lion_paint::Color::rgb(1.0, 0.0, 0.0)));
        assert_eq!(style.font_family, Some("serif".into()));
        assert_eq!(style.font_size, Some(18.0));
    }
}