//! External commands with a time limit, so a stuck service cannot hold up the login.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const LIMIT: Duration = Duration::from_secs(3);

/// Standard output of a successful run; `None` if it fails or takes longer than `limit`.
pub fn output_within(command: &mut Command, limit: Duration) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    // Read while waiting: a full pipe would block the command.
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        let _ = pipe.read_to_end(&mut text);
        let _ = sender.send(text);
    });
    let deadline = Instant::now() + limit;
    let text = receiver.recv_timeout(limit).ok();
    while text.is_some() && Instant::now() < deadline {
        if let Some(status) = child.try_wait().ok()? {
            return text
                .filter(|_| status.success())
                .map(|t| String::from_utf8_lossy(&t).into_owned());
        }
        thread::sleep(Duration::from_millis(2));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_output_and_gives_up_on_slow_or_failing_commands() {
        let echo = output_within(Command::new("echo").arg("hi"), LIMIT);
        assert_eq!(echo.as_deref(), Some("hi\n"));
        assert_eq!(output_within(&mut Command::new("false"), LIMIT), None);

        let start = Instant::now();
        let slow = output_within(Command::new("sleep").arg("5"), Duration::from_millis(100));
        assert_eq!(slow, None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
