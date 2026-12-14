use std::path::Path;
use std::process::Command;

use crate::error::ProtocolError;
use crate::redact::redact;

pub fn rtsps_url(host: &str, access_code: &str, port: u16) -> Result<String, ProtocolError> {
    if host.is_empty()
        || host
            .chars()
            .any(|ch| ch.is_whitespace() || matches!(ch, '@' | '/' | '?' | '#'))
    {
        return Err(ProtocolError::Message(format!(
            "'{host}' is not a usable printer address for the camera."
        )));
    }
    if access_code.len() < 4
        || access_code.len() > 64
        || !access_code
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(ProtocolError::Message(
            "The access code cannot be put in the camera address. Use the code from the printer's network screen, without spaces.".into(),
        ));
    }
    Ok(format!(
        "rtsps://bblp:{access_code}@{host}:{port}/streaming/live/1"
    ))
}

pub fn ffmpeg_args(url: &str, output: &Path) -> Vec<String> {
    vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-rtsp_transport".into(),
        "tcp".into(),
        "-i".into(),
        url.into(),
        "-frames:v".into(),
        "1".into(),
        output.display().to_string(),
    ]
}

pub fn explain_ffmpeg_failure(stderr: &str, access_code: &str) -> String {
    format!(
        "The camera snapshot failed.\n{}",
        redact(stderr, &[access_code])
    )
}

pub fn capture_snapshot(
    ffmpeg: &Path,
    host: &str,
    access_code: &str,
    port: u16,
    output: &Path,
) -> Result<(), ProtocolError> {
    if !ffmpeg.is_file() && which_on_path(ffmpeg).is_none() {
        return Err(ProtocolError::Message(
            "Install ffmpeg and leave it on PATH to see the chamber camera. MySlicer asks ffmpeg for one JPEG from the printer's RTSPS stream.".into(),
        ));
    }
    let url = rtsps_url(host, access_code, port)?;
    let output_result = Command::new(ffmpeg)
        .args(ffmpeg_args(&url, output))
        .output();
    let produced = match output_result {
        Ok(produced) => produced,
        Err(error) => {
            return Err(ProtocolError::Message(format!(
                "Could not start ffmpeg: {error}. Install ffmpeg to see the chamber camera."
            )))
        }
    };
    if !produced.status.success() || !output.is_file() {
        let stderr = String::from_utf8_lossy(&produced.stderr);
        return Err(ProtocolError::Message(explain_ffmpeg_failure(
            &stderr,
            access_code,
        )));
    }
    Ok(())
}

pub fn mjpeg_ffmpeg_args(url: &str) -> Vec<String> {
    vec![
        "-loglevel".into(),
        "error".into(),
        "-rtsp_transport".into(),
        "tcp".into(),
        "-i".into(),
        url.into(),
        "-an".into(),
        "-c:v".into(),
        "mjpeg".into(),
        "-q:v".into(),
        "5".into(),
        "-f".into(),
        "mpjpeg".into(),
        "pipe:1".into(),
    ]
}

pub const MJPEG_HEADER: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=ffmpeg\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";

pub fn write_mjpeg_response(
    client: &mut impl std::io::Write,
    body: &[u8],
) -> Result<(), ProtocolError> {
    client
        .write_all(MJPEG_HEADER)
        .and_then(|_| client.write_all(body))
        .map_err(|error| {
            ProtocolError::Message(format!("The camera stream could not be written: {error}"))
        })
}

pub struct MjpegProxy {
    port: u16,
    shutdown: std::sync::Arc<std::sync::atomic::AtomicBool>,
    child: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MjpegProxy {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn start(program: &Path, args: &[String]) -> Result<Self, ProtocolError> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|error| {
            ProtocolError::Message(format!("Could not open a local camera port: {error}"))
        })?;
        let port = listener
            .local_addr()
            .map_err(|error| {
                ProtocolError::Message(format!("Could not read the camera port: {error}"))
            })?
            .port();
        let shutdown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let child_slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let flag = shutdown.clone();
        let slot = child_slot.clone();
        let program = program.to_path_buf();
        let args = args.to_vec();
        let thread = std::thread::spawn(move || serve(listener, flag, slot, program, args));
        Ok(Self {
            port,
            shutdown,
            child: child_slot,
            thread: Some(thread),
        })
    }
}

impl Drop for MjpegProxy {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
        let _ = std::net::TcpStream::connect(("127.0.0.1", self.port));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(
    listener: std::net::TcpListener,
    shutdown: std::sync::Arc<std::sync::atomic::AtomicBool>,
    child_slot: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>,
    program: std::path::PathBuf,
    args: Vec<String>,
) {
    use std::io::{Read, Write};
    use std::sync::atomic::Ordering;
    loop {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        let accepted = listener.accept();
        let mut socket = match accepted {
            Ok((socket, _)) => socket,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        };
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        let mut request = [0_u8; 512];
        let _ = socket.read(&mut request);
        let spawned = Command::new(&program)
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                let message = format!("Could not start the camera decoder: {error}");
                let _ = socket.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n");
                let _ = socket.write_all(message.as_bytes());
                continue;
            }
        };
        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            continue;
        };
        if let Ok(mut guard) = child_slot.lock() {
            *guard = Some(child);
        }
        if write_mjpeg_response(&mut socket, &[]).is_err() {
            if let Ok(mut guard) = child_slot.lock() {
                if let Some(mut child) = guard.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            continue;
        }
        let mut chunk = [0_u8; 8192];
        loop {
            if shutdown.load(Ordering::SeqCst) {
                break;
            }
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if socket.write_all(&chunk[..n]).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if let Ok(mut guard) = child_slot.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn which_on_path(name: &Path) -> Option<std::path::PathBuf> {
    let text = name.to_string_lossy();
    if text.contains(std::path::MAIN_SEPARATOR) || text.contains('/') {
        return None;
    }
    let path_env = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_env) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;

    #[test]
    fn builds_the_x1_class_stream_and_hides_the_code() {
        let url = rtsps_url("192.0.2.20", "ZXCV1234", 322).unwrap();
        assert_eq!(url, "rtsps://bblp:ZXCV1234@192.0.2.20:322/streaming/live/1");
        let shown = explain_ffmpeg_failure(&format!("failed {url}"), "ZXCV1234");
        assert!(!shown.contains("ZXCV1234"));
        let live = mjpeg_ffmpeg_args(&url);
        assert!(live.iter().any(|arg| arg == "mpjpeg"));
        assert!(!MJPEG_HEADER.windows(8).any(|window| window == b"ZXCV1234"));
        let joined = live.join(" ");
        assert!(joined.contains("rtsps://"));
    }

    #[test]
    fn mjpeg_response_is_a_multipart_stream() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut ignore = [0_u8; 64];
            let _ = socket.read(&mut ignore);
            write_mjpeg_response(&mut socket, &[0xff, 0xd8, 0xff, 0xd9]).unwrap();
        });
        let mut client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut received = Vec::new();
        client.read_to_end(&mut received).unwrap();
        server.join().unwrap();
        assert!(received.starts_with(b"HTTP/1.1 200 OK"));
        assert!(received
            .windows(4)
            .any(|window| window == [0xff, 0xd8, 0xff, 0xd9]));
    }
}
