use crate::{Color, TextStyle};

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
        Self {
            control_height: [24.0, 28.0, 36.0],
            button_horizontal_padding: [10.0, 12.0, 16.0],
            button_min_width: [56.0, 68.0, 84.0],
            icon_button_extent: [24.0, 32.0, 40.0],
            row_height: [24.0, 28.0, 36.0],
            option_height: [20.0, 22.0, 28.0],
        }
    }
}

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
    /// Default low-elevation shadow tint. Hosts should preserve its alpha.
    pub shadow: Color,
}

/// Theme tokens shared by components; the default is Maple Graphite with Maple orange.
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
                shadow: Color(0x52000000),
            },
            spacing: [4.0, 8.0, 12.0, 16.0, 24.0],
            radius: [4.0, 8.0, 12.0],
            control_height: 28.0,
            metrics: ComponentMetrics::maple(),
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
        Self::maple_graphite()
    }
}
