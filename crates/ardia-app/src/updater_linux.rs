use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::{
    PendingUpdate, SwitchEvent, UPDATER, current_channel, display_version, note_later,
    pending_update, set_pending,
};
use crate::coordinator::{AppCoordinator, ShellEffect};
use crate::linux_update_kind::{
    self as kind, CheckOutcome, HELPER_NAME, InstallKind, MARKER_NAME, MAX_MARKER_BYTES,
    MAX_RELEASES_BYTES, PackageManager, RELEASES_URL, RPM_REPOSITORY_FILES, UpdateNotice,
};

const PREFERENCES_FILE: &str = "updater.json";
const LAST_CHECK_KEY: &str = "ACUpdateLastCheckMs";
const AUTOMATIC_KEYS: [&str; 2] = ["SUEnableAutomaticChecks", "SUAutomaticallyUpdate"];
const HELPER_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";
const KIND_DEADLINE: Duration = Duration::from_secs(10);
const KIND_POLL: Duration = Duration::from_millis(50);

static COORDINATOR: Mutex<Option<Weak<AppCoordinator>>> = Mutex::new(None);
static PREFERENCES: Mutex<Option<Preferences>> = Mutex::new(None);
static KIND: Mutex<Option<InstallKind>> = Mutex::new(None);
static CHECKING: AtomicBool = AtomicBool::new(false);

struct Preferences {
    file: Option<PathBuf>,
    values: serde_json::Map<String, serde_json::Value>,
}

pub fn attach(coordinator: &Arc<AppCoordinator>) {
    *COORDINATOR.lock() = Some(Arc::downgrade(coordinator));
    let file = coordinator
        .config()
        .data_dir
        .as_ref()
        .map(|dir| dir.join(PREFERENCES_FILE));
    let values = file
        .as_deref()
        .and_then(|file| std::fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    *PREFERENCES.lock() = Some(Preferences { file, values });
}

pub fn held_update_dropped() {}

pub fn remember_install_failure(_build: u64) {}

pub fn after_launch(_coordinator: &AppCoordinator) {}

pub fn flush_settings(_wait_at_most: Duration) {}

pub fn channel_switched(_channel: super::UpdateChannel) {}

fn coordinator() -> Option<Arc<AppCoordinator>> {
    COORDINATOR.lock().as_ref().and_then(Weak::upgrade)
}

fn preference(key: &str) -> Option<serde_json::Value> {
    PREFERENCES.lock().as_ref()?.values.get(key).cloned()
}

fn set_preference(key: &str, value: serde_json::Value) {
    let mut preferences = PREFERENCES.lock();
    let preferences = preferences.get_or_insert_with(|| Preferences {
        file: None,
        values: serde_json::Map::new(),
    });
    if preferences.values.get(key) == Some(&value) {
        return;
    }
    preferences.values.insert(key.to_owned(), value);
    let Some(file) = preferences.file.clone() else {
        return;
    };
    let text = serde_json::Value::Object(preferences.values.clone()).to_string();
    let written = file
        .parent()
        .map(|dir| dir.join(format!(".{PREFERENCES_FILE}.part")))
        .ok_or_else(|| std::io::Error::other("no folder"))
        .and_then(|part| std::fs::write(&part, text).and_then(|()| std::fs::rename(part, &file)));
    if let Err(problem) = written {
        log::warn!("[updater] couldn't save the update settings: {problem}");
    }
}

pub fn short_version() -> Option<String> {
    Some(crate::cli::current_app_version())
}

pub fn build_channel() -> super::UpdateChannel {
    super::channel_of_version(&crate::cli::current_app_version())
}

pub fn info_string(key: &str) -> Option<String> {
    match key {
        "SUFeedURL" => option_env!("ARDIA_RELEASE_VERSION").map(|_| RELEASES_URL.to_owned()),
        _ => None,
    }
}

pub fn keyless_feed(feed: &str) -> bool {
    releases_url(feed).is_some()
}

fn releases_url(feed: &str) -> Option<String> {
    if feed == RELEASES_URL {
        return Some(RELEASES_URL.to_owned());
    }
    kind::test_feed_releases_url(feed)
}

pub fn default_string(key: &str) -> Option<String> {
    preference(key)?.as_str().map(str::to_owned)
}

pub fn set_default_string(key: &str, value: &str) {
    set_preference(key, serde_json::Value::from(value));
}

pub fn default_bool(key: &str) -> bool {
    preference(key)
        .and_then(|value| value.as_bool())
        .unwrap_or(AUTOMATIC_KEYS.contains(&key))
}

pub fn set_default_bool(key: &str, on: bool) {
    set_preference(key, serde_json::Value::from(on));
}

pub fn set_default_integer(key: &str, value: i64) {
    set_preference(key, serde_json::Value::from(value));
}

pub fn show_not_set_up() {
    show(kind::not_set_up());
}

pub fn retry_after(after: Duration) {
    later(after, super::retry_switch);
}

pub fn later(after: Duration, job: impl FnOnce() + Send + 'static) {
    if let Some(coordinator) = coordinator() {
        coordinator.later_under("updater", crate::counted::token(), after, move |_| job());
    }
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

pub fn read_feed(
    build: String,
    channel: super::UpdateChannel,
    generation: u64,
    _feed: String,
    _allowed: Vec<String>,
) {
    super::staged_checked(build, channel, generation, Ok(None))
}

fn show(notice: UpdateNotice) {
    let Some(coordinator) = coordinator() else {
        return;
    };
    if coordinator.config().background {
        return log::info!("[updater] {}: {}", notice.title, notice.message);
    }
    if let Some(manager) = notice.manager {
        ardia_telemetry::counts::count(manager.offer_field());
    }
    coordinator.effect(ShellEffect::UpdateNotice(notice));
}

fn install_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn absolute_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| value.starts_with('/'))
}

fn run_kind_helper(helper: &Path) -> InstallKind {
    let failed = || InstallKind::Unsupported("helperFailed".to_owned());
    let mut command = Command::new(helper);
    command
        .arg("kind")
        .env_clear()
        .env("PATH", HELPER_PATH)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(appimage) = absolute_env("APPIMAGE") {
        command.env("APPIMAGE", appimage);
        if let Some(mount) = absolute_env("APPDIR") {
            command.env("APPDIR", mount);
        }
    }
    let Ok(mut child) = command.spawn() else {
        return failed();
    };
    let deadline = Instant::now() + KIND_DEADLINE;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(KIND_POLL),
            _ => break None,
        }
    };
    if !status.is_some_and(|status| status.success()) {
        let _ = child.kill();
        let _ = child.wait();
        log::warn!("[updater] ardia-update kind didn't answer");
        return failed();
    }
    let mut output = String::new();
    let read = child
        .stdout
        .take()
        .map(|stdout| stdout.take(4096).read_to_string(&mut output));
    match read {
        Some(Ok(_)) => kind::read_kind(&output),
        _ => failed(),
    }
}

fn install_kind(dir: Option<&Path>) -> InstallKind {
    if let Some(known) = KIND.lock().clone() {
        return known;
    }
    let helper = dir.map(|dir| dir.join(HELPER_NAME));
    let read = match helper.as_deref().filter(|helper| executable(helper)) {
        Some(helper) => run_kind_helper(helper),
        None => InstallKind::Unsupported("noHelper".to_owned()),
    };
    if read != InstallKind::Unsupported("helperFailed".to_owned()) {
        *KIND.lock() = Some(read.clone());
    }
    read
}

fn package_manager(dir: Option<&Path>) -> PackageManager {
    let mut bytes = Vec::new();
    let read = dir
        .and_then(|dir| std::fs::File::open(dir.join(MARKER_NAME)).ok())
        .and_then(|file| {
            file.take(MAX_MARKER_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()
        });
    kind::read_marker(read.map(|_| bytes.as_slice()))
}

fn rpm_repository() -> bool {
    RPM_REPOSITORY_FILES
        .iter()
        .any(|file| Path::new(file).is_file())
}

struct Checked {
    kind: InstallKind,
    manager: PackageManager,
    rpm_repository: bool,
    outcome: CheckOutcome,
}

fn fetch_releases(url: &str) -> Option<Vec<kind::Release>> {
    let transport = crate::net::shared()?;
    let reply = transport
        .send(
            "GET",
            url,
            &[("Accept", "application/vnd.github+json".to_owned())],
            None,
        )
        .ok()?;
    if !reply.ok() || reply.body.len() > MAX_RELEASES_BYTES {
        log::warn!("[updater] the release list answered {}", reply.status);
        return None;
    }
    kind::parse_releases(&reply.body)
}

fn run_check(url: &str, current: &str, channel: super::UpdateChannel) -> Option<Checked> {
    let releases = fetch_releases(url)?;
    let dir = install_dir();
    let kind = install_kind(dir.as_deref());
    let manager = match kind {
        InstallKind::Managed => package_manager(dir.as_deref()),
        _ => PackageManager::Package,
    };
    Some(Checked {
        kind,
        rpm_repository: manager == PackageManager::Rpm && rpm_repository(),
        manager,
        outcome: kind::outcome(current, &releases, channel),
    })
}

fn quiet_switch_check() -> bool {
    UPDATER.with(|cell| {
        cell.try_borrow().ok().is_some_and(|cell| {
            cell.as_ref()
                .is_some_and(|updater| updater.switch.pending() && !updater.switch.user_asked())
        })
    })
}

fn finish_check(
    checked: Option<Checked>,
    asked: bool,
    channel: super::UpdateChannel,
    current: String,
) {
    CHECKING.store(false, Ordering::SeqCst);
    let quiet = !asked || quiet_switch_check();
    let shown_current = display_version(&current);
    let Some(checked) = checked else {
        ardia_telemetry::counts::count("update_check_failures");
        note_later(SwitchEvent::Finished { failed: true });
        if !quiet {
            show(kind::check_failed());
        }
        return super::settle_now();
    };
    set_default_string(LAST_CHECK_KEY, &(now_secs() * 1000).to_string());
    match &checked.outcome {
        CheckOutcome::Found(release) => {
            ardia_telemetry::counts::count("update_checks_found");
            let shown = display_version(&release.version);
            set_pending(Some(PendingUpdate {
                version: shown.clone(),
                downloaded: false,
            }));
            note_later(SwitchEvent::Found(shown.clone()));
            if asked {
                show(kind::offer(
                    &checked.kind,
                    checked.manager,
                    checked.rpm_repository,
                    &shown_current,
                    release,
                    &shown,
                ));
            }
        }
        CheckOutcome::UpToDate | CheckOutcome::NewerThanLatest => {
            let newer_than_latest = checked.outcome == CheckOutcome::NewerThanLatest;
            if pending_update().is_some() {
                set_pending(None);
            }
            note_later(SwitchEvent::NotFound { newer_than_latest });
            if !quiet {
                show(kind::up_to_date(&shown_current, channel, newer_than_latest));
            }
        }
    }
    note_later(SwitchEvent::Finished { failed: false });
    super::settle_now();
}

fn start_check(url: String, asked: bool) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    ardia_telemetry::counts::count(if asked {
        "update_checks_asked"
    } else {
        "update_checks_automatic"
    });
    let channel = current_channel();
    let current = crate::cli::current_app_version();
    let Some(coordinator) = coordinator() else {
        CHECKING.store(false, Ordering::SeqCst);
        return;
    };
    let posted = Arc::downgrade(&coordinator);
    let started =
        crate::counted::thread_under("linux-update-check", crate::counted::token(), move || {
            let checked = run_check(&url, &current, channel);
            if let Some(coordinator) = posted.upgrade() {
                coordinator.post(move |_| finish_check(checked, asked, channel, current));
            } else {
                CHECKING.store(false, Ordering::SeqCst);
            }
        });
    if started.is_err() {
        CHECKING.store(false, Ordering::SeqCst);
        note_later(SwitchEvent::Finished { failed: true });
    }
}

pub struct Sparkle {
    releases: String,
}

impl Sparkle {
    pub fn start() -> Option<Sparkle> {
        let feed = super::Updater::feed_override().or_else(|| info_string("SUFeedURL"))?;
        releases_url(&feed).map(|releases| Sparkle { releases })
    }
    pub fn automatic_checks(&self) -> bool {
        default_bool(AUTOMATIC_KEYS[0])
    }
    pub fn automatic_downloads(&self) -> bool {
        default_bool(AUTOMATIC_KEYS[1])
    }
    pub fn set_automatic(&self, on: bool) {
        for key in AUTOMATIC_KEYS {
            set_default_bool(key, on);
        }
    }
    pub fn can_check(&self) -> bool {
        !CHECKING.load(Ordering::SeqCst)
    }
    pub fn session_in_progress(&self) -> bool {
        CHECKING.load(Ordering::SeqCst)
    }
    pub fn last_check_ms(&self) -> Option<f64> {
        default_string(LAST_CHECK_KEY)?.parse().ok()
    }
    pub fn check(&self) {
        start_check(self.releases.clone(), true);
    }
    pub fn check_in_background(&self) {
        start_check(self.releases.clone(), false);
    }
    pub fn feed_url(&self) -> Option<String> {
        Some(self.releases.clone())
    }
    pub fn install(&self) -> bool {
        false
    }
}
