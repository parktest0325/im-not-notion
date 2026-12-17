//! B46, B48, B53. Only parse the leading metadata, leaving the Markdown source intact.
use serde_json::Value;

pub fn parse(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    if text.starts_with('{') {
        serde_json::Deserializer::from_str(text)
            .into_iter::<Value>()
            .next()
            .and_then(Result::ok)
    } else {
        let mut lines = text.lines();
        let Some(marker @ ("---" | "+++")) = lines.next().map(str::trim_end) else {
            return None;
        };
        let mut header = String::new();
        loop {
            match lines.next() {
                Some(line) if line.trim_end() == marker => break,
                Some(line) => {
                    header.push_str(line);
                    header.push('\n');
                }
                None => return None,
            }
        }
        if marker == "---" {
            serde_yaml_ng::from_str::<Value>(&header).ok()
        } else {
            let mut table = toml::from_str::<toml::Table>(&header).ok()?;
            // Use TOML's public Datetime type for unquoted dates.
            if let Some(toml::Value::Datetime(date)) = table.get("date") {
                table.insert("date".into(), toml::Value::String(date.to_string()));
            }
            serde_json::to_value(table).ok()
        }
    }
}

// B69. Only the editor asks for these values. They never decide web access.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Publication {
    #[default]
    Draft,
    Public,
    Private,
    Unknown,
}

// B79. Read both independent flags in the same bounded pass. No title, hash or body in the reply.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PostState {
    pub visibility: Publication,
    pub protected: bool,
    // B83. Older agents only sent protected. Missing on open posts and old responses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub individual: Option<bool>,
}

impl PostState {
    pub const UNKNOWN: Self = Self {
        visibility: Publication::Unknown,
        protected: false,
        individual: None,
    };
}

pub fn publication(input: impl std::io::Read) -> Publication {
    post_state(input).visibility
}

pub fn post_state(input: impl std::io::Read) -> PostState {
    use std::io::{BufRead, BufReader};
    let mut lines = BufReader::with_capacity(2048, input.take(256 * 1024)).lines();
    let Some(Ok(first)) = lines.next() else {
        return PostState::UNKNOWN;
    };
    if first.trim_start_matches('\u{feff}').trim_end() != "---" {
        return PostState::UNKNOWN;
    }
    let mut header = String::new();
    for line in &mut lines {
        let Ok(line) = line else {
            return PostState::UNKNOWN;
        };
        if line.trim_end() == "---" {
            let Ok(value) = serde_yaml_ng::from_str::<Value>(&header) else {
                return PostState::UNKNOWN;
            };
            let visibility = match value.get("visibility") {
                Some(v) => match v.as_str() {
                    Some("private") => Publication::Private,
                    Some("public") => Publication::Public,
                    Some("draft") => Publication::Draft,
                    _ => Publication::Unknown,
                },
                None if value.is_object() => Publication::Draft,
                None => Publication::Unknown,
            };
            // B83. The per-post hash wins even when the shared flag is also set.
            let individual = value
                .get("password_hash")
                .and_then(Value::as_str)
                .is_some_and(|hash| hash.starts_with("$argon2id$"));
            let protected =
                individual || value.get("protected").and_then(Value::as_bool) == Some(true);
            return PostState {
                visibility,
                protected,
                individual: protected.then_some(individual),
            };
        }
        header.push_str(&line);
        header.push('\n');
    }
    PostState::UNKNOWN
}

#[test]
fn b79_protection_is_independent_of_visibility_and_only_uses_the_header() {
    // B83. None on open posts. The shared flag alone is never an individual lock.
    for (line, protected, individual) in [
        ("protected: true", true, Some(false)),
        ("protected: false", false, None),
        ("password_hash: '$argon2id$fixture'", true, Some(true)),
        (
            "protected: false\npassword_hash: '$argon2id$fixture'",
            true,
            Some(true),
        ),
        (
            "protected: true\npassword_hash: '$argon2id$fixture'",
            true,
            Some(true),
        ),
        ("title: example", false, None),
    ] {
        let text = format!(
            "\u{feff}---\r\nvisibility: private\r\n{line}\r\n---\r\nprotected: true\r\n{}",
            "x".repeat(300000)
        );
        let mut input = std::io::Cursor::new(text.as_bytes());
        let state = post_state(&mut input);
        assert_eq!(state.visibility, Publication::Private);
        assert_eq!(state.protected, protected);
        assert_eq!(state.individual, individual);
        assert!(input.position() <= 2048);
        assert!(!serde_json::to_string(&state).unwrap().contains("fixture"));
    }
}

#[test]
fn b69_publication_uses_only_the_first_yaml_header() {
    use Publication::*;
    let text = format!(
        "---\r\ntitle: x\r\nvisibility: 'private' # hidden\r\n---\r\n{}",
        "x".repeat(200000)
    );
    let mut input = std::io::Cursor::new(text.as_bytes());
    assert_eq!(publication(&mut input), Private);
    assert!(input.position() <= 2048);
    assert_eq!(
        publication(&b"---\ntitle: x\n---\nvisibility: public\n"[..]),
        Draft
    );
    assert_eq!(publication(&b"---\nvisibility: public\n---\n"[..]), Public);
    assert_eq!(publication(&b"---\nvisibility: private\n"[..]), Unknown);
    assert_eq!(
        publication(&b"---\nvisibility: invalid\n---\n"[..]),
        Unknown
    );
}

// B53. Section ordering reads only front matter. A malformed or missing header
// leaves the entry visible with the same defaults as an unweighted, undated post.
pub fn ordering(
    mut input: impl std::io::BufRead,
) -> std::io::Result<(Option<i32>, Option<String>)> {
    let mut first = String::new();
    input.read_line(&mut first)?;
    let marker = first.trim_start_matches('\u{feff}').trim_end();
    let value = if matches!(marker, "---" | "+++") {
        let mut header = first.clone();
        loop {
            let at = header.len();
            if input.read_line(&mut header)? == 0 {
                return Ok((None, None));
            }
            if header[at..].trim_end() == marker {
                break;
            }
        }
        parse(&header)
    } else if marker.starts_with('{') {
        use std::io::Read;
        serde_json::Deserializer::from_reader(
            first.trim_start_matches('\u{feff}').as_bytes().chain(input),
        )
        .into_iter::<Value>()
        .next()
        .and_then(Result::ok)
    } else {
        None
    };
    let Some(value) = value else {
        return Ok((None, None));
    };
    let weight = value.get("weight").and_then(|w| {
        w.as_i64()
            .and_then(|i| i32::try_from(i).ok())
            .or_else(|| w.as_str()?.trim().parse().ok())
    });
    let date = value
        .get("date")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Ok((weight, date))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b53_tree_reads_only_the_sorting_fields() {
        for header in [
            "---\r\nweight: 3\r\ndate: 2025-07-11\r\n---",
            "\u{feff}+++\nweight = 3\ndate = 2025-07-11\n+++",
            "{\n\"weight\":3,\"date\":\"2025-07-11\"}",
        ] {
            let body = format!("{header}\nweight: 1\ndate: 2026-06-01\n");
            assert_eq!(
                ordering(body.as_bytes()).unwrap(),
                (Some(3), Some("2025-07-11".into()))
            );
        }
        for body in ["weight: 1", "---\nweight: 2", "+++\nwrong\n+++\n", ""] {
            assert_eq!(ordering(body.as_bytes()).unwrap(), (None, None));
        }
    }
}
