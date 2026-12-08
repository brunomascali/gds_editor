#[derive(Debug, Clone, Copy)]
pub enum PathType {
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
