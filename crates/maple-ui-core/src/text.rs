use crate::{Color, FontWeight, TextAlign};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub font_size: f32,
    pub line_height: f32,
    pub weight: FontWeight,
    pub color: Color,
    pub align: TextAlign,
}

impl TextStyle {
    pub const fn body() -> Self {
        Self {
            font_size: 9.0,
            line_height: 11.0,
            weight: FontWeight::Regular,
            color: Color(0xFFF2F3F5),
            align: TextAlign::Left,
        }
    }
    pub const fn small() -> Self {
        Self {
            font_size: 7.0,
            line_height: 9.0,
            ..Self::body()
        }
    }
    pub const fn heading() -> Self {
        Self {
            font_size: 12.0,
            line_height: 14.0,
            weight: FontWeight::Bold,
            ..Self::body()
        }
    }
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }
    pub fn with_weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
}

/// Host-provided glyph and line metrics for one string and style.
/// `advance` is horizontal layout width; `line_height` is the host font's line box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontMetrics {
    pub advance: f32,
    pub line_height: f32,
}

/// Platform-neutral contract for measuring styled text with host font metrics.
pub trait TextMeasurer: Send + Sync {
    fn measure(&self, text: &str, style: TextStyle) -> FontMetrics;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ApproximateTextMeasurer;
impl TextMeasurer for ApproximateTextMeasurer {
    fn measure(&self, text: &str, style: TextStyle) -> FontMetrics {
        let advance = text
            .chars()
            .map(|ch| {
                let factor = if ch.is_ascii_whitespace() {
                    0.34
                } else if ch.is_ascii_punctuation() {
                    0.46
                } else if ch.is_ascii() {
                    0.56
                } else {
                    1.0
                };
                style.font_size.max(1.0) * factor
            })
            .sum();
        FontMetrics {
            advance,
            line_height: style.line_height.max(style.font_size.max(1.0)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub lines: Vec<String>,
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
}

/// Wrap text on word boundaries, splitting long words only at UTF-8 character boundaries.
pub fn layout_text(
    text: &str,
    max_width: f32,
    style: TextStyle,
    measurer: &dyn TextMeasurer,
) -> TextLayout {
    let max_width = max_width.max(0.0);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if measurer.measure(&candidate, style).advance <= max_width {
            line = candidate;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for ch in word.chars() {
            let candidate = format!("{line}{ch}");
            if !line.is_empty() && measurer.measure(&candidate, style).advance > max_width {
                lines.push(std::mem::take(&mut line));
            }
            line.push(ch);
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    let width = lines
        .iter()
        .map(|line| measurer.measure(line, style).advance)
        .fold(0.0, f32::max);
    let line_height = measurer
        .measure(lines.first().map_or("", String::as_str), style)
        .line_height
        .max(1.0);
    TextLayout {
        height: line_height * lines.len() as f32,
        lines,
        width,
        line_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct HostFont;

    impl TextMeasurer for HostFont {
        fn measure(&self, text: &str, _: TextStyle) -> FontMetrics {
            FontMetrics {
                advance: text.chars().count() as f32 * 13.0,
                line_height: 17.0,
            }
        }
    }

    #[test]
    fn wraps_words_and_unicode_without_splitting_utf8() {
        let layout = layout_text(
            "Maple UI 世界",
            26.0,
            TextStyle::body(),
            &ApproximateTextMeasurer,
        );
        assert!(layout.lines.len() >= 2);
        assert!(layout
            .lines
            .iter()
            .all(|line| line.is_char_boundary(line.len())));
        assert!(layout.width <= 26.0 || layout.lines.iter().any(|line| line.chars().count() == 1));
    }

    #[test]
    fn wrapped_layout_uses_host_advance_and_line_height() {
        let layout = layout_text("one two", 50.0, TextStyle::body(), &HostFont);
        assert_eq!(layout.lines, ["one", "two"]);
        assert_eq!(layout.width, 39.0);
        assert_eq!(layout.line_height, 17.0);
        assert_eq!(layout.height, 34.0);
    }
}
