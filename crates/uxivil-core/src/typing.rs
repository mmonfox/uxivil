use std::sync::OnceLock;

pub fn can_type() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        std::process::Command::new("wtype")
            .arg("-h")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
    })
}

pub fn type_text(text: &str) {
    if !can_type() || text.is_empty() || text.starts_with('-') {
        return;
    }
    match std::process::Command::new("wtype").arg(text).stdin(std::process::Stdio::null()).output() {
        Ok(out) if out.status.success() => tracing::debug!(text, "typed"),
        Ok(out) => tracing::warn!(text, code = ?out.status.code(), err = %String::from_utf8_lossy(&out.stderr).trim(), "wtype failed"),
        Err(e) => tracing::warn!(text, %e, "wtype did not run"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_nothing_is_a_no_op() {
        type_text("");
    }
}
