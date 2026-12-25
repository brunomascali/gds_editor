pub const MICRONS_PER_METER: f64 = 1e6;
const AREA_DECIMALS: usize = 6;

pub fn format_length(length: f64, db_unit: f64) -> String {
    format!("{} µm", format_microns(length, db_unit))
}

pub fn format_microns(length: f64, db_unit: f64) -> String {
    let microns = db_unit * MICRONS_PER_METER;
    let decimals = (-microns.log10() - 1e-6).ceil().clamp(0., 9.) as usize;
    format!("{:.decimals$}", length * microns)
}

pub fn parse_length(text: &str, db_unit: f64) -> Option<i32> {
    let text = text.trim();
    let (number, unit) = [
        ("nm", 1e-3),
        ("um", 1.),
        ("\u{b5}m", 1.),
        ("\u{3bc}m", 1.),
        ("", 1.),
    ]
    .into_iter()
    .find_map(|(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))?;
    let microns: f64 = number.trim().replace(',', ".").parse().ok()?;
    let length = (microns * unit / (db_unit * MICRONS_PER_METER)).round();
    (length.abs() < f64::from(i32::MAX)).then_some(length as i32)
}

pub fn format_area(area: i64, db_unit: f64) -> String {
    let microns = db_unit * MICRONS_PER_METER;
    format!("{:.AREA_DECIMALS$} µm²", area as f64 * microns * microns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_decimals_follow_database_unit() {
        assert_eq!(format_length(12345., 1e-10), "1.2345 µm");
        assert_eq!(format_length(-500., 1e-9), "-0.500 µm");
    }

    #[test]
    fn typed_lengths_are_microns_unless_they_name_a_unit() {
        for text in ["0.065", " 0.065 um", "0,065", "65nm", "65 nm", "0.0650 µm"] {
            assert_eq!(parse_length(text, 1e-10), Some(650), "{text}");
        }
        assert_eq!(parse_length("-1.5", 1e-9), Some(-1500));
        for text in ["", "nm", "abc", "1 2", "NaN", "inf", "1e30", "5mm"] {
            assert_eq!(parse_length(text, 1e-10), None, "{text}");
        }
    }

    #[test]
    fn area_is_shown_in_square_microns() {
        assert_eq!(format_area(650 * 650, 1e-10), "0.004225 µm²");
    }
}
