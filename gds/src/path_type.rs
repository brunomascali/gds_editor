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
