use super::*;

pub(super) fn type_words(ty: Ty) -> &'static str {
    match ty {
        Ty::Text | Ty::Session => "a string",
        Ty::Bool => "a boolean",
        Ty::Int(..) => "a whole number",
        Ty::Ids(_) => "a list",
    }
}

pub(super) fn is_session(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub(super) fn whole(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    (number.is_finite() && number.fract() == 0.0 && number.abs() <= 9_007_199_254_740_991.0)
        .then_some(number as i64)
}

pub(super) fn value_problem(ty: Ty, value: &Value, path: &str) -> Option<String> {
    let wrong = || Some(format!("{path} must be {}.", type_words(ty)));
    match ty {
        Ty::Text => (!value.is_string()).then(&wrong).flatten(),
        Ty::Session => match value.as_str() {
            None => wrong(),
            Some(text) if !is_session(text) => Some(format!("{path} doesn't have the right form.")),
            Some(_) => None,
        },
        Ty::Bool => (!value.is_boolean()).then(&wrong).flatten(),
        Ty::Int(min, max) => match whole(value) {
            None if value.is_number() && value.as_f64().is_some_and(|n| !n.is_finite()) => {
                Some(format!("{path} must be a finite number."))
            }
            None => wrong(),
            Some(n) if n < min => Some(format!("{path} must be at least {min}.")),
            Some(n) if n > max => Some(format!("{path} must be at most {max}.")),
            Some(_) => None,
        },
        Ty::Ids(max) => {
            let Some(items) = value.as_array() else {
                return wrong();
            };
            if items.is_empty() {
                return Some(format!("{path} needs at least 1 item."));
            }
            if items.len() > max {
                return Some(format!("{path} takes at most {max} items."));
            }
            items
                .iter()
                .position(|item| !item.is_string())
                .map(|at| format!("{path}[{at}] must be a string."))
        }
    }
}

pub(super) fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn schema_problem(
    method: &str,
    params: &Value,
    takes: &[Param],
    required: &[&str],
) -> Option<ControlError> {
    let empty = Map::new();
    let fields = params.as_object().unwrap_or(&empty);
    let problem = required
        .iter()
        .find(|key| fields.get(**key).is_none())
        .map(|key| format!("{} is required.", capitalized(key)))
        .or_else(|| {
            fields
                .iter()
                .find_map(|(key, value)| match takes.iter().find(|p| p.name == key) {
                    Some(p) => value_problem(p.ty, value, key),
                    None => {
                        let names: Vec<&str> = takes.iter().map(|p| p.name).collect();
                        let listed = if names.is_empty() {
                            String::new()
                        } else {
                            format!(" (it takes {})", names.join(", "))
                        };
                        Some(format!("This method takes no {key}{listed}."))
                    }
                })
        })?;
    Some(ControlError::new(
        "bad_request",
        format!("{method}: {problem}"),
    ))
}
