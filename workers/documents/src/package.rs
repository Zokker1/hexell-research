use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
fn text(n: roxmltree::Node) -> String {
    n.descendants()
        .filter(|v| v.is_text())
        .filter_map(|v| v.text())
        .collect::<String>()
        .trim()
        .to_owned()
}
pub fn read(kind: &str, data: &[u8]) -> Result<Vec<Value>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    if zip.len() > 5000 {
        return Err("too many entries".into());
    }
    let mut files = BTreeMap::new();
    let mut size = 0u64;
    let mut names = BTreeSet::new();
    for i in 0..zip.len() {
        let f = zip.by_index(i)?;
        let path = f.name().to_owned();
        if f.enclosed_name().is_none()
            || f.is_symlink()
            || path.contains(['\\', ':'])
            || path.split('/').any(|p| p == "..")
            || !names.insert(path.to_lowercase())
        {
            return Err("path".into());
        }
        if f.is_dir() {
            continue;
        }
        if path.to_lowercase().ends_with(".bin") || path.contains("externalLinks/") {
            return Err("active".into());
        }
        size = size.checked_add(f.size()).ok_or("size")?;
        if size > 64 << 20 || f.size() > 16 << 20 {
            return Err("size".into());
        }
        if !path.ends_with(".xml")
            && !path.ends_with(".rels")
            && !path.ends_with(".xhtml")
            && !path.ends_with(".html")
            && path != "mimetype"
        {
            continue;
        }
        let mut body = String::new();
        let expected = f.size();
        f.take(expected + 1).read_to_string(&mut body)?;
        if body.len() as u64 != expected {
            return Err("length".into());
        }
        if path.ends_with(".rels") {
            let doc = roxmltree::Document::parse(&body)?;
            for rel in doc.descendants().filter(|n| n.is_element()) {
                if rel
                    .attribute("TargetMode")
                    .is_some_and(|s| s.eq_ignore_ascii_case("external"))
                    || rel
                        .attribute("Target")
                        .is_some_and(|s| s.contains(':') || s.starts_with("//"))
                {
                    return Err("external".into());
                }
            }
        }
        files.insert(path, body);
    }
    if kind == "epub" {
        if files.get("mimetype").map(|s| s.as_str()) != Some("application/epub+zip")
            || !files.contains_key("META-INF/container.xml")
        {
            return Err("epub".into());
        }
    } else if !files.contains_key("[Content_Types].xml") {
        return Err("package".into());
    }
    let mut strings = vec![];
    let mut out = vec![];
    if let Some(ss) = files.get("xl/sharedStrings.xml") {
        let doc = roxmltree::Document::parse(ss)?;
        strings.extend(doc.descendants().filter(|n| n.has_tag_name("si")).map(text));
    }
    for (path, body) in files {
        let selected = match kind {
            "docx" => path == "word/document.xml" || path == "word/footnotes.xml",
            "xlsx" => path.starts_with("xl/worksheets/sheet") && path.ends_with(".xml"),
            "pptx" => path.starts_with("ppt/slides/slide") && path.ends_with(".xml"),
            "epub" => path.ends_with(".xhtml") || path.ends_with(".html"),
            _ => false,
        };
        if !selected {
            continue;
        }
        let doc = roxmltree::Document::parse(&body)?;
        if doc.descendants().any(|n| {
            n.is_element() && matches!(n.tag_name().name(), "script" | "object" | "iframe")
        }) {
            return Err("active".into());
        }
        for (i, n) in doc
            .descendants()
            .filter(|n| n.has_tag_name(if kind == "xlsx" { "c" } else { "p" }))
            .enumerate()
        {
            let mut value = text(n);
            let mut at = format!("{} ¶{}", path, i + 1);
            let mut label = if n
                .ancestors()
                .any(|a| a.has_tag_name("tc") || a.has_tag_name("td"))
            {
                "table"
            } else if path.contains("footnotes") {
                "footnote"
            } else {
                "text"
            };
            if kind == "xlsx" {
                label = "table";
                at = format!("{} {}", path, n.attribute("r").ok_or("cell")?);
                if let Some(v) = n.children().find(|x| x.has_tag_name("v")) {
                    value = text(v)
                }
                if n.attribute("t") == Some("s") {
                    value = strings.get(value.parse::<usize>()?).ok_or("index")?.clone()
                }
            }
            if !value.is_empty() {
                out.push(json!({"at":at,"text":value,"kind":label}))
            }
        }
    }
    Ok(out)
}
