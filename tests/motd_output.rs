//! Runs the real binary with a throwaway HOME built from the shipped configuration.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Copies the project's `.config/modt` into a new HOME and returns what the binary prints.
fn run_motd(test: &str, disk_yml: Option<&str>) -> String {
    run_motd_with(test, disk_yml, None)
}

/// With `cache`, the update cache is seeded and the check stays on; without it the check is
/// off, so the tests never reach the network.
fn run_motd_with(test: &str, disk_yml: Option<&str>, cache: Option<&str>) -> String {
    let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".config/modt");
    let home = std::env::temp_dir().join(format!("motd-{test}-{}", std::process::id()));
    for dir in ["config.d"] {
        let target = home.join(".config/modt").join(dir);
        fs::create_dir_all(&target).unwrap();
        for entry in fs::read_dir(shipped.join(dir)).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), target.join(entry.file_name())).unwrap();
        }
    }
    if let Some(yml) = disk_yml {
        fs::write(home.join(".config/modt/config.d/03-disk.yml"), yml).unwrap();
    }

    let mut command = Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"));
    command
        .env("HOME", &home)
        .env_remove("XDG_CACHE_HOME")
        .current_dir(&home);
    match cache {
        Some(text) => {
            fs::create_dir_all(home.join(".cache/modt")).unwrap();
            fs::write(home.join(".cache/modt/latest-version"), text).unwrap();
        }
        None => {
            command.env("UBUNTU_MOTD_NO_UPDATE_CHECK", "1");
        }
    }
    let output = command.output().unwrap();
    fs::remove_dir_all(&home).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn temperature_comes_before_docker() {
    let out = run_motd("order", None);
    let temperature = out.find("Temperature Status").expect("temperature panel");
    let docker = out.find("Docker Status").expect("docker panel");
    assert!(
        temperature < docker,
        "temperature must be printed before docker"
    );
}

#[test]
fn disk_labels_rename_matching_mount_points() {
    // "/" is contained in every mount point, so every disk line takes the label.
    let yml = "enabled: true\nmodule_type: \"disk\"\nlabels:\n  /: Renomeado\n";
    let out = run_motd("labels", Some(yml));
    assert!(out.contains("  Renomeado "), "label not applied:\n{out}");
}

#[test]
fn the_theme_colors_the_panels() {
    let binary = env!("CARGO_BIN_EXE_ubuntu-motd");
    let home = std::env::temp_dir().join(format!("motd-theme-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    let out = Command::new(binary)
        .env("HOME", &home)
        .env("MOTD_THEME", "catppuccin-latte")
        .output()
        .unwrap();
    fs::remove_dir_all(&home).unwrap();
    let out = String::from_utf8_lossy(&out.stdout);
    // Latte accent; nothing may keep a Mocha color.
    assert!(out.contains("38;2;136;57;239"), "latte accent missing");
    assert!(!out.contains("38;2;203;166;247"), "mocha color left over");
}

#[test]
fn english_by_default_and_portuguese_on_request() {
    let run = |language: Option<&str>| {
        let name = language.unwrap_or("default");
        let home = std::env::temp_dir().join(format!("motd-lang-{name}-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"))
            .env("HOME", &home)
            .env_remove("MOTD_LANG")
            .envs(language.map(|l| ("MOTD_LANG", l)))
            .output()
            .unwrap();
        fs::remove_dir_all(&home).unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let english = run(None);
    assert!(
        english.contains("System Info") && english.contains("Disk Usage"),
        "{english}"
    );
    let portuguese = run(Some("pt-br"));
    assert!(
        portuguese.contains("Sistema") && portuguese.contains("Discos"),
        "{portuguese}"
    );
}

#[test]
fn container_layers_are_not_listed_as_disks() {
    let output = run_motd("overlay", None);
    assert!(!output.contains("/merged"), "{output}");
}

#[test]
fn unknown_arguments_fail_and_help_succeeds() {
    let run = |arg: &str| {
        Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"))
            .arg(arg)
            .output()
            .unwrap()
    };
    assert!(!run("--nope").status.success());
    assert!(run("--help").status.success());
}

#[test]
fn panel_labels_line_up() {
    let output = run_motd("align", None);
    let mut plain = String::new();
    let mut chars = output.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            chars.by_ref().find(|&c| c == 'm');
        } else {
            plain.push(c);
        }
    }
    let columns: Vec<usize> = plain.lines().filter_map(|line| line.find(" : ")).collect();
    assert!(columns.len() > 5, "{plain}");
    assert!(columns.iter().all(|&c| c == columns[0]), "{plain}");
}

/// The disk panel of a run, from its title to the blank line after it.
fn disk_panel(out: &str) -> &str {
    let start = out.find("Disk Usage").expect("disk panel");
    out[start..].split("\n\n").next().unwrap()
}

fn has_private_use(text: &str) -> bool {
    text.chars().any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
}

#[test]
fn disk_bar_is_the_nerd_font_one_by_default() {
    let out = run_motd("disk-nerd", None);
    let panel = disk_panel(&out);
    assert!(has_private_use(panel), "{panel}");
    assert!(
        panel.contains('\u{ee03}') && panel.contains('\u{ee02}'),
        "{panel}"
    );
    assert!(!panel.contains('━'), "{panel}");
}

#[test]
fn disk_bar_plain_style_needs_no_nerd_font() {
    let yml = "enabled: true\nmodule_type: \"disk\"\nbar_style: plain\n";
    let out = run_motd("disk-plain", Some(yml));
    let panel = disk_panel(&out);
    assert!(panel.contains('━'), "{panel}");
    assert!(!has_private_use(panel), "{panel}");
}

#[test]
fn disk_bar_invalid_style_falls_back_to_the_default() {
    let yml = "enabled: true\nmodule_type: \"disk\"\nbar_style: fancy\n";
    let out = run_motd("disk-invalid", Some(yml));
    assert!(has_private_use(disk_panel(&out)));
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[test]
fn notice_shows_a_newer_cached_version_only() {
    // A fresh cache: no background check is started and nothing touches the network.
    let newer = run_motd_with("notice-new", None, Some(&format!("{} 99.0.0\n", now())));
    assert!(newer.contains("99.0.0"), "{newer}");
    assert!(newer.contains("ubuntu-motd --update"), "{newer}");

    let current = env!("CARGO_PKG_VERSION");
    let same = run_motd_with("notice-same", None, Some(&format!("{} {current}\n", now())));
    assert!(!same.contains("--update"), "{same}");
}

#[test]
fn notice_is_off_when_the_check_is_disabled() {
    assert!(!run_motd("notice-off", None).contains("--update"));
}

#[test]
fn version_flag_reports_the_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("ubuntu-motd {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn disk_panel_fits_narrow_columns_env() {
    let home = std::env::temp_dir().join(format!("motd-cols-{}", std::process::id()));
    let config_dir = home.join(".config/modt/config.d");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(
        config_dir.join("03-disk.yml"),
        "enabled: true\nmodule_type: \"disk\"\nbar_style: plain\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"))
        .env("HOME", &home)
        .env("COLUMNS", "42")
        .env("UBUNTU_MOTD_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    fs::remove_dir_all(&home).unwrap();
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut plain = String::new();
    let mut chars = stdout.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            chars.by_ref().find(|&c| c == 'm');
        } else {
            plain.push(c);
        }
    }
    let panel = disk_panel(&plain);
    for line in panel.lines() {
        assert!(
            line.chars().count() <= 42,
            "line exceeded 42 columns ({}): {line:?}",
            line.chars().count()
        );
    }
}
