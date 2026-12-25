//! Backend-neutral UI tree, lifecycle, geometry, input, and painting contracts.
//! This crate deliberately has no Minecraft, Fabric, windowing, or GPU dependency.

mod component;
mod context;
mod geometry;
mod input;
mod paint;
mod tree;

pub use component::{Component, ComponentId, ComponentLifecycle};
pub use context::UiContext;
pub use geometry::{Point, Rect, Size};
pub use input::{Key, UiEvent};
pub use paint::{Color, Painter, TextAlign, TextSize};
pub use tree::UiTree;
