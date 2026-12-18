//! Disk usage panel.

use crate::ModuleConfig;
use crate::color::ColorResolver;
use crate::lang::tr;
use sysinfo::Disks;

/// Kernel paths and the layers Docker mounts for each container are not disks.
/// An overlay root is kept: it is the disk when running inside a container.
fn is_shown(file_system: &str, mount: &str) -> bool {
    let kernel_path = ["/sys", "/proc", "/dev"]
        .iter()
        .any(|prefix| mount.starts_with(prefix));
    !kernel_path && (file_system != "overlay" || mount == "/")
}

pub fn print_disks(config: &ModuleConfig, resolver: &ColorResolver) {
    let p_color = resolver.get_color("primaria");
    let b_fill = resolver.get_color("barra_preenchida");
    let reset = resolver.get_color("reset");

    println!("\n{}{}:{}", p_color, tr("Disk Usage", "Discos"), reset);

    let list = Disks::new_with_refreshed_list().ok();
    let disks = list.as_deref().unwrap_or_default();

    for disk in disks {
        let mut mount = disk.mount_point().to_str().unwrap_or("").to_string();
        if !is_shown(&disk.file_system().to_string_lossy(), &mount) {
            continue;
        }

        // Friendly names from the module settings
        let label = config
            .labels
            .iter()
            .flatten()
            .find(|(fragment, _)| mount.contains(fragment.as_str()));
        if let Some((_, name)) = label {
            mount = name.clone();
        }

        let total_bytes = disk.total_space();
        let used_bytes = disk.total_space() - disk.available_space();

        let format_size = |bytes: u64| -> String {
            let b = bytes as f64;
            if b >= 1_099_511_627_776.0 {
                format!("{:.1}T", b / 1_099_511_627_776.0)
            } else if b >= 1_073_741_824.0 {
                format!("{:.1}G", b / 1_073_741_824.0)
            } else if b >= 1_048_576.0 {
                format!("{:.1}M", b / 1_048_576.0)
            } else {
                format!("{:.0}K", b / 1024.0)
            }
        };

        let used_str = format_size(used_bytes);
        let total_str = format_size(total_bytes);

        // Fixed width for the text columns
        let mount_width = 30;

        // Shorten long mount points
        let display_mount = if mount.chars().count() > mount_width {
            format!(
                "...{}",
                mount
                    .chars()
                    .skip(mount.chars().count().saturating_sub(mount_width - 3))
                    .collect::<String>()
            )
        } else {
            mount
        };

        // Aligned line, about 60 columns
        let line = format!(
            "  {:<30} {:>7} {} {:>7}",
            display_mount,
            used_str,
            tr("used out of", "usados de  "),
            total_str
        );
        println!("{}", line);

        // Progress bar as wide as the line above: indent (2) + 58 cells = 60 columns
        let (bar_fill, bar_empty) = usage_bar(used_bytes, total_bytes, 58);

        // Bar color by usage: warning from 75%, critical from 95%
        let percent = if total_bytes > 0 {
            used_bytes as u128 * 100 / total_bytes as u128
        } else {
            0
        };
        let color = match percent {
            95.. => resolver.get_color("barra_critica"),
            75.. => resolver.get_color("barra_alerta"),
            _ => b_fill.clone(),
        };
        println!("  {}{}{}{}", color, bar_fill, bar_empty, reset);
    }
    println!();
}

/// Filled and empty parts of the usage bar. Plain box-drawing glyphs exist in
/// every monospace font, so the bar also renders without a Nerd Font (Termux).
fn usage_bar(used_bytes: u64, total_bytes: u64, width: usize) -> (String, String) {
    let progress = if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64 * width as f64) as usize).min(width)
    } else {
        0
    };
    ("━".repeat(progress), "─".repeat(width - progress))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_bar_has_fixed_width_and_no_private_use_glyphs() {
        for used in [0, 1, 50, 100] {
            let (fill, empty) = usage_bar(used, 100, 58);
            assert_eq!(fill.chars().count() + empty.chars().count(), 58);
            assert!(
                fill.chars()
                    .chain(empty.chars())
                    .all(|c| !('\u{E000}'..='\u{F8FF}').contains(&c))
            );
        }
        assert_eq!(usage_bar(50, 100, 58).0.chars().count(), 29);
        assert_eq!(usage_bar(0, 0, 58).0, "");
    }

    #[test]
    fn hides_container_layers_but_keeps_real_disks() {
        assert!(!is_shown("overlay", "/var/lib/docker/overlay2/abc/merged"));
        assert!(!is_shown("tmpfs", "/dev/shm"));
        assert!(is_shown("overlay", "/"));
        assert!(is_shown("ext4", "/"));
        assert!(is_shown("fuse.rclone", "/mnt/drive"));
    }
}
