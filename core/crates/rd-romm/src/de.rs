//! Lenient serde helpers so a DTO survives servers that send `null` where a
//! value is expected, numbers as strings, or values from a newer enum.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// `null` (or a missing field, with `#[serde(default)]`) becomes `T::default()`.
pub(crate) fn nullable<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// An integer that may arrive as a number or a numeric string. Anything else is `None`.
pub(crate) fn lenient_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    })
}

/// A string that may arrive as a string or a number. Empty strings become `None`.
pub(crate) fn lenient_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::String(s)) if !s.is_empty() => Some(s),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    })
}

/// An enum value; an unknown value becomes `None` instead of failing the whole response.
pub(crate) fn lenient_enum<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    Ok(match Option::<Value>::deserialize(d)? {
        Some(v) if !v.is_null() => serde_json::from_value(v).ok(),
        _ => None,
    })
}

/// A JSON field with three states: left out, explicitly `null`, or a value.
///
/// Some RomM endpoints treat "missing" and "null" differently: in a snapshot
/// manifest an omitted `expected_current_id` means "infer it" while `null`
/// means "expect an empty channel". Use with
/// `#[serde(default, skip_serializing_if = "Tri::is_omitted")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tri<T> {
    /// Leave the field out of the JSON.
    #[default]
    Omit,
    /// Send `null`.
    Null,
    /// Send this value.
    Value(T),
}

impl<T> Tri<T> {
    pub fn is_omitted(&self) -> bool {
        matches!(self, Self::Omit)
    }

    /// `Some(v)` becomes `Value(v)`, `None` becomes `Null`.
    pub fn from_option(v: Option<T>) -> Self {
        match v {
            Some(v) => Self::Value(v),
            None => Self::Null,
        }
    }
}

impl<T: Serialize> Serialize for Tri<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Value(v) => v.serialize(s),
            Self::Null | Self::Omit => s.serialize_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Sample {
        #[serde(deserialize_with = "nullable")]
        names: Vec<String>,
        #[serde(deserialize_with = "lenient_i64")]
        id: Option<i64>,
        #[serde(deserialize_with = "lenient_string")]
        code: Option<String>,
    }

    #[derive(Serialize)]
    struct Patch {
        #[serde(skip_serializing_if = "Tri::is_omitted")]
        a: Tri<i32>,
        #[serde(skip_serializing_if = "Tri::is_omitted")]
        b: Tri<i32>,
        #[serde(skip_serializing_if = "Tri::is_omitted")]
        c: Tri<i32>,
    }

    #[test]
    fn tolerates_nulls_and_mixed_types() {
        let s: Sample =
            serde_json::from_str(r#"{"names":null,"id":"42","code":7,"extra":true}"#).unwrap();
        assert!(s.names.is_empty());
        assert_eq!(s.id, Some(42));
        assert_eq!(s.code.as_deref(), Some("7"));
        let s: Sample = serde_json::from_str(r#"{"id":"n/a","code":""}"#).unwrap();
        assert_eq!(s.id, None);
        assert_eq!(s.code, None);
    }

    #[test]
    fn tri_state_serialises_three_ways() {
        let p = Patch {
            a: Tri::Omit,
            b: Tri::Null,
            c: Tri::Value(3),
        };
        assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"b":null,"c":3}"#);
    }
}
