//! Paints a [`lion_paint::DisplayList`] with Godot canvas calls.
//!
//! Text is drawn with the theme font for now. M3 replaces this with the
//! engine's own glyph atlas so that the renderer and the layout engine agree on
//! every advance width; the item shape does not change when that happens.

use std::collections::HashMap;

use godot::builtin::{Corner, Side};
use godot::classes::{Control, Font, StyleBox, StyleBoxFlat};
use godot::prelude::*;
use lion_paint::{Color as LionColor, DisplayList, Item, Rect as LionRect, TextStyle};

pub struct Fonts {
    pub ui: Option<Gd<Font>>,
    pub mono: Option<Gd<Font>>,
}

pub fn draw(base: &mut Gd<Control>, list: &DisplayList, fonts: &Fonts, scroll: f32) {
    let viewport = base.get_size();
    let background = to_color(list.background);
    base.draw_rect(Rect2::new(Vector2::ZERO, viewport), background);

    base.draw_set_transform(Vector2::new(0.0, -scroll));
    let mut cache = HashMap::new();
    for item in &list.items {
        draw_item(base, item, fonts, 1.0, &mut cache);
    }
    base.draw_set_transform(Vector2::ZERO);

    draw_scrollbar(base, list, scroll);
}

fn draw_item(
    base: &mut Gd<Control>,
    item: &Item,
    fonts: &Fonts,
    opacity: f32,
    cache: &mut HashMap<StyleKey, Gd<StyleBoxFlat>>,
) {
    match item {
        Item::Fill {
            rect,
            color,
            radius,
            border,
            shadow,
        } => draw_fill(
            base, *rect, *color, opacity, *radius, *border, *shadow, cache,
        ),
        Item::Text {
            origin,
            text,
            style,
        } => draw_text(base, *origin, text, style, fonts, opacity),
        Item::Image { rect, tint, .. } => {
            // No image decoder yet (M3). Paint the eventual area so layout
            // problems are visible instead of silently blank.
            base.draw_rect(godot_rect(*rect), to_color(tint.fade(0.25 * opacity)));
        }
        Item::Group {
            opacity: group_opacity,
            items,
            ..
        } => {
            for child in items {
                draw_item(base, child, fonts, opacity * group_opacity, cache);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fill(
    base: &mut Gd<Control>,
    rect: LionRect,
    color: LionColor,
    opacity: f32,
    radius: lion_paint::Radius,
    border: Option<lion_paint::Border>,
    shadow: Option<lion_paint::Shadow>,
    cache: &mut HashMap<StyleKey, Gd<StyleBoxFlat>>,
) {
    let color = color.fade(opacity);
    if !color.is_visible() || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let plain = radius.is_zero() && border.is_none() && shadow.is_none();
    if plain {
        base.draw_rect(godot_rect(rect), to_color(color));
        return;
    }

    let key = StyleKey::new(radius, color, border, shadow);
    let style = cache
        .entry(key)
        .or_insert_with(|| build_stylebox(key))
        .clone();
    let style: Gd<StyleBox> = style.upcast();
    base.draw_style_box(&style, godot_rect(rect));
}

fn draw_text(
    base: &mut Gd<Control>,
    origin: lion_paint::Point,
    text: &str,
    style: &TextStyle,
    fonts: &Fonts,
    opacity: f32,
) {
    if text.is_empty() {
        return;
    }
    let font = if style.mono {
        fonts.mono.as_ref().or(fonts.ui.as_ref())
    } else {
        fonts.ui.as_ref()
    };
    let Some(font) = font else {
        return;
    };
    let text = GString::from(text);
    base.draw_string_ex(font, Vector2::new(origin.x, origin.y), &text)
        .font_size((style.size.round() as i32).max(1))
        .modulate(to_color(style.color.fade(opacity)))
        .done();
}

fn draw_scrollbar(base: &mut Gd<Control>, list: &DisplayList, scroll: f32) {
    let viewport = base.get_size();
    if list.size.h <= viewport.y + 1.0 || viewport.y < 64.0 {
        return;
    }
    let track_top = 8.0;
    let track_height = viewport.y - 16.0;
    let ratio = (viewport.y / list.size.h).clamp(0.05, 1.0);
    let thumb_height = (track_height * ratio).max(24.0);
    let max_scroll = (list.size.h - viewport.y).max(1.0);
    let progress = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb_top = track_top + (track_height - thumb_height) * progress;
    let x = viewport.x - 7.0;
    base.draw_rect(
        Rect2::new(Vector2::new(x, thumb_top), Vector2::new(3.0, thumb_height)),
        Color::from_rgba(1.0, 1.0, 1.0, 0.16),
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StyleKey {
    radii: [i32; 4],
    background: u32,
    border_width: i32,
    border_color: u32,
    shadow: Option<(i32, i32, i32, u32)>,
}

impl StyleKey {
    fn new(
        radius: lion_paint::Radius,
        color: LionColor,
        border: Option<lion_paint::Border>,
        shadow: Option<lion_paint::Shadow>,
    ) -> Self {
        let radii = [
            radius.top_left.round() as i32,
            radius.top_right.round() as i32,
            radius.bottom_right.round() as i32,
            radius.bottom_left.round() as i32,
        ];
        Self {
            radii,
            background: pack(color),
            border_width: border.map(|b| b.width.round() as i32).unwrap_or(0),
            border_color: border.map(|b| pack(b.color)).unwrap_or(0),
            shadow: shadow.map(|s| {
                (
                    s.dx.round() as i32,
                    s.dy.round() as i32,
                    s.blur.round() as i32,
                    pack(s.color),
                )
            }),
        }
    }
}

fn build_stylebox(key: StyleKey) -> Gd<StyleBoxFlat> {
    let mut style = StyleBoxFlat::new_gd();
    style.set_bg_color(unpack(key.background));
    style.set_corner_radius(Corner::TOP_LEFT, key.radii[0]);
    style.set_corner_radius(Corner::TOP_RIGHT, key.radii[1]);
    style.set_corner_radius(Corner::BOTTOM_RIGHT, key.radii[2]);
    style.set_corner_radius(Corner::BOTTOM_LEFT, key.radii[3]);
    style.set_anti_aliased(true);

    if key.border_width > 0 {
        style.set_border_width(Side::TOP, key.border_width);
        style.set_border_width(Side::LEFT, key.border_width);
        style.set_border_width(Side::RIGHT, key.border_width);
        style.set_border_width(Side::BOTTOM, key.border_width);
        style.set_border_color(unpack(key.border_color));
    }

    if let Some((dx, dy, blur, color)) = key.shadow {
        style.set_shadow_color(unpack(color));
        style.set_shadow_size(blur);
        style.set_shadow_offset(Vector2::new(dx as f32, dy as f32));
    }

    style
}

fn godot_rect(rect: LionRect) -> Rect2 {
    Rect2::new(
        Vector2::new(rect.x, rect.y),
        Vector2::new(rect.w.max(0.0), rect.h.max(0.0)),
    )
}

fn to_color(color: LionColor) -> Color {
    Color::from_rgba(
        color.r.clamp(0.0, 1.0),
        color.g.clamp(0.0, 1.0),
        color.b.clamp(0.0, 1.0),
        color.a.clamp(0.0, 1.0),
    )
}

fn pack(color: LionColor) -> u32 {
    let channel = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (channel(color.r) << 24) | (channel(color.g) << 16) | (channel(color.b) << 8) | channel(color.a)
}

fn unpack(value: u32) -> Color {
    let channel = |shift: u32| ((value >> shift) & 0xff) as f32 / 255.0;
    Color::from_rgba(channel(24), channel(16), channel(8), channel(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_packing_round_trips() {
        let color = LionColor::rgba(0.984, 0.749, 0.141, 0.5);
        let again = unpack(pack(color));
        assert!((again.r - color.r).abs() < 0.01);
        assert!((again.g - color.g).abs() < 0.01);
        assert!((again.b - color.b).abs() < 0.01);
        assert!((again.a - color.a).abs() < 0.01);
    }
}
