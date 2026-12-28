use hexel_documents::Selected;
use std::path::Path;
#[test]
fn boundary() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("data.txt");
    std::fs::write(&p, "first").unwrap();
    let f = Selected::capture(&p).unwrap();
    std::fs::write(&p, "second").unwrap();
    let v = f
        .parse(Path::new(env!("CARGO_BIN_EXE_hexel-reader")))
        .unwrap();
    assert_eq!(v["document"]["regions"][0]["text"], "first");
    println!("{v}");
    let hash = v["version"].as_str().unwrap();
    assert!(hexel_documents::permitted(&v, hash, 0, false).is_err());
    assert!(hexel_documents::permitted(&v, "other", 0, true).is_err());
    assert_eq!(
        hexel_documents::permitted(&v, hash, 0, true).unwrap().1,
        "first"
    );
}
#[test]
#[ignore = "acceptance fixture"]
fn formats() {
    for (file, locator, value) in [
        ("sample.txt", "rivi 1", "Teksti"),
        ("sample.md", "rivi 1", "Otsikko"),
        ("sample.csv", "R2C2", "55"),
        ("sample.json", "$", "55"),
        ("sample.docx", "document.xml", "Teksti"),
        ("sample.pptx", "slide1.xml", "Teksti"),
        ("sample.xlsx", "A1", "55"),
        ("sample.epub", "page.xhtml", "Teksti"),
        ("scan.jpg", "kuva 1", "2025"),
        ("scan.png", "kuva 1", "2025"),
    ] {
        let result = read(file).unwrap();
        let rows = result["document"]["regions"].as_array().unwrap();
        assert!(
            rows.iter()
                .any(|r| r["at"].as_str().unwrap().contains(locator)
                    && r["text"].as_str().unwrap().contains(value)),
            "{file} {rows:?}"
        );
        assert!(read(&format!("bad.{}", file.split('.').last().unwrap())).is_err());
        println!("{file} {locator} {value} OK and damaged rejected");
    }
    assert!(read("bad.pdf").is_err());
}
#[test]
#[ignore = "acceptance fixture"]
fn isolation() {
    boundary();
    for file in ["outside.docx", "huge.docx", "link.docx"] {
        assert!(read(file).is_err());
        println!("Rejected {file}")
    }
}
fn read(name: &str) -> hexel_documents::Result<serde_json::Value> {
    let path = std::env::var_os("HEXEL_TEST_HOME").unwrap();
    Selected::capture(&Path::new(&path).join(name))?
        .parse(Path::new(env!("CARGO_BIN_EXE_hexel-reader")))
}
#[test]
#[ignore = "acceptance fixture"]
fn pdf() {
    let v = read("sample.pdf").unwrap();
    let app = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/hexel-research.exe")
        .canonicalize()
        .unwrap();
    let path = std::env::var_os("HEXEL_TEST_HOME").unwrap();
    // A PDF read from the network goes through the same isolated reader.
    let bytes = std::fs::read(Path::new(&path).join("sample.pdf")).unwrap();
    let web = Selected::from_bytes("pdf", &bytes)
        .unwrap()
        .parse(Path::new(env!("CARGO_BIN_EXE_hexel-reader")))
        .unwrap();
    assert_eq!(web["document"], v["document"]);
    assert!(Selected::from_bytes("exe", &bytes).is_err());
    let actual = Selected::capture(&Path::new(&path).join("sample.pdf"))
        .unwrap()
        .parse(&app)
        .unwrap();
    assert_eq!(v, actual);
    println!("Desktop and standalone readers agree on all regions");
    let rows = v["document"]["regions"].as_array().unwrap();
    println!(
        "{} regions: {:?}, {:?}, {:?}, {:?}",
        rows.len(),
        rows[1],
        rows[2],
        rows[rows.len() - 2],
        rows.last().unwrap()
    );
    let pages: std::collections::BTreeSet<_> =
        rows.iter().map(|r| r["page"].as_u64().unwrap()).collect();
    assert_eq!(pages.len(), 284);
    assert!(rows.iter().any(|r| r["page"] == 2 && r["kind"] == "table"));
    assert!(rows
        .iter()
        .any(|r| r["page"] == 3 && r["kind"] == "footnote"));
    assert!(rows.iter().any(|r| r["page"] == 283
        && r["kind"] == "ocr"
        && r["text"].as_str().unwrap().contains("2025")));
    assert!(rows
        .iter()
        .any(|r| r["page"] == 284 && r["kind"] == "unreadable"));
}
