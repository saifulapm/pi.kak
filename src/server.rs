use std::time::{Duration, Instant};

/// Accumulates bytes and yields complete newline-terminated JSONL lines.
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// Finds `\n` positions, drains bytes up to and including `\n`,
    /// converts to String, and strips trailing `\r` for CRLF support.
    pub fn drain_lines(&mut self) -> impl Iterator<Item = String> + '_ {
        std::iter::from_fn(move || {
            let pos = self.buf.iter().position(|&b| b == b'\n')?;
            let line_bytes: Vec<u8> = self.buf.drain(..=pos).collect();
            let mut s = String::from_utf8_lossy(&line_bytes).into_owned();
            // Strip trailing \n
            if s.ends_with('\n') {
                s.pop();
            }
            // Strip trailing \r for CRLF
            if s.ends_with('\r') {
                s.pop();
            }
            Some(s)
        })
    }
}

/// A simple debounce timer that fires after an interval has elapsed since trigger.
pub struct DebounceTimer {
    interval: Duration,
    pub triggered_at: Option<Instant>,
}

impl DebounceTimer {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            triggered_at: None,
        }
    }

    /// Sets triggered_at if None.
    pub fn trigger(&mut self) {
        if self.triggered_at.is_none() {
            self.triggered_at = Some(Instant::now());
        }
    }

    pub fn is_pending(&self) -> bool {
        self.triggered_at.is_some()
    }

    /// Returns true if triggered_at has elapsed past the interval.
    pub fn should_fire(&self) -> bool {
        match self.triggered_at {
            Some(t) => t.elapsed() >= self.interval,
            None => false,
        }
    }

    /// Resets triggered_at to None.
    pub fn reset(&mut self) {
        self.triggered_at = None;
    }
}

/// Server skeleton — full event loop implementation comes in Task 9.
pub struct Server {
    pub session_name: String,
    pub client_name: String,
    pub cwd: String,
    pub is_streaming: bool,
    pub running: bool,
}

impl Server {
    pub fn new(session_name: String, client_name: String, cwd: String) -> Self {
        Self {
            session_name,
            client_name,
            cwd,
            is_streaming: false,
            running: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn test_line_buffer_single_line() {
        let mut lb = LineBuffer::new();
        lb.push(b"{\"type\":\"agent_start\"}\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "{\"type\":\"agent_start\"}");
    }

    #[test]
    fn test_line_buffer_partial_then_complete() {
        let mut lb = LineBuffer::new();
        lb.push(b"{\"partial\":");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 0);

        lb.push(b"true}\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "{\"partial\":true}");
    }

    #[test]
    fn test_line_buffer_multiple_lines() {
        let mut lb = LineBuffer::new();
        lb.push(b"line1\nline2\nline3\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "line1");
        assert_eq!(lines[1], "line2");
        assert_eq!(lines[2], "line3");
    }

    #[test]
    fn test_line_buffer_crlf() {
        let mut lb = LineBuffer::new();
        lb.push(b"line1\r\nline2\r\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "line1");
        assert_eq!(lines[1], "line2");
    }

    #[test]
    fn test_debounce_timer() {
        let mut timer = DebounceTimer::new(Duration::from_millis(50));
        assert!(!timer.is_pending());
        assert!(!timer.should_fire());

        timer.trigger();
        assert!(timer.is_pending());

        // Manually set triggered_at to the past so should_fire returns true
        timer.triggered_at = Some(Instant::now() - Duration::from_millis(100));
        assert!(timer.should_fire());

        timer.reset();
        assert!(!timer.is_pending());
        assert!(!timer.should_fire());
    }
}
