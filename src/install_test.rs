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
fn links_are_removed_without_touching_their_destination() {
    let layout = fake_system("links");
    let wrapper = layout.path("wrapper");
    fs::write(&wrapper, "sysinfo").unwrap();
    set_mode(&wrapper, 0o755).unwrap();
    let link = layout.path("etc/update-motd.d/50-landscape-sysinfo");
    let ignored = layout.path("etc/update-motd.d/50-landscape-sysinfo.disabled");
    std::os::unix::fs::symlink(&wrapper, &link).unwrap();
    std::os::unix::fs::symlink(&wrapper, &ignored).unwrap();

    install(&layout, "alice", &layout.path("binary")).unwrap();
    assert!(!link.is_symlink());
    assert!(ignored.is_symlink());
    assert_eq!(mode_of(&wrapper).unwrap(), 0o755);

    // A package upgrade brings the link back; installing again removes it.
    std::os::unix::fs::symlink(&wrapper, &link).unwrap();
    install(&layout, "alice", &layout.path("binary")).unwrap();
    assert!(!link.is_symlink());

    uninstall(&layout).unwrap();
    assert_eq!(fs::read_link(&link).unwrap(), wrapper);
    assert_eq!(mode_of(&wrapper).unwrap(), 0o755);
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
