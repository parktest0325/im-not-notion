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

pub fn publication(input: impl std::io::Read) -> Publication {
    use std::io::{BufRead, BufReader};
    let mut lines = BufReader::with_capacity(2048, input.take(256 * 1024)).lines();
    let Some(Ok(first)) = lines.next() else {
        return Publication::Unknown;
    };
    if first.trim_start_matches('\u{feff}').trim_end() != "---" {
        return Publication::Unknown;
    }
    let mut header = String::new();
    for line in &mut lines {
        let Ok(line) = line else {
            return Publication::Unknown;
        };
        if line.trim_end() == "---" {
            let Ok(value) = serde_yaml_ng::from_str::<Value>(&header) else {
                return Publication::Unknown;
            };
            return match value.get("visibility") {
                Some(v) => match v.as_str() {
                    Some("private") => Publication::Private,
                    Some("public") => Publication::Public,
                    Some("draft") => Publication::Draft,
                    _ => Publication::Unknown,
                },
                None if value.is_object() => Publication::Draft,
                None => Publication::Unknown,
            };
        }
        header.push_str(&line);
        header.push('\n');
    }
    Publication::Unknown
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
