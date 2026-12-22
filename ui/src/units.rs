pub const MICRONS_PER_METER: f64 = 1e6;
const AREA_DECIMALS: usize = 6;

pub fn format_length(length: f64, db_unit: f64) -> String {
    let microns = db_unit * MICRONS_PER_METER;
    let decimals = (-microns.log10() - 1e-6).ceil().clamp(0., 9.) as usize;
    format!("{:.decimals$} µm", length * microns)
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
    fn area_is_shown_in_square_microns() {
        assert_eq!(format_area(650 * 650, 1e-10), "0.004225 µm²");
    }
}
