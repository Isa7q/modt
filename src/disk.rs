//! Disk usage panel.

use crate::ModuleConfig;
use crate::color::ColorResolver;
use crate::lang::tr;
use sysinfo::Disks;

/// Kernel paths and the layers Docker mounts for each container are not disks.
/// An overlay root is kept: it is the disk when running inside a container.
/// A mount with no size is one this user cannot query, such as a bind under Docker's data directory.
fn is_shown(file_system: &str, mount: &str, total: u64) -> bool {
    let kernel_path = ["/sys", "/proc", "/dev"]
        .iter()
        .any(|prefix| mount.starts_with(prefix));
    total > 0 && !kernel_path && (file_system != "overlay" || mount == "/")
}

pub fn print_disks(config: &ModuleConfig, resolver: &ColorResolver) {
    let p_color = resolver.get_color("primaria");
    let b_fill = resolver.get_color("barra_preenchida");
    let reset = resolver.get_color("reset");

    println!("\n{}{}:{}", p_color, tr("Disk Usage", "Discos"), reset);
    let style = bar_style(config);

    let list = Disks::new_with_refreshed_list().ok();
    let disks = list.as_deref().unwrap_or_default();

    for disk in disks {
        let mut mount = disk.mount_point().to_str().unwrap_or("").to_string();
        if !is_shown(
            &disk.file_system().to_string_lossy(),
            &mount,
            disk.total_space(),
        ) {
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

        let bar = usage_bar(style, used_bytes, total_bytes);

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
        println!("  {}{}{}", color, bar, reset);
    }
    println!();
}

/// How the usage bar is drawn (`bar_style` in the disk module).
#[derive(Clone, Copy, Debug, PartialEq)]
enum BarStyle {
    /// Nerd Font progress-bar glyphs with end caps: the default look. They live in the Unicode
    /// private-use area, so a terminal without a Nerd Font shows them as `�` or boxes.
    Nerd,
    /// Box-drawing characters that exist in every monospace font, for terminals without a Nerd Font.
    Plain,
}

impl BarStyle {
    /// (start cap, filled cell, empty cell, end cap, cells). Both styles are 60 columns wide with
    /// the two-space indent, as wide as the text line above the bar.
    fn parts(
        self,
    ) -> (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        usize,
    ) {
        match self {
            BarStyle::Nerd => ("\u{ee03}", "\u{ee04}", "\u{ee01}", "\u{ee02}", 56),
            BarStyle::Plain => ("", "━", "─", "", 58),
        }
    }
}

/// `nerd` (default when unset) or `plain`; anything else is reported and treated as `nerd`.
fn bar_style(config: &ModuleConfig) -> BarStyle {
    match config.bar_style.as_deref().map(str::trim) {
        None | Some("nerd") => BarStyle::Nerd,
        Some("plain") => BarStyle::Plain,
        Some(other) => {
            eprintln!(
                "{}: bar_style \"{other}\" {}",
                tr("Invalid setting", "Configuração inválida"),
                tr("(use nerd or plain)", "(use nerd ou plain)")
            );
            BarStyle::Nerd
        }
    }
}

fn usage_bar(style: BarStyle, used_bytes: u64, total_bytes: u64) -> String {
    let (start, fill, empty, end, width) = style.parts();
    let progress = if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64 * width as f64) as usize).min(width)
    } else {
        0
    };
    format!(
        "{start}{}{}{end}",
        fill.repeat(progress),
        empty.repeat(width - progress)
    )
}

#[cfg(test)]
#[path = "disk_test.rs"]
mod tests;
