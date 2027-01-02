//! Interactive live-refresh mode (`--watch [SECONDS]`).

use crate::lang::tr;
use crate::{print_motd, term};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const DEFAULT_INTERVAL_SECS: u64 = 2;

const SIGINT: i32 = 2;
const SIGWINCH: i32 = 28;

const ENTER_ALT_SCREEN: &str = "\x1b[?1049h\x1b[?25l";
const LEAVE_ALT_SCREEN: &str = "\x1b[?25h\x1b[?1049l";
const CLEAR_HOME: &str = "\x1b[H\x1b[2J";

static QUIT: AtomicBool = AtomicBool::new(false);
static RESIZED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
}

extern "C" fn handle_sigint(_: i32) {
    QUIT.store(true, Ordering::Relaxed);
}

extern "C" fn handle_sigwinch(_: i32) {
    RESIZED.store(true, Ordering::Relaxed);
}

/// Parses the optional interval argument for `--watch [SECONDS]`.
/// Defaults to `DEFAULT_INTERVAL_SECS` (2s) and enforces a minimum of 1 second.
pub fn parse_interval(arg: Option<&str>) -> io::Result<u64> {
    let Some(raw) = arg else {
        return Ok(DEFAULT_INTERVAL_SECS);
    };
    let secs = raw.trim().parse::<u64>().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            tr(
                "watch interval must be a positive integer (seconds)",
                "o intervalo do watch deve ser um inteiro positivo (segundos)",
            ),
        )
    })?;
    if secs < 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            tr(
                "watch interval must be at least 1 second",
                "o intervalo do watch deve ser de pelo menos 1 segundo",
            ),
        ));
    }
    Ok(secs)
}

fn footer(interval_secs: u64, width: usize) -> String {
    format!(
        "  \x1b[2mLIVE · {interval_secs}s · {width} cols · q {}\x1b[0m",
        tr("to quit", "para sair")
    )
}

fn stty_capture() -> Option<String> {
    let tty = File::open("/dev/tty").ok()?;
    let output = Command::new("stty")
        .arg("-g")
        .stdin(tty)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let state = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!state.is_empty()).then_some(state)
}

fn stty_apply(args: &[&str]) {
    if let Ok(tty) = File::open("/dev/tty") {
        let _ = Command::new("stty")
            .args(args)
            .stdin(tty)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

struct WatchGuard {
    saved_stty: Option<String>,
    prev_sigint: usize,
    prev_sigwinch: usize,
}

impl WatchGuard {
    fn enter() -> io::Result<Self> {
        QUIT.store(false, Ordering::Relaxed);
        RESIZED.store(false, Ordering::Relaxed);

        let prev_sigint = unsafe { signal(SIGINT, handle_sigint as *const () as usize) };
        let prev_sigwinch = unsafe { signal(SIGWINCH, handle_sigwinch as *const () as usize) };

        let saved_stty = stty_capture();
        stty_apply(&["-icanon", "-echo", "min", "0", "time", "1"]);

        let mut stdout = io::stdout();
        stdout.write_all(ENTER_ALT_SCREEN.as_bytes())?;
        stdout.flush()?;

        Ok(Self {
            saved_stty,
            prev_sigint,
            prev_sigwinch,
        })
    }
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        if let Some(state) = &self.saved_stty {
            stty_apply(&[state.as_str()]);
        } else {
            stty_apply(&["sane"]);
        }
        let mut stdout = io::stdout();
        let _ = stdout.write_all(LEAVE_ALT_SCREEN.as_bytes());
        let _ = stdout.flush();

        unsafe {
            signal(SIGINT, self.prev_sigint);
            signal(SIGWINCH, self.prev_sigwinch);
        }
    }
}

fn is_quit_key(byte: u8) -> bool {
    matches!(byte, b'q' | b'Q' | 0x1b)
}

fn wait_for_next_tick(reader: &mut Option<File>, interval: Duration) -> bool {
    let deadline = Instant::now() + interval;
    let mut buf = [0u8; 1];

    while Instant::now() < deadline {
        if QUIT.load(Ordering::Relaxed) {
            return false;
        }
        if RESIZED.swap(false, Ordering::Relaxed) {
            return true;
        }
        if let Some(file) = reader.as_mut() {
            let started = Instant::now();
            match file.read(&mut buf) {
                Ok(n) if n > 0 => {
                    if is_quit_key(buf[0]) {
                        return false;
                    }
                }
                Ok(_) | Err(_) => {
                    if started.elapsed() < Duration::from_millis(20) {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    !QUIT.load(Ordering::Relaxed)
}

/// Runs the MOTD in alternate-screen live-refresh mode until `q`, `Q`, `Esc`, or `SIGINT`.
pub fn run(theme: &str, interval_secs: u64) -> io::Result<()> {
    let _guard = WatchGuard::enter()?;
    let mut tty = OpenOptions::new().read(true).open("/dev/tty").ok();
    let interval = Duration::from_secs(interval_secs);

    loop {
        if QUIT.load(Ordering::Relaxed) {
            break;
        }
        RESIZED.store(false, Ordering::Relaxed);

        let mut stdout = io::stdout();
        stdout.write_all(CLEAR_HOME.as_bytes())?;
        stdout.flush()?;

        print_motd(theme);
        writeln!(stdout, "{}", footer(interval_secs, term::width()))?;
        stdout.flush()?;

        if !wait_for_next_tick(&mut tty, interval) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_watch_interval_with_default_and_minimum() {
        assert_eq!(parse_interval(None).unwrap(), DEFAULT_INTERVAL_SECS);
        assert_eq!(parse_interval(Some("1")).unwrap(), 1);
        assert_eq!(parse_interval(Some(" 5 ")).unwrap(), 5);
        assert!(parse_interval(Some("0")).is_err());
        assert!(parse_interval(Some("-2")).is_err());
        assert!(parse_interval(Some("abc")).is_err());
    }

    #[test]
    fn recognizes_quit_keys() {
        assert!(is_quit_key(b'q'));
        assert!(is_quit_key(b'Q'));
        assert!(is_quit_key(0x1b));
        assert!(!is_quit_key(b'r'));
        assert!(!is_quit_key(b'\n'));
    }

    #[test]
    fn footer_mentions_interval_width_and_quit() {
        let line = footer(2, 80);
        assert!(line.contains("LIVE"));
        assert!(line.contains("2s"));
        assert!(line.contains("80 cols"));
        assert!(line.contains("q "));
    }
}
