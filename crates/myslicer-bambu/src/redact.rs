/// Replace secret values so logs and error text can be shown.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut output = text.to_string();
    for secret in secrets {
        if secret.len() < 4 {
            continue;
        }
        output = output.replace(secret, "••••");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_an_access_code() {
        let text = redact(
            "ffmpeg failed for rtsps://bblp:ABCD1234@printer",
            &["ABCD1234"],
        );
        assert!(!text.contains("ABCD1234"));
        assert!(text.contains("••••"));
    }
}
