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
    const DESKTOP_TAB_OBSERVER: &str = include_str!(
        "../../../../engine/ardiacore-desktop/src/ardia/desktop/ac_desktop_tab_observer.cc"
    );
    const MAC_TAB_BRIDGE: &str =
        include_str!("../../../../engine/ardiacore/src/ardia/core/ac_tab_bridge.mm");
    const LINUX_PAGE_STATUS: &str =
        include_str!("../../../../engine/ardiacore-linux/src/ardia/linux/ac_linux_page_status.cc");

    fn code_of(constant: &str) -> i64 {
        CHROMIUM_TERMINATION_STATUS
            .iter()
            .find(|(name, _)| *name == constant)
            .unwrap_or_else(|| panic!("{constant} is not a Chromium TerminationStatus"))
            .1
    }

    fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("{signature} is gone from the engine source"));
        let rest = &source[start..];
        &rest[..rest.find("\n}\n").expect("the function closes")]
    }

    fn named_cases(switch: &str) -> Vec<(i64, String)> {
        switch
            .split("case base::")
            .skip(1)
            .map(|case| {
                let constant = case.split(':').next().unwrap().trim();
                let name = case
                    .split("return \"")
                    .nth(1)
                    .and_then(|named| named.split('"').next())
                    .unwrap_or_else(|| panic!("{constant} names no reason"));
                (code_of(constant), name.to_owned())
            })
            .collect()
    }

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

    #[test]
    fn the_desktop_tab_observer_still_sends_the_chromium_status_code() {
        let gone = body_of(
            DESKTOP_TAB_OBSERVER,
            "void DesktopTabObserver::PrimaryMainFrameRenderProcessGone(",
        );
        assert!(
            gone.contains("data.Set(\"status\", static_cast<int>(status));")
                && gone.contains("Send(\"crashed\", std::move(data));"),
            "the Linux and Windows engines changed how they report a page process exit; \
             update termination_name and desktop.rs's \"crashed\" arm to read it:\n{gone}"
        );
    }

    #[test]
    fn engines_that_send_reason_names_use_the_names_the_app_reads() {
        for (engine, source, signature) in [
            (
                "macOS",
                MAC_TAB_BRIDGE,
                "const char* TerminationName(base::TerminationStatus status) {",
            ),
            (
                "Linux page status",
                LINUX_PAGE_STATUS,
                "std::string LinuxCrashReason(base::TerminationStatus status) {",
            ),
        ] {
            let cases = named_cases(body_of(source, signature));
            assert!(cases.len() >= 5, "{engine} names too few statuses");
            for (code, name) in cases {
                if code == 0 {
                    continue;
                }
                assert_eq!(
                    termination_name(&json!(code)),
                    name,
                    "{engine} names status {code} differently from the desktop engines"
                );
            }
        }
    }
}
