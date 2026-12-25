/// ARGB color. Alpha is preserved by the renderer backend.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Color(pub u32);

impl Color {
    pub const TRANSPARENT: Self = Self(0x0000_0000);
    pub const fn argb(value: u32) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextSize {
    Small,
    Body,
    Heading,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FontWeight {
    Regular,
    Medium,
    Bold,
}

/// Backend-neutral paint operations. The interface uses logical UI coordinates only.
pub trait Painter {
    fn rounded_rect(&mut self, rect: crate::Rect, radius: f32, fill: Color, border: Color);
    /// Draws one host-provided atlas glyph. IDs are opaque to the framework.
    fn icon(&mut self, _id: u32, _rect: crate::Rect, _color: Color) {}
    fn text(&mut self, value: &str, x: f32, y: f32, color: Color, align: TextAlign, size: TextSize);
    /// Rich text hook. Legacy backends still receive the nearest supported size.
    fn styled_text(&mut self, value: &str, x: f32, y: f32, style: crate::TextStyle) {
        let size = if style.font_size < 8.0 {
            TextSize::Small
        } else if style.font_size > 10.0 {
            TextSize::Heading
        } else {
            TextSize::Body
        };
        self.text(value, x, y, style.color, style.align, size);
    }
    fn push_clip(&mut self, rect: crate::Rect);
    fn pop_clip(&mut self);
}
