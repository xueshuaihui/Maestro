//! Mapping helpers between the zero-dependency port records and SQL columns.

use maestro_ports::InstallationTarget;

/// Product table for one installation target. Returned as a constant so no
/// caller can interpolate an arbitrary identifier into a statement.
pub fn table_for(target: InstallationTarget) -> &'static str {
    match target {
        InstallationTarget::Cli => "cli_installations",
        InstallationTarget::AgentClient => "agent_client_apps",
    }
}

/// Union of previously stored evidence sources and this scan's sources, in
/// first-seen order. A rescan adds evidence but never removes history.
pub fn merge_sources(existing_json: Option<&str>, observed: &[String]) -> String {
    let mut sources: Vec<String> = existing_json
        .and_then(serde_json_fallback)
        .unwrap_or_default();
    for source in observed {
        if !sources.contains(source) {
            sources.push(source.clone());
        }
    }
    let mut encoded = String::from("[");
    for (index, source) in sources.iter().enumerate() {
        if index > 0 {
            encoded.push(',');
        }
        encoded.push_str(&json_quote(source));
    }
    encoded.push(']');
    encoded
}

fn json_quote(value: &str) -> String {
    let mut out = String::from("\"");
    for escaped in json_escape(value) {
        out.push_str(&escaped);
    }
    out.push('"');
    out
}

/// Minimal JSON string-array reader. Kept local so the adapters crate needs no
/// serde dependency just to merge a diagnostics-only column.
fn serde_json_fallback(text: &str) -> Option<Vec<String>> {
    let trimmed = text.trim();
    let inner = trimmed.strip_prefix('[')?.strip_suffix(']')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(|piece| unquote(piece.trim()))
        .collect()
}

fn unquote(piece: &str) -> Option<String> {
    let inner = piece.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn json_escape(value: &str) -> Vec<String> {
    value
        .chars()
        .map(|ch| match ch {
            '"' => "\\\"".to_string(),
            '\\' => "\\\\".to_string(),
            '\n' => "\\n".to_string(),
            '\r' => "\\r".to_string(),
            '\t' => "\\t".to_string(),
            c if c < ' ' => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_are_merged_deduplicated_in_first_seen_order() {
        let merged = merge_sources(
            Some("[\"path\",\"known\"]"),
            &["saved".to_string(), "known".to_string(), "extra".to_string()],
        );
        assert_eq!(merged, r#"["path","known","saved","extra"]"#);
    }

    #[test]
    fn malformed_stored_sources_do_not_panic() {
        assert_eq!(merge_sources(Some("not json"), &[]), "[]");
        assert_eq!(merge_sources(None, &["path".to_string()]), r#"["path"]"#);
    }

    #[test]
    fn table_for_is_a_closed_mapping() {
        assert_eq!(table_for(InstallationTarget::Cli), "cli_installations");
        assert_eq!(
            table_for(InstallationTarget::AgentClient),
            "agent_client_apps"
        );
    }
}
