use super::*;

pub fn endpoint_from_engine(
    reply: &Value,
    expected_grant: Option<&str>,
) -> Result<Value, &'static str> {
    let port = whole(reply.get("port")).filter(|p| (1..=65535).contains(p));
    let generation = whole(reply.get("generation")).filter(|g| *g > 0);
    let (Some(port), Some(generation)) = (port, generation) else {
        return Err(SERVER_OFF);
    };
    if let Some(expected) = expected_grant
        && reply.get("grant").and_then(Value::as_str) != Some(expected)
    {
        return Err(UNREADABLE);
    }
    let token = reply
        .get("token")
        .and_then(Value::as_str)
        .filter(|t| is_token(t))
        .ok_or(UNREADABLE)?;
    Ok(json!({ "port": port, "generation": generation, "token": token }))
}

pub fn endpoint_args(scope: &crate::control_doorbell::TokenScope) -> Value {
    match scope {
        crate::control_doorbell::TokenScope::Server => json!({}),
        crate::control_doorbell::TokenScope::Grant { id, until } => {
            json!({ "grant": id, "until": until })
        }
    }
}

pub fn endpoint_from_status(status: &Value, pid: u32) -> Result<Value, &'static str> {
    let port = whole(status.get("port")).filter(|p| (1..=65535).contains(p));
    let generation = whole(status.get("generation")).filter(|g| *g > 0);
    let on = status.get("state").and_then(Value::as_str) == Some("on");
    let (true, Some(port), Some(generation)) = (on, port, generation) else {
        return Err(SERVER_OFF);
    };
    let file = status
        .get("file")
        .and_then(Value::as_str)
        .filter(|path| path.starts_with('/'))
        .and_then(own_file)
        .ok_or(UNREADABLE)?;
    if whole(file.get("port")) != Some(port)
        || whole(file.get("generation")) != Some(generation)
        || whole(file.get("pid")) != Some(i64::from(pid))
    {
        return Err(STALE);
    }
    let token = file
        .get("token")
        .and_then(Value::as_str)
        .filter(|t| is_token(t))
        .ok_or(UNREADABLE)?;
    Ok(json!({ "port": port, "generation": generation, "token": token }))
}

pub(super) fn whole(value: Option<&Value>) -> Option<i64> {
    let number = value?.as_f64()?;
    (number.is_finite() && number == number.trunc() && number.abs() < 1e15).then_some(number as i64)
}

pub fn is_token(text: &str) -> bool {
    (16..=256).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
