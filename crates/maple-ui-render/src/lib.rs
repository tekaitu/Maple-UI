//! Backend-replaceable rendering commands and compact transport encoding.
//! Host adapters consume this stream; no windowing or graphics API is linked here.

use maple_ui_core::{
    Color, FontWeight, GradientAxis, GradientStop, Painter, Rect, TextAlign, TextSize, TextStyle,
    TextureHandle,
};

#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    RoundedRect {
        rect: Rect,
        radius: f32,
        fill: Color,
        border: Color,
    },
    Shadow {
        rect: Rect,
        radius: f32,
        spread: f32,
        color: Color,
    },
    Gradient {
        rect: Rect,
        start: Color,
        end: Color,
        axis: GradientAxis,
    },
    LinearGradient {
        rect: Rect,
        stops: Vec<GradientStop>,
        axis: GradientAxis,
    },
    BackdropBlur {
        rect: Rect,
        radius: f32,
        corner: f32,
    },
    Icon {
        id: u32,
        rect: Rect,
        color: Color,
    },
    Texture {
        handle: TextureHandle,
        rect: Rect,
        tint: Color,
    },
    HostWidget {
        id: u32,
        rect: Rect,
        flags: u32,
    },
    Text {
        value: String,
        x: f32,
        y: f32,
        color: Color,
        align: TextAlign,
        size: TextSize,
    },
    StyledText {
        value: String,
        x: f32,
        y: f32,
        style: TextStyle,
    },
    PushClip(Rect),
    PopClip,
}

#[derive(Default)]
pub struct CommandBuffer {
    commands: Vec<DrawCommand>,
}

impl CommandBuffer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&mut self) {
        self.commands.clear();
    }
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    /// Encodes commands as little-endian primitives for a compact host boundary.
    /// Each frame is length-prefixed and must be validated by the receiving adapter.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + self.commands.len() * 32);
        put_u32(&mut out, self.commands.len() as u32);
        for command in &self.commands {
            match command {
                DrawCommand::RoundedRect {
                    rect,
                    radius,
                    fill,
                    border,
                } => {
                    out.push(1);
                    put_rect(&mut out, *rect);
                    put_f32(&mut out, *radius);
                    put_u32(&mut out, fill.0);
                    put_u32(&mut out, border.0);
                }
                DrawCommand::Shadow {
                    rect,
                    radius,
                    spread,
                    color,
                } => {
                    out.push(7);
                    put_rect(&mut out, *rect);
                    put_f32(&mut out, *radius);
                    put_f32(&mut out, *spread);
                    put_u32(&mut out, color.0);
                }
                DrawCommand::Gradient {
                    rect,
                    start,
                    end,
                    axis,
                } => {
                    out.push(8);
                    put_rect(&mut out, *rect);
                    put_u32(&mut out, start.0);
                    put_u32(&mut out, end.0);
                    out.push(match axis {
                        GradientAxis::Horizontal => 0,
                        GradientAxis::Vertical => 1,
                    });
                }
                DrawCommand::LinearGradient { rect, stops, axis } => {
                    out.push(10);
                    put_rect(&mut out, *rect);
                    out.push(match axis {
                        GradientAxis::Horizontal => 0,
                        GradientAxis::Vertical => 1,
                    });
                    out.push(stops.len() as u8);
                    for stop in stops {
                        put_f32(&mut out, stop.position);
                        put_u32(&mut out, stop.color.0);
                    }
                }
                DrawCommand::BackdropBlur {
                    rect,
                    radius,
                    corner,
                } => {
                    out.push(9);
                    put_rect(&mut out, *rect);
                    put_f32(&mut out, *radius);
                    put_f32(&mut out, *corner);
                }
                DrawCommand::Icon { id, rect, color } => {
                    out.push(6);
                    put_u32(&mut out, *id);
                    put_rect(&mut out, *rect);
                    put_u32(&mut out, color.0);
                }
                DrawCommand::Texture { handle, rect, tint } => {
                    out.push(11);
                    put_u32(&mut out, handle.0);
                    put_rect(&mut out, *rect);
                    put_u32(&mut out, tint.0);
                }
                DrawCommand::HostWidget { id, rect, flags } => {
                    out.push(12);
                    put_u32(&mut out, *id);
                    put_rect(&mut out, *rect);
                    put_u32(&mut out, *flags);
                }
                DrawCommand::Text {
                    value,
                    x,
                    y,
                    color,
                    align,
                    size,
                } => {
                    out.push(2);
                    put_f32(&mut out, *x);
                    put_f32(&mut out, *y);
                    put_u32(&mut out, color.0);
                    out.push(match align {
                        TextAlign::Left => 0,
                        TextAlign::Center => 1,
                        TextAlign::Right => 2,
                    });
                    out.push(match size {
                        TextSize::Small => 0,
                        TextSize::Body => 1,
                        TextSize::Heading => 2,
                    });
                    let bytes = value.as_bytes();
                    put_u32(&mut out, bytes.len() as u32);
                    out.extend_from_slice(bytes);
                }
                DrawCommand::StyledText { value, x, y, style } => {
                    out.push(5);
                    put_f32(&mut out, *x);
                    put_f32(&mut out, *y);
                    put_u32(&mut out, style.color.0);
                    put_f32(&mut out, style.font_size);
                    put_f32(&mut out, style.line_height);
                    out.push(match style.align {
                        TextAlign::Left => 0,
                        TextAlign::Center => 1,
                        TextAlign::Right => 2,
                    });
                    out.push(match style.weight {
                        FontWeight::Regular => 0,
                        FontWeight::Medium => 1,
                        FontWeight::Bold => 2,
                    });
                    let bytes = value.as_bytes();
                    put_u32(&mut out, bytes.len() as u32);
                    out.extend_from_slice(bytes);
                }
                DrawCommand::PushClip(rect) => {
                    out.push(3);
                    put_rect(&mut out, *rect);
                }
                DrawCommand::PopClip => out.push(4),
            }
        }
        out
    }
}

impl Painter for CommandBuffer {
    fn rounded_rect(&mut self, rect: Rect, radius: f32, fill: Color, border: Color) {
        if !rect.is_empty() {
            self.commands.push(DrawCommand::RoundedRect {
                rect,
                radius: radius.max(0.0),
                fill,
                border,
            });
        }
    }

    fn shadow(&mut self, rect: Rect, radius: f32, spread: f32, color: Color) {
        let finite_geometry = [rect.x, rect.y, rect.width, rect.height, radius, spread]
            .into_iter()
            .all(f32::is_finite);
        if finite_geometry
            && !rect.is_empty()
            && radius >= 0.0
            && (0.0..=64.0).contains(&spread)
            && color.0 >> 24 != 0
        {
            self.commands.push(DrawCommand::Shadow {
                rect,
                radius: radius.max(0.0),
                spread,
                color,
            });
        }
    }

    fn gradient(&mut self, rect: Rect, start: Color, end: Color, axis: GradientAxis) {
        let finite_geometry = [rect.x, rect.y, rect.width, rect.height]
            .into_iter()
            .all(f32::is_finite);
        if finite_geometry && !rect.is_empty() {
            self.commands.push(DrawCommand::Gradient {
                rect,
                start,
                end,
                axis,
            });
        }
    }

    fn linear_gradient(&mut self, rect: Rect, stops: &[GradientStop], axis: GradientAxis) {
        let finite_geometry = [rect.x, rect.y, rect.width, rect.height]
            .into_iter()
            .all(f32::is_finite);
        let valid_stops = (2..=8).contains(&stops.len())
            && stops
                .iter()
                .all(|stop| stop.position.is_finite() && (0.0..=1.0).contains(&stop.position))
            && stops
                .windows(2)
                .all(|pair| pair[0].position <= pair[1].position);
        if finite_geometry && !rect.is_empty() && valid_stops {
            self.commands.push(DrawCommand::LinearGradient {
                rect,
                stops: stops.to_vec(),
                axis,
            });
        }
    }

    fn backdrop_blur(&mut self, rect: Rect, radius: f32, corner: f32) {
        if [rect.x, rect.y, rect.width, rect.height, radius, corner]
            .into_iter()
            .all(f32::is_finite)
            && !rect.is_empty()
            && (0.5..=32.0).contains(&radius)
        {
            self.commands.push(DrawCommand::BackdropBlur {
                rect,
                radius,
                corner: corner.max(0.0),
            });
        }
    }

    fn icon(&mut self, id: u32, rect: Rect, color: Color) {
        self.commands.push(DrawCommand::Icon { id, rect, color });
    }

    fn texture(&mut self, handle: TextureHandle, rect: Rect, tint: Color) {
        if handle.0 != 0
            && [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .all(f32::is_finite)
            && !rect.is_empty()
        {
            self.commands
                .push(DrawCommand::Texture { handle, rect, tint });
        }
    }

    fn host_widget(&mut self, id: u32, rect: Rect, flags: u32) {
        if [rect.x, rect.y, rect.width, rect.height]
            .into_iter()
            .all(f32::is_finite)
            && !rect.is_empty()
        {
            self.commands
                .push(DrawCommand::HostWidget { id, rect, flags });
        }
    }

    fn text(
        &mut self,
        value: &str,
        x: f32,
        y: f32,
        color: Color,
        align: TextAlign,
        size: TextSize,
    ) {
        if !value.is_empty() {
            self.commands.push(DrawCommand::Text {
                value: value.to_owned(),
                x,
                y,
                color,
                align,
                size,
            });
        }
    }

    fn styled_text(&mut self, value: &str, x: f32, y: f32, style: TextStyle) {
        if !value.is_empty() {
            self.commands.push(DrawCommand::StyledText {
                value: value.to_owned(),
                x,
                y,
                style,
            });
        }
    }

    fn push_clip(&mut self, rect: Rect) {
        self.commands.push(DrawCommand::PushClip(rect));
    }
    fn pop_clip(&mut self) {
        self.commands.push(DrawCommand::PopClip);
    }
}

fn put_rect(out: &mut Vec<u8>, rect: Rect) {
    put_f32(out, rect.x);
    put_f32(out, rect.y);
    put_f32(out, rect.width);
    put_f32(out, rect.height);
}

fn put_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_encoding_is_stable_little_endian_and_includes_text() {
        let mut commands = CommandBuffer::new();
        commands.rounded_rect(
            Rect::new(1.0, 2.0, 3.0, 4.0),
            5.0,
            Color(0xFFE25303),
            Color(0),
        );
        commands.text(
            "Maple",
            6.0,
            7.0,
            Color(0xFFFFFFFF),
            TextAlign::Center,
            TextSize::Body,
        );
        let encoded = commands.encode();
        assert_eq!(&encoded[0..4], &2_u32.to_le_bytes());
        assert_eq!(encoded[4], 1);
        assert_eq!(&encoded[5..9], &1.0_f32.to_le_bytes());
        assert_eq!(encoded[33], 2);
        assert!(encoded.windows(5).any(|window| window == b"Maple"));
    }

    #[test]
    fn shadow_command_uses_additive_wire_id_and_preserves_parameters() {
        let mut commands = CommandBuffer::new();
        commands.shadow(Rect::new(2.0, 3.0, 40.0, 20.0), 6.0, 8.0, Color(0x52000000));
        let encoded = commands.encode();
        assert_eq!(&encoded[0..4], &1_u32.to_le_bytes());
        assert_eq!(encoded[4], 7);
        assert_eq!(
            &encoded[5..21],
            &[2.0_f32, 3.0, 40.0, 20.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert_eq!(&encoded[21..25], &6.0_f32.to_le_bytes());
        assert_eq!(&encoded[25..29], &8.0_f32.to_le_bytes());
        assert_eq!(&encoded[29..33], &0x52000000_u32.to_le_bytes());
    }

    #[test]
    fn invalid_shadow_geometry_is_not_emitted() {
        let mut commands = CommandBuffer::new();
        commands.shadow(
            Rect::new(f32::NAN, 3.0, 40.0, 20.0),
            6.0,
            8.0,
            Color(0x52000000),
        );
        commands.shadow(
            Rect::new(2.0, 3.0, 40.0, 20.0),
            6.0,
            65.0,
            Color(0x52000000),
        );
        commands.shadow(Rect::new(2.0, 3.0, 40.0, 20.0), 6.0, 8.0, Color(0));
        assert!(commands.commands().is_empty());
    }

    #[test]
    fn gradient_command_preserves_axis_and_alpha_stops() {
        let mut commands = CommandBuffer::new();
        commands.gradient(
            Rect::new(4.0, 5.0, 40.0, 2.0),
            Color(0x66E25303),
            Color(0x00E25303),
            GradientAxis::Horizontal,
        );
        let encoded = commands.encode();
        assert_eq!(encoded[4], 8);
        assert_eq!(&encoded[21..25], &0x66E25303_u32.to_le_bytes());
        assert_eq!(&encoded[25..29], &0x00E25303_u32.to_le_bytes());
        assert_eq!(encoded[29], 0);
    }

    #[test]
    fn multi_stop_gradient_and_region_blur_are_encoded() {
        let mut commands = CommandBuffer::new();
        commands.linear_gradient(
            Rect::new(2.0, 3.0, 40.0, 12.0),
            &[
                GradientStop::new(0.0, Color(0x00E25303)),
                GradientStop::new(0.35, Color(0xAAE25303)),
                GradientStop::new(1.0, Color(0xFF1B1F25)),
            ],
            GradientAxis::Horizontal,
        );
        commands.backdrop_blur(Rect::new(4.0, 5.0, 30.0, 16.0), 7.5, 6.0);

        assert!(matches!(
            commands.commands().first(),
            Some(DrawCommand::LinearGradient { stops, axis: GradientAxis::Horizontal, .. })
                if stops.len() == 3 && stops[1].position == 0.35
        ));
        assert!(matches!(
            commands.commands().get(1),
            Some(DrawCommand::BackdropBlur { radius, .. }) if *radius == 7.5
        ));
        let encoded = commands.encode();
        assert!(encoded.contains(&10));
        assert!(encoded.contains(&9));
    }

    #[test]
    fn invalid_gradient_stops_and_blur_radii_are_ignored() {
        let mut commands = CommandBuffer::new();
        commands.linear_gradient(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            &[
                GradientStop::new(0.7, Color(1)),
                GradientStop::new(0.2, Color(2)),
            ],
            GradientAxis::Vertical,
        );
        commands.backdrop_blur(Rect::new(0.0, 0.0, 10.0, 10.0), f32::NAN, 0.0);
        commands.backdrop_blur(Rect::new(0.0, 0.0, 10.0, 10.0), 4.0, f32::NAN);
        assert!(commands.commands().is_empty());
    }

    #[test]
    fn texture_command_encodes_host_handle_and_tint() {
        let mut commands = CommandBuffer::new();
        commands.texture(
            TextureHandle(9),
            Rect::new(1.0, 2.0, 16.0, 20.0),
            Color(0x80_FF_FF_FF),
        );
        let encoded = commands.encode();
        assert_eq!(&encoded[..4], &1_u32.to_le_bytes());
        assert_eq!(encoded[4], 11);
        assert_eq!(&encoded[5..9], &9_u32.to_le_bytes());
        assert_eq!(
            &encoded[9..25],
            &[1.0_f32, 2.0, 16.0, 20.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert_eq!(&encoded[25..29], &0x80_FF_FF_FF_u32.to_le_bytes());
    }

    #[test]
    fn host_widget_command_encodes_opaque_id_geometry_and_flags() {
        let mut commands = CommandBuffer::new();
        commands.host_widget(17, Rect::new(4.0, 8.0, 32.0, 12.0), 5);
        let bytes = commands.encode();
        assert_eq!(bytes[0..4], 1_u32.to_le_bytes());
        assert_eq!(bytes[4], 12);
        assert_eq!(bytes[5..9], 17_u32.to_le_bytes());
        assert_eq!(bytes[9..13], 4.0_f32.to_le_bytes());
        assert_eq!(bytes[13..17], 8.0_f32.to_le_bytes());
        assert_eq!(bytes[17..21], 32.0_f32.to_le_bytes());
        assert_eq!(bytes[21..25], 12.0_f32.to_le_bytes());
        assert_eq!(bytes[25..29], 5_u32.to_le_bytes());
    }

    #[test]
    fn invalid_texture_handles_or_geometry_are_ignored() {
        let mut commands = CommandBuffer::new();
        commands.texture(
            TextureHandle(0),
            Rect::new(0.0, 0.0, 8.0, 8.0),
            Color(0xFFFF_FFFF),
        );
        commands.texture(
            TextureHandle(1),
            Rect::new(f32::NAN, 0.0, 8.0, 8.0),
            Color(0xFFFF_FFFF),
        );
        commands.texture(
            TextureHandle(1),
            Rect::new(0.0, 0.0, 0.0, 8.0),
            Color(0xFFFF_FFFF),
        );
        assert!(commands.commands().is_empty());
    }
}
