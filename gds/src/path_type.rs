#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PathType {
    #[default]
    Flush,
    Round,
    HalfSquare,
    Custom {
        start: i32,
        end: i32,
    },
}

impl TryFrom<i16> for PathType {
    type Error = String;

    fn try_from(value: i16) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PathType::Flush),
            1 => Ok(PathType::Round),
            2 => Ok(PathType::HalfSquare),
            4 => Ok(PathType::Custom { start: 0, end: 0 }),
            _ => Err(format!("Unknown path type: {value}")),
        }
    }
}

impl From<PathType> for i16 {
    fn from(value: PathType) -> Self {
        match value {
            PathType::Flush => 0,
            PathType::Round => 1,
            PathType::HalfSquare => 2,
            PathType::Custom { .. } => 4,
        }
    }
}
