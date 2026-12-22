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

/// Fecha y hora local sin zona: `"AAAA-MM-DDTHH:MM"` (formato de
/// `<input type="datetime-local">`) o con segundos.
pub mod local_datetime {
    use chrono::NaiveDateTime;
    use serde::{Deserialize, Deserializer, de::Error};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDateTime, D::Error> {
        parse(&String::deserialize(d)?).map_err(D::Error::custom)
    }

    /// Lista de fechas y horas locales con el mismo formato.
    pub fn deserialize_vec<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<NaiveDateTime>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|raw| parse(raw).map_err(D::Error::custom))
            .collect()
    }

    fn parse(raw: &str) -> Result<NaiveDateTime, String> {
        NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
            .or_else(|_| NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S"))
            .map_err(|_| format!("fecha y hora no válidas '{raw}' (AAAA-MM-DDTHH:MM)"))
    }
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

    #[derive(Deserialize)]
    struct L(
        #[serde(with = "super::local_datetime")]
        #[allow(dead_code)]
        chrono::NaiveDateTime,
    );

    #[test]
    fn local_datetime_with_or_without_seconds() {
        assert!(serde_json::from_str::<L>("\"2027-01-04T09:00\"").is_ok());
        assert!(serde_json::from_str::<L>("\"2027-01-04T09:00:30\"").is_ok());
        assert!(serde_json::from_str::<L>("\"2027-01-04 09:00\"").is_err());
    }
}
