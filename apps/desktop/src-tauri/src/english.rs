//! Tests of bilingualism: every message and every text of the views has an English counterpart.
use hexel_core::english;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn sources(dir: &Path, kind: &str, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, kind, out);
        } else if path.extension().is_some_and(|e| e.to_str().is_some_and(|e| kind.contains(e))) {
            let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            out.push((path, text));
        }
    }
}
/// The text from the opening quotation mark to the next one.
fn literal(code: &str, quote: char) -> Option<(&str, &str)> {
    let code = code.trim_start().strip_prefix(quote)?;
    let mut skip = false;
    let end = code.char_indices().find(|(_, c)| {
        let stop = *c == quote && !skip;
        skip = *c == '\\' && !skip;
        stop
    })?;
    Some((&code[..end.0], &code[end.0 + 1..]))
}
/// The commands return errors in Finnish. The user interface shows them in English from the shared list.
#[test]
fn every_error_message_has_an_english_version() {
    let mut files = vec![];
    for dir in ["crates", "workers", "apps/desktop/src-tauri/src"] {
        sources(&root().join(dir), "rs", &mut files);
    }
    let (mut missing, mut seen) = (vec![], 0);
    for (path, text) in files {
        // Tests, the test service and an outdated build directory are not shown to the user.
        if path.components().any(|c| ["target", "tests", "fixture.rs", "language.rs", "english.rs"].iter().any(|v| c.as_os_str() == *v)) {
            continue;
        }
        let code = text.split("\n#[cfg(test)]\n").next().unwrap();
        for mark in ["Err(", "ok_or(", "|_| ", "|| ", "Err(format!(", "|e| format!("] {
            for part in code.split(mark).skip(1) {
                let Some((said, _)) = literal(part, '"') else { continue };
                let finnish = said.contains(['ä', 'ö']) || said.starts_with(|c: char| c.is_uppercase()) && !["Offline", "TLS"].contains(&said);
                if !finnish {
                    continue;
                }
                seen += 1;
                // The gaps are marked {} in the list, whether or not the variable has a name.
                let mut key = String::new();
                let mut inside = false;
                for c in said.chars() {
                    inside = c == '{' || inside && c != '}';
                    if !inside || c == '{' {
                        key.push(c);
                    }
                }
                if english(&key) == key {
                    missing.push(format!("{}: {said}", path.file_name().unwrap().to_string_lossy()));
                }
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
    assert!(seen > 80, "{seen}");
}
/// The lists of the settings come from the tools in Finnish.
#[test]
fn every_listed_tool_has_an_english_version() {
    let lists = [
        hexel_tools::science::capabilities(),
        hexel_tools::data::capabilities(),
        hexel_experiments::capabilities(),
        hexel_tools::mcp::extension_capabilities(),
    ];
    let mut seen = 0;
    for item in lists.iter().flatten() {
        for field in ["label", "purpose", "reason", "status_reason", "limitations"] {
            let said = item[field].as_str().unwrap_or("");
            assert!(!english(said).contains(['ä', 'ö']), "{said}");
            // The names are the same in both languages, the explanations are not.
            assert!(field == "label" || said.is_empty() || english(said) != said, "{said}");
            seen += 1;
        }
    }
    assert!(seen > 100, "{seen}");
}
/// In the views a Finnish text is always paired with an English one: t('…','…').
#[test]
fn every_view_text_is_in_both_languages() {
    let mut files = vec![];
    sources(&root().join("apps/desktop/src"), "tsx", &mut files);
    let mut pairs = 0;
    for (path, text) in files {
        // An error of the backend is always shown through the told() function, which is in the file lang.ts. Cancelling the choice of folder is only recognised.
        assert!(path.ends_with("lang.ts") || !text.replace("String(e).includes(", "").contains("String(e)"), "{}", path.display());
        let mut rest = String::new();
        let mut code = text.as_str();
        while let Some(at) = code.find("t('") {
            let call = &code[at + 2..];
            let pair = literal(call, '\'').and_then(|(fi, after)| Some((fi, literal(after.strip_prefix(',')?, '\'')?)));
            // Only an independent t(…), not for example format('…').
            let whole = !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
            let Some((fi, (en, after))) = pair.filter(|_| whole) else {
                rest.push_str(&code[..at + 3]);
                code = &code[at + 3..];
                continue;
            };
            assert!(!en.trim().is_empty() && !en.contains(['ä', 'ö']), "{fi}: {en}");
            rest.push_str(&code[..at]);
            pairs += 1;
            code = after;
        }
        rest.push_str(code);
        for line in rest.lines() {
            let line = line.trim();
            // Explanations, stored values, the headings of the report and the language's own name.
            let known = ["//", "/**", "* ", "{/*"].iter().any(|v| line.starts_with(v))
                || line.contains("sources=[")
                || line.contains("'Käsin annettu'")
                || line.contains("opening:Record")
                || line.replace("'kyllä'", "").replace("/* Mukana", "// Mukana").split("//").next().is_some_and(|v| !v.contains(['ä', 'ö']));
            assert!(known, "{}: {line}", path.display());
        }
    }
    assert!(pairs > 350, "{pairs}");
}
