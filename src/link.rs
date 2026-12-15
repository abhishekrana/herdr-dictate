//! A fixed path to the binary Herdr last ran.
//!
//! Herdr installs each version of a plugin into a directory of its own, so the
//! binary's path changes with every update. Anything outside Herdr that runs it -
//! the tab bar chip above all - names this link instead, which each run of an
//! installed binary points at itself.

use std::path::{Path, PathBuf};

use crate::{Result, session};

/// The link's file name, in the plugin's state directory.
pub const NAME: &str = "herdr-dictate";

/// Where the link lives: the plugin's state directory, which no update moves.
pub fn path() -> Result<PathBuf> {
    Ok(session::state_dir()?.join(NAME))
}

/// Points the link at the running binary when Herdr runs it, or when it is an
/// installed copy. A build run by hand from a checkout leaves the link alone, so
/// trying one does not redirect the chip. A failure costs only the chip, so it
/// is logged and swallowed.
pub fn refresh() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let from_herdr = std::env::var_os("HERDR_PLUGIN_STATE_DIR").is_some_and(|v| !v.is_empty());
    if !from_herdr && !installed_by_herdr(&exe) {
        return;
    }
    match path().and_then(|link| refresh_at(&link, &exe)) {
        Ok(true) => tracing::info!(exe = %exe.display(), "pointed the command link at this binary"),
        Ok(false) => {}
        Err(err) => tracing::warn!(%err, "could not update the command link"),
    }
}

/// Whether `exe` sits in Herdr's plugin directory, where `herdr plugin install`
/// puts it.
fn installed_by_herdr(exe: &Path) -> bool {
    exe.to_string_lossy().contains("/herdr/plugins/")
}

/// Points `link` at `exe` unless it already does, and says whether it changed.
/// A new link is made beside the old and renamed over it, so a reader never
/// finds the link missing.
pub fn refresh_at(link: &Path, exe: &Path) -> Result<bool> {
    if std::fs::read_link(link).ok().as_deref() == Some(exe) {
        return Ok(false);
    }
    if let Some(dir) = link.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = link.with_file_name(format!(".{NAME}.{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(exe, &tmp)?;
    std::fs::rename(&tmp, link)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_points_at_the_binary_and_follows_it() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("state").join(NAME);
        let first = dir.path().join("1/herdr-dictate");
        let second = dir.path().join("2/herdr-dictate");

        assert!(refresh_at(&link, &first).unwrap());
        assert_eq!(std::fs::read_link(&link).unwrap(), first);
        assert!(
            !refresh_at(&link, &first).unwrap(),
            "an unchanged link is left alone"
        );
        assert!(refresh_at(&link, &second).unwrap());
        assert_eq!(std::fs::read_link(&link).unwrap(), second);
    }

    #[test]
    fn only_a_binary_in_herdrs_plugin_directory_counts_as_installed() {
        let installed = Path::new(
            "/home/u/.config/herdr/plugins/github-installations/abhishekrana.dictate-1/2-0/checkout/target/release/herdr-dictate",
        );
        assert!(installed_by_herdr(installed));
        assert!(!installed_by_herdr(Path::new(
            "/home/u/src/herdr-dictate/target/release/herdr-dictate"
        )));
    }
}
