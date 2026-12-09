pub mod cell;
pub mod datatype;
pub mod element;
pub mod gds;
pub mod library;
pub mod parser;
pub mod path_type;
pub mod record;

use chrono::{NaiveDate, NaiveDateTime};


fn gds_real8(b: [u8; 8]) -> f64 {
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let exp = (b[0] & 0x7f) as i32 - 64;
    let mut mant = 0u64;
    for &x in &b[1..] {
        mant = (mant << 8) | x as u64;
    }
    sign * (mant as f64 / 2f64.powi(56)) * 16f64.powi(exp)
}

fn date_from_gds_array(arr: &[i16]) -> Option<NaiveDateTime> {
    NaiveDate::from_ymd_opt(arr[0] as i32, arr[1] as u32, arr[2] as u32)?.and_hms_opt(
        arr[3] as u32,
        arr[4] as u32,
        arr[5] as u32,
    )
}
