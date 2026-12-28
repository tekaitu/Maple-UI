use std::{fmt, sync::Arc};

use crate::{
    layout_text, ApproximateTextMeasurer, FontMetrics, Point, Size, TextLayout, TextMeasurer,
    TextStyle, Theme,
};

#[derive(Clone)]
pub struct UiContext {
    viewport: Size,
    scale_factor: f32,
    pointer: Point,
    focused: Option<crate::ComponentId>,
    time_seconds: f32,
    theme: Theme,
    text_measurer: Arc<dyn TextMeasurer>,
}

impl fmt::Debug for UiContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UiContext")
            .field("viewport", &self.viewport)
            .field("scale_factor", &self.scale_factor)
            .field("pointer", &self.pointer)
            .field("focused", &self.focused)
            .field("time_seconds", &self.time_seconds)
            .field("theme", &self.theme)
            .finish_non_exhaustive()
    }
}

impl UiContext {
    pub fn new(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            viewport: Size::new(width.max(0.0), height.max(0.0)),
            scale_factor: safe_scale(scale_factor),
            pointer: Point::default(),
            focused: None,
            time_seconds: 0.0,
            theme: Theme::default(),
            text_measurer: Arc::new(ApproximateTextMeasurer),
        }
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
    pub fn pointer(&self) -> Point {
        self.pointer
    }
    pub fn focused(&self) -> Option<crate::ComponentId> {
        self.focused
    }
    pub fn time_seconds(&self) -> f32 {
        self.time_seconds
    }
    /// How long a transition of `seconds` takes: no time at all when the theme has animations off.
    pub fn transition(&self, seconds: f32) -> f32 {
        if self.theme.animations {
            seconds
        } else {
            0.0
        }
    }
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }
    /// Installs host font metrics used by component measurement and text layout.
    pub fn set_text_measurer(&mut self, text_measurer: Arc<dyn TextMeasurer>) {
        self.text_measurer = text_measurer;
    }
    /// Measures text through the active host provider.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> FontMetrics {
        self.text_measurer.measure(text, style)
    }
    /// Wraps text using the active host font metrics, so layout and drawing share the same font.
    pub fn layout_text(&self, text: &str, max_width: f32, style: TextStyle) -> TextLayout {
        layout_text(text, max_width, style, self.text_measurer.as_ref())
    }

    pub(crate) fn resize(&mut self, width: f32, height: f32, scale_factor: f32) {
        self.viewport = Size::new(width.max(0.0), height.max(0.0));
        self.scale_factor = safe_scale(scale_factor);
    }

    pub(crate) fn move_pointer(&mut self, point: Point) {
        self.pointer = point;
    }
    pub(crate) fn set_focus(&mut self, focused: Option<crate::ComponentId>) {
        self.focused = focused;
    }
    pub(crate) fn advance(&mut self, delta_seconds: f32) {
        if delta_seconds.is_finite() {
            self.time_seconds += delta_seconds.clamp(0.0, 0.1);
        }
    }
}

fn safe_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}
