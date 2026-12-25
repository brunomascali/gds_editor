use gpui_kit::assets::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Draw,
    Label,
    Ruler,
    Net,
}

impl Tool {
    pub fn places_points(self) -> bool {
        matches!(self, Self::Draw | Self::Label | Self::Ruler | Self::Net)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    Draw,
    Merge,
    Erase,
}

impl DrawMode {
    pub const ALL: [Self; 3] = [Self::Draw, Self::Merge, Self::Erase];

    pub fn icon(self) -> IconName {
        match self {
            Self::Draw => IconName::VectorPolygon,
            Self::Merge => IconName::SquaresUnite,
            Self::Erase => IconName::Eraser,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Draw => "Draw",
            Self::Merge => "Merge",
            Self::Erase => "Erase",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Draw => {
                "Draw a rectangle on the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
            Self::Merge => {
                "Join a rectangle with the polygons it touches on the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
            Self::Erase => {
                "Cut a rectangle out of the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
        }
    }
}
