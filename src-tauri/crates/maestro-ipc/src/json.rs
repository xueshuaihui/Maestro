//! Minimal, strict JSON subset — the only serialisation `maestro-ipc` is
//! allowed to use (D-K7: this crate has zero third-party dependencies, so
//! `serde` / `serde_json` may never appear here).
//!
//! This is deliberately **not** a general JSON library. It covers exactly the
//! shapes the ADR-0008 transport shell and the frozen contract envelopes need:
//! one UTF-8 JSON document made of objects, strings (with escape
//! recognition), numbers, booleans, `null` and arrays. It is strict where
//! generic parsers are permissive:
//!
//! * duplicate object keys are rejected — field-set validation must be exact;
//! * after the top-level value only whitespace may follow;
//! * unescaped control characters inside strings are rejected;
//! * surrogate-pair rules are enforced (no lone surrogates);
//! * the writer emits one compact line, matching the wire format the desktop
//!   supervisor and daemon have always produced.

use std::collections::HashSet;
use std::fmt;

/// Maximum container nesting the parser accepts, aligned with `serde_json`'s
/// default recursion limit. Without this cap a 63 KiB frame of bare `[` (which
/// passes the 64 KiB frame cap) recurses far enough to overflow the default
/// 2 MiB per-connection thread stack — and the parse happens **before**
/// authentication, so any local process could abort the daemon with one frame
/// (SEC review MAJOR-1). The counter reaches this limit on the 128th open
/// bracket/brace: at most 127 levels of nesting parse successfully.
const MAX_DEPTH: usize = 128;

/// A parsed JSON value. Object fields keep their wire order and are
/// duplicate-free by construction.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// Negative integer (mirrors `serde_json`'s i64/u64 split so callers can
    /// recover the exact wire number through the desktop-side conversion).
    Int(i64),
    /// Non-negative integer.
    UInt(u64),
    Float(f64),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Why a document was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    UnexpectedEof,
    InvalidSyntax,
    InvalidNumber,
    InvalidEscape,
    ControlCharacter,
    LoneSurrogate,
    DuplicateKey(String),
    TrailingContent,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::UnexpectedEof => write!(f, "unexpected end of input"),
            JsonError::InvalidSyntax => write!(f, "invalid JSON syntax"),
            JsonError::InvalidNumber => write!(f, "invalid number"),
            JsonError::InvalidEscape => write!(f, "invalid string escape"),
            JsonError::ControlCharacter => write!(f, "unescaped control character in string"),
            JsonError::LoneSurrogate => write!(f, "lone surrogate escape"),
            JsonError::DuplicateKey(key) => write!(f, "duplicate object key: {key}"),
            JsonError::TrailingContent => write!(f, "trailing content after the JSON value"),
        }
    }
}

impl std::error::Error for JsonError {}

impl Json {
    /// Parse one JSON document. `text` must already be valid UTF-8 (the frame
    /// reader enforces the byte-level rule).
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        let mut parser = Parser {
            input: text,
            bytes: text.as_bytes(),
            pos: 0,
            depth: 0,
        };
        parser.skip_ws();
        let value = parser.parse_value()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(JsonError::TrailingContent);
        }
        Ok(value)
    }

    /// Compact one-line serialisation (no trailing newline).
    pub fn to_json_string(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// Object projection.
    pub fn is_object(&self) -> bool {
        matches!(self, Json::Object(_))
    }

    /// Object fields, in wire order.
    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(fields) => Some(fields),
            _ => None,
        }
    }

    /// Field lookup; `None` for non-objects and absent keys alike.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_object()?
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, value)| value)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::UInt(value) => Some(*value),
            Json::Int(value) => u64::try_from(*value).ok(),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(value) => Some(*value),
            Json::UInt(value) => i64::try_from(*value).ok(),
            _ => None,
        }
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Int(value) => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("{value}"));
            }
            Json::UInt(value) => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("{value}"));
            }
            Json::Float(value) => {
                // serde_json compatibility: non-finite floats serialise as
                // null, integral floats keep a decimal point so a re-parse
                // cannot silently widen them into integers.
                if value.is_finite() {
                    let text = format!("{value}");
                    out.push_str(&text);
                    if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                        out.push_str(".0");
                    }
                } else {
                    out.push_str("null");
                }
            }
            Json::Str(value) => write_escaped(out, value),
            Json::Array(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Object(fields) => {
                out.push('{');
                for (index, (key, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    write_escaped(out, key);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// Escape exactly like `serde_json`'s default writer: quotes, backslash and
/// the short control escapes, everything else verbatim.
fn write_escaped(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = std::fmt::Write::write_fmt(out, format_args!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    /// Current container nesting depth; bounded by [`MAX_DEPTH`].
    depth: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, JsonError> {
        match self.peek() {
            None => Err(JsonError::UnexpectedEof),
            Some(b'{') => self.parse_nested(false),
            Some(b'[') => self.parse_nested(true),
            Some(b'"') => Ok(Json::Str(self.parse_string()?)),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(JsonError::InvalidSyntax),
        }
    }

    /// Bounded recursion entry point for containers. Nesting beyond
    /// [`MAX_DEPTH`] is rejected as plain invalid syntax — the error is
    /// indistinguishable from any other structural rejection on the wire.
    fn parse_nested(&mut self, array: bool) -> Result<Json, JsonError> {
        if self.depth + 1 >= MAX_DEPTH {
            return Err(JsonError::InvalidSyntax);
        }
        self.depth += 1;
        let result = if array {
            self.parse_array()
        } else {
            self.parse_object()
        };
        self.depth -= 1;
        result
    }

    fn parse_literal(&mut self, text: &str, value: Json) -> Result<Json, JsonError> {
        if self.input[self.pos..].starts_with(text) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(JsonError::InvalidSyntax)
        }
    }

    fn parse_object(&mut self) -> Result<Json, JsonError> {
        self.pos += 1; // '{'
        let mut fields: Vec<(String, Json)> = Vec::new();
        // O(1) duplicate detection: a linear scan over `fields` degraded to
        // O(n²) comparisons on wide frames (up to ~4 billion compares for a
        // 64 KiB object of one-character keys).
        let mut seen: HashSet<String> = HashSet::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(JsonError::InvalidSyntax);
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(JsonError::InvalidSyntax);
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.parse_value()?;
            if !seen.insert(key.clone()) {
                return Err(JsonError::DuplicateKey(key));
            }
            fields.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(JsonError::InvalidSyntax),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, JsonError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(JsonError::InvalidSyntax),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.pos += 1; // opening quote
        let mut out = String::new();
        loop {
            let Some(&byte) = self.bytes.get(self.pos) else {
                return Err(JsonError::UnexpectedEof);
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let Some(&escape) = self.bytes.get(self.pos) else {
                        return Err(JsonError::UnexpectedEof);
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.parse_unicode_escape()?),
                        _ => return Err(JsonError::InvalidEscape),
                    }
                }
                0x00..=0x1F => return Err(JsonError::ControlCharacter),
                _ => {
                    // `input` is a `&str`, so every byte run here is a whole
                    // valid UTF-8 character; copy it verbatim.
                    let ch = self.input[self.pos..]
                        .chars()
                        .next()
                        .ok_or(JsonError::UnexpectedEof)?;
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, JsonError> {
        let first = self.parse_hex4()?;
        let ch = if (0xD800..=0xDBFF).contains(&first) {
            // A high surrogate must be followed by its `\uDC00..\uDFFF` pair.
            if self.bytes.get(self.pos) == Some(&b'\\')
                && self.bytes.get(self.pos + 1) == Some(&b'u')
            {
                self.pos += 2;
                let second = self.parse_hex4()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(JsonError::LoneSurrogate);
                }
                let combined = 0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                char::from_u32(combined).ok_or(JsonError::LoneSurrogate)?
            } else {
                return Err(JsonError::LoneSurrogate);
            }
        } else if (0xDC00..=0xDFFF).contains(&first) {
            return Err(JsonError::LoneSurrogate);
        } else {
            char::from_u32(first).ok_or(JsonError::LoneSurrogate)?
        };
        Ok(ch)
    }

    fn parse_hex4(&mut self) -> Result<u32, JsonError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(JsonError::UnexpectedEof);
        }
        let mut value = 0u32;
        for _ in 0..4 {
            let byte = self.bytes[self.pos];
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => return Err(JsonError::InvalidEscape),
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(JsonError::InvalidNumber);
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(JsonError::InvalidNumber),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidNumber);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidNumber);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = &self.input[start..self.pos];
        if !is_float {
            // Mirror serde_json's number domains: negatives are i64,
            // non-negatives are u64, anything beyond becomes a float.
            if text.starts_with('-') {
                if let Ok(int) = text.parse::<i64>() {
                    return Ok(Json::Int(int));
                }
            } else if let Ok(uint) = text.parse::<u64>() {
                return Ok(Json::UInt(uint));
            }
        }
        let float = text.parse::<f64>().map_err(|_| JsonError::InvalidNumber)?;
        if !float.is_finite() {
            return Err(JsonError::InvalidNumber);
        }
        Ok(Json::Float(float))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_shapes_the_shell_and_envelopes_need() {
        assert_eq!(Json::parse("null"), Ok(Json::Null));
        assert_eq!(Json::parse(" true "), Ok(Json::Bool(true)));
        assert_eq!(Json::parse("-12"), Ok(Json::Int(-12)));
        assert_eq!(Json::parse("12"), Ok(Json::UInt(12)));
        assert_eq!(
            Json::parse(r#"{"a":"x","b":[1,2.5,null]}"#),
            Ok(Json::Object(vec![
                ("a".into(), Json::Str("x".into())),
                (
                    "b".into(),
                    Json::Array(vec![Json::UInt(1), Json::Float(2.5), Json::Null])
                ),
            ]))
        );
    }

    #[test]
    fn rejects_duplicate_keys_undeclared_shapes_and_trailing_content() {
        assert_eq!(
            Json::parse(r#"{"a":1,"a":2}"#),
            Err(JsonError::DuplicateKey("a".into()))
        );
        assert_eq!(
            Json::parse("[1,2] trailing"),
            Err(JsonError::TrailingContent)
        );
        assert_eq!(Json::parse("\"bare\""), Ok(Json::Str("bare".into())));
        assert!(Json::parse("{").is_err());
        assert!(Json::parse("{\"a\"}").is_err());
    }

    #[test]
    fn rejects_unescaped_control_characters_and_lone_surrogates() {
        assert_eq!(
            Json::parse("\"a\u{0001}b\""),
            Err(JsonError::ControlCharacter)
        );
        assert_eq!(Json::parse("\"\\ud800\""), Err(JsonError::LoneSurrogate));
        // A complete surrogate pair is accepted and recombined.
        assert_eq!(
            Json::parse("\"\\ud83d\\ude00\""),
            Ok(Json::Str("\u{1F600}".into()))
        );
    }

    #[test]
    fn writer_round_trips_through_the_parser() {
        let value = Json::Object(vec![
            ("auth".into(), Json::Str("t/\"x\"\n".into())),
            (
                "params".into(),
                Json::Object(vec![("n".into(), Json::Int(-3))]),
            ),
        ]);
        let text = value.to_json_string();
        assert_eq!(Json::parse(&text), Ok(value));
        // serde_json-compatible escaping of the control characters.
        assert_eq!(
            Json::Str("t/\"x\"\n".into()).to_json_string(),
            "\"t/\\\"x\\\"\\n\""
        );
    }

    #[test]
    fn float_writer_keeps_integral_floats_distinguishable() {
        assert_eq!(Json::Float(1.0).to_json_string(), "1.0");
        assert_eq!(Json::Float(0.25).to_json_string(), "0.25");
        assert_eq!(Json::Float(f64::NAN).to_json_string(), "null");
    }

    #[test]
    fn nesting_depth_is_bounded_at_127_levels() {
        // The real boundary: 127 levels parse, 128 or more are rejected with
        // the plain invalid-syntax error (SEC review MAJOR-1 — a deep frame
        // must never recurse into a stack overflow on the daemon thread).
        let nested = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        assert!(
            Json::parse(&nested(127)).is_ok(),
            "127 levels of nesting must parse"
        );
        assert_eq!(Json::parse(&nested(128)), Err(JsonError::InvalidSyntax));
        assert_eq!(Json::parse(&nested(200)), Err(JsonError::InvalidSyntax));

        // Objects count toward the same depth budget.
        let object_nesting =
            |levels: usize| format!("{}null{}", "{\"a\":".repeat(levels), "}".repeat(levels));
        assert!(
            Json::parse(&object_nesting(127)).is_ok(),
            "127 levels of object nesting must parse"
        );
        assert_eq!(
            Json::parse(&object_nesting(128)),
            Err(JsonError::InvalidSyntax)
        );
    }

    #[test]
    fn wide_objects_with_many_unique_keys_parse_in_linear_time() {
        // 4_000 unique keys: fine (and fast now that duplicate detection is
        // hash-based instead of an O(n²) scan).
        let text: String = (0..4_000)
            .map(|index| format!(r#""key{index}":{index},"#))
            .collect();
        let text = format!("{{{text}\"last\":true}}");
        let value = Json::parse(&text).expect("wide object");
        assert_eq!(value.get("key3999").and_then(Json::as_u64), Some(3999));
    }
}
