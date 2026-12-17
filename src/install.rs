//! System integration (`--install`) and its undo (`--uninstall`).
//!
//! Every change is recorded in a manifest under `var/backups/ubuntu-motd` before it happens.

use crate::lang::tr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const BINARY: &str = "usr/local/bin/ubuntu-motd";
const MOTD_DIR: &str = "etc/update-motd.d";
const SCRIPT: &str = "etc/update-motd.d/00-ubuntu-motd";
const MOTD: &str = "etc/motd";
const NEWS: &str = "etc/default/motd-news";
const SSHD_DIR: &str = "etc/ssh/sshd_config.d";
const SSHD: &str = "etc/ssh/sshd_config.d/10-ubuntu-motd.conf";
const BACKUP: &str = "var/backups/ubuntu-motd";

/// `/` on a real system; a temporary directory in tests.
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn live(&self) -> bool {
        self.root == Path::new("/")
    }
}

/// Accepts only names that are safe to write into a root-run shell script.
pub fn valid_user(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 32
        && name != "root"
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn error(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

fn run(program: &str, args: &[&str]) -> io::Result<()> {
    let status = Command::new(program).args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(error(format!(
            "{program} {} {} ({status})",
            args.join(" "),
            tr("failed", "falhou")
        )))
    }
}

fn mode_of(path: &Path) -> io::Result<u32> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o7777)
}

fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

fn recorded(layout: &Layout, path: &str) -> bool {
    fs::read_to_string(layout.path(BACKUP).join("manifest"))
        .unwrap_or_default()
        .lines()
        .any(|l| l.split('\t').nth(1) == Some(path))
}

/// Appends one `action<TAB>path<TAB>value` line, keeping only the first record of each path
/// so that a second install does not overwrite the original state.
fn record(layout: &Layout, action: &str, path: &str, value: &str) -> io::Result<()> {
    let manifest = layout.path(BACKUP).join("manifest");
    fs::create_dir_all(layout.path(BACKUP))?;
    if recorded(layout, path) {
        return Ok(());
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(manifest)?;
    writeln!(file, "{action}\t{path}\t{value}")
}

/// Saves a copy of a file that is about to be edited.
fn back_up(layout: &Layout, path: &str) -> io::Result<()> {
    let copy = path.replace('/', "_");
    // Copied before it is recorded, so the manifest never points to a missing backup.
    if !recorded(layout, path) {
        fs::create_dir_all(layout.path(BACKUP))?;
        fs::copy(layout.path(path), layout.path(BACKUP).join(&copy))?;
        record(layout, "restore", path, &copy)?;
    }
    Ok(())
}

/// Writes a new file (replacing by rename, so a running binary can be updated).
fn create(layout: &Layout, path: &str, content: &[u8], mode: u32) -> io::Result<()> {
    let target = layout.path(path);
    if target.exists() {
        // Keeps the record from the first install, or saves a foreign file.
        back_up(layout, path)?;
    } else {
        record(layout, "created", path, "")?;
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let staged = target.with_extension("new");
    let _ = fs::remove_file(&staged);
    fs::write(&staged, content)?;
    set_mode(&staged, mode)?;
    fs::rename(staged, target)
}

fn reload_ssh(layout: &Layout) -> io::Result<()> {
    if !layout.live() {
        return Ok(());
    }
    // Containers and machines without an SSH server have nothing to reload.
    if Path::new("/run/systemd/system").exists() && run("systemctl", &["reload", "ssh"]).is_err() {
        eprintln!(
            "{}",
            tr(
                "Warning: could not reload SSH; reload it by hand.",
                "Aviso: não foi possível recarregar o SSH; recarregue manualmente."
            )
        );
    }
    Ok(())
}

pub fn plan(user: &str) -> String {
    let en = format!(
        "Changes for user '{user}' (copies in /{BACKUP}):\n\
         - install /{BINARY} and /{SCRIPT}\n\
         - disable the other scripts in /{MOTD_DIR} (chmod -x)\n\
         - empty /{MOTD} and turn off motd-news\n\
         - create /{SSHD} (PrintMotd no, PrintLastLog no) and reload SSH"
    );
    let pt_br = format!(
        "Mudanças para o usuário '{user}' (cópias em /{BACKUP}):\n\
         - instalar /{BINARY} e /{SCRIPT}\n\
         - desativar os outros scripts de /{MOTD_DIR} (chmod -x)\n\
         - esvaziar /{MOTD} e desativar o motd-news\n\
         - criar /{SSHD} (PrintMotd no, PrintLastLog no) e recarregar o SSH"
    );
    if tr("en", "pt") == "en" { en } else { pt_br }
}

/// Installs, undoing everything if a first installation fails part of the way.
/// A failed update keeps the previous installation and its backups.
pub fn install(layout: &Layout, user: &str, binary: &Path) -> io::Result<()> {
    let manifest = layout.path(BACKUP).join("manifest");
    let update = manifest.exists();
    let result = apply(layout, user, binary);
    if result.is_err() && !update && manifest.exists() {
        match uninstall(layout) {
            Ok(()) => eprintln!(
                "{}",
                tr("The changes were undone.", "As mudanças foram desfeitas.")
            ),
            Err(e) => eprintln!(
                "{}: {e}",
                tr(
                    "Could not undo; run --uninstall",
                    "Não foi possível desfazer; rode --uninstall"
                )
            ),
        }
    }
    result
}

fn apply(layout: &Layout, user: &str, binary: &Path) -> io::Result<()> {
    if !valid_user(user) {
        return Err(error(format!(
            "{}: '{user}'",
            tr("invalid user name", "nome de usuário inválido")
        )));
    }
    let script = format!("#!/bin/sh\nexec /usr/bin/sudo -u {user} -H /{BINARY}\n");
    create(layout, BINARY, &fs::read(binary)?, 0o755)?;
    create(layout, SCRIPT, script.as_bytes(), 0o755)?;

    for entry in fs::read_dir(layout.path(MOTD_DIR))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let relative = format!("{MOTD_DIR}/{name}");
        let path = layout.path(&relative);
        if relative == SCRIPT || !path.is_file() {
            continue;
        }
        let mode = mode_of(&path)?;
        if mode & 0o111 != 0 {
            record(layout, "chmod", &relative, &format!("{mode:o}"))?;
            set_mode(&path, mode & !0o111)?;
        }
    }

    let motd = layout.path(MOTD);
    if motd.is_file() && fs::metadata(&motd)?.len() > 0 {
        back_up(layout, MOTD)?;
        fs::write(&motd, "")?;
    }

    let news = layout.path(NEWS);
    if let Ok(content) = fs::read_to_string(&news)
        && content.contains("ENABLED=1")
    {
        back_up(layout, NEWS)?;
        fs::write(&news, content.replace("ENABLED=1", "ENABLED=0"))?;
    }

    if layout.path(SSHD_DIR).is_dir() {
        create(layout, SSHD, b"PrintMotd no\nPrintLastLog no\n", 0o644)?;
        if layout.live() && Path::new("/usr/sbin/sshd").exists() {
            fs::create_dir_all("/run/sshd")?;
            if let Err(e) = run("/usr/sbin/sshd", &["-t"]) {
                fs::remove_file(layout.path(SSHD))?;
                return Err(error(format!(
                    "{}: {e}",
                    tr(
                        "SSH configuration rejected and removed",
                        "configuração do SSH recusada e desfeita"
                    )
                )));
            }
            reload_ssh(layout)?;
        }
    }
    Ok(())
}

/// Reverts everything in the manifest, newest change first.
pub fn uninstall(layout: &Layout) -> io::Result<()> {
    let backup = layout.path(BACKUP);
    let manifest = fs::read_to_string(backup.join("manifest")).map_err(|_| {
        error(tr(
            "nothing installed: manifest not found",
            "nada instalado: manifesto não encontrado",
        ))
    })?;
    for line in manifest.lines().rev() {
        let mut parts = line.split('\t');
        let (Some(action), Some(path)) = (parts.next(), parts.next()) else {
            continue;
        };
        let value = parts.next().unwrap_or("");
        let target = layout.path(path);
        match action {
            "created" if target.exists() => fs::remove_file(target)?,
            "restore" => {
                fs::copy(backup.join(value), target)?;
            }
            "chmod" if target.exists() => {
                let mode = u32::from_str_radix(value, 8).map_err(|e| error(e.to_string()))?;
                set_mode(&target, mode)?;
            }
            _ => {}
        }
    }
    fs::remove_dir_all(backup)?;
    reload_ssh(layout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_system(test: &str) -> Layout {
        let root = std::env::temp_dir().join(format!("motd-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in [MOTD_DIR, SSHD_DIR, "etc/default"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let layout = Layout { root };
        fs::write(layout.path("etc/update-motd.d/10-help-text"), "help").unwrap();
        set_mode(&layout.path("etc/update-motd.d/10-help-text"), 0o755).unwrap();
        fs::write(layout.path(MOTD), "welcome\n").unwrap();
        fs::write(layout.path(NEWS), "ENABLED=1\n").unwrap();
        fs::write(layout.path("binary"), "new build").unwrap();
        layout
    }

    #[test]
    fn install_twice_then_uninstall_restores_the_system() {
        let layout = fake_system("roundtrip");
        install(&layout, "alice", &layout.path("binary")).unwrap();
        install(&layout, "alice", &layout.path("binary")).unwrap();

        let script = fs::read_to_string(layout.path(SCRIPT)).unwrap();
        assert!(script.contains("sudo -u alice -H /usr/local/bin/ubuntu-motd"));
        assert_eq!(
            mode_of(&layout.path("etc/update-motd.d/10-help-text")).unwrap(),
            0o644
        );
        assert_eq!(fs::read_to_string(layout.path(MOTD)).unwrap(), "");

        uninstall(&layout).unwrap();
        assert_eq!(
            mode_of(&layout.path("etc/update-motd.d/10-help-text")).unwrap(),
            0o755
        );
        assert_eq!(fs::read_to_string(layout.path(MOTD)).unwrap(), "welcome\n");
        assert_eq!(
            fs::read_to_string(layout.path(NEWS)).unwrap(),
            "ENABLED=1\n"
        );
        for path in [BINARY, SCRIPT, SSHD, BACKUP] {
            assert!(!layout.path(path).exists(), "{path} left behind");
        }
        fs::remove_dir_all(&layout.root).unwrap();
    }

    #[test]
    fn a_failed_install_is_undone() {
        let layout = fake_system("rollback");
        // A directory where the SSH drop-in goes makes the last step fail.
        fs::create_dir_all(layout.path(SSHD)).unwrap();

        assert!(install(&layout, "alice", &layout.path("binary")).is_err());

        let help = layout.path("etc/update-motd.d/10-help-text");
        assert_eq!(mode_of(&help).unwrap(), 0o755);
        assert_eq!(fs::read_to_string(layout.path(MOTD)).unwrap(), "welcome\n");
        for path in [BINARY, SCRIPT, BACKUP] {
            assert!(!layout.path(path).exists(), "{path} left behind");
        }
        fs::remove_dir_all(&layout.root).unwrap();
    }

    #[test]
    fn rejects_unsafe_user_names() {
        for name in ["root", "", "a; rm -rf /", "../x", "Alice", "a b", "-u"] {
            assert!(!valid_user(name), "{name:?} accepted");
        }
        assert!(valid_user("alice_2-x"));
    }
}
