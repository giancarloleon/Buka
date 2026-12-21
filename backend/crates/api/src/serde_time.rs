//! (De)serialización de horas del día como `"HH:MM"`, el formato de `<input type="time">`.

use chrono::NaiveTime;
use serde::{Deserialize, Deserializer, Serializer, de::Error};

pub fn serialize<S: Serializer>(time: &NaiveTime, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&time.format("%H:%M").to_string())
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveTime, D::Error> {
    let raw = String::deserialize(d)?;
    NaiveTime::parse_from_str(&raw, "%H:%M")
        .map_err(|_| D::Error::custom(format!("hora no válida '{raw}' (formato HH:MM)")))
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct W(#[serde(with = "super")] chrono::NaiveTime);

    #[test]
    fn round_trip() {
        let w: W = serde_json::from_str("\"09:30\"").unwrap();
        assert_eq!(serde_json::to_string(&w).unwrap(), "\"09:30\"");
        assert!(serde_json::from_str::<W>("\"9:30pm\"").is_err());
        assert!(serde_json::from_str::<W>("\"25:00\"").is_err());
    }
}
