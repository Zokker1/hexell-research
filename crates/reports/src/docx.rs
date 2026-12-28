//! The Word export of the report: its own heading styles, lists, tables, links, page numbers and table of contents.
use crate::export::{esc_xml, safe_cell, Result};
use crate::picture::Picture;
use crate::text::{blocks, plain, raw, spans, Block, Link, Span};
use crate::Report;
use hexel_core::{say, Lang};
use std::collections::BTreeSet;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"";
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
/// The width of the text area in twips (A4, 2.2 cm margins).
const WIDTH: usize = 9412;

#[derive(Default)]
struct Doc {
    body: String,
    links: Vec<String>,
    marks: usize,
    /// The sources and chapters in the text to which an internal link can point.
    known: BTreeSet<String>,
    pictures: Vec<Picture>,
}
/// XML 1.0 does not allow control characters.
fn clean(s: &str) -> String {
    esc_xml(&s.chars().filter(|c| *c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}') || *c == '\t').collect::<String>())
}
fn chapter_mark(name: &str) -> Option<String> {
    let n: String = name.chars().take_while(char::is_ascii_digit).collect();
    (!n.is_empty() && name[n.len()..].starts_with(". ")).then(|| format!("luku_{n}"))
}
impl Doc {
    fn run(s: &Span, link: bool, bold: bool) -> String {
        let mut p = String::new();
        if link {
            p.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        }
        if s.bold || bold {
            p.push_str("<w:b/>");
        }
        if s.italic {
            p.push_str("<w:i/>");
        }
        format!("<w:r><w:rPr>{p}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>", clean(&s.text))
    }
    fn runs(&mut self, text: &[Span], bold: bool) -> String {
        let mut out = String::new();
        for s in text {
            let anchor = match &s.link {
                Some(Link::Url(u)) => {
                    self.links.push(u.clone());
                    out.push_str(&format!("<w:hyperlink r:id=\"rIdL{}\">{}</w:hyperlink>", self.links.len(), Self::run(s, true, bold)));
                    continue;
                }
                Some(Link::Source(n)) => Some(format!("lahde_{n}")),
                Some(Link::Chapter(name)) => chapter_mark(name),
                None => None,
            };
            match anchor.filter(|a| self.known.contains(a)) {
                Some(a) => out.push_str(&format!("<w:hyperlink w:anchor=\"{a}\">{}</w:hyperlink>", Self::run(s, true, bold))),
                None => out.push_str(&Self::run(s, false, bold)),
            }
        }
        out
    }
    fn para(&mut self, style: &str, extra: &str, text: &[Span], mark: Option<String>) {
        let runs = self.runs(text, false);
        let (open, close) = match mark {
            Some(name) => {
                self.marks += 1;
                (format!("<w:bookmarkStart w:id=\"{0}\" w:name=\"{name}\"/>", self.marks), format!("<w:bookmarkEnd w:id=\"{}\"/>", self.marks))
            }
            None => Default::default(),
        };
        self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{extra}</w:pPr>{open}{runs}{close}</w:p>"));
    }
    /// A picture as wide as the text. The caption stays on the same page.
    fn picture(&mut self, name: &str) -> bool {
        let Some(i) = self.pictures.iter().position(|p| p.name == name) else { return false };
        let p = &self.pictures[i];
        // Word measures pictures in EMU units: 635 in one twip.
        let most = (WIDTH as f64 * 635.0 / p.width as f64).min(5_400_000.0 / p.height as f64);
        let (w, h, n) = ((p.width as f64 * most) as u64, (p.height as f64 * most) as u64, i + 1);
        let title = clean(&p.title);
        self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Normal\"/><w:keepNext/><w:spacing w:before=\"120\" w:after=\"80\" w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{n}\" name=\"Kuva {n}\" descr=\"{title}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"{}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdP{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", clean(&p.name)));
        true
    }
    fn heading(&mut self, level: usize, text: &[Span], mark: Option<String>) {
        let n = level.clamp(2, 4) - 1;
        self.para(&format!("Heading{n}"), &format!("<w:outlineLvl w:val=\"{}\"/>", n - 1), text, mark);
    }
    /// A table whose heading row is repeated when the page changes.
    fn table(&mut self, rows: &[Vec<Vec<Span>>], shares: Option<&[usize]>) {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let weight: Vec<usize> = match shares {
            Some(s) => s.to_vec(),
            None => (0..cols)
                .map(|c| {
                    let longest = rows.iter().filter_map(|r| r.get(c)).map(|v| v.iter().map(|s| s.text.chars().count()).sum::<usize>()).max();
                    longest.unwrap_or(0).clamp(9, 45)
                })
                .collect(),
        };
        let total: usize = weight.iter().sum::<usize>().max(1);
        let widths: Vec<usize> = weight.iter().map(|w| WIDTH * w / total).collect();
        let grid: String = widths.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect();
        let mut out = format!("<w:tbl><w:tblPr><w:tblStyle w:val=\"HexelTable\"/><w:tblW w:w=\"{WIDTH}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblLook w:val=\"0420\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"0\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>");
        for (r, row) in rows.iter().enumerate() {
            out.push_str(if r == 0 { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr>" });
            for (c, width) in widths.iter().enumerate() {
                let shade = if r == 0 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"E8F1F1\"/>" } else { "" };
                let runs = row.get(c).map(|v| self.runs(v, r == 0)).unwrap_or_default();
                out.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{shade}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"TableText\"/></w:pPr>{runs}</w:p></w:tc>"));
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl><w:p/>");
        self.body.push_str(&out);
    }
    fn text(&mut self, text: &str) {
        let all = blocks(text);
        let mut part = String::new();
        for b in &all {
            match b {
                Block::Heading(n, t) => {
                    if *n <= 2 {
                        part = plain(t);
                        self.known.extend(chapter_mark(&part));
                    }
                }
                Block::Numbered(n, _) if crate::cited_part(&part) => _ = self.known.insert(format!("lahde_{n}")),
                _ => {}
            }
        }
        part.clear();
        let mut rows: Vec<Vec<Vec<Span>>> = vec![];
        let mut caption = false;
        for b in all.into_iter().map(Some).chain([None]) {
            if let Some(Block::Row(cells)) = b {
                rows.push(cells.iter().map(|c| spans(c)).collect());
                continue;
            }
            if !rows.is_empty() {
                self.table(&std::mem::take(&mut rows), None);
            }
            match b {
                Some(Block::Heading(n, t)) => {
                    let mut mark = None;
                    if n <= 2 {
                        part = plain(&t);
                        mark = chapter_mark(&part);
                    }
                    self.heading(n, &spans(&t), mark);
                }
                Some(Block::Item(d, t)) => {
                    self.para("ListBullet", &format!("<w:numPr><w:ilvl w:val=\"{d}\"/><w:numId w:val=\"1\"/></w:numPr>"), &spans(&t), None)
                }
                Some(Block::Numbered(n, t)) => {
                    let mut line = raw(&format!("{n}. "));
                    let mut mark = None;
                    match part.as_str() {
                        part if crate::contents_part(part) => {
                            let name = format!("{n}. {}", plain(&t));
                            line = vec![Span { text: name.clone(), link: Some(Link::Chapter(name)), ..Default::default() }];
                        }
                        other => {
                            mark = crate::cited_part(other).then(|| format!("lahde_{n}"));
                            line.extend(spans(&t));
                        }
                    }
                    self.para(if mark.is_some() { "Bibliography" } else { "ListNumber" }, "", &line, mark);
                }
                Some(Block::Picture(name)) => {
                    caption = self.picture(&name);
                    continue;
                }
                Some(Block::Code(lines)) => {
                    let runs: Vec<_> = lines.iter().map(|l| format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", clean(l))).collect();
                    self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Code\"/></w:pPr>{}</w:p>", runs.join("<w:r><w:br/></w:r>")));
                }
                Some(Block::Text(t)) => self.para(if caption { "Meta" } else { "Normal" }, "", &spans(&t), None),
                Some(Block::Row(_)) | None => {}
            }
            caption = false;
        }
    }
}
fn styles(l: Lang) -> String {
    let heading = |n: usize, size: usize, color: &str, before: usize, after: usize| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"264\" w:lineRule=\"auto\"/><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"{color}\"/><w:sz w:val=\"{size}\"/></w:rPr></w:style>", n - 1)
    };
    let small = |id: &str, name: &str, ppr: &str, rpr: &str| {
        format!("<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>")
    };
    let edge = "w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CCD6DD\"";
    [
        format!("{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Calibri\" w:cs=\"Calibri\"/><w:color w:val=\"1C2633\"/><w:sz w:val=\"22\"/><w:lang w:val=\"{}\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"140\" w:line=\"288\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>", l.pick("fi-FI", "en-US")),
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style><w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"085E63\"/></w:rPr></w:style>".into(),
        "<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:after=\"120\" w:line=\"252\" w:lineRule=\"auto\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"48\"/></w:rPr></w:style>".into(),
        heading(1, 34, "085E63", 420, 140),
        heading(2, 26, "1C2633", 260, 80),
        heading(3, 23, "1C2633", 200, 60),
        "<w:style w:type=\"paragraph\" w:styleId=\"ListBullet\"><w:name w:val=\"List Bullet\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"80\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"ListNumber\"><w:name w:val=\"List Number\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"80\"/><w:ind w:left=\"400\" w:hanging=\"400\"/></w:pPr></w:style>".into(),
        "<w:style w:type=\"paragraph\" w:styleId=\"Bibliography\"><w:name w:val=\"Bibliography\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\" w:line=\"252\" w:lineRule=\"auto\"/><w:ind w:left=\"440\" w:hanging=\"440\"/></w:pPr><w:rPr><w:sz w:val=\"19\"/></w:rPr></w:style>".into(),
        small("Meta", l.pick("Raportin tiedot", "Report details"), "<w:spacing w:after=\"80\"/>", "<w:color w:val=\"616E7D\"/><w:sz w:val=\"19\"/>"),
        small("Code", l.pick("Koodi", "Code"), "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"085E63\"/></w:pBdr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"EEF4F4\"/><w:spacing w:before=\"120\" w:after=\"200\" w:line=\"252\" w:lineRule=\"auto\"/><w:ind w:left=\"200\"/>", "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:noProof/><w:sz w:val=\"18\"/>"),
        small("TableText", l.pick("Taulukon teksti", "Table text"), "<w:spacing w:before=\"50\" w:after=\"50\" w:line=\"252\" w:lineRule=\"auto\"/>", "<w:sz w:val=\"19\"/>"),
        format!("<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style><w:style w:type=\"table\" w:customStyle=\"1\" w:styleId=\"HexelTable\"><w:name w:val=\"Hexell-taulukko\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders><w:top {edge}/><w:left {edge}/><w:bottom {edge}/><w:right {edge}/><w:insideH {edge}/><w:insideV {edge}/></w:tblBorders></w:tblPr></w:style></w:styles>"),
    ]
    .concat()
}
fn numbering() -> String {
    let levels: String = (0..4)
        .map(|i| format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"•\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"280\"/></w:pPr></w:lvl>", 400 + i * 360))
        .collect();
    format!("{HEAD}<w:numbering {NS}><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{levels}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>")
}
impl Report {
    pub fn docx(&self) -> Result<Vec<u8>> {
        let mut d = Doc { pictures: self.pictures.clone(), ..Doc::default() };
        d.para("Title", "", &raw(&self.title), None);
        let (l, kind) = (self.lang, self.kind());
        d.para("Meta", "", &raw(&say!(l, "{kind} · Hexell Research · versio {}", "{kind} · Hexell Research · version {}", self.revision)), None);
        if self.title != self.objective {
            let mut line = raw(l.pick("Tutkimuskysymys: ", "Research question: "));
            line[0].bold = true;
            line.extend(raw(&self.objective));
            d.para("Meta", "", &line, None);
        }
        if let Some(text) = &self.synthesis {
            let mut note = raw(self.origin_note());
            (note[0].italic, note[0].bold) = (!self.unsourced, self.unsourced);
            d.para(if self.unsourced { "Normal" } else { "Meta" }, "", &note, None);
            if self.long_report().is_none() {
                d.heading(2, &raw(crate::long_report(l).trim_start_matches('#').trim()), None);
            }
            d.text(text);
            d.heading(2, &raw(self.themes_title()), None);
        }
        let mut rows = vec![vec![raw(l.pick("Osio", "Section")), raw(l.pick("Väite", "Claim")), raw(l.pick("Viitteet", "Citations"))]];
        for s in self.order.iter().filter_map(|k| self.sections.get(k)) {
            let mut cites = vec![];
            for (i, (l, k, r)) in s.sources.iter().enumerate() {
                cites.extend(raw(&format!("{}{} ", if i > 0 { "; " } else { "" }, safe_cell(k))));
                cites.push(Span { text: l.url.clone(), link: Some(Link::Url(l.url.clone())), ..Default::default() });
                cites.extend(raw(&say!(self.lang, " kappale {} ({r})", " paragraph {} ({r})", l.paragraph)));
            }
            rows.push(vec![raw(&safe_cell(&s.heading)), raw(&safe_cell(&s.claim)), cites]);
        }
        d.table(&rows, Some(&[26, 40, 34]));
        let doc = format!("{HEAD}<w:document {NS}><w:body>{}<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdFooter\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1304\" w:right=\"1247\" w:bottom=\"1247\" w:left=\"1247\" w:header=\"624\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>", d.body);
        let field = |name: &str| format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {name} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
        let footer = format!("{HEAD}<w:ftr {NS}><w:p><w:pPr><w:pStyle w:val=\"Meta\"/><w:jc w:val=\"right\"/></w:pPr>{}<w:r><w:t xml:space=\"preserve\"> / </w:t></w:r>{}</w:p></w:ftr>", field("PAGE"), field("NUMPAGES"));
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let mut rels = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdStyles\" Type=\"{REL}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rIdNumbering\" Type=\"{REL}/numbering\" Target=\"numbering.xml\"/><Relationship Id=\"rIdFooter\" Type=\"{REL}/footer\" Target=\"footer1.xml\"/><Relationship Id=\"rIdChart\" Type=\"{REL}/image\" Target=\"media/chart.svg\"/>");
        for (i, url) in d.links.iter().enumerate() {
            rels.push_str(&format!("<Relationship Id=\"rIdL{}\" Type=\"{REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", i + 1, clean(url)));
        }
        for (i, p) in self.pictures.iter().enumerate() {
            rels.push_str(&format!("<Relationship Id=\"rIdP{}\" Type=\"{REL}/image\" Target=\"media/{}\"/>", i + 1, clean(&p.name)));
        }
        rels.push_str("</Relationships>");
        const PART: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
        let types = format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"svg\" ContentType=\"image/svg+xml\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"{PART}.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"{PART}.styles+xml\"/><Override PartName=\"/word/numbering.xml\" ContentType=\"{PART}.numbering+xml\"/><Override PartName=\"/word/footer1.xml\" ContentType=\"{PART}.footer+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>");
        let root = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>");
        let core = format!("{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Hexell Research</dc:creator><dc:language>{}</dc:language></cp:coreProperties>", clean(&self.title), l.pick("fi-FI", "en-US"));
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in [
            ("[Content_Types].xml", types),
            ("_rels/.rels", root),
            ("docProps/core.xml", core),
            ("word/document.xml", doc),
            ("word/_rels/document.xml.rels", rels),
            ("word/styles.xml", styles(l)),
            ("word/numbering.xml", numbering()),
            ("word/footer1.xml", footer),
            ("word/media/chart.svg", self.chart_svg()),
        ] {
            z.start_file(name, SimpleFileOptions::default())?;
            z.write_all(body.as_bytes())?;
        }
        for p in &self.pictures {
            z.start_file(format!("word/media/{}", p.name), SimpleFileOptions::default())?;
            z.write_all(&p.bytes)?;
        }
        Ok(z.finish()?.into_inner())
    }
}
