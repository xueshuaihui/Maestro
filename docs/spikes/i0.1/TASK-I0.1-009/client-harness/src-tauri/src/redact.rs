//! Log redaction (DoD: logs carry a correlation_id and never contain secrets
//! or private absolute paths).
//!
//! The frontend repeats the same redaction before rendering (defence in depth),
//! so a regression in either layer alone cannot leak a secret into the UI.

use std::sync::OnceLock;

use regex::Regex;

pub const REDACTED: &str = "<redacted>";
pub const CORRELATION_ID_MISSING: &str = "correlation_id=unavailable";

struct Patterns {
    bearer: Regex,
    key_value: Regex,
    home: Regex,
    correlation: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| Patterns {
        bearer: Regex::new(r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{8,}").expect("bearer regex"),
        key_value: Regex::new(
            r#"(?i)\b(token|access[_-]?token|secret|client[_-]?secret|password|passwd|api[_-]?key|authorization|bearer)\b("?)(\s*[:=]\s*)("[^"]*"|'[^']*'|[^\s,;]+)"#,
        )
        .expect("key/value regex"),
        // Unix and Windows private home prefixes, including %VAR% forms.
        home: Regex::new(
            r#"(?i)(?:[A-Za-z]:[\\/](?:Users|home)[\\/][^\\/\s:"']+|(?:%USERPROFILE%|%APPDATA%|%LOCALAPPDATA%)[\\/][^\\/\s:"']*|(?:/Users|/home)/[^/\s:"']+)"#,
        )
        .expect("home regex"),
        correlation: Regex::new(r"\bcorrelation_id=[^\s]+").expect("correlation regex"),
    })
}

pub fn redact_log_line(line: &str) -> String {
    let p = patterns();
    let bearer = p.bearer.replace_all(line, format!("Bearer {REDACTED}").as_str());
    let kv = p
        .key_value
        .replace_all(&bearer, |caps: &regex::Captures<'_>| {
            format!(
                "{}{}{}{}",
                &caps[1],
                &caps[2],
                &caps[3],
                REDACTED
            )
        })
        .to_string();
    p.home.replace_all(&kv, REDACTED).to_string()
}

/// Redact, then guarantee the `correlation_id=` token the log panel requires.
pub fn project_log_line(line: &str) -> String {
    let clean = redact_log_line(line);
    if patterns().correlation.is_match(&clean) {
        return clean;
    }
    format!("{} {CORRELATION_ID_MISSING}", clean.trim_end())
}

pub fn project_log_lines<'a, I>(lines: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
{
    lines.into_iter().map(project_log_line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_key_value_secrets_and_keeps_the_key() {
        let line = "bootstrap token=ghp_FAKEFAKEFAKEFAKEFAKE correlation_id=abc-123";
        let clean = redact_log_line(line);
        assert!(clean.contains("token=<redacted>"), "{clean}");
        assert!(!clean.contains("ghp_FAKE"), "{clean}");
        assert!(clean.contains("correlation_id=abc-123"), "{clean}");
    }

    #[test]
    fn redacts_json_and_colon_style_secrets() {
        assert!(!redact_log_line(r#"{"client_secret": "s3cr3t"}"#).contains("s3cr3t"));
        assert_eq!(redact_log_line("password: hunter2"), "password: <redacted>");
        assert!(!redact_log_line("Authorization=Bearer abcdefghijklmnop").contains("abcdefghijklmnop"));
    }

    #[test]
    fn redacts_absolute_home_paths() {
        let clean = redact_log_line("/Users/realperson/Library/Application Support/x/heartbeat.json");
        assert!(!clean.contains("realperson"), "{clean}");
        assert!(clean.contains(REDACTED), "{clean}");
    }

    #[test]
    fn redacts_windows_home_paths_and_env_forms() {
        for line in [
            r"C:\Users\realperson\AppData\Local\Programs\harness.log",
            r"C:/Users/realperson/Documents/note.txt",
            r"%USERPROFILE%\Desktop\secret-note.txt",
            r"%APPDATA%\com.maestro.spike.i0.1-009\harness.log",
        ] {
            let clean = redact_log_line(line);
            assert!(!clean.contains("realperson"), "{clean}");
            assert!(!clean.contains("%USERPROFILE%"), "{clean}");
            assert!(clean.contains(REDACTED), "{clean}");
        }
    }

    #[test]
    fn never_leaks_the_build_machine_home() {
        // Neutral fake username: the assertion still proves home prefixes are
        // redacted, without hard-coding a real build-machine account name.
        let line = r"/Users/testuser/Library/Application Support/com.maestro.spike.i0.1-009/harness.log";
        let clean = redact_log_line(line);
        assert!(!clean.contains("testuser"), "{clean}");
        assert!(clean.contains(REDACTED), "{clean}");
        let win = r"C:\Users\testuser\AppData\Roaming\harness.log";
        let clean_win = redact_log_line(win);
        assert!(!clean_win.contains("testuser"), "{clean_win}");
        assert!(clean_win.contains(REDACTED), "{clean_win}");
    }

    #[test]
    fn every_projected_line_has_a_correlation_id() {
        let lines = project_log_lines(vec!["hello correlation_id=s1", "no id here", "token=x"]);
        assert!(lines[0].contains("correlation_id=s1"));
        assert!(lines[1].ends_with(CORRELATION_ID_MISSING));
        assert!(lines[2].contains("token=<redacted>"));
        assert!(lines[2].contains("correlation_id=unavailable"));
    }
}
