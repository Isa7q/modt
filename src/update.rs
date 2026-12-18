//! Update check (cached, never blocks the login) and self-update from the GitHub releases.

use crate::command::output_within;
use crate::lang::tr;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const RELEASES: &str = "https://github.com/Isa7q/modt/releases";
const ARCHIVE: &str = "ubuntu-motd-x86_64-linux.tar.gz";
/// The MOTD asks GitHub at most once a day.
const CHECK_EVERY: u64 = 24 * 60 * 60;
const LOOKUP_LIMIT: Duration = Duration::from_secs(8);
/// Set it to any value to turn off the check and the notice.
const DISABLE_VAR: &str = "UBUNTU_MOTD_NO_UPDATE_CHECK";

fn other(message: String) -> io::Error {
    io::Error::other(message)
}

/// `1.2.3` or `v1.2.3`; anything else (pre-releases included) is not a version we compare.
fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let version = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(version)
}

fn is_newer(candidate: &str, current: &str) -> bool {
    matches!(
        (parse_version(candidate), parse_version(current)),
        (Some(candidate), Some(current)) if candidate > current
    )
}

/// The version in the address `releases/latest` redirects to (`.../releases/tag/v1.2.3`).
fn version_from_url(url: &str) -> Option<String> {
    let tag = url.trim().rsplit_once("/tag/")?.1;
    parse_version(tag)?;
    Some(tag.trim_start_matches('v').to_string())
}

fn latest_version() -> Option<String> {
    let url = output_within(
        Command::new("curl").args([
            "-fsSL",
            "--max-time",
            "6",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
            &format!("{RELEASES}/latest"),
        ]),
        LOOKUP_LIMIT,
    )?;
    version_from_url(&url)
}

struct Cache {
    checked: u64,
    version: String,
}

fn parse_cache(text: &str) -> Option<Cache> {
    let (checked, version) = text.trim().split_once(' ')?;
    parse_version(version)?;
    Some(Cache {
        checked: checked.parse().ok()?,
        version: version.to_string(),
    })
}

fn is_stale(cache: &Cache, now: u64) -> bool {
    now.saturating_sub(cache.checked) >= CHECK_EVERY
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn cache_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))?;
    Some(base.join("modt/latest-version"))
}

fn read_cache() -> Option<Cache> {
    parse_cache(&fs::read_to_string(cache_file()?).ok()?)
}

/// Runs in the background (`--check-update`). A failed lookup still stamps the cache,
/// so an offline machine does not retry on every login.
pub fn refresh_cache() -> io::Result<()> {
    let file = cache_file().ok_or_else(|| other("HOME is not set".into()))?;
    let version = latest_version()
        .or_else(|| read_cache().map(|c| c.version))
        .unwrap_or_else(|| CURRENT.to_string());
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(file, format!("{} {version}\n", now()))
}

fn spawn_refresh() {
    if let Ok(exe) = std::env::current_exe() {
        // Detached on purpose: the MOTD must not wait for the network.
        let _ = Command::new(exe)
            .arg("--check-update")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn message(version: &str) -> Option<String> {
    is_newer(version, CURRENT).then(|| {
        format!(
            "{}: {CURRENT} -> {version}  ({}: ubuntu-motd --update)",
            tr("Update available", "Atualização disponível"),
            tr("run", "execute")
        )
    })
}

/// The notice from the cache, if there is a newer version; refreshes a stale cache in the background.
pub fn notice() -> Option<String> {
    if std::env::var_os(DISABLE_VAR).is_some() {
        return None;
    }
    let cache = read_cache();
    if cache.as_ref().is_none_or(|c| is_stale(c, now())) {
        spawn_refresh();
    }
    message(&cache?.version)
}

fn run(command: &mut Command, what: &str) -> io::Result<()> {
    let status = command
        .stdin(Stdio::null())
        .status()
        .map_err(|e| other(format!("{what}: {e}")))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| other(what.to_string()))
}

/// Downloads the latest release, checks the checksum and replaces the running binary.
pub fn update() -> io::Result<()> {
    if std::env::consts::OS != "linux" || std::env::consts::ARCH != "x86_64" {
        return Err(other(
            tr(
                "prebuilt binaries are for Linux x86_64; build from source",
                "os binários prontos são para Linux x86_64; compile a partir do código",
            )
            .into(),
        ));
    }
    let latest = latest_version().ok_or_else(|| {
        other(
            tr(
                "could not find the latest version (no network?)",
                "não foi possível achar a última versão (sem rede?)",
            )
            .into(),
        )
    })?;
    if !is_newer(&latest, CURRENT) {
        println!(
            "{} ({CURRENT})",
            tr("Already up to date", "Já está atualizado")
        );
        return Ok(());
    }
    println!("{} {CURRENT} -> {latest}", tr("Updating", "Atualizando"));

    let dir = std::env::temp_dir().join(format!("ubuntu-motd-update-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let result = install_release(&dir, &latest);
    let _ = fs::remove_dir_all(&dir);
    result?;
    println!("{} {latest}", tr("Updated to", "Atualizado para"));
    // The notice is gone as soon as the cache knows the new version.
    let _ = refresh_cache();
    Ok(())
}

fn install_release(dir: &Path, version: &str) -> io::Result<()> {
    let base = format!("{RELEASES}/download/v{version}");
    let archive = dir.join(ARCHIVE);
    let checksum = dir.join(format!("{ARCHIVE}.sha256"));
    for (url, target) in [
        (format!("{base}/{ARCHIVE}"), &archive),
        (format!("{base}/{ARCHIVE}.sha256"), &checksum),
    ] {
        let target = target.to_string_lossy().into_owned();
        run(
            Command::new("curl").args(["-fsSL", "--max-time", "120", "-o", &target, &url]),
            tr("download failed", "falha no download"),
        )?;
    }
    run(
        Command::new("sha256sum")
            .args(["-c", "--quiet", &format!("{ARCHIVE}.sha256")])
            .current_dir(dir),
        tr("checksum does not match", "checksum não confere"),
    )?;
    run(
        Command::new("tar")
            .args(["-xzf", ARCHIVE, "ubuntu-motd"])
            .current_dir(dir),
        tr(
            "could not extract the archive",
            "falha ao extrair o arquivo",
        ),
    )?;

    let fresh = dir.join("ubuntu-motd");
    // A binary that does not run, or reports another version, never replaces the working one.
    let reported = output_within(Command::new(&fresh).arg("--version"), LOOKUP_LIMIT);
    if reported.as_deref().map(str::trim) != Some(&format!("ubuntu-motd {version}")) {
        return Err(other(
            tr(
                "the downloaded binary does not run or has another version",
                "o binário baixado não executa ou tem outra versão",
            )
            .into(),
        ));
    }
    replace_running_binary(&fresh, &std::env::current_exe()?)
}

/// Copies next to the target and renames over it: replacing by rename works while it runs.
fn replace_running_binary(fresh: &Path, target: &Path) -> io::Result<()> {
    let staged = target.with_file_name(".ubuntu-motd.new");
    let staged_result = fs::copy(fresh, &staged)
        .and_then(|_| fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)))
        .and_then(|_| fs::rename(&staged, target));
    if let Err(e) = staged_result {
        let _ = fs::remove_file(&staged);
        return Err(if e.kind() == io::ErrorKind::PermissionDenied {
            other(format!(
                "{} {}",
                target.display(),
                tr(
                    "is not writable; run with sudo",
                    "não é gravável; execute com sudo"
                )
            ))
        } else {
            e
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_only_plain_versions() {
        assert_eq!(parse_version("v1.2.3"), Some([1, 2, 3]));
        assert_eq!(parse_version("0.10.0\n"), Some([0, 10, 0]));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("1.2.3-rc1"), None);
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(!is_newer("garbage", "0.1.1"));
    }

    #[test]
    fn reads_the_version_from_the_redirect_address() {
        let tagged = "https://github.com/Isa7q/modt/releases/tag/v0.2.0";
        assert_eq!(version_from_url(tagged).as_deref(), Some("0.2.0"));
        // No release yet: GitHub stays on the `latest` page.
        assert_eq!(version_from_url(&format!("{RELEASES}/latest")), None);
        assert_eq!(version_from_url("https://x/releases/tag/nightly"), None);
    }

    #[test]
    fn cache_goes_stale_after_a_day_and_rejects_garbage() {
        let cache = parse_cache("1000 0.2.0\n").unwrap();
        assert_eq!(cache.version, "0.2.0");
        assert!(!is_stale(&cache, 1000 + CHECK_EVERY - 1));
        assert!(is_stale(&cache, 1000 + CHECK_EVERY));
        assert!(parse_cache("").is_none());
        assert!(parse_cache("soon 0.2.0").is_none());
        assert!(parse_cache("1000 nightly").is_none());
    }

    #[test]
    fn notice_appears_only_for_newer_versions() {
        assert!(
            message("99.0.0")
                .unwrap()
                .contains(&format!("{CURRENT} -> 99.0.0"))
        );
        assert_eq!(message(CURRENT), None);
        assert_eq!(message("0.0.1"), None);
    }

    #[test]
    fn replaces_the_binary_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("motd-replace-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (fresh, target) = (dir.join("fresh"), dir.join("ubuntu-motd"));
        fs::write(&fresh, "new").unwrap();
        fs::write(&target, "old").unwrap();

        replace_running_binary(&fresh, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert!(!dir.join(".ubuntu-motd.new").exists());

        // A target in a missing directory fails without leaving a staged file.
        assert!(replace_running_binary(&fresh, &dir.join("gone/ubuntu-motd")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
