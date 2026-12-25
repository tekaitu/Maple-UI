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

/// Backend-neutral paint operations. The interface uses logical UI coordinates only.
pub trait Painter {
    fn rounded_rect(&mut self, rect: crate::Rect, radius: f32, fill: Color, border: Color);
    fn text(&mut self, value: &str, x: f32, y: f32, color: Color, align: TextAlign, size: TextSize);
    fn push_clip(&mut self, rect: crate::Rect);
    fn pop_clip(&mut self);
}
