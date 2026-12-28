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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GradientAxis {
    Horizontal,
    Vertical,
}

/// One normalized stop in a host-independent linear gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub position: f32,
    pub color: Color,
}

/// Opaque host-owned texture handle. The framework never opens or releases host assets.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct TextureHandle(pub u32);

impl GradientStop {
    pub const fn new(position: f32, color: Color) -> Self {
        Self { position, color }
    }
}

/// Backend-neutral paint operations. The interface uses logical UI coordinates only.
pub trait Painter {
    fn rounded_rect(&mut self, rect: crate::Rect, radius: f32, fill: Color, border: Color);
    /// Draws a backend-provided soft shadow behind a surface. Backends without a shadow
    /// primitive may leave this as a no-op; layout and component behavior remain unaffected.
    fn shadow(&mut self, _rect: crate::Rect, _radius: f32, _spread: f32, _color: Color) {}
    /// Fills a rectangular region with a two-stop linear gradient. Hosts may opt out.
    fn gradient(&mut self, _rect: crate::Rect, _start: Color, _end: Color, _axis: GradientAxis) {}
    /// Fills a region with a bounded, multi-stop gradient. Stops are ordered by position.
    fn linear_gradient(
        &mut self,
        _rect: crate::Rect,
        _stops: &[GradientStop],
        _axis: GradientAxis,
    ) {
    }
    /// Blurs the already-rendered host backdrop under this region, whose corners are rounded by `corner`. Hosts may opt out.
    fn backdrop_blur(&mut self, _rect: crate::Rect, _radius: f32, _corner: f32) {}
    /// Draws one host-provided atlas glyph. IDs are opaque to the framework.
    fn icon(&mut self, _id: u32, _rect: crate::Rect, _color: Color) {}
    /// Draws a host-registered image. Unknown handles are ignored by the backend.
    fn texture(&mut self, _handle: TextureHandle, _rect: crate::Rect, _tint: Color) {}
    /// Delegates the contents of a logical widget rectangle to the host renderer.
    /// `host_id` is opaque to the framework; flags are application-defined bits.
    fn host_widget(&mut self, _host_id: u32, _rect: crate::Rect, _flags: u32) {}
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
