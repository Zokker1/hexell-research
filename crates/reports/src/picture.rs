//! The illustrations attached to the report. The text of the report stays as it is: a picture is added after the first
//! paragraph of its chapter only when the report is shown or exported.
use crate::Report;
use hexel_core::{say, Lang};

/// The folder of the pictures beside the Markdown file.
pub fn folder(l: Lang) -> &'static str {
    l.pick("kuvat", "pictures")
}
/// Shown under every picture, so that the picture is not taken for source material.
fn origin(l: Lang) -> &'static str {
    l.pick("Tekoälyn piirtämä havainnekuva, ei lähdeaineistoa.", "Illustration drawn by an AI, not source material.")
}
/// The name of the file in the language of the report.
pub fn file_name(n: usize, ext: &str, l: Lang) -> String {
    say!(l, "kuva-{n}.{ext}", "picture-{n}.{ext}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// The name of the file, for example `kuva-1.jpg`.
    pub name: String,
    /// The heading of the chapter as it is in the report, for example `2. Toimintaperiaate` (operating principle).
    pub chapter: String,
    pub title: String,
    pub caption: String,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
/// The file extension and size of the picture. Only JPEG and PNG are valid because they work in all the exports.
pub fn inspect(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    let (ext, w, h) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let info = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
        ("png", info.info().width, info.info().height)
    } else {
        let (w, h, _) = jpeg(bytes)?;
        ("jpg", w, h)
    };
    ((1..=8_192).contains(&w) && (1..=8_192).contains(&h)).then_some((ext, w, h))
}
/// The width, height and colour channels of a JPEG picture. A CMYK picture is not shown correctly in all the exports.
pub(crate) fn jpeg(b: &[u8]) -> Option<(u32, u32, u8)> {
    if !b.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let mut at = 2;
    loop {
        while *b.get(at)? == 0xff && *b.get(at + 1)? == 0xff {
            at += 1;
        }
        let (mark, kind) = (*b.get(at)?, *b.get(at + 1)?);
        let len = u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) as usize;
        if mark != 0xff || len < 2 {
            return None;
        }
        if matches!(kind, 0xc0..=0xc2) {
            let s = b.get(at + 4..at + 10)?;
            let size = |i: usize| u32::from(u16::from_be_bytes([s[i], s[i + 1]]));
            return (s[0] == 8 && matches!(s[5], 1 | 3)).then_some((size(3), size(1), s[5]));
        }
        if matches!(kind, 0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf | 0xd9 | 0xda) {
            return None;
        }
        at += 2 + len;
    }
}
/// The pixels of a PNG picture in RGB form. A transparent spot turns white.
pub(crate) fn png_rgb(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = d.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size().filter(|n| *n <= 300 << 20)?];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let over = |c: u8, a: u8| (255 - (255 - u32::from(c)) * u32::from(a) / 255) as u8;
    Some(match info.color_type {
        png::ColorType::Rgb => data.to_vec(),
        png::ColorType::Rgba => data.chunks_exact(4).flat_map(|p| [over(p[0], p[3]), over(p[1], p[3]), over(p[2], p[3])]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|v| [*v; 3]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [over(p[0], p[1]); 3]).collect(),
        png::ColorType::Indexed => return None,
    })
}
/// The caption without Markdown marks and line breaks.
pub fn label(s: &str, most: usize) -> String {
    let clean: String = s.chars().map(|c| if "[]()*_`<>|#!\\".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = clean.chars().take(most).collect();
    if out.len() < clean.len() {
        out = out.trim_end().to_string() + "…";
    }
    out
}
/// The sections that suit a picture: the numbered chapters and after them the proposal of invention mode. The serial number of a chapter
/// in the list is thus the same as its number in the report.
pub fn chapters(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut open = false;
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            let digits = head.bytes().take_while(u8::is_ascii_digit).count();
            open = digits > 0 && head[digits..].starts_with(". ") || proposal(head);
            if open {
                out.push((head.trim().into(), String::new()));
            }
        } else if let (true, Some(last)) = (open, out.last_mut()) {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out.sort_by_key(|(head, _)| proposal(head));
    out
}
fn proposal(head: &str) -> bool {
    ["Ehdotus", "The proposal"].contains(&head.trim())
}
impl Report {
    /// Attaches the pictures to their chapters and numbers them in order of appearance. A picture whose chapter
    /// is not in this version is left out.
    pub fn place(&mut self, pictures: Vec<Picture>) {
        let Some(text) = self.synthesis.as_deref().filter(|_| !pictures.is_empty()) else { return };
        let l = self.lang;
        let mut lines: Vec<String> = vec![];
        let mut waiting: Vec<&Picture> = vec![];
        let mut placed: Vec<Picture> = vec![];
        let mut put = |lines: &mut Vec<String>, waiting: &mut Vec<&Picture>| {
            for p in waiting.drain(..) {
                placed.push(p.clone());
                let n = placed.len();
                let (title, caption) = (label(&p.title, 120), label(&p.caption, 400));
                lines.extend([
                    String::new(),
                    format!("![{} {n}. {title}]({}/{})", l.pick("Kuva", "Picture"), folder(l), p.name),
                    String::new(),
                    format!("*{} {n}. {}{}{}*", l.pick("Kuva", "Picture"), sentence(&title), sentence(&caption), origin(l)),
                    String::new(),
                ]);
            }
        };
        let mut started = false;
        for line in text.lines() {
            let row = line.trim_start();
            if !waiting.is_empty() {
                // The paragraph ended, or the chapter begins with something other than body text.
                let other = row.starts_with(['#', '|', '-', '*', '>']) && !row.starts_with("**") || row.starts_with("```");
                if started && row.is_empty() || other {
                    put(&mut lines, &mut waiting);
                }
                started |= !row.is_empty();
            }
            if let Some(head) = line.strip_prefix("## ") {
                waiting = pictures.iter().filter(|p| p.chapter == head.trim()).collect();
                started = false;
            }
            lines.push(line.into());
        }
        put(&mut lines, &mut waiting);
        self.synthesis = Some(lines.join("\n") + "\n");
        self.pictures = placed;
    }
}
fn sentence(s: &str) -> String {
    match s.chars().last() {
        None => String::new(),
        Some('.' | '!' | '?' | '…') => format!("{s} "),
        Some(_) => format!("{s}. "),
    }
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::export::sample_report;
    pub(crate) const JPG: &[u8] = include_bytes!("../tests/kuva.jpg");
    pub(crate) fn png(color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, 2, 1);
        e.set_color(color);
        e.write_header().unwrap().write_image_data(data).unwrap();
        out
    }
    #[test]
    fn proposal_can_be_illustrated_and_code_stays_whole() {
        let mut rep = sample_report();
        rep.synthesis = Some("## Ehdotus\n\n**Nimi**\n\nKuvaus.\n\n## 1. Eka\n\n```\na\n\nb\n```\n\nTeksti.\n".into());
        let list = chapters(rep.synthesis.as_deref().unwrap());
        assert_eq!(list.iter().map(|(h, _)| h.as_str()).collect::<Vec<_>>(), ["1. Eka", "Ehdotus"]);
        rep.place(vec![picture("kuva-1.jpg", "Ehdotus", JPG.to_vec()), picture("kuva-2.jpg", "1. Eka", JPG.to_vec())]);
        let text = rep.synthesis.unwrap();
        assert!(text.contains("```\na\n\nb\n```\n") && text.contains("## 1. Eka\n\n\n![Kuva 2."), "{text}");
        assert!(text.contains("**Nimi**\n\n![Kuva 1."), "{text}");
    }
    pub(crate) fn picture(name: &str, chapter: &str, bytes: Vec<u8>) -> Picture {
        let (_, width, height) = inspect(&bytes).unwrap();
        Picture { name: name.into(), chapter: chapter.into(), title: "Verkon *rakenne*](x)".into(), caption: "Näin signaali <b>kulkee".into(), bytes, width, height }
    }
    pub(crate) fn illustrated() -> Report {
        let mut rep = sample_report();
        rep.synthesis = Some(format!("{}\n\nLyhyesti [1].\n\n## Sisällys\n\n1. Eka\n2. Toka\n\n## 1. Eka\n\nAlku\njatkuu.\n\nLoppu.\n\n## 2. Toka\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n## Lähdeluettelo\n\n1. <https://a.example/x>\n", crate::LONG_REPORT));
        rep.place(vec![
            picture("kuva-3.png", "2. Toka", png(png::ColorType::Rgba, &[255, 0, 0, 255, 0, 0, 0, 0])),
            picture("kuva-1.jpg", "1. Eka", JPG.to_vec()),
            picture("kuva-2.jpg", "7. Poistunut luku", JPG.to_vec()),
        ]);
        rep
    }
    #[test]
    fn pictures_follow_first_paragraph() {
        let rep = illustrated();
        let text = rep.synthesis.clone().unwrap();
        assert!(text.contains("## 1. Eka\n\nAlku\njatkuu.\n\n![Kuva 1. Verkon rakenne x](kuvat/kuva-1.jpg)\n\n*Kuva 1. Verkon rakenne x. Näin signaali b kulkee. Tekoälyn piirtämä havainnekuva, ei lähdeaineistoa.*\n\n\nLoppu."), "{text}");
        assert!(text.contains("## 2. Toka\n\n\n![Kuva 2. Verkon rakenne x](kuvat/kuva-3.png)") && text.contains("*\n\n| A | B |"), "{text}");
        assert_eq!(rep.pictures.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["kuva-1.jpg", "kuva-3.png"]);
        assert!(!text.contains("Poistunut") && rep.markdown().contains("(kuvat/kuva-1.jpg)"));
        let list = chapters(&text);
        assert_eq!(list.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["1. Eka", "2. Toka"]);
        assert!(list[0].1.contains("Loppu.") && !list[1].1.contains("a.example"));
    }
    #[test]
    fn exports_carry_the_image_files() {
        let rep = illustrated();
        let html = rep.html();
        assert!(html.contains("src=\"data:image/jpeg;base64,/9j/") && html.contains("src=\"data:image/png;base64,"));
        assert!(html.contains("Kuva 1. Verkon rakenne x. ") && !html.contains("kuvat/"));
        let files = |zip: Vec<u8>| -> std::collections::BTreeMap<String, Vec<u8>> {
            let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
            (0..z.len()).map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut b = vec![];
                std::io::Read::read_to_end(&mut f, &mut b).unwrap();
                (f.name().to_string(), b)
            }).collect()
        };
        let word = files(rep.docx().unwrap());
        assert_eq!(word["word/media/kuva-1.jpg"], JPG);
        let part = |n: &str| String::from_utf8(word[n].clone()).unwrap();
        let (doc, rels) = (part("word/document.xml"), part("word/_rels/document.xml.rels"));
        assert_eq!(doc.matches("<w:drawing>").count(), 2);
        assert!(doc.contains("r:embed=\"rIdP2\"") && rels.contains("Id=\"rIdP2\"") && rels.contains("media/kuva-3.png"));
        assert!(part("[Content_Types].xml").contains("Extension=\"jpg\"") && !doc.contains("kuvat/"));
        let bundle = files(rep.repro_bundle("r", &[]).unwrap());
        assert_eq!(bundle["kuvat/kuva-1.jpg"], JPG);
        assert!(String::from_utf8_lossy(&bundle["manifest.json"]).contains("kuvat/kuva-3.png"));
    }
    #[test]
    fn only_real_images_are_accepted() {
        assert_eq!(inspect(JPG), Some(("jpg", 320, 180)));
        let p = png(png::ColorType::Rgba, &[255, 0, 0, 255, 0, 0, 0, 0]);
        assert_eq!(inspect(&p), Some(("png", 2, 1)));
        assert_eq!(png_rgb(&p).unwrap(), [255, 0, 0, 255, 255, 255]);
        assert_eq!(png_rgb(&png(png::ColorType::Grayscale, &[0, 9])).unwrap(), [0, 0, 0, 9, 9, 9]);
        for bad in [&b""[..], b"RIFF1234WEBPVP8 ", b"<svg onload=alert(1)>", &JPG[..40], b"\x89PNG\r\n\x1a\nrikki", b"\xff\xd8\xff\xff\xff\xff"] {
            assert_eq!(inspect(bad), None);
        }
    }
}
