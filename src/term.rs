//! Terminal width detection with a 60-column fallback.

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
}
