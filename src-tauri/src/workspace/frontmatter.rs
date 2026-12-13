//! B46, B48. Only parse the leading metadata, leaving the Markdown source intact.
use serde_json::Value;

pub(super) fn parse(text: &str) -> Option<Value> {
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
            toml::from_str::<Value>(&header).ok()
        }
    }
}
