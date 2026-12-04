//! Text shaping using HarfBuzz (optional) with a simple fallback.

#[cfg(feature = "harfbuzz")]
use harfbuzz::{Buffer, Font, Face, Direction, Feature, GlyphPosition, GlyphInfo};
#[cfg(feature = "harfbuzz")]
use unicode_linebreak::break_lines_utf8;

use crate::geometry::{LayoutPoint, LayoutSize, LayoutRect};

/// A shaped line of text with positioned glyphs.
#[derive(Clone, Debug)]
pub struct ShapedLine {
    pub glyphs: Vec<ShapedGlyph>,
    pub advance: f32,
    pub ascent: f32,
    pub descent: f32,
    pub line_height: f32,
    pub bounds: LayoutRect,
}

#[derive(Clone, Copy, Debug)]
pub struct ShapedGlyph {
    pub glyph_id: u32,
    pub cluster: u32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub x_advance: f32,
    pub y_advance: f32,
}

#[cfg(feature = "harfbuzz")]
/// Text shaper using HarfBuzz.
pub struct TextShaper {
    font: Font,
    size_px: f32,
}

#[cfg(feature = "harfbuzz")]
impl TextShaper {
    /// Create a new text shaper from a font file and size.
    pub fn new(font_path: &str, size_px: f32) -> Result<Self, String> {
        let face = Face::from_file(font_path, 0).map_err(|_| "Failed to load font face")?;
        let font = Font::new(face);
        font.set_scale(size_px as i32 * 64, size_px as i32 * 64); // 26.6 fixed point
        Ok(Self { font, size_px })
    }

    /// Create from an existing HarfBuzz font.
    pub fn from_font(font: Font, size_px: f32) -> Self {
        Self { font, size_px }
    }

    /// Shape a single line of text.
    pub fn shape_line(&self, text: &str, lang: Option<&str>) -> ShapedLine {
        let mut buffer = Buffer::new();
        buffer.push_str(text);
        buffer.set_direction(Direction::LeftToRight);
        if let Some(lang) = lang {
            buffer.set_language(lang);
        }

        let mut features = [Feature::from_str("kern").unwrap()];
        self.font.shape_with_features(&mut buffer, &mut features);

        let glyph_infos = buffer.glyph_infos();
        let glyph_positions = buffer.glyph_positions();

        let mut glyphs = Vec::with_capacity(glyph_infos.len());
        let mut total_advance = 0.0;
        let mut max_ascent = 0.0;
        let mut max_descent = 0.0;

        for (info, pos) in glyph_infos.iter().zip(glyph_positions.iter()) {
            let x_advance = pos.x_advance as f32 / 64.0;
            let y_advance = pos.y_advance as f32 / 64.0;
            let x_offset = pos.x_offset as f32 / 64.0;
            let y_offset = pos.y_offset as f32 / 64.0;

            glyphs.push(ShapedGlyph {
                glyph_id: info.codepoint,
                cluster: info.cluster,
                x_offset,
                y_offset,
                x_advance,
                y_advance,
            });

            total_advance += x_advance;

            // Get glyph extents for ascent/descent
            if let Some(extents) = self.font.glyph_extents(info.codepoint) {
                max_ascent = max_ascent.max(extents.y_bearing as f32 / 64.0);
                max_descent = max_descent.max(-(extents.y_bearing as f32 / 64.0 + extents.height as f32 / 64.0));
            }
        }

        // Fallback ascent/descent from font metrics
        if max_ascent == 0.0 {
            let (ascent, descent) = self.font.ascent_descent();
            max_ascent = ascent as f32 / 64.0;
            max_descent = descent as f32 / 64.0;
        }

        let line_height = max_ascent + max_descent + 2.0; // small line gap

        ShapedLine {
            glyphs,
            advance: total_advance,
            ascent: max_ascent,
            descent: max_descent,
            line_height,
            bounds: LayoutRect::new(0.0, -max_ascent, total_advance, line_height),
        }
    }

    /// Shape text with line breaking.
    pub fn shape_paragraph(&self, text: &str, max_width: f32, lang: Option<&str>) -> Vec<ShapedLine> {
        // First, find line break opportunities
        let breaks: Vec<usize> = break_lines_utf8(text)
            .map(|(start, end)| end)
            .collect();

        let mut lines = Vec::new();
        let mut last_break = 0;

        for break_pos in breaks {
            let line_text = &text[last_break..break_pos].trim_end();
            if !line_text.is_empty() {
                let shaped = self.shape_line(line_text, lang);
                if shaped.advance <= max_width {
                    lines.push(shaped);
                } else {
                    // Line too long - need to break within the line (simplified: just push as-is)
                    lines.push(shaped);
                }
            }
            last_break = break_pos;
        }

        // Handle remaining text
        if last_break < text.len() {
            let remaining = text[last_break..].trim_end();
            if !remaining.is_empty() {
                lines.push(self.shape_line(remaining, lang));
            }
        }

        lines
    }
}

#[cfg(not(feature = "harfbuzz"))]
/// Text shaper fallback when HarfBuzz is not available.
pub struct TextShaper {
    size_px: f32,
}

#[cfg(not(feature = "harfbuzz"))]
impl TextShaper {
    /// Create a new text shaper (fallback).
    pub fn new(_font_path: &str, size_px: f32) -> Result<Self, String> {
        Ok(Self { size_px })
    }

    /// Shape a single line of text (fallback).
    pub fn shape_line(&self, text: &str, _lang: Option<&str>) -> ShapedLine {
        let advance = text.chars().count() as f32 * self.size_px * 0.6;
        let ascent = self.size_px * 0.8;
        let descent = self.size_px * 0.2;
        let line_height = ascent + descent + 2.0;

        ShapedLine {
            glyphs: Vec::new(),
            advance,
            ascent,
            descent,
            line_height,
            bounds: LayoutRect::new(0.0, -ascent, advance, line_height),
        }
    }

    /// Shape text with line breaking (fallback).
    pub fn shape_paragraph(&self, text: &str, max_width: f32, _lang: Option<&str>) -> Vec<ShapedLine> {
        // Simple word-wrapping fallback
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut lines = Vec::new();
        let mut current_line = String::new();
        let mut current_width = 0.0;

        for word in words {
            let word_width = word.chars().count() as f32 * self.size_px * 0.6;
            if current_width + word_width > max_width && !current_line.is_empty() {
                lines.push(self.shape_line(&current_line, None));
                current_line = word.to_string();
                current_width = word_width;
            } else {
                if !current_line.is_empty() {
                    current_line.push(' ');
                    current_width += self.size_px * 0.6; // space width
                }
                current_line.push_str(word);
                current_width += word_width;
            }
        }

        if !current_line.is_empty() {
            lines.push(self.shape_line(&current_line, None));
        }

        lines
    }
}

/// Simple text measurement without HarfBuzz (fallback).
pub fn measure_text_simple(text: &str, font_size: f32) -> LayoutSize {
    // Rough approximation: average char width ~ 0.6 * font_size
    let width = text.chars().count() as f32 * font_size * 0.6;
    LayoutSize::new(width, font_size * 1.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_shaper_creation_works() {
        let result = TextShaper::new("/nonexistent/font.ttf", 16.0);
        // With fallback (no harfbuzz feature), this succeeds
        // With harfbuzz feature, this would fail
        assert!(result.is_ok());
    }

    #[test]
    fn measure_text_simple_rough() {
        let size = measure_text_simple("Hello", 16.0);
        assert!(size.width > 0.0);
        assert_eq!(size.height, 19.2);
    }
}