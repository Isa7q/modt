use super::*;

fn is_private_use(c: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&c)
}

#[test]
fn both_styles_are_60_columns_wide_with_the_indent() {
    for style in [BarStyle::Nerd, BarStyle::Plain] {
        for used in [0, 1, 50, 100] {
            let bar = usage_bar(style, used, 100);
            assert_eq!(bar.chars().count() + 2, 60, "{style:?} at {used}%");
        }
        // No total (an empty or virtual disk) is an empty bar, not a panic.
        assert_eq!(usage_bar(style, 0, 0), usage_bar(style, 0, 100));
    }
}

#[test]
fn nerd_is_the_original_look_and_plain_avoids_private_use_glyphs() {
    let nerd = usage_bar(BarStyle::Nerd, 50, 100);
    assert!(nerd.starts_with('\u{ee03}') && nerd.ends_with('\u{ee02}'));
    assert_eq!(nerd.matches('\u{ee04}').count(), 28);
    assert_eq!(nerd.matches('\u{ee01}').count(), 28);

    let plain = usage_bar(BarStyle::Plain, 50, 100);
    assert!(!plain.chars().any(is_private_use), "{plain}");
    assert_eq!(plain.matches('━').count(), 29);
    assert_eq!(plain.matches('─').count(), 29);
}

#[test]
fn hides_container_layers_but_keeps_real_disks() {
    assert!(!is_shown(
        "overlay",
        "/var/lib/docker/overlay2/abc/merged",
        1
    ));
    assert!(!is_shown("tmpfs", "/dev/shm", 1));
    assert!(is_shown("overlay", "/", 1));
    assert!(is_shown("ext4", "/", 1));
    assert!(is_shown("fuse.rclone", "/mnt/drive", 1));
    assert!(!is_shown("ext4", "/app/docker/volumes/cache/_data", 0));
}

#[test]
fn narrows_disk_line_and_bar_to_fit_split_terminals() {
    for max_width in [50, 40, 30] {
        let line = format_disk_line("/mnt/google-drive", "65.3G", "5.0T", max_width);
        assert!(
            line.chars().count() <= max_width,
            "width {max_width}: got {} chars: {line:?}",
            line.chars().count()
        );
        for style in [BarStyle::Nerd, BarStyle::Plain] {
            let bar = usage_bar_for(style, 50, 100, max_width);
            assert!(
                bar.chars().count() + 2 <= max_width,
                "{style:?} width {max_width}: got {} cols",
                bar.chars().count() + 2
            );
        }
    }

    let wide = format_disk_line("/app", "110.2G", "170.6G", 120);
    assert_eq!(wide.chars().count(), 120, "{wide:?}");
    let default_capped = format_disk_line("/app", "110.2G", "170.6G", 60);
    assert_eq!(default_capped.chars().count(), 60, "{default_capped:?}");
    for style in [BarStyle::Nerd, BarStyle::Plain] {
        let wide_bar = usage_bar_for(style, 50, 100, 100);
        assert_eq!(wide_bar.chars().count() + 2, 100, "{style:?} at 100 cols");
    }

    let compact = format_disk_line("/mnt/google-drive", "65.3G", "5.0T", 40);
    assert!(compact.contains("65.3G/5.0T"), "{compact:?}");
}
