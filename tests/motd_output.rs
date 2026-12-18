//! Runs the real binary with a throwaway HOME built from the shipped configuration.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Copies the project's `.config/modt` into a new HOME and returns what the binary prints.
fn run_motd(test: &str, disk_yml: Option<&str>) -> String {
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

    let output = Command::new(env!("CARGO_BIN_EXE_ubuntu-motd"))
        .env("HOME", &home)
        .current_dir(&home)
        .output()
        .unwrap();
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

#[test]
fn disk_bar_uses_plain_unicode_glyphs() {
    let out = run_motd("disk-bar", None);
    let start = out.find("Disk Usage").expect("disk panel");
    let panel = out[start..].split("\n\n").next().unwrap();
    assert!(
        panel.contains('━'),
        "bar must use box-drawing glyphs: {panel}"
    );
    assert!(
        panel
            .chars()
            .all(|c| !('\u{E000}'..='\u{F8FF}').contains(&c)),
        "private-use glyphs need a Nerd Font and break on Termux: {panel}"
    );
}
