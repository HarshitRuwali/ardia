use std::io::Read;
use std::path::{Path, PathBuf};

const LAUNCH_SCRIPT: &str = "ardia-launch";
const BROWSER: &str = "ardia";
const RUNTIME: &str = "lib/ardia";
const STUB_LIMIT: u64 = 4096;
const INSTALLED_STUB_START: &str = "#!/usr/bin/env sh\nexec \"";
const INSTALLED_STUB_END: &str = "/lib/ardia/ardia-launch\" \"$@\"\n";
const PACKAGED_STUB: &str = "#!/usr/bin/env sh\nardia_bin_dir=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\nexec \"$ardia_bin_dir/../lib/ardia/ardia-launch\" \"$@\"\n";

pub fn is_ardia_launcher(path: &Path) -> bool {
    runs_launch_script(path) || stub_target(path).is_some_and(|target| runs_launch_script(&target))
}

fn runs_launch_script(path: &Path) -> bool {
    std::fs::canonicalize(path).is_ok_and(|real| {
        real.file_name().is_some_and(|name| name == LAUNCH_SCRIPT)
            && real.is_file()
            && real.parent().is_some_and(|runtime| {
                runtime.ends_with(RUNTIME) && runtime.join(BROWSER).is_file()
            })
    })
}

fn stub_target(path: &Path) -> Option<PathBuf> {
    let text = small_text(path)?;
    if text == PACKAGED_STUB {
        return Some(path.parent()?.join("..").join(RUNTIME).join(LAUNCH_SCRIPT));
    }
    let prefix = text
        .strip_prefix(INSTALLED_STUB_START)?
        .strip_suffix(INSTALLED_STUB_END)?;
    is_install_prefix(prefix).then(|| Path::new(prefix).join(RUNTIME).join(LAUNCH_SCRIPT))
}

fn is_install_prefix(prefix: &str) -> bool {
    prefix.starts_with('/')
        && prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/+-".contains(&byte))
}

fn small_text(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > STUB_LIMIT {
        return None;
    }
    let mut text = String::new();
    file.take(STUB_LIMIT + 1).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
pub mod fixtures {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::{INSTALLED_STUB_END, INSTALLED_STUB_START, PACKAGED_STUB};

    pub fn executable(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub fn runtime(prefix: &Path) -> PathBuf {
        let runtime = prefix.join("lib/ardia");
        executable(&runtime.join("ardia"), "browser");
        executable(&runtime.join("ardia-launch"), "#!/usr/bin/env bash\n");
        runtime.join("ardia-launch")
    }

    pub fn installed_stub(prefix: &Path) -> String {
        format!(
            "{INSTALLED_STUB_START}{}{INSTALLED_STUB_END}",
            prefix.display()
        )
    }

    pub fn packaged_stub() -> &'static str {
        PACKAGED_STUB
    }
}

#[cfg(test)]
mod tests;
