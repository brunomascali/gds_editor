#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PathType {
    #[default]
    Flush,
    Round,
    HalfSquare,
}

impl From<i16> for PathType {
    fn from(value: i16) -> Self {
        match value {
            0 => PathType::Flush,
            1 => PathType::Round,
            2 => PathType::HalfSquare,
            _ => unreachable!(),
        }
    }
}

impl From<PathType> for i16 {
    fn from(value: PathType) -> Self {
        match value {
            PathType::Flush => 0,
            PathType::Round => 1,
            PathType::HalfSquare => 2,
        }
    }
}
