//! Symlinked MOTD scripts and the landscape sysinfo setting.
//!
//! A `chmod` through a symlink changes the file of the owning package, which an upgrade reverts,
//! so links are removed and recreated instead. `landscape-common` recreates its link on every
//! upgrade unless its debconf choice says not to.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

pub const QUESTION: &str = "landscape-common/sysinfo";
pub const HIDDEN: &str = "Do not display sysinfo on login";
/// Link used by the "Run sysinfo on every login" choice.
pub const PROFILE_LINK: &str = "etc/profile.d/50-landscape-sysinfo.sh";

/// Whether `run-parts --lsbsysinit`, as called by `pam_motd`, executes a file with this name.
pub fn runs_at_login(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    if name.bytes().all(plain) {
        return true;
    }
    // Dotted names run only in the hierarchical form (`my.org-info`), minus dpkg leftovers.
    let leftover = [".dpkg-old", ".dpkg-dist", ".dpkg-new", ".dpkg-tmp"]
        .iter()
        .any(|suffix| name.ends_with(suffix));
    let lower = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let segments: Vec<&str> = name.strip_prefix('_').unwrap_or(name).split('-').collect();
    let Some((last, parents)) = segments.split_last() else {
        return false;
    };
    !leftover
        && !parents.is_empty()
        && parents
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| lower(b) || b == b'_' || b == b'.'))
        && !last.is_empty()
        && last.bytes().all(lower)
}

/// Recreates a removed link, unless something is there already or its destination is gone.
pub fn restore_link(link: &Path, destination: &str) -> io::Result<()> {
    let resolved = link.parent().map(|dir| dir.join(destination));
    if fs::symlink_metadata(link).is_ok() || !resolved.is_some_and(|p| p.exists()) {
        return Ok(());
    }
    std::os::unix::fs::symlink(destination, link)
}

/// Reads the answer from `debconf-show` output (`* question: answer`).
fn parse_choice(output: &str) -> Option<&str> {
    output.lines().find_map(|line| {
        let line = line.trim_start_matches(['*', ' ']);
        let answer = line.strip_prefix(QUESTION)?.strip_prefix(':')?.trim();
        (!answer.is_empty()).then_some(answer)
    })
}

/// The current choice; `None` without `landscape-common` or debconf.
pub fn choice() -> Option<String> {
    let output = Command::new("debconf-show")
        .arg("landscape-common")
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse_choice(&String::from_utf8_lossy(&output.stdout)).map(str::to_owned)
}

pub fn set_choice(value: &str) -> io::Result<()> {
    let mut child = Command::new("debconf-set-selections")
        .stdin(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "landscape-common {QUESTION} select {value}")?;
    }
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "debconf-set-selections ({status})"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_debconf_answer() {
        let shown = "* landscape-common/sysinfo: Cache sysinfo in /etc/motd\n";
        assert_eq!(parse_choice(shown), Some("Cache sysinfo in /etc/motd"));
        assert_eq!(parse_choice("  landscape-common/sysinfo: \n"), None);
        assert_eq!(parse_choice(""), None);
    }

    #[test]
    fn knows_which_names_run_at_login() {
        assert!(runs_at_login("50-landscape-sysinfo"));
        assert!(!runs_at_login("50-landscape-sysinfo.disabled"));
        assert!(runs_at_login("60-my.org-info"));
        assert!(!runs_at_login("60-my.org-info.dpkg-old"));
    }
}
