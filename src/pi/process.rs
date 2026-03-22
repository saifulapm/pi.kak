use std::io::{self, Write};
use std::os::unix::io::{AsRawFd, RawFd};
use std::process::{Child, Command, ExitStatus, Stdio};

pub struct PiProcess {
    child: Child,
    stdin: std::process::ChildStdin,
    stdout: std::process::ChildStdout,
}

impl PiProcess {
    /// Spawns a child process with piped stdin/stdout.
    pub fn spawn(program: &str, args: &[&str], cwd: &str, stderr: Stdio) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()?;

        let stdin = child.stdin.take().expect("stdin was piped");
        let stdout = child.stdout.take().expect("stdout was piped");

        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    /// Spawns `pi --mode rpc`, routing stderr to log_file or null.
    /// Sessions are saved to disk (~/.pi/sessions/) for export, resume, and fork.
    pub fn spawn_pi(cwd: &str, log_file: Option<std::fs::File>) -> io::Result<Self> {
        let stderr = match log_file {
            Some(f) => Stdio::from(f),
            None => Stdio::null(),
        };
        Self::spawn("pi", &["--mode", "rpc"], cwd, stderr)
    }

    /// Writes a JSON line to stdin, appending a newline and flushing.
    pub fn write_command(&mut self, json_line: &str) -> io::Result<()> {
        self.stdin.write_all(json_line.as_bytes())?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()
    }

    /// Reads from stdout into the provided buffer.
    pub fn read_stdout(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        io::Read::read(&mut self.stdout, buf)
    }

    /// Returns the raw file descriptor of stdout for mio registration.
    pub fn stdout_fd(&self) -> RawFd {
        self.stdout.as_raw_fd()
    }

    /// Kills the child process and waits for it to exit.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Checks if the child has exited without blocking.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    /// Returns the OS-assigned process ID of the child.
    pub fn id(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for PiProcess {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pi_process_spawns_and_writes() {
        let mut proc = PiProcess::spawn("cat", &[], "/tmp", Stdio::null()).unwrap();
        proc.write_command(r#"{"type":"prompt","message":"hi"}"#).unwrap();
        let mut buf = [0u8; 256];
        let n = proc.read_stdout(&mut buf).unwrap();
        let line = std::str::from_utf8(&buf[..n]).unwrap();
        assert!(line.contains("prompt"));
        proc.kill();
    }

    #[test]
    fn test_pi_process_stdout_fd() {
        let proc = PiProcess::spawn("cat", &[], "/tmp", Stdio::null()).unwrap();
        let fd = proc.stdout_fd();
        assert!(fd >= 0);
    }
}
