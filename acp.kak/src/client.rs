use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub fn send_message(socket_path: &Path, message: &str) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket_path)?;
    stream.write_all(message.as_bytes())?;
    if !message.ends_with('\n') {
        stream.write_all(b"\n")?;
    }
    stream.flush()?;
    Ok(())
}

pub fn socket_path(session: &str) -> std::path::PathBuf {
    let tmp = std::env::temp_dir();
    tmp.join("kak-acp").join(session).join("sock")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::unix::net::UnixListener;

    #[test]
    fn test_send_message_to_socket() {
        let dir = tempfile::tempdir().unwrap();
        let sock_path = dir.path().join("sock");
        let listener = UnixListener::bind(&sock_path).unwrap();
        send_message(&sock_path, r#"{"type":"abort","client":"c0"}"#).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).unwrap();
        assert!(buf.contains("abort"));
    }
}
