use crate::Size;

/// Main axis of a stack container.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Cross-axis child alignment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

/// Main-axis distribution after fixed and content-sized children are measured.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceEvenly,
}

/// Edge insets in logical UI coordinates supplied by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Padding {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Padding {
    pub const ZERO: Self = Self {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
    pub const fn all(value: f32) -> Self {
        Self {
            left: value,
            top: value,
            right: value,
            bottom: value,
        }
    }
    pub const fn xy(horizontal: f32, vertical: f32) -> Self {
        Self {
            left: horizontal,
            top: vertical,
            right: horizontal,
            bottom: vertical,
        }
    }
    pub fn horizontal(self) -> f32 {
        self.left.max(0.0) + self.right.max(0.0)
    }
    pub fn vertical(self) -> f32 {
        self.top.max(0.0) + self.bottom.max(0.0)
    }
}

/// How a child asks its parent for space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dimension {
    /// Use the component's measured size.
    Content,
    /// Use this many logical GUI units.
    Fixed(f32),
    /// Divide the remaining main-axis space by this positive weight.
    Fill(f32),
    /// A fraction of the available axis, clamped to 0..=1.
    Percent(f32),
}

/// Child sizing and cross-axis override.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutItem {
    pub width: Dimension,
    pub height: Dimension,
    pub min: Size,
    pub max: Size,
    pub align: Option<Align>,
}

impl Default for LayoutItem {
    fn default() -> Self {
        Self {
            width: Dimension::Content,
            height: Dimension::Content,
            min: Size::ZERO,
            max: Size::INFINITY,
            align: None,
        }
    }
}

impl LayoutItem {
    pub const fn fill() -> Self {
        Self {
            width: Dimension::Fill(1.0),
            height: Dimension::Fill(1.0),
            min: Size::ZERO,
            max: Size::INFINITY,
            align: None,
        }
    }
    pub const fn fixed(width: f32, height: f32) -> Self {
        Self {
            width: Dimension::Fixed(width),
            height: Dimension::Fixed(height),
            min: Size::ZERO,
            max: Size::INFINITY,
            align: None,
        }
    }
    pub fn constrained(mut self, min: Size, max: Size) -> Self {
        self.min = min;
        self.max = max;
        self
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }
}

/// Layout behavior for children of one tree node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerLayout {
    pub axis: Axis,
    pub padding: Padding,
    pub gap: f32,
    pub align: Align,
    pub justify: Justify,
    pub clip: bool,
    pub scrollable: bool,
}

impl ContainerLayout {
    pub const fn row(gap: f32) -> Self {
        Self {
            axis: Axis::Horizontal,
            padding: Padding::ZERO,
            gap,
            align: Align::Stretch,
            justify: Justify::Start,
            clip: false,
            scrollable: false,
        }
    }
    pub const fn column(gap: f32) -> Self {
        Self {
            axis: Axis::Vertical,
            padding: Padding::ZERO,
            gap,
            align: Align::Stretch,
            justify: Justify::Start,
            clip: false,
            scrollable: false,
        }
    }
    pub fn padded(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }
    pub fn clipped(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self.clip |= scrollable;
        self
    }
}
