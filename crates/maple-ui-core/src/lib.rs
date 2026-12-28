//! Backend-neutral UI tree, lifecycle, geometry, input, and painting contracts.
//! This crate deliberately has no Minecraft, Fabric, windowing, or GPU dependency.

mod animation;
mod component;
mod context;
mod geometry;
mod input;
mod layout;
mod paint;
mod text;
mod theme;
mod tree;
pub mod website_tokens;

pub use animation::{Easing, Transition};
pub use component::{
    AccessibilityNode, AccessibilityRole, Component, ComponentId, ComponentLifecycle,
};
pub use context::UiContext;
pub use geometry::{Point, Rect, Size};
pub use input::{Key, Modifiers, UiEvent};
pub use layout::{Align, Axis, ContainerLayout, Dimension, Justify, LayoutItem, Padding};
pub use paint::{
    Color, FontWeight, GradientAxis, GradientStop, Painter, TextAlign, TextSize, TextureHandle,
};
pub use text::{
    layout_text, ApproximateTextMeasurer, FontMetrics, TextLayout, TextMeasurer, TextStyle,
};
pub use theme::{ComponentMetrics, ComponentSize, Theme, ThemePalette, ThemeVariant};
pub use tree::UiTree;
