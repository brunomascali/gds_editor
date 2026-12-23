use std::str::FromStr;

use serde::Deserialize;

const MICRONS_PER_METER: f64 = 1e6;
const NANOMETERS_PER_METER: f64 = 1e9;

pub trait IntoDbUnits {
    fn into_db_units(self, db_unit: f64) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Um(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Nm(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DbUnits(pub i32);

impl IntoDbUnits for DbUnits {
    fn into_db_units(self, _db_unit: f64) -> i32 {
        self.0
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub enum Length {
    Um(Um),
    Nm(Nm),
}

impl Length {
    pub fn nanometers(self) -> f64 {
        match self {
            Length::Um(Um(value)) => value * 1000.,
            Length::Nm(Nm(value)) => value,
        }
    }
}

impl IntoDbUnits for Length {
    fn into_db_units(self, db_unit: f64) -> i32 {
        match self {
            Length::Um(um) => um.into_db_units(db_unit),
            Length::Nm(nm) => nm.into_db_units(db_unit),
        }
    }
}

impl FromStr for Length {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let parse = |number: &str| {
            number
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.)
        };
        let length = if let Some(number) = text.strip_suffix("um") {
            parse(number).map(|value| Length::Um(Um(value)))
        } else if let Some(number) = text.strip_suffix("nm") {
            parse(number).map(|value| Length::Nm(Nm(value)))
        } else {
            None
        };
        length.ok_or_else(|| {
            format!("invalid length \"{text}\", expected a number with um or nm, like \"0.05um\"")
        })
    }
}

impl TryFrom<String> for Length {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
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

    #[test]
    fn database_units_are_not_scaled() {
        assert_eq!(DbUnits(650).into_db_units(1e-10), 650);
        assert_eq!(DbUnits(650).into_db_units(1e-9), 650);
    }

    #[test]
    fn lengths_parse_with_their_unit() {
        assert_eq!("0.05um".parse(), Ok(Length::Um(Um(0.05))));
        assert_eq!("50 nm".parse(), Ok(Length::Nm(Nm(50.))));
    }

    #[test]
    fn lengths_need_a_number_of_zero_or_more_and_a_known_unit() {
        for text in ["", "50", "um", "50mm", "-1um", "NaNum", "infnm"] {
            assert!(text.parse::<Length>().is_err(), "{text}");
        }
    }
}
