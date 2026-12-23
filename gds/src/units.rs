const MICRONS_PER_METER: f64 = 1e6;
const NANOMETERS_PER_METER: f64 = 1e9;

pub trait IntoDbUnits {
    fn into_db_units(self, db_unit: f64) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Um(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Nm(pub f64);

impl IntoDbUnits for Um {
    fn into_db_units(self, db_unit: f64) -> i32 {
        (self.0 / (db_unit * MICRONS_PER_METER)).round() as i32
    }
}

impl IntoDbUnits for Nm {
    fn into_db_units(self, db_unit: f64) -> i32 {
        (self.0 / (db_unit * NANOMETERS_PER_METER)).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microns_convert_to_whole_database_units() {
        assert_eq!(Um(0.05).into_db_units(1e-10), 500);
        assert_eq!(Um(0.065).into_db_units(1e-10), 650);
        assert_eq!(Um(0.065).into_db_units(1e-9), 65);
    }

    #[test]
    fn nanometers_match_the_same_length_in_microns() {
        assert_eq!(Nm(50.).into_db_units(1e-10), 500);
        assert_eq!(Nm(2.5).into_db_units(1e-10), 25);
        assert_eq!(Nm(65.).into_db_units(1e-9), Um(0.065).into_db_units(1e-9));
    }
}
