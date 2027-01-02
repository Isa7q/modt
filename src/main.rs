mod color;
mod command;
mod config;
mod disk;
mod docker;
mod gpu;
mod install;
mod landscape;
mod lang;
mod logo;
mod system;
mod term;
mod update;
mod watch;

use crate::color::ColorResolver;
use crate::disk::print_disks;
use crate::docker::print_docker;
use crate::lang::tr;
use crate::logo::print_logo;
use crate::system::{print_system_info, print_temperature};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use sysinfo::System;

#[derive(Deserialize, Debug)]
struct ModuleConfig {
    enabled: Option<bool>,
    module_type: Option<String>,
    text: Option<String>,
    hide_stopped: Option<bool>,
    /// Disk module: mount point fragment -> name shown.
    labels: Option<BTreeMap<String, String>>,
    /// Disk module: `nerd` (default) or `plain`, for terminals without a Nerd Font.
    bar_style: Option<String>,
    /// Docker module: main containers, most relevant first.
    main: Option<Vec<String>>,
    /// Docker module: name fragment -> category, for containers the program does not know.
    apps: Option<BTreeMap<String, String>>,
}

fn print_last_login() {
    let Ok(user) = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")) else {
        return;
    };
    // `last` is missing on some distributions; the line is then left out.
    let Ok(output) = std::process::Command::new("last")
        .args(["-n", "2", "--", &user])
        .output()
    else {
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    println!(
        "{}: {}",
        tr("Last login", "Último acesso"),
        previous_login(&stdout).unwrap_or(tr("first login", "primeiro login"))
    );
}

/// The second session listed by `last`; the first one is the current login.
/// The blank line and the "wtmp begins" footer are not sessions.
fn previous_login(last: &str) -> Option<&str> {
    last.lines()
        .take_while(|line| !line.trim().is_empty())
        .nth(1)
}

fn print_motd(theme: &str) {
    let color_resolver = ColorResolver::new(theme);

    // Only what is shown: a full refresh would also walk every process.
    // Fails only where `sysinfo` has no support; the other panels still print.
    let sys = System::new().ok().map(|mut sys| {
        sys.refresh_memory();
        sys.refresh_cpu_all();
        sys
    });

    for content in config::modules() {
        let config: ModuleConfig = match serde_yaml_ng::from_str(&content) {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!(
                    "{}: {e}",
                    tr("Could not read a module", "Falha ao ler um módulo")
                );
                continue;
            }
        };
        if !config.enabled.unwrap_or(false) {
            continue;
        }
        match config.module_type.as_deref().unwrap_or("") {
            "logo" => {
                print_logo(&config, &color_resolver);
                print_last_login();
            }
            "system" => {
                if let Some(sys) = &sys {
                    print_system_info(sys, &color_resolver);
                }
            }
            "disk" => print_disks(&config, &color_resolver),
            "docker" => print_docker(&config, &color_resolver),
            "temperature" => print_temperature(&color_resolver),
            _ => {}
        }
    }

    if let Some(notice) = update::notice() {
        println!(
            "{}{notice}{}\n",
            color_resolver.get_color("barra_alerta"),
            color_resolver.get_color("reset")
        );
    }
}

fn is_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|o| o.stdout.trim_ascii() == b"0")
}

fn confirm(question: &str) -> bool {
    print!("{question} {} ", tr("[y/N]", "[s/N]"));
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).is_ok()
        && ["y", "yes", "s", "sim"].contains(&answer.trim().to_ascii_lowercase().as_str())
}

fn system_command(install: bool, assume_yes: bool) -> std::io::Result<()> {
    if !is_root() {
        return Err(std::io::Error::other(tr(
            "run it with sudo",
            "execute com sudo",
        )));
    }
    let layout = install::Layout { root: "/".into() };
    if !install {
        if !assume_yes
            && !confirm(tr(
                "Undo the installation and restore the backups?",
                "Desfazer a instalação e restaurar os backups?",
            ))
        {
            return Ok(());
        }
        return install::uninstall(&layout);
    }
    let user = std::env::var("SUDO_USER").unwrap_or_default();
    if !install::valid_user(&user) {
        return Err(std::io::Error::other(tr(
            "run with sudo from the user who will see the MOTD",
            "rode com sudo a partir do usuário que verá o MOTD",
        )));
    }
    println!("{}", install::plan(&user));
    if !assume_yes && !confirm(tr("Continue?", "Continuar?")) {
        return Ok(());
    }
    install::install(&layout, &user, &std::env::current_exe()?)?;
    // As the user, so the files belong to them and root never writes into their home.
    let status = std::process::Command::new("sudo")
        .args([
            "-u",
            &user,
            "-H",
            "/usr/local/bin/ubuntu-motd",
            "--init-config",
        ])
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(tr(
            "could not create ~/.config/modt",
            "não foi possível criar ~/.config/modt",
        )));
    }
    println!(
        "{}: sudo ubuntu-motd --uninstall",
        tr("Installed. Undo with", "Instalado. Desfaça com")
    );
    Ok(())
}

fn usage() -> String {
    format!(
        "{}: ubuntu-motd [--themes | --theme NAME | --watch [SECONDS] | --init-config | --install [--yes] | --uninstall [--yes] | --update | --version]",
        tr("usage", "uso")
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let assume_yes = args.iter().any(|a| a == "--yes");
    let result = match args.first().map(String::as_str) {
        None => {
            print_motd(&color::selected());
            Ok(())
        }
        Some("--themes") => {
            print!("{}", color::list());
            Ok(())
        }
        Some("--theme") if args.len() > 1 => {
            print_motd(&args[1]);
            Ok(())
        }
        Some("--watch") => {
            if args.len() > 2 {
                eprintln!("{}", usage());
                return ExitCode::FAILURE;
            }
            watch::parse_interval(args.get(1).map(String::as_str))
                .and_then(|secs| watch::run(&color::selected(), secs))
        }
        Some("--update") => update::update(),
        // Run in the background by the MOTD itself to refresh the cached latest version.
        Some("--check-update") => update::refresh_cache(),
        Some("-V" | "--version") => {
            println!("ubuntu-motd {}", update::CURRENT);
            Ok(())
        }
        Some("--install") => system_command(true, assume_yes),
        Some("--uninstall") => system_command(false, assume_yes),
        Some("--init-config") => config::config_dir()
            .ok_or_else(|| std::io::Error::other(tr("HOME is not set", "HOME não definido")))
            .and_then(|dir| config::init(Path::new(&dir)))
            .map(|n| {
                println!(
                    "{n} {} ~/.config/modt",
                    tr("file(s) created in", "arquivo(s) criado(s) em")
                )
            }),
        Some("-h" | "--help") => {
            println!("{}", usage());
            Ok(())
        }
        Some(_) => {
            eprintln!("{}", usage());
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}: {e}", tr("Error", "Erro"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_login_skips_the_footer() {
        let footer = "\nwtmp begins Mon Jan  1 00:00:00 2026\n";
        assert_eq!(
            previous_login(&format!("now\nbefore\n{footer}")),
            Some("before")
        );
        assert_eq!(previous_login(&format!("now\n{footer}")), None);
        assert_eq!(previous_login(footer), None);
    }
}
