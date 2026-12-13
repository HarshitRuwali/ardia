use serde::Deserialize;
use serde::de::{self, Deserializer};
use serde_json::Value;

pub fn wire_u64(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) if is_decimal(text) => text.parse().ok(),
        _ => None,
    }
}

pub fn wire_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) if is_decimal(text.strip_prefix('-').unwrap_or(text)) => {
            text.parse().ok()
        }
        _ => None,
    }
}

fn is_decimal(text: &str) -> bool {
    !text.is_empty() && text.len() <= 20 && text.bytes().all(|b| b.is_ascii_digit())
}

pub fn wire_i64_field<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    let value = Value::deserialize(deserializer)?;
    wire_i64(&value).ok_or_else(|| {
        de::Error::custom(format!(
            "expected a 64-bit integer as a number or a decimal string, got {value}"
        ))
    })
}
