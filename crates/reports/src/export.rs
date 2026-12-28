use super::Report;
use crate::picture::Picture;
use crate::text::{blocks, Block};
use hexel_core::say;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// The text of the HTML export without formatting marks.
fn plain_inline(s: &str) -> String {
    let s = s.strip_prefix('*').and_then(|l| l.strip_suffix('*')).filter(|l| !l.contains('*')).unwrap_or(s);
    s.replace("**", "").replace("&lt;", "<")
}
/// Collects consecutive table rows and list items into groups of their own.
fn html_body(text: &str, pictures: &[Picture]) -> String {
    let (mut out, mut open) = (String::new(), "");
    for b in blocks(text) {
        let group = match b {
            Block::Item(..) => "ul",
            Block::Row(_) => "table",
            _ => "",
        };
        if group != open {
            if !open.is_empty() {
                out.push_str(&format!("</{open}>"));
            }
            if !group.is_empty() {
                out.push_str(&format!("<{group}>"));
            }
            open = group;
        }
        match b {
            Block::Heading(n, t) => {
                let n = n.clamp(2, 6);
                out.push_str(&format!("<h{n}>{}</h{n}>", esc_xml(&plain_inline(&t))));
            }
            Block::Item(_, t) => out.push_str(&format!("<li>{}</li>", esc_xml(&plain_inline(&t)))),
            Block::Row(cells) => {
                out.push_str("<tr>");
                for c in cells {
                    out.push_str(&format!("<td>{}</td>", esc_xml(&plain_inline(&c))));
                }
                out.push_str("</tr>");
            }
            Block::Picture(name) => {
                if let Some(p) = pictures.iter().find(|p| p.name == name) {
                    let mime = if name.ends_with(".png") { "png" } else { "jpeg" };
                    out.push_str(&format!("<p><img alt=\"{}\" src=\"data:image/{mime};base64,{}\"></p>", esc_xml(&p.title), base64_encode(&p.bytes)));
                }
            }
            Block::Code(lines) => out.push_str(&format!("<pre>{}</pre>", esc_xml(&lines.join("\n")))),
            Block::Numbered(n, t) => out.push_str(&format!("<p>{n}. {}</p>", esc_xml(&plain_inline(&t)))),
            Block::Text(t) => out.push_str(&format!("<p>{}</p>", esc_xml(&plain_inline(&t)))),
        }
    }
    if !open.is_empty() {
        out.push_str(&format!("</{open}>"));
    }
    out
}
/// Neutralize spreadsheet formula injection (CWE-1236).
pub(crate) fn safe_cell(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn csv_quote(s: &str) -> String {
    let clean = safe_cell(s);
    if clean.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", clean.replace('"', "\"\""))
    } else {
        clean
    }
}

fn base64_encode(bytes: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };
        out.push(TBL[b0 >> 2] as char);
        out.push(TBL[((b0 & 3) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 {
            TBL[((b1 & 15) << 2) | (b2 >> 6)] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TBL[b2 & 63] as char
        } else {
            '='
        });
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Reject exports if any caller-supplied secret token is present in the content.
pub fn ensure_no_secrets(bytes: &[u8], secrets: &[&str]) -> Result<()> {
    let text = String::from_utf8_lossy(bytes);
    for secret in secrets {
        if !secret.is_empty() && text.contains(secret) {
            return Err("secret detected in export".into());
        }
    }
    Ok(())
}

impl Report {
    fn state(&self, open: bool) -> &'static str {
        if open { self.lang.pick("Avoin", "Open") } else { self.lang.pick("Vahvistettu", "Confirmed") }
    }
    /// Standalone SVG summary chart (no scripts, no external links).
    pub fn chart_svg(&self) -> String {
        let supported = self.sections.values().filter(|s| !s.open).count();
        let open = self.sections.values().filter(|s| s.open).count();
        let max_v = supported.max(open).max(1) as f64;
        let h_sup = ((supported as f64 / max_v) * 90.0).round() as usize;
        let h_open = ((open as f64 / max_v) * 90.0).round() as usize;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="360" height="150" viewBox="0 0 360 150"><title>{}</title><rect width="360" height="150" fill="#ffffff"/><line x1="30" y1="120" x2="330" y2="120" stroke="#182433"/><rect x="70" y="{}" width="64" height="{h_sup}" fill="#085e63"/><text x="102" y="138" font-size="12" text-anchor="middle" fill="#182433">{} ({supported})</text><rect x="210" y="{}" width="64" height="{h_open}" fill="#8a4b10"/><text x="242" y="138" font-size="12" text-anchor="middle" fill="#182433">{} ({open})</text></svg>"##,
            esc_xml(&self.objective),
            120 - h_sup,
            self.lang.pick("Vahvistetut", "Confirmed"),
            120 - h_open,
            self.lang.pick("Avoimet", "Open")
        )
    }

    pub fn json(&self) -> Value {
        let sections: Vec<Value> = self
            .order
            .iter()
            .filter_map(|k| {
                let s = self.sections.get(k)?;
                let sources: Vec<Value> = s
                    .sources
                    .iter()
                    .map(|(loc, kind, reason)| {
                        json!({
                            "url": loc.url,
                            "version": loc.version,
                            "paragraph": loc.paragraph,
                            "kind": kind,
                            "reason": reason,
                        })
                    })
                    .collect();
                let notes: Vec<Value> = s
                    .notes
                    .iter()
                    .map(|(claim, loc, kind, reason)| json!({"claim":claim,"url":loc.url,"version":loc.version,"paragraph":loc.paragraph,"kind":kind,"reason":reason}))
                    .collect();
                Some(json!({
                    "key": k,
                    "heading": s.heading,
                    "claim": s.claim,
                    "version": s.version,
                    "open": s.open,
                    "sources": sources,
                    "notes": notes,
                }))
            })
            .collect();
        json!({
            "schema": 1,
            "language": self.lang,
            "title": self.title,
            "objective": self.objective,
            "goal": self.goal,
            "revision": self.revision,
            "partial": self.partial,
            "unsourced": self.unsourced,
            "sections": sections,
            "synthesis": self.synthesis,
            "trust": "untrusted",
        })
    }

    pub fn html(&self) -> String {
        let l = self.lang;
        let svg_b64 = base64_encode(self.chart_svg().as_bytes());
        let mut rows_html = String::new();
        let mut body_sections = String::new();
        for key in &self.order {
            if let Some(s) = self.sections.get(key) {
                let state = self.state(s.open);
                rows_html.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>v{}</td><td>{}</td></tr>",
                    esc_xml(&s.heading),
                    esc_xml(state),
                    s.version,
                    s.sources.len()
                ));
                let mut src_list = String::new();
                for (loc, kind, reason) in &s.sources {
                    let link = if loc.url.starts_with("https://") {
                        format!(
                            "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                            esc_xml(&loc.url),
                            esc_xml(&loc.url)
                        )
                    } else {
                        esc_xml(&loc.url)
                    };
                    src_list.push_str(&say!(
                        l,
                        "<li><strong>{}</strong> · {} · kappale {} · <code>{}</code> · {}</li>",
                        "<li><strong>{}</strong> · {} · paragraph {} · <code>{}</code> · {}</li>",
                        esc_xml(kind),
                        link,
                        loc.paragraph,
                        esc_xml(&loc.version),
                        esc_xml(reason)
                    ));
                }
                for (claim, loc, kind, reason) in &s.notes {
                    src_list.push_str(&say!(
                        l,
                        "<li><strong>Lisälähde · {}</strong> · {} · {} · kappale {} · {}</li>",
                        "<li><strong>Further source · {}</strong> · {} · {} · paragraph {} · {}</li>",
                        esc_xml(kind),
                        esc_xml(claim),
                        esc_xml(&loc.url),
                        loc.paragraph,
                        esc_xml(reason)
                    ));
                }
                body_sections.push_str(&format!(
                    "<section><h2>{} · v{}</h2><p class=\"{}\">{}</p><ul>{}</ul></section>",
                    esc_xml(&s.heading),
                    s.version,
                    if s.open { "open" } else { "claim" },
                    esc_xml(&s.claim),
                    src_list
                ));
            }
        }
        let title = self.kind();
        let tag = if self.unsourced { "strong" } else { "em" };
        if let Some(text) = self.long_report() {
            body_sections.insert_str(0, &format!("<section><p><{tag}>{}</{tag}></p>{}</section>", self.origin_note(), html_body(text, &self.pictures)));
        } else if let Some(text) = &self.synthesis {
            body_sections.insert_str(0, &say!(
                l,
                "<section><h2>Yhteenveto ja päätelmät</h2><p><em>Kirjoittaja-mallin laatima synteesi tarkistetusta näytöstä. Johtopäätökset ovat mallin tulkintaa.</em></p><div style=\"white-space:pre-wrap\">{}</div></section>",
                "<section><h2>Summary and conclusions</h2><p><em>A synthesis written by the writer model from the checked evidence. The conclusions are the model's interpretation.</em></p><div style=\"white-space:pre-wrap\">{}</div></section>",
                esc_xml(text)
            ));
        }
        format!(
            "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:;\"><title>{}</title><style>body{{font:16px/1.6 'Segoe UI',sans-serif;max-width:78ch;margin:32px auto;padding:0 16px;color:#182433;background:#f5f7fa}}section,table{{background:#fff;border:1px solid #cfd9e2;border-radius:10px;padding:16px;margin:16px 0;width:100%;border-collapse:collapse}}th,td{{border-bottom:1px solid #e4ebf1;padding:8px;text-align:left}}.open{{color:#8a4b10}}img{{max-width:100%;height:auto}}pre{{white-space:pre-wrap;overflow-wrap:anywhere;font:14px/1.5 Consolas,monospace;background:#eef4f4;border-left:3px solid #085e63;border-radius:6px;padding:12px 14px}}</style></head><body><h1>{}</h1><p>{} · {} {} · {} {}</p><img alt=\"{}\" src=\"data:image/svg+xml;base64,{svg_b64}\"><table><thead>{}</thead><tbody>{rows_html}</tbody></table>{body_sections}</body></html>",
            l.pick("fi", "en"),
            esc_xml(&self.title),
            esc_xml(&self.title),
            esc_xml(title),
            l.pick("tavoite", "goal"),
            self.goal,
            l.pick("versio", "version"),
            self.revision,
            l.pick("Yhteenvetokaavio", "Summary chart"),
            l.pick(
                "<tr><th>Osio</th><th>Tila</th><th>Versio</th><th>Viitteitä</th></tr>",
                "<tr><th>Section</th><th>Status</th><th>Version</th><th>Citations</th></tr>",
            )
        )
    }

    pub fn csv(&self) -> String {
        let mut out = String::from(self.lang.pick("\u{FEFF}osio,tila,versio,vaite,viitteet\r\n", "\u{FEFF}section,status,version,claim,citations\r\n"));
        for key in &self.order {
            if let Some(s) = self.sections.get(key) {
                let state = self.state(s.open);
                let cites = s
                    .sources
                    .iter()
                    .map(|(l, k, r)| say!(self.lang, "{k} {} kappale {} ({})", "{k} {} paragraph {} ({})", l.url, l.paragraph, r))
                    .collect::<Vec<_>>()
                    .join(" | ");
                out.push_str(&format!(
                    "{},{},{},{},{}\r\n",
                    csv_quote(&s.heading),
                    csv_quote(state),
                    s.version,
                    csv_quote(&s.claim),
                    csv_quote(&cites)
                ));
            }
        }
        out
    }

    /// Valid OOXML XLSX where ALL untrusted strings are inlineStr with neutralized formula prefixes.
    pub fn xlsx(&self) -> Result<Vec<u8>> {
        let mut rows_xml = String::from(
            self.lang.pick("<row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>Osio</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>Tila</t></is></c><c r=\"C1\" t=\"inlineStr\"><is><t>Väite</t></is></c><c r=\"D1\" t=\"inlineStr\"><is><t>Viitteet</t></is></c></row>", "<row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>Section</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>Status</t></is></c><c r=\"C1\" t=\"inlineStr\"><is><t>Claim</t></is></c><c r=\"D1\" t=\"inlineStr\"><is><t>Citations</t></is></c></row>"),
        );
        let mut row_idx = 2usize;
        for key in &self.order {
            if let Some(s) = self.sections.get(key) {
                let state = self.state(s.open);
                let cites = s
                    .sources
                    .iter()
                    .map(|(l, k, r)| say!(self.lang, "{k} {} kappale {} ({r})", "{k} {} paragraph {} ({r})", l.url, l.paragraph))
                    .collect::<Vec<_>>()
                    .join(" | ");
                rows_xml.push_str(&format!(
                    "<row r=\"{row_idx}\"><c r=\"A{row_idx}\" t=\"inlineStr\"><is><t>{}</t></is></c><c r=\"B{row_idx}\" t=\"inlineStr\"><is><t>{}</t></is></c><c r=\"C{row_idx}\" t=\"inlineStr\"><is><t>{}</t></is></c><c r=\"D{row_idx}\" t=\"inlineStr\"><is><t>{}</t></is></c></row>",
                    esc_xml(&safe_cell(&s.heading)),
                    esc_xml(state),
                    esc_xml(&safe_cell(&s.claim)),
                    esc_xml(&safe_cell(&cites))
                ));
                row_idx += 1;
            }
        }
        let sheet_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows_xml}</sheetData></worksheet>"
        );
        let buf = Cursor::new(Vec::new());
        let mut z = ZipWriter::new(buf);
        let opts = SimpleFileOptions::default();
        z.start_file("[Content_Types].xml", opts)?;
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#)?;
        z.start_file("_rels/.rels", opts)?;
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)?;
        z.start_file("xl/workbook.xml", opts)?;
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Raportti" sheetId="1" r:id="rId1"/></sheets></workbook>"#)?;
        z.start_file("xl/_rels/workbook.xml.rels", opts)?;
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#)?;
        z.start_file("xl/worksheets/sheet1.xml", opts)?;
        z.write_all(sheet_xml.as_bytes())?;
        Ok(z.finish()?.into_inner())
    }

    /// Build a sealed repro bundle containing every format and a SHA-256 manifest.
    pub fn repro_bundle(&self, run_id: &str, secrets_to_scrub: &[&str]) -> Result<Vec<u8>> {
        let md = self.markdown().into_bytes();
        let html = self.html().into_bytes();
        let csv = self.csv().into_bytes();
        let json_bytes = serde_json::to_vec_pretty(&self.json())?;
        let pdf = self.pdf();
        let docx = self.docx()?;
        let xlsx = self.xlsx()?;
        let chart = self.chart_svg().into_bytes();

        let fixed: [(&str, &[u8]); 8] = [
            ("report.md", &md),
            ("report.html", &html),
            ("report.csv", &csv),
            ("report.json", &json_bytes),
            ("report.pdf", &pdf),
            ("report.docx", &docx),
            ("report.xlsx", &xlsx),
            ("chart.svg", &chart),
        ];
        let mut entries: Vec<_> = fixed.iter().map(|(name, bytes)| (name.to_string(), *bytes)).collect();
        entries.extend(self.pictures.iter().map(|p| (format!("{}/{}", crate::picture::folder(self.lang), p.name), p.bytes.as_slice())));
        let mut files_meta = BTreeMap::new();
        for (name, bytes) in &entries {
            ensure_no_secrets(bytes, secrets_to_scrub)?;
            files_meta.insert(
                name.to_string(),
                json!({"size": bytes.len(), "sha256": sha256_hex(bytes)}),
            );
        }
        let manifest = serde_json::to_vec_pretty(&json!({
            "schema": 1,
            "run_id": run_id,
            "revision": self.revision,
            "goal": self.goal,
            "files": files_meta,
        }))?;
        let buf = Cursor::new(Vec::new());
        let mut z = ZipWriter::new(buf);
        let opts = SimpleFileOptions::default();
        z.start_file("manifest.json", opts)?;
        z.write_all(&manifest)?;
        for (name, bytes) in &entries {
            z.start_file(name.as_str(), opts)?;
            z.write_all(bytes)?;
        }
        Ok(z.finish()?.into_inner())
    }
}

#[cfg(test)]
pub(crate) fn sample_report() -> Report {
    use super::Section;
    use hexel_core::quality::Locator;
    let mut sections = BTreeMap::new();
    sections.insert(
        "s1".into(),
        Section {
            heading: "Ääkköset ja kävijät".into(),
            claim: "Kävijöitä oli 39 000 · <script>alert(1)</script> · =CMD|' /C calc'!A0".into(),
            version: 2,
            citations: vec!["Tuki · https://stats.example/report · kappale 2".into()],
            sources: vec![(
                Locator {
                    url: "https://stats.example/report".into(),
                    version: "a".repeat(64),
                    paragraph: 2,
                },
                "Tuki".into(),
                "Vahvistettu tilasto".into(),
            )],
            open: false,
            notes: vec![],
        },
    );
    sections.insert(
        "s2".into(),
        Section {
            heading: "Avoin tarkistus".into(),
            claim: "Avoin kysymys".into(),
            version: 1,
            citations: vec![],
            sources: vec![],
            open: true,
            notes: vec![],
        },
    );
    sections.insert(
        "s3".into(),
        Section {
            heading: "Kaavatesti".into(),
            claim: "=CMD|' /C calc'!A0".into(),
            version: 1,
            citations: vec![],
            sources: vec![],
            open: true,
            notes: vec![],
        },
    );
    Report {
        order: vec!["s1".into(), "s2".into(), "s3".into()],
        title: "Ääkköset ja lähdevertailu".into(),
        objective: "Ääkköset ja lähdevertailu".into(),
        revision: 3,
        goal: 1,
        partial: false,
        sections,
        synthesis: None,
        pictures: vec![],
        unsourced: false,
        lang: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_report_keeps_structure_and_escapes() {
        let mut rep = sample_report();
        rep.synthesis = Some(format!("{}\n\n### Väli\n\nTeksti **vahva** [1] &lt;script>x\n\n- kohta\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nLoppu", crate::LONG_REPORT));
        let html = rep.html();
        assert!(html.contains("<h2>Yhteenveto ja päätelmät</h2><h3>Väli</h3><p>Teksti vahva [1] &lt;script&gt;x</p><ul><li>kohta</li></ul><table><tr><td>A</td><td>B</td></tr><tr><td>1</td><td>2</td></tr></table><p>Loppu</p>"), "{html}");
        let mut z = zip::ZipArchive::new(Cursor::new(rep.docx().unwrap())).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut xml).unwrap();
        assert!(xml.contains("<w:outlineLvl w:val=\"0\"/>") && xml.contains("&lt;script&gt;x") && !xml.contains("###"));
        assert_eq!(xml.matches("<w:tbl>").count(), xml.matches("</w:tbl>").count());
    }
    #[test]
    fn formats() {
        let rep = sample_report();
        let out_dir = std::env::var_os("HEXEL_EXPORT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("report.html"), rep.html()).unwrap();
        std::fs::write(out_dir.join("report.pdf"), rep.pdf()).unwrap();
        std::fs::write(out_dir.join("report.docx"), rep.docx().unwrap()).unwrap();
        std::fs::write(out_dir.join("report.xlsx"), rep.xlsx().unwrap()).unwrap();
        std::fs::write(out_dir.join("report.csv"), rep.csv()).unwrap();
        std::fs::write(
            out_dir.join("report.json"),
            serde_json::to_vec_pretty(&rep.json()).unwrap(),
        )
        .unwrap();
        std::fs::write(
            out_dir.join("bundle.zip"),
            rep.repro_bundle("run-1", &[]).unwrap(),
        )
        .unwrap();
    }
}
