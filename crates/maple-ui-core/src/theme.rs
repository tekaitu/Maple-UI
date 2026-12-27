use crate::{website_tokens, Color, TextStyle};

/// Named density variant used by reusable controls.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ComponentSize {
    Compact,
    #[default]
    Standard,
    Large,
}

impl ComponentSize {
    pub const fn index(self) -> usize {
        match self {
            Self::Compact => 0,
            Self::Standard => 1,
            Self::Large => 2,
        }
    }
}

/// Shared geometric tokens for controls. Values use logical UI coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComponentMetrics {
    pub control_height: [f32; 3],
    pub button_horizontal_padding: [f32; 3],
    pub button_min_width: [f32; 3],
    pub icon_button_extent: [f32; 3],
    pub row_height: [f32; 3],
    pub option_height: [f32; 3],
}

impl ComponentMetrics {
    pub const fn maple() -> Self {
        let standard_height = website_tokens::CONTROL_HEIGHT * 0.7;
        Self {
            control_height: [
                standard_height - 4.0,
                standard_height,
                standard_height + 8.0,
            ],
            button_horizontal_padding: [8.0, website_tokens::CONTROL_HEIGHT * 0.3, 16.0],
            button_min_width: [56.0, 68.0, 84.0],
            icon_button_extent: [24.0, 32.0, 40.0],
            row_height: [24.0, 28.0, 36.0],
            option_height: [20.0, 22.0, 28.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeVariant {
    MapleLight,
    MapleDark,
    /// Compatibility variant for callers that still explicitly request graphite.
    MapleGraphite,
    Forest,
}

/// Reusable palette tokens. Component geometry and appearance never depend on Minecraft types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThemePalette {
    pub background: Color,
    pub surface: Color,
    pub raised: Color,
    pub border: Color,
    pub border_focus: Color,
    pub text: Color,
    pub muted: Color,
    pub primary: Color,
    pub primary_hover: Color,
    pub primary_pressed: Color,
    pub selected: Color,
    pub disabled: Color,
    pub danger: Color,
    /// Default low-elevation shadow tint. Hosts should preserve its alpha.
    pub shadow: Color,
}

/// Theme tokens shared by components; the default matches the Maple Website's light palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub variant: ThemeVariant,
    pub colors: ThemePalette,
    pub spacing: [f32; 5],
    pub radius: [f32; 3],
    pub control_height: f32,
    pub metrics: ComponentMetrics,
    pub text: TextStyle,
}

impl Theme {
    pub const fn maple_light() -> Self {
        Self {
            variant: ThemeVariant::MapleLight,
            colors: ThemePalette {
                background: website_tokens::LIGHT_BACKGROUND_PRIMARY,
                surface: website_tokens::LIGHT_SURFACE,
                raised: website_tokens::LIGHT_SURFACE_ELEVATED,
                border: Color(0x24E25303),
                border_focus: website_tokens::LIGHT_ACCENT,
                text: website_tokens::LIGHT_TEXT_PRIMARY,
                muted: website_tokens::LIGHT_TEXT_SECONDARY,
                primary: website_tokens::LIGHT_ACCENT,
                primary_hover: website_tokens::LIGHT_ACCENT_DEEP,
                primary_pressed: website_tokens::LIGHT_ACCENT_DEEP,
                selected: website_tokens::LIGHT_BACKGROUND_SECONDARY,
                disabled: Color(0xFF9AA3B2),
                danger: Color(0xFFB91C1C),
                shadow: Color(0x1F0F172A),
            },
            spacing: [
                website_tokens::SPACE[0],
                website_tokens::SPACE[1],
                website_tokens::SPACE[2],
                website_tokens::SPACE[3],
                website_tokens::SPACE[4],
            ],
            radius: [
                website_tokens::CONTROL_RADIUS * 0.5,
                website_tokens::CARD_RADIUS * 0.75,
                website_tokens::PANEL_RADIUS * 0.75,
            ],
            control_height: website_tokens::CONTROL_HEIGHT * 0.7,
            metrics: ComponentMetrics::maple(),
            text: TextStyle::body(),
        }
    }

    pub const fn maple_dark() -> Self {
        Self {
            variant: ThemeVariant::MapleDark,
            colors: ThemePalette {
                background: website_tokens::DARK_BACKGROUND_PRIMARY,
                surface: website_tokens::DARK_SURFACE,
                raised: website_tokens::DARK_SURFACE_ELEVATED,
                border: Color(0xFF302A27),
                border_focus: website_tokens::DARK_ACCENT_BRIGHT,
                text: website_tokens::DARK_TEXT_PRIMARY,
                muted: website_tokens::DARK_TEXT_SECONDARY,
                primary: website_tokens::DARK_ACCENT,
                primary_hover: website_tokens::DARK_ACCENT_BRIGHT,
                primary_pressed: website_tokens::DARK_ACCENT_DEEP,
                selected: Color(0xFF33231C),
                disabled: Color(0xFF5C5A58),
                danger: Color(0xFFEF6B6B),
                shadow: Color(0xAA000000),
            },
            spacing: [
                website_tokens::SPACE[0],
                website_tokens::SPACE[1],
                website_tokens::SPACE[2],
                website_tokens::SPACE[3],
                website_tokens::SPACE[4],
            ],
            radius: [
                website_tokens::CONTROL_RADIUS * 0.5,
                website_tokens::CARD_RADIUS * 0.75,
                website_tokens::PANEL_RADIUS * 0.75,
            ],
            control_height: website_tokens::CONTROL_HEIGHT * 0.7,
            metrics: ComponentMetrics::maple(),
            text: TextStyle::body(),
        }
    }

    /// Legacy graphite entry point. New code should choose `maple_light` or `maple_dark`.
    pub const fn maple_graphite() -> Self {
        let mut theme = Self::maple_dark();
        theme.variant = ThemeVariant::MapleGraphite;
        theme
    }

    pub const fn forest() -> Self {
        let mut theme = Self::maple_dark();
        theme.variant = ThemeVariant::Forest;
        theme.colors.primary = Color(0xFF36B77A);
        theme.colors.primary_hover = Color(0xFF4BCE8C);
        theme.colors.primary_pressed = Color(0xFF25885A);
        theme.colors.selected = Color(0xFF1E4636);
        theme
    }

    pub fn spacing(&self, index: usize) -> f32 {
        self.spacing[index.min(self.spacing.len() - 1)]
    }
    pub fn corner_radius(&self, index: usize) -> f32 {
        self.radius[index.min(self.radius.len() - 1)]
    }
    pub fn control_height_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.control_height, size)
    }
    pub fn button_padding_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.button_horizontal_padding, size)
    }
    pub fn button_min_width_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.button_min_width, size)
    }
    pub fn icon_button_extent_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.icon_button_extent, size)
    }
    pub fn row_height_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.row_height, size)
    }
    pub fn option_height_for(&self, size: ComponentSize) -> f32 {
        metric(self.metrics.option_height, size)
    }
}

fn metric(values: [f32; 3], size: ComponentSize) -> f32 {
    values[size.index()]
}

impl Default for Theme {
    fn default() -> Self {
        Self::maple_light()
    }
}

#[cfg(test)]
mod tests {
    use super::{Theme, ThemeVariant};

    #[test]
    fn default_theme_matches_the_website_light_contract() {
        let theme = Theme::default();
        assert_eq!(theme.variant, ThemeVariant::MapleLight);
        assert_eq!(
            theme.colors.background,
            crate::website_tokens::LIGHT_BACKGROUND_PRIMARY
        );
        assert_eq!(theme.colors.surface, crate::website_tokens::LIGHT_SURFACE);
        assert_eq!(
            theme.colors.raised,
            crate::website_tokens::LIGHT_SURFACE_ELEVATED
        );
        assert_eq!(theme.colors.primary, crate::website_tokens::LIGHT_ACCENT);
        assert_eq!(theme.radius[1], 9.0);
        assert_eq!(theme.control_height, 28.0);
    }

    #[test]
    fn dark_theme_uses_the_website_charcoal_and_ember_ramp() {
        let theme = Theme::maple_dark();
        assert_eq!(theme.variant, ThemeVariant::MapleDark);
        assert_eq!(
            theme.colors.background,
            crate::website_tokens::DARK_BACKGROUND_PRIMARY
        );
        assert_eq!(theme.colors.primary, crate::website_tokens::DARK_ACCENT);
        assert_eq!(
            theme.colors.primary_hover,
            crate::website_tokens::DARK_ACCENT_BRIGHT
        );
        assert_eq!(
            theme.colors.primary_pressed,
            crate::website_tokens::DARK_ACCENT_DEEP
        );
    }
}
