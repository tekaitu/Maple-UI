use crate::{Color, TextStyle};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeVariant {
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
}

/// Theme tokens shared by components; the default is Maple Graphite with Maple orange.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub variant: ThemeVariant,
    pub colors: ThemePalette,
    pub spacing: [f32; 5],
    pub radius: [f32; 3],
    pub control_height: f32,
    pub text: TextStyle,
}

impl Theme {
    pub const fn maple_graphite() -> Self {
        Self {
            variant: ThemeVariant::MapleGraphite,
            colors: ThemePalette {
                background: Color(0xFF111318),
                surface: Color(0xFF1B1F25),
                raised: Color(0xFF252A31),
                border: Color(0xFF40464F),
                border_focus: Color(0xFFFFBB7E),
                text: Color(0xFFF2F3F5),
                muted: Color(0xFFB8BCC3),
                primary: Color(0xFFE25303),
                primary_hover: Color(0xFFF06418),
                primary_pressed: Color(0xFFB94000),
                selected: Color(0xFF56311F),
                disabled: Color(0xFF4A4D52),
                danger: Color(0xFFE24B4B),
            },
            spacing: [4.0, 8.0, 12.0, 16.0, 24.0],
            radius: [4.0, 8.0, 12.0],
            control_height: 28.0,
            text: TextStyle::body(),
        }
    }

    pub const fn forest() -> Self {
        let mut theme = Self::maple_graphite();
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
}

impl Default for Theme {
    fn default() -> Self {
        Self::maple_graphite()
    }
}
