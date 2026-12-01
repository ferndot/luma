use luma_core::domain::Rgb;
use md5::{Digest, Md5};
use serde_json::{json, Value};
use sha2::Sha256;

/// Series whose lamps take the single-colour `d5` HSV datapoint (from the public LeproTB1 notes).
const B_SERIES: [&str; 7] = ["B1", "B2", "B3", "BC1", "BP1", "T1", "SE1"];

pub fn is_b_series(series: &str) -> bool {
    B_SERIES.iter().any(|s| series.contains(s))
}

/// The login `mac`: "02:" plus five byte pairs from the MD5 of the account.
pub fn mac_for(account: &str) -> String {
    let h = hex::encode(Md5::digest(account.as_bytes()));
    format!("02:{}:{}:{}:{}:{}", &h[0..2], &h[2..4], &h[4..6], &h[6..8], &h[8..10])
}

/// MQTT client id the official app uses: "lepro-app-" plus 32 hex chars of SHA-256(account).
pub fn client_id(account: &str) -> String {
    format!("lepro-app-{}", &hex::encode(Sha256::digest(account.as_bytes()))[..32])
}

/// HSV in the lamp's units: hue in degrees, saturation and value 0..=1000.
pub fn hsv(c: Rgb) -> (u16, u16, u16) {
    let (r, g, b) = (c.0 as f32, c.1 as f32, c.2 as f32);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    ((h.round() as u16) % 360, (s * 1000.0).round() as u16, (max / 255.0 * 1000.0).round() as u16)
}

/// The `d` datapoints that show one colour on a B-series lamp. Black turns the lamp off.
pub fn colour_dps(c: Rgb) -> Value {
    let (h, s, v) = hsv(c);
    if v == 0 {
        return json!({ "d1": 0 });
    }
    // Hex fields are fixed-width 4 digits: HHHH SSSS VVVV.
    json!({ "d1": 1, "d2": 1, "d5": format!("{h:04X}{s:04X}{v:04X}") })
}

/// Body published to `le/{did}/prp/set`.
pub fn set_message(id: u32, unix_secs: u64, d: Value) -> String {
    json!({ "id": id, "t": unix_secs, "d": d }).to_string()
}

pub fn set_topic(did: &str) -> String {
    format!("le/{did}/prp/set")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_has_the_documented_shape() {
        let m = mac_for("someone@example.com");
        assert_eq!(m.len(), 17);
        assert!(m.starts_with("02:"));
        assert_eq!(m, mac_for("someone@example.com"));
    }

    #[test]
    fn client_id_is_prefixed_and_32_hex() {
        let id = client_id("someone@example.com");
        assert_eq!(id.len(), "lepro-app-".len() + 32);
        assert!(id.starts_with("lepro-app-"));
    }

    #[test]
    fn hsv_of_primaries_and_white() {
        assert_eq!(hsv((255, 0, 0)), (0, 1000, 1000));
        assert_eq!(hsv((0, 255, 0)), (120, 1000, 1000));
        assert_eq!(hsv((0, 0, 255)), (240, 1000, 1000));
        assert_eq!(hsv((255, 255, 255)), (0, 0, 1000));
        assert_eq!(hsv((0, 0, 0)).2, 0);
    }

    #[test]
    fn colour_dps_encodes_fixed_width_hsv() {
        assert_eq!(colour_dps((255, 0, 0)), json!({ "d1": 1, "d2": 1, "d5": "000003E803E8" }));
        assert_eq!(colour_dps((0, 0, 0)), json!({ "d1": 0 }));
    }

    #[test]
    fn b_series_detection() {
        assert!(is_b_series("B1"));
        assert!(!is_b_series("S1"));
    }
}
