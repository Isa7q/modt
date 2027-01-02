//! Terminal width detection with a 60-column fallback and configurable `max_width`.

use serde::Deserialize;
use std::fs::File;
use std::process::{Command, Stdio};

pub const DEFAULT_WIDTH: usize = 60;

/// Returns the terminal column count from `COLUMNS`, `/dev/tty` via `stty size`,
/// or `DEFAULT_WIDTH` when running non-interactively.
pub fn width() -> usize {
    if let Ok(val) = std::env::var("COLUMNS")
        && let Some(cols) = parse_columns(&val)
    {
        return cols;
    }
    tty_width().unwrap_or(DEFAULT_WIDTH)
}

/// Reads `max_width` from `theme.yml`: `DEFAULT_WIDTH` when omitted, `0` for no cap.
pub fn max_width() -> usize {
    parse_max_width(&crate::config::read("theme.yml"))
}

/// Effective render width: detected terminal width bounded by `max_width` from `theme.yml`.
pub fn render_width() -> usize {
    apply_max_width(width(), max_width())
}

fn parse_max_width(yml: &str) -> usize {
    #[derive(Deserialize)]
    struct ThemeWidth {
        max_width: Option<usize>,
    }
    serde_yaml_ng::from_str::<ThemeWidth>(yml)
        .ok()
        .and_then(|cfg| cfg.max_width)
        .unwrap_or(DEFAULT_WIDTH)
}

fn apply_max_width(term_width: usize, cap: usize) -> usize {
    if cap == 0 {
        term_width
    } else {
        term_width.min(cap)
    }
}

fn parse_columns(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|&n| n > 0)
}

/// Parses the `"rows cols"` output of `stty size`.
fn parse_stty_size(output: &str) -> Option<usize> {
    let mut parts = output.split_whitespace();
    let _rows = parts.next()?;
    let cols = parts.next()?;
    parse_columns(cols)
}

fn tty_width() -> Option<usize> {
    let tty = File::open("/dev/tty").ok()?;
    let output = Command::new("stty")
        .arg("size")
        .stdin(tty)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_stty_size(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_columns_and_stty_size() {
        assert_eq!(parse_columns("80"), Some(80));
        assert_eq!(parse_columns(" 42 \n"), Some(42));
        assert_eq!(parse_columns("0"), None);
        assert_eq!(parse_columns("abc"), None);

        assert_eq!(parse_stty_size("24 80\n"), Some(80));
        assert_eq!(parse_stty_size("40 52"), Some(52));
        assert_eq!(parse_stty_size("24 0"), None);
        assert_eq!(parse_stty_size(""), None);
    }

    #[test]
    fn parses_max_width_and_applies_cap() {
        // Missing or unparseable -> default 60
        assert_eq!(parse_max_width("theme: catppuccin-mocha\n"), DEFAULT_WIDTH);
        assert_eq!(parse_max_width(""), DEFAULT_WIDTH);
        assert_eq!(parse_max_width("max_width: not-a-number\n"), DEFAULT_WIDTH);

        // Explicit positive cap
        assert_eq!(parse_max_width("max_width: 60\n"), 60);
        assert_eq!(parse_max_width("max_width: 100\n"), 100);

        // 0 means uncapped
        assert_eq!(parse_max_width("max_width: 0\n"), 0);

        // Applying cap to detected terminal width
        assert_eq!(apply_max_width(120, 60), 60);
        assert_eq!(apply_max_width(44, 60), 44);
        assert_eq!(apply_max_width(120, 100), 100);
        assert_eq!(apply_max_width(80, 100), 80);
        assert_eq!(apply_max_width(120, 0), 120);
        assert_eq!(apply_max_width(44, 0), 44);
    }
}
