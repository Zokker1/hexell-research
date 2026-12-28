//! The structure of the report's Markdown for the exports: the blocks and the formatting within a line.
use hexel_core::Lang;

pub enum Block {
    Heading(usize, String),
    /// The level of indentation and the text.
    Item(usize, String),
    Numbered(usize, String),
    Row(Vec<String>),
    /// The file name of a picture attached to the report. The next line of text is the caption.
    Picture(String),
    /// The lines of a code block with their indentations. No markup is interpreted in them.
    Code(Vec<String>),
    Text(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Url(String),
    /// The reference [n] to the list of sources.
    Source(usize),
    /// A row of the table of contents to the chapter that has this heading.
    Chapter(String),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub link: Option<Link>,
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut out = vec![];
    let lines: Vec<&str> = text.lines().collect();
    let mut at = 0;
    while let Some(raw) = lines.get(at) {
        let line = raw.trim();
        at += 1;
        if line.is_empty() {
            continue;
        }
        if let Some(mark) = fence(line) {
            // An unclosed block must not swallow the rest of the report: then only the opening line is left out.
            if let Some(len) = lines[at..].iter().position(|l| closes(l, mark)) {
                out.push(Block::Code(lines[at..at + len].iter().map(|l| l.trim_end().to_string()).collect()));
                at += len + 1;
            }
            continue;
        }
        let depth = ((raw.len() - raw.trim_start().len()) / 2).min(3);
        let level = line.bytes().take_while(|b| *b == b'#').count();
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=6).contains(&level) && line[level..].starts_with(' ') {
            out.push(Block::Heading(level, line[level..].trim().into()));
        } else if line.len() >= 3 && ["-", "*", "_"].iter().any(|c| line.replace(c, "").is_empty()) {
            continue; // A separator line
        } else if let Some(name) = picture(line) {
            out.push(Block::Picture(name.into()));
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            out.push(Block::Item(depth, item.trim().into()));
        } else if (1..=4).contains(&digits) && line[digits..].starts_with(". ") {
            out.push(Block::Numbered(line[..digits].parse().unwrap_or(0), line[digits + 2..].trim().into()));
        } else if line.starts_with('|') && line.ends_with('|') && line.len() > 2 {
            if line.bytes().all(|b| b"|-: ".contains(&b)) {
                continue;
            }
            out.push(Block::Row(line[1..line.len() - 1].split('|').map(|c| c.trim().to_string()).collect()));
        } else {
            out.push(Block::Text(line.strip_prefix("> ").unwrap_or(line).into()));
        }
    }
    out
}

/// The number of marks on the opening line of a code block.
fn fence(line: &str) -> Option<usize> {
    let n = line.bytes().take_while(|b| *b == b'`').count();
    (n >= 3 && !line[n..].contains('`')).then_some(n)
}
fn closes(line: &str, mark: usize) -> bool {
    let line = line.trim();
    line.len() >= mark && line.bytes().all(|b| b == b'`')
}
/// Only a picture that points to the report's own picture folder is recognised. A picture from the network is never loaded.
fn picture(line: &str) -> Option<&str> {
    let (_, at) = line.strip_prefix("![")?.split_once("](")?;
    let (folder, name) = at.strip_suffix(')')?.split_once('/')?;
    [Lang::Fi, Lang::En].iter().any(|l| crate::picture::folder(*l) == folder).then_some(name)
}
fn url_end(s: &str) -> usize {
    let end = s.find(|c: char| c.is_whitespace() || "<>\"|".contains(c)).unwrap_or(s.len());
    s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '*']).len()
}
/// Resolves the bold, italics, links and source references of a line. Any other markup is kept as text.
pub fn spans(line: &str) -> Vec<Span> {
    let line = line.replace("&lt;br>", " ").replace("&lt;br/>", " ").replace("<br>", " ");
    let mut out: Vec<Span> = vec![];
    let (mut bold, mut italic) = (false, false);
    let mut cur = String::new();
    let mut rest = line.as_str();
    fn flush(out: &mut Vec<Span>, cur: &mut String, bold: bool, italic: bool) {
        if !cur.is_empty() {
            out.push(Span { text: std::mem::take(cur), bold, italic, link: None });
        }
    }
    while let Some(ch) = rest.chars().next() {
        let after = &rest[ch.len_utf8()..];
        let mut link = None;
        if ch == '\\' && after.starts_with(|c: char| c.is_ascii_punctuation()) {
            cur.push_str(&after[..1]);
            rest = &after[1..];
            continue;
        }
        if let Some((code, plain)) = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&')].iter().find(|(c, _)| rest.starts_with(c)) {
            cur.push(*plain);
            rest = &rest[code.len()..];
            continue;
        }
        if rest.starts_with("**") && (bold || rest[2..].contains("**")) {
            flush(&mut out, &mut cur, bold, italic);
            bold = !bold;
            rest = &rest[2..];
            continue;
        }
        if ch == '*'
            && (italic && !cur.ends_with(' ')
                || !italic && after.contains('*') && after.starts_with(|c: char| !c.is_whitespace() && c != '*'))
        {
            flush(&mut out, &mut cur, bold, italic);
            italic = !italic;
            rest = after;
            continue;
        }
        if ch == '`' {
            rest = after;
            continue;
        }
        if ch == '<' && after.starts_with("https://") {
            if let Some(end) = after.find('>') {
                link = Some((after[..end].to_string(), Link::Url(after[..end].into()), &after[end + 1..]));
            }
        } else if rest.starts_with("https://") {
            let end = url_end(rest);
            link = Some((rest[..end].to_string(), Link::Url(rest[..end].into()), &rest[end..]));
        } else if ch == '[' {
            if let Some(end) = after.find(']') {
                let (label, tail) = (&after[..end], &after[end + 1..]);
                if let Some(n) = label.parse().ok().filter(|_| label.len() <= 4 && label.bytes().all(|b| b.is_ascii_digit())) {
                    link = Some((format!("[{label}]"), Link::Source(n), tail));
                } else if tail.starts_with("(https://") {
                    if let Some(close) = tail.find(')') {
                        link = Some((label.replace("**", ""), Link::Url(tail[1..close].into()), &tail[close + 1..]));
                    }
                }
            }
        }
        if let Some((text, target, tail)) = link {
            flush(&mut out, &mut cur, bold, italic);
            out.push(Span { text, bold, italic, link: Some(target) });
            rest = tail;
        } else {
            cur.push(ch);
            rest = after;
        }
    }
    flush(&mut out, &mut cur, bold, italic);
    out
}
/// The text as such, without interpreting Markdown.
pub fn raw(text: &str) -> Vec<Span> {
    vec![Span { text: text.into(), ..Default::default() }]
}
pub fn plain(line: &str) -> String {
    spans(line).into_iter().map(|s| s.text).collect()
}

/// A short title when there is none given by the model: the question as such or its beginning.
pub fn short_title(objective: &str) -> String {
    let all = objective.split_whitespace().collect::<Vec<_>>().join(" ");
    if all.chars().count() <= 90 {
        return all;
    }
    let head: String = all.chars().take(90).collect();
    if let Some((i, _)) = head.char_indices().filter(|(i, c)| *i >= 25 && ".,;:?!".contains(*c)).last() {
        return head[..i + usize::from(head[i..].starts_with('?'))].into();
    }
    let cut = head.rfind(' ').unwrap_or(head.len());
    format!("{}…", &head[..cut])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline() {
        let s = spans("Uni **on *tärkeä*** [12] ja 5 * 3, [ohje](https://a.example/x) sekä <https://b.example/y>. &lt;b>");
        let text: String = s.iter().map(|v| v.text.as_str()).collect();
        assert_eq!(text, "Uni on tärkeä [12] ja 5 * 3, ohje sekä https://b.example/y. <b>");
        assert!(s.iter().any(|v| v.text == "tärkeä" && v.bold && v.italic));
        assert!(s.iter().any(|v| v.link == Some(Link::Source(12))));
        assert!(s.iter().any(|v| v.text == "ohje" && v.link == Some(Link::Url("https://a.example/x".into()))));
        assert_eq!(plain("[javascript:x](javascript:x) **auki"), "[javascript:x](javascript:x) **auki");
    }
    #[test]
    fn code_keeps_its_lines_and_never_swallows_the_report() {
        let text = "Alku\n```python\ndef f(x):\n\n    return x[1] * 2  # **ei** lihavoida\n## ei otsikko\n```\n## Otsikko\n- a";
        let b = blocks(text);
        assert!(matches!(&b[1], Block::Code(v) if v[..] == ["def f(x):", "", "    return x[1] * 2  # **ei** lihavoida", "## ei otsikko"]));
        assert!(b.len() == 4 && matches!(&b[2], Block::Heading(2, t) if t == "Otsikko"));
        // A longer fence may contain a shorter one, and an unclosed fence is left out.
        assert!(matches!(&blocks("````\n```\n````")[..], [Block::Code(v)] if v[..] == ["```"]));
        assert!(matches!(&blocks("```\n## Otsikko\nTeksti")[..], [Block::Heading(..), Block::Text(_)]));
    }
    #[test]
    fn titles() {
        assert_eq!(short_title("Kävijät 2025"), "Kävijät 2025");
        let long = "Tutki biohakkerin protokollaa nimeltä Blueprint, mitä kaikkea se sisältää ja koosta siitä sitten sellainen PDF-tiedosto";
        assert_eq!(short_title(long), "Tutki biohakkerin protokollaa nimeltä Blueprint");
        assert!(short_title(&"pitkäsana ".repeat(30)).ends_with("pitkäsana…"));
        assert!(short_title(&"ä".repeat(300)).chars().count() <= 91);
    }
}
