//! CMS-08, B43. Keep filesystem paths separate from Markdown destinations.
use super::store::validate;
use anyhow::Result;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
use std::{collections::BTreeSet, ops::Range, sync::OnceLock};

pub fn encode_path(name: &str) -> String {
    const PATH: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'/');
    utf8_percent_encode(name, PATH).to_string()
}

pub fn decode_path(raw: &str) -> Result<String> {
    let name = percent_decode_str(raw).decode_utf8()?;
    validate(&name)?;
    Ok(name.into_owned())
}

// B58. Preserve the literal query and layout fragment when changing only the path.
pub fn local_ref(url: &str) -> Option<(String, &str)> {
    let (raw, suffix) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
    let raw = raw
        .strip_prefix('/')
        .or_else(|| raw.strip_prefix("./"))
        .unwrap_or(raw);
    Some((decode_path(raw).ok()?, suffix))
}

#[derive(Clone, Copy, PartialEq)]
enum Targets {
    // Moving an adjacent directory also affects ordinary links to files in that directory.
    Adjacent,
    // The registered Hugo service synchronizes only images, including HTML img tags.
    HugoImages,
}

type Spans = BTreeSet<(usize, usize)>;

// Use the parser for structure and edit just the original destination bytes. Do not
// serialize the AST: that would change code examples, line endings, titles and widths.
fn destination(spans: &mut Spans, body: &str, range: Range<usize>, mark: &str, url: &str) {
    if url.is_empty() {
        return;
    }
    let raw = &body[range.clone()];
    for (pos, _) in raw.match_indices(mark) {
        let start = raw[pos + mark.len()..].trim_start();
        let start = start.strip_prefix('<').unwrap_or(start);
        if let Some(rest) = start.strip_prefix(url) {
            if rest.is_empty()
                || rest.starts_with(['>', ')'])
                || rest.starts_with(char::is_whitespace)
            {
                let offset = range.end - start.len();
                spans.insert((offset, offset + url.len()));
                return;
            }
        }
    }
}

fn html_images(spans: &mut Spans, body: &str, range: Range<usize>) {
    static IMG: OnceLock<regex::Regex> = OnceLock::new();
    let img = IMG.get_or_init(|| {
        regex::Regex::new(r#"(?i)<img\b[^>]*?\ssrc\s*=\s*["']([^"']+)["']"#).unwrap()
    });
    for cap in img.captures_iter(&body[range.clone()]) {
        let src = cap.get(1).unwrap();
        spans.insert((range.start + src.start(), range.start + src.end()));
    }
}

fn destinations(body: &str, targets: Targets) -> Spans {
    let parser = Parser::new_ext(
        body,
        Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
            | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
            | Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES,
    );
    let mut spans = Spans::new();
    if targets == Targets::Adjacent {
        for (_, def) in parser.reference_definitions().iter() {
            destination(&mut spans, body, def.span.clone(), "]:", &def.dest);
        }
    }
    let mut events = parser.into_offset_iter();
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Image {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) => {
                destination(&mut spans, body, range, "](", &dest_url);
            }
            Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) if targets == Targets::Adjacent => {
                destination(&mut spans, body, range, "](", &dest_url);
            }
            Event::Start(Tag::Image { id, .. }) if targets == Targets::HugoImages => {
                if let Some(def) = events.reference_definitions().get(&id) {
                    destination(&mut spans, body, def.span.clone(), "]:", &def.dest);
                }
            }
            Event::Html(_) | Event::InlineHtml(_) if targets == Targets::HugoImages => {
                html_images(&mut spans, body, range);
            }
            _ => {}
        }
    }
    spans
}

fn rewrite(
    text: &str,
    targets: Targets,
    mut replace: impl FnMut(&str) -> Option<String>,
) -> String {
    let body = text.trim_start_matches('\u{feff}');
    let mut result = String::with_capacity(text.len());
    result.push_str(&text[..text.len() - body.len()]);
    let mut cursor = 0;
    for (start, end) in destinations(body, targets) {
        if start < cursor {
            continue;
        }
        if let Some(next) = replace(&body[start..end]) {
            result.push_str(&body[cursor..start]);
            result.push_str(&next);
            cursor = end;
        }
    }
    result.push_str(&body[cursor..]);
    result
}

// B53. Return the exact original byte spans so distant link edits stay independent.
pub fn image_spans(text: &str) -> impl Iterator<Item = Range<usize>> {
    let body = text.trim_start_matches('\u{feff}');
    let bom = text.len() - body.len();
    destinations(body, Targets::HugoImages)
        .into_iter()
        .map(move |(start, end)| start + bom..end + bom)
}

// B88. A download link or a Markdown reference can still own the file after
// one image was removed. The Markdown parser skips code and front matter.
pub(super) fn adjacent_links(text: &str) -> impl Iterator<Item = &str> {
    let body = text.trim_start_matches('\u{feff}');
    destinations(body, Targets::Adjacent)
        .into_iter()
        .map(move |(start, end)| &body[start..end])
}

pub fn rewrite_images(text: &str, replace: impl FnMut(&str) -> Option<String>) -> String {
    rewrite(text, Targets::HugoImages, replace)
}

pub(super) fn change_links(text: &str, old: &str, new: &str) -> String {
    if old == new {
        return text.to_owned();
    }
    let next = encode_path(new);
    rewrite(text, Targets::Adjacent, |url| {
        let (prefix, relative) = url.strip_prefix("./").map_or(("", url), |s| ("./", s));
        let (folder, file) = relative.split_once('/')?;
        (percent_decode_str(folder).decode_utf8().ok()? == old)
            .then(|| format!("{prefix}{next}/{file}"))
    })
}
