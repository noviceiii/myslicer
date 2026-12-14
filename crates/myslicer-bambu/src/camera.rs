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
    use super::*;

    #[test]
    fn builds_the_x1_class_stream_and_hides_the_code() {
        let url = rtsps_url("192.0.2.20", "ZXCV1234", 322).unwrap();
        assert_eq!(url, "rtsps://bblp:ZXCV1234@192.0.2.20:322/streaming/live/1");
        let shown = explain_ffmpeg_failure(&format!("failed {url}"), "ZXCV1234");
        assert!(!shown.contains("ZXCV1234"));
    }
}
