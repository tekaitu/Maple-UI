//! The byte stream is read by Maple Client's shared Java decoder. `fixtures/all_commands.hex` is checked in to both
//! repositories; if this test fails, the wire format changed and the Java copy and API version must change with it.

use maple_ui_core::{
    Color, FontWeight, GradientAxis, GradientStop, Painter, Rect, TextAlign, TextSize, TextStyle,
    TextureHandle,
};
use maple_ui_render::CommandBuffer;

fn all_commands() -> CommandBuffer {
    let mut out = CommandBuffer::new();
    out.push_clip(Rect::new(0.0, 0.0, 200.0, 100.0));
    out.rounded_rect(
        Rect::new(10.0, 20.0, 60.0, 30.0),
        6.0,
        Color(0xFFE25303),
        Color(0x24FFFFFF),
    );
    out.shadow(
        Rect::new(10.0, 20.0, 60.0, 30.0),
        6.0,
        4.0,
        Color(0x52000000),
    );
    out.text(
        "Maple",
        12.0,
        22.0,
        Color(0xFF111111),
        TextAlign::Center,
        TextSize::Heading,
    );
    let mut style = TextStyle::small()
        .with_weight(FontWeight::Bold)
        .with_color(Color(0xFF222222));
    style.align = TextAlign::Right;
    out.styled_text("1.8.9 · Ünï", 14.0, 24.0, style);
    out.icon(27, Rect::new(5.0, 6.0, 12.0, 12.0), Color(0xFF333333));
    out.gradient(
        Rect::new(1.0, 2.0, 30.0, 4.0),
        Color(0xFF000000),
        Color(0x00000000),
        GradientAxis::Vertical,
    );
    out.linear_gradient(
        Rect::new(0.0, 0.0, 100.0, 4.0),
        &[
            GradientStop::new(0.0, Color(0xFF000001)),
            GradientStop::new(0.25, Color(0xFF000002)),
            GradientStop::new(1.0, Color(0xFF000003)),
        ],
        GradientAxis::Horizontal,
    );
    out.backdrop_blur(Rect::new(3.0, 3.0, 9.0, 9.0), 8.0, 4.0);
    out.texture(
        TextureHandle(1),
        Rect::new(7.0, 7.0, 16.0, 16.0),
        Color(0xFFFFFFFF),
    );
    out.host_widget(4, Rect::new(8.0, 9.0, 40.0, 10.0), 5);
    // Last on purpose: a reader that mis-measures any earlier payload cannot reach this correctly.
    out.pop_clip();
    out
}

#[test]
fn every_command_matches_the_fixture_shared_with_the_java_decoder() {
    let hex: String = all_commands()
        .encode()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/all_commands.hex"
    );
    if std::env::var_os("MAPLE_UPDATE_FIXTURES").is_some() {
        std::fs::write(path, format!("{hex}\n")).unwrap();
    }
    assert_eq!(hex, std::fs::read_to_string(path).unwrap().trim());
}
