use serde_json::Value;

pub const TERMINATION_STATUS_NAMES: [(i64, &str); 7] = [
    (1, "abnormal"),
    (2, "killed"),
    (3, "crashed"),
    (7, "launchFailed"),
    (8, "oom"),
    (9, "integrity"),
    (10, "evicted"),
];
pub const UNNAMED_TERMINATION: &str = "other";

pub fn termination_name(status: &Value) -> &'static str {
    status
        .as_i64()
        .and_then(|code| {
            TERMINATION_STATUS_NAMES
                .iter()
                .find(|(known, _)| *known == code)
        })
        .map_or(UNNAMED_TERMINATION, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CHROMIUM_TERMINATION_STATUS: [(&str, i64); 11] = [
        ("TERMINATION_STATUS_NORMAL_TERMINATION", 0),
        ("TERMINATION_STATUS_ABNORMAL_TERMINATION", 1),
        ("TERMINATION_STATUS_PROCESS_WAS_KILLED", 2),
        ("TERMINATION_STATUS_PROCESS_CRASHED", 3),
        ("TERMINATION_STATUS_STILL_RUNNING", 4),
        ("TERMINATION_STATUS_PROCESS_WAS_KILLED_BY_OOM", 5),
        ("TERMINATION_STATUS_OOM_PROTECTED", 6),
        ("TERMINATION_STATUS_LAUNCH_FAILED", 7),
        ("TERMINATION_STATUS_OOM", 8),
        ("TERMINATION_STATUS_INTEGRITY_FAILURE", 9),
        ("TERMINATION_STATUS_EVICTED_FOR_MEMORY", 10),
    ];

    #[test]
    fn every_chromium_status_a_desktop_engine_sends_has_a_name_and_the_rest_are_other() {
        for (constant, code) in CHROMIUM_TERMINATION_STATUS {
            let expected = match constant {
                "TERMINATION_STATUS_ABNORMAL_TERMINATION" => "abnormal",
                "TERMINATION_STATUS_PROCESS_WAS_KILLED" => "killed",
                "TERMINATION_STATUS_PROCESS_CRASHED" => "crashed",
                "TERMINATION_STATUS_LAUNCH_FAILED" => "launchFailed",
                "TERMINATION_STATUS_OOM" => "oom",
                "TERMINATION_STATUS_INTEGRITY_FAILURE" => "integrity",
                "TERMINATION_STATUS_EVICTED_FOR_MEMORY" => "evicted",
                _ => UNNAMED_TERMINATION,
            };
            assert_eq!(termination_name(&json!(code)), expected, "{constant}");
        }
        for odd in [
            json!(-1),
            json!(11),
            json!(i64::MAX),
            json!(7.5),
            json!("7"),
            json!("launchFailed"),
            json!(null),
            json!({}),
        ] {
            assert_eq!(termination_name(&odd), UNNAMED_TERMINATION, "{odd}");
        }
    }
}
