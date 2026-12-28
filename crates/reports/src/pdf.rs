//! The PDF layout of the report: A4, embedded fonts, tables, page numbers, bookmarks and working links.
//! The text is written as WinAnsi characters, so it can be searched and copied. The other characters
//! travel as glyph numbers of the same font with a ToUnicode table.
use crate::font::Font;
use crate::picture::{jpeg, png_rgb, Picture};
use crate::text::{blocks, plain, raw, spans, Block, Link, Span};
use crate::Report;
use hexel_core::{say, Lang};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const W: f64 = 595.0;
const H: f64 = 842.0;
const LEFT: f64 = 62.0;
const WIDTH: f64 = W - 2.0 * LEFT;
const TOP: f64 = H - 64.0;
const BOTTOM: f64 = 64.0;
/// The monospaced font for code, and the characters missing from the other fonts, such as ∈ and ⌊.
const MONO: usize = 3;
const SYMBOLS: usize = 4;
type Rgb = (f64, f64, f64);
const INK: Rgb = (0.11, 0.15, 0.20);
const SOFT: Rgb = (0.38, 0.43, 0.49);
const TEAL: Rgb = (0.03, 0.37, 0.39);
const TINT: Rgb = (0.91, 0.95, 0.95);
const RULE: Rgb = (0.80, 0.84, 0.87);

/// The WinAnsi code for a character.
fn ansi(c: char) -> Option<u8> {
    const HIGH: &str = "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•–—˜™š›œ\0žŸ";
    match c {
        ' '..='~' | '¡'..='ÿ' => Some(c as u32 as u8),
        '\0' => None,
        _ => HIGH.chars().position(|h| h == c).map(|i| 0x80 + i as u8),
    }
}
fn from_ansi(b: u8) -> Option<char> {
    match b {
        0x80..=0x9f => (0u32..0x2fff).filter_map(char::from_u32).find(|c| ansi(*c) == Some(b)),
        _ => Some(b as char),
    }
}
struct Face {
    font: Option<Font>,
    codes: BTreeSet<u8>,
    wide: BTreeMap<u16, char>,
}
impl Face {
    fn new(names: &[&str]) -> Self {
        Self { font: Font::system(names), codes: BTreeSet::new(), wide: BTreeMap::new() }
    }
    fn width(&self, c: char) -> f64 {
        match &self.font {
            Some(f) => f.width(f.glyph(c).or_else(|| f.glyph('?')).unwrap_or(0)),
            None => 580.0,
        }
    }
}
#[derive(Clone, Copy)]
struct Style {
    size: f64,
    lead: f64,
    color: Rgb,
    bold: bool,
    x: f64,
    width: f64,
}
const BODY: Style = Style { size: 10.5, lead: 15.8, color: INK, bold: false, x: LEFT, width: WIDTH };
const SMALL: Style = Style { size: 8.5, lead: 12.2, color: SOFT, ..BODY };
#[derive(Clone)]
struct Piece {
    text: String,
    face: usize,
    link: Option<Link>,
    width: f64,
}
type Line = Vec<Piece>;
#[derive(Default)]
struct Page {
    ops: String,
    links: Vec<([f64; 4], Link)>,
}
struct Layout {
    faces: [Face; 5],
    pages: Vec<Page>,
    y: f64,
    sources: BTreeMap<usize, (usize, f64)>,
    chapters: Vec<(String, usize, f64)>,
    contents: Vec<(usize, f64, String)>,
    pictures: Vec<Picture>,
}
fn rgb(c: Rgb) -> String {
    format!("{:.2} {:.2} {:.2} rg\n", c.0, c.1, c.2)
}
fn utf16(s: &str) -> String {
    s.encode_utf16().fold(String::from("<FEFF"), |mut o, u| {
        let _ = write!(o, "{u:04X}");
        o
    }) + ">"
}
/// Invisible characters out; the parts of large numbers stay on the same line.
fn tidy(text: &str) -> String {
    let c: Vec<char> = text
        .chars()
        .filter(|c| !matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe0f}' | '\u{feff}'))
        .map(|c| match c {
            '\u{202f}' | '\u{2009}' => '\u{a0}',
            '\u{2010}' | '\u{2011}' => '-',
            '\u{2212}' => '–',
            _ => c,
        })
        .collect();
    (0..c.len())
        .map(|i| {
            let digit = |k: usize| c.get(k).is_some_and(char::is_ascii_digit);
            if c[i] == ' ' && i > 0 && digit(i - 1) && (1..4).all(|k| digit(i + k)) && !digit(i + 4) { '\u{a0}' } else { c[i] }
        })
        .collect()
}
impl Layout {
    fn new() -> Self {
        Self {
            faces: [
                Face::new(&["segoeui.ttf", "arial.ttf"]),
                Face::new(&["segoeuib.ttf", "arialbd.ttf"]),
                Face::new(&["segoeuii.ttf", "ariali.ttf"]),
                Face::new(&["consola.ttf", "cour.ttf"]),
                Face::new(&["seguisym.ttf"]),
            ],
            pages: vec![Page::default()],
            y: TOP,
            sources: BTreeMap::new(),
            chapters: vec![],
            contents: vec![],
            pictures: vec![],
        }
    }
    fn measure(&self, text: &str, face: usize, size: f64) -> f64 {
        text.chars().map(|c| self.faces[self.face_of(face, c)].width(c)).sum::<f64>() * size / 1000.0
    }
    /// The font in which the character is found: primarily the requested one, otherwise the symbol font.
    fn face_of(&self, face: usize, c: char) -> usize {
        let has = |i: usize| self.faces[i].font.as_ref().is_some_and(|f| f.glyph(c).is_some());
        let plain = self.faces[face].font.is_none() && ansi(c).is_some();
        if has(face) || plain || c == '\u{a0}' || !has(SYMBOLS) { face } else { SYMBOLS }
    }
    fn room(&self) -> f64 {
        self.y - BOTTOM
    }
    fn turn(&mut self) {
        self.pages.push(Page::default());
        self.y = TOP;
    }
    fn need(&mut self, height: f64) {
        if self.room() < height && self.y < TOP {
            self.turn();
        }
    }
    fn gap(&mut self, height: f64) {
        if self.y < TOP {
            self.y -= height;
        }
    }
    fn ops(&mut self) -> &mut String {
        &mut self.pages.last_mut().unwrap().ops
    }
    fn fill(&mut self, x: f64, y: f64, w: f64, h: f64, c: Rgb) {
        let op = format!("{}{x:.2} {y:.2} {w:.2} {h:.2} re\nf\n", rgb(c));
        self.ops().push_str(&op);
    }
    /// The words between which a line can break. A word may consist of parts formatted in different ways.
    fn tokens(&self, text: &[Span], st: &Style) -> Vec<Line> {
        let mut out: Vec<Line> = vec![];
        let mut open = false;
        for s in text {
            let face = if s.bold || st.bold { 1 } else if s.italic { 2 } else { 0 };
            let body = tidy(&s.text);
            for (i, part) in body.split([' ', '\t', '\n', '\r']).enumerate() {
                if i > 0 {
                    open = false;
                }
                if part.is_empty() {
                    continue;
                }
                let mut left = part;
                while !left.is_empty() {
                    // An address longer than the line is cut between characters.
                    let mut used = 0.0;
                    let mut cut = left.len();
                    for (at, c) in left.char_indices() {
                        used += self.faces[self.face_of(face, c)].width(c) * st.size / 1000.0;
                        if used > st.width && at > 0 {
                            cut = at;
                            break;
                        }
                    }
                    let piece = Piece { text: left[..cut].into(), face, link: s.link.clone(), width: self.measure(&left[..cut], face, st.size) };
                    let joined = out.last().map_or(0.0, |t| t.iter().map(|p| p.width).sum::<f64>()) + piece.width <= st.width;
                    match out.last_mut().filter(|_| open && joined) {
                        Some(token) => token.push(piece),
                        None => out.push(vec![piece]),
                    }
                    open = cut == left.len();
                    left = &left[cut..];
                }
            }
        }
        out
    }
    fn wrap(&self, text: &[Span], st: &Style) -> Vec<Line> {
        let mut lines: Vec<Line> = vec![];
        let mut used = 0.0;
        for token in self.tokens(text, st) {
            let width: f64 = token.iter().map(|p| p.width).sum();
            let face = token[0].face;
            let space = self.measure(" ", face, st.size);
            match lines.last_mut().filter(|_| used + space + width <= st.width) {
                Some(line) => {
                    // A space belongs to a link only if both sides are of the same link.
                    let link = line.last().and_then(|p| p.link.clone()).filter(|l| token[0].link.as_ref() == Some(l));
                    line.push(Piece { text: " ".into(), face, link, width: space });
                    line.extend(token);
                    used += space + width;
                }
                None => {
                    lines.push(token);
                    used = width;
                }
            }
        }
        lines
    }
    /// Draws the line on the baseline `y`. Consecutive similar parts are combined into one string.
    fn draw(&mut self, line: &[Piece], x: f64, y: f64, size: f64, color: Rgb) {
        let mut at = x;
        let mut i = 0;
        while i < line.len() {
            let (face, link) = (line[i].face, line[i].link.clone());
            let mut text = String::new();
            let mut width = 0.0;
            while i < line.len() && line[i].face == face && line[i].link == link {
                text.push_str(&line[i].text);
                width += line[i].width;
                i += 1;
            }
            let paint = if matches!(link, Some(Link::Url(_) | Link::Source(_))) { TEAL } else { color };
            let mut op = format!("BT\n{}{at:.2} {y:.2} Td\n", rgb(paint));
            self.show(&text, face, size, &mut op);
            op.push_str("ET\n");
            self.ops().push_str(&op);
            if let Some(link) = link {
                let area = [at, y - size * 0.25, at + width, y + size * 0.85];
                self.pages.last_mut().unwrap().links.push((area, link));
            }
            at += width;
        }
    }
    fn show(&mut self, text: &str, face: usize, size: f64, op: &mut String) {
        let mut mode = None;
        let mut run = String::new();
        let mut close = |mode: Option<(usize, bool)>, run: &mut String| {
            match mode {
                Some((face, true)) => _ = write!(op, "/F{face} {size} Tf\n({run}) Tj\n"),
                Some((face, false)) => _ = write!(op, "/G{face} {size} Tf\n<{run}> Tj\n"),
                None => {}
            }
            run.clear();
        };
        for c in text.chars() {
            let c = if c == '\u{a0}' { ' ' } else { c };
            let at = self.face_of(face, c);
            let f = &mut self.faces[at];
            let gid = f.font.as_ref().and_then(|v| v.glyph(c));
            let code = ansi(c).filter(|_| gid.is_some() || f.font.is_none());
            let simple = code.is_some() || gid.is_none();
            if mode != Some((at, simple)) {
                close(mode, &mut run);
                mode = Some((at, simple));
            }
            if simple {
                let b = code.unwrap_or(b'?');
                f.codes.insert(b);
                match b {
                    b'(' | b')' | b'\\' => {
                        run.push('\\');
                        run.push(b as char);
                    }
                    0x20..=0x7e => run.push(b as char),
                    _ => _ = write!(run, "\\{b:03o}"),
                }
            } else if let Some(g) = gid {
                f.wide.insert(g, c);
                let _ = write!(run, "{g:04X}");
            }
        }
        close(mode, &mut run);
    }
    fn para(&mut self, text: &[Span], st: Style, after: f64) {
        let lines = self.wrap(text, &st);
        // The first line of a paragraph is not left alone at the bottom of the page.
        self.need(st.lead * lines.len().min(2) as f64);
        for (i, line) in lines.iter().enumerate() {
            let last_two = i > 0 && i + 2 == lines.len() && self.room() < 2.0 * st.lead;
            if self.room() < st.lead || last_two {
                self.turn();
            }
            self.y -= st.lead;
            let y = self.y + (st.lead - st.size) / 2.0 + st.size * 0.12;
            self.draw(line, st.x, y, st.size, st.color);
        }
        self.gap(after);
    }
    fn heading(&mut self, level: usize, title: &[Span]) {
        let (size, before, after, color) = match level {
            0..=2 => (17.0, 24.0, 7.0, TEAL),
            3 => (12.5, 12.0, 3.0, INK),
            _ => (11.0, 9.0, 2.0, INK),
        };
        let st = Style { size, lead: size * 1.35, color, bold: true, ..BODY };
        let height = self.wrap(title, &st).len() as f64 * st.lead;
        self.gap(before);
        self.need(height + after + 3.0 * BODY.lead);
        if level <= 2 {
            let name: String = title.iter().map(|s| s.text.as_str()).collect();
            self.chapters.push((name, self.pages.len() - 1, self.y));
        }
        self.para(title, st, after);
    }
    fn marked(&mut self, marker: &str, text: &[Span], st: Style, indent: f64) {
        let inner = Style { x: st.x + indent, width: st.width - indent, ..st };
        let lines = self.wrap(text, &inner).len().max(1);
        self.need(st.lead * lines.min(2) as f64);
        let y = self.y - st.lead + (st.lead - st.size) / 2.0 + st.size * 0.12;
        let width = self.measure(marker, 0, st.size);
        self.draw(&[Piece { text: marker.into(), face: 0, link: None, width }], st.x + indent - width - 6.0, y, st.size, st.color);
        self.para(text, inner, st.lead * 0.22);
    }
    fn table(&mut self, rows: &[Vec<String>]) {
        const PAD: f64 = 5.0;
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let size = match cols { 0..=4 => 9.0, 5..=6 => 8.2, _ => 7.2 };
        let st = Style { size, lead: size * 1.36, ..BODY };
        let wide = Style { width: 1e6, ..st };
        let (mut least, mut ideal) = (vec![18.0f64; cols], vec![18.0f64; cols]);
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let tokens = self.tokens(&spans(cell), &Style { bold: r == 0, ..wide });
                let widths: Vec<f64> = tokens.iter().map(|t| t.iter().map(|p| p.width).sum()).collect();
                least[c] = least[c].max(widths.iter().copied().fold(0.0, f64::max).min(130.0) + 0.5);
                ideal[c] = ideal[c].max(widths.iter().map(|w| w + size * 0.28).sum::<f64>().min(330.0));
            }
        }
        let total = WIDTH - 2.0 * PAD * cols as f64;
        let (min, want) = (least.iter().sum::<f64>(), ideal.iter().sum::<f64>());
        let widths: Vec<f64> = (0..cols)
            .map(|c| {
                if min > total {
                    least[c] * total / min
                } else if want <= total {
                    ideal[c] * total / want
                } else {
                    least[c] + (ideal[c] - least[c]).max(0.0) * (total - min) / (0..cols).map(|k| (ideal[k] - least[k]).max(0.0)).sum::<f64>().max(1.0)
                }
            })
            .collect();
        let set: Vec<Vec<Vec<Line>>> = rows
            .iter()
            .enumerate()
            .map(|(r, row)| {
                (0..cols)
                    .map(|c| self.wrap(&spans(row.get(c).map_or("", String::as_str)), &Style { bold: r == 0, width: widths[c], ..st }))
                    .collect()
            })
            .collect();
        let tall = |row: &[Vec<Line>]| row.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let head = tall(&set[0]) as f64 * st.lead + 2.0 * PAD;
        self.gap(4.0);
        let first = set.get(1).map_or(0.0, |r| tall(r).min(12) as f64 * st.lead + 2.0 * PAD);
        self.need(head + first);
        for (r, row) in set.iter().enumerate() {
            let count = tall(row);
            let mut from = 0;
            while from < count {
                let need = (count - from) as f64 * st.lead + 2.0 * PAD;
                let whole = TOP - BOTTOM - head;
                if self.room() < need && (need <= whole || self.room() < 4.0 * st.lead + 2.0 * PAD) && self.y < TOP {
                    self.turn();
                    if r > 0 && head < 200.0 {
                        self.table_row(&set[0], 0, tall(&set[0]), &widths, st, PAD, true);
                    }
                }
                let fits = (((self.room() - 2.0 * PAD) / st.lead + 1e-6).floor() as usize).max(1).min(count - from);
                self.table_row(row, from, fits, &widths, st, PAD, r == 0);
                from += fits;
            }
        }
        self.gap(12.0);
    }
    /// A code block in monospace, keeping the indentations. A long line continues indented on the next one.
    fn code(&mut self, lines: &[String]) {
        const PAD: f64 = 9.0;
        let st = Style { size: 8.6, lead: 12.4, ..BODY };
        let most = ((WIDTH - 2.0 * PAD - 4.0) / self.measure("0", MONO, st.size)) as usize;
        let mut rows: Vec<String> = vec![];
        for line in lines {
            let mut left: Vec<char> = line.replace('\t', "    ").chars().filter(|c| !c.is_control()).collect();
            let indent = left.iter().take_while(|c| **c == ' ').count().min(most / 2);
            while left.len() > most {
                let cut = (most / 2..most).rev().find(|i| left[*i] == ' ').map_or(most, |i| i + 1);
                let rest = left.split_off(cut);
                rows.push(left.iter().collect());
                left = std::iter::repeat_n(' ', indent + 2).chain(rest).collect();
            }
            rows.push(left.into_iter().collect());
        }
        self.gap(2.0);
        let mut from = 0;
        while from < rows.len() {
            let height = |n: usize| n as f64 * st.lead + 2.0 * PAD;
            // A short block stays on one page.
            self.need(height((rows.len() - from).min(if rows.len() <= 24 { 24 } else { 4 })));
            let fits = (((self.room() - 2.0 * PAD) / st.lead + 1e-6).floor() as usize).clamp(1, rows.len() - from);
            let bottom = self.y - height(fits);
            self.fill(LEFT, bottom, WIDTH, height(fits), TINT);
            self.fill(LEFT, bottom, 2.0, height(fits), TEAL);
            for (i, row) in rows[from..from + fits].iter().enumerate() {
                let y = self.y - PAD - (i + 1) as f64 * st.lead + (st.lead - st.size) / 2.0 + st.size * 0.12;
                self.draw(&[Piece { text: row.clone(), face: MONO, link: None, width: 0.0 }], LEFT + PAD + 2.0, y, st.size, st.color);
            }
            self.y = bottom;
            from += fits;
        }
        self.gap(10.0);
    }
    #[allow(clippy::too_many_arguments)]
    fn table_row(&mut self, row: &[Vec<Line>], from: usize, count: usize, widths: &[f64], st: Style, pad: f64, head: bool) {
        let height = count as f64 * st.lead + 2.0 * pad;
        let bottom = self.y - height;
        if head {
            self.fill(LEFT, bottom, WIDTH, height, TINT);
        }
        self.fill(LEFT, bottom, WIDTH, 0.6, if head { TEAL } else { RULE });
        let mut x = LEFT + pad;
        for (cell, width) in row.iter().zip(widths) {
            for (i, line) in cell.iter().skip(from).take(count).enumerate() {
                let y = self.y - pad - (i + 1) as f64 * st.lead + (st.lead - st.size) / 2.0 + st.size * 0.12;
                self.draw(line, x, y, st.size, st.color);
            }
            x += width + 2.0 * pad;
        }
        self.y = bottom;
    }
    /// A picture as wide as the whole text or at most 400 points high. The caption fits on the same page.
    fn picture(&mut self, name: &str) -> bool {
        let Some(i) = self.pictures.iter().position(|p| p.name == name) else { return false };
        let (w, h) = (self.pictures[i].width as f64, self.pictures[i].height as f64);
        let scale = (WIDTH / w).min(400.0 / h);
        let (w, h) = (w * scale, h * scale);
        self.gap(4.0);
        self.need(h + 4.0 * SMALL.lead);
        self.y -= h;
        let (x, y) = (LEFT + (WIDTH - w) / 2.0, self.y);
        let op = format!("q\n{w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm\n/P{i} Do\nQ\n");
        self.ops().push_str(&op);
        self.gap(5.0);
        true
    }
    fn body(&mut self, text: &str) {
        let mut caption = false;
        let mut rows: Vec<Vec<String>> = vec![];
        let mut part = String::new();
        for b in blocks(text).into_iter().map(Some).chain([None]) {
            if let Some(Block::Row(cells)) = b {
                rows.push(cells);
                continue;
            }
            if !rows.is_empty() {
                self.table(&std::mem::take(&mut rows));
            }
            match b {
                Some(Block::Heading(n, t)) => {
                    if n <= 2 {
                        part = plain(&t);
                    }
                    self.heading(n, &spans(&t));
                }
                Some(Block::Item(d, t)) => {
                    let shift = d as f64 * 14.0;
                    self.marked("•", &spans(&t), Style { x: LEFT + shift, width: WIDTH - shift, ..BODY }, 17.0);
                }
                Some(Block::Numbered(n, t)) if crate::contents_part(&part) => {
                    let name = format!("{n}. {}", plain(&t));
                    let line = [Span { text: name.clone(), link: Some(Link::Chapter(name.clone())), ..Default::default() }];
                    self.para(&line, Style { width: WIDTH - 40.0, lead: 18.0, ..BODY }, 0.0);
                    self.contents.push((self.pages.len() - 1, self.y + 5.0, name));
                }
                Some(Block::Numbered(n, t)) if crate::cited_part(&part) => {
                    let st = Style { size: 9.0, lead: 12.8, ..BODY };
                    self.need(2.0 * st.lead);
                    self.sources.insert(n, (self.pages.len() - 1, self.y));
                    self.marked(&format!("{n}."), &spans(&t), st, 26.0);
                }
                Some(Block::Numbered(n, t)) => self.marked(&format!("{n}."), &spans(&t), BODY, 22.0),
                Some(Block::Picture(name)) => {
                    caption = self.picture(&name);
                    continue;
                }
                Some(Block::Code(lines)) => self.code(&lines),
                Some(Block::Text(t)) if caption => self.para(&spans(&t), SMALL, 11.0),
                Some(Block::Text(t)) => self.para(&spans(&t), BODY, 7.5),
                Some(Block::Row(_)) | None => {}
            }
            caption = false;
        }
    }
    fn target(&self, link: &Link) -> Option<(usize, f64)> {
        match link {
            Link::Source(n) => self.sources.get(n).copied(),
            Link::Chapter(name) => self.chapters.iter().find(|c| c.0 == *name).map(|c| (c.1, c.2)),
            Link::Url(_) => None,
        }
    }
    /// The page numbers into the table of contents and the footers when the number of pages is known.
    fn number(&mut self, title: &str) {
        let total = self.pages.len();
        let right = |me: &mut Self, page: usize, text: String, y: f64, size: f64, color: Rgb| {
            let width = me.measure(&text, 0, size);
            let mut op = format!("BT\n{}{:.2} {y:.2} Td\n", rgb(color), LEFT + WIDTH - width);
            me.show(&text, 0, size, &mut op);
            op.push_str("ET\n");
            me.pages[page].ops.push_str(&op);
        };
        for (page, y, name) in std::mem::take(&mut self.contents) {
            if let Some((at, _)) = self.target(&Link::Chapter(name)) {
                right(self, page, (at + 1).to_string(), y, BODY.size, SOFT);
            }
        }
        let mut short = tidy(title);
        while self.measure(&short, 0, 8.0) > WIDTH - 70.0 {
            short = short.trim_end_matches('…').trim_end().chars().rev().skip(1).collect::<Vec<_>>().into_iter().rev().collect::<String>() + "…";
        }
        for page in 0..total {
            let mut op = format!("BT\n{}{LEFT:.2} 36 Td\n", rgb(SOFT));
            self.show(&short, 0, 8.0, &mut op);
            op.push_str("ET\n");
            self.pages[page].ops.push_str(&op);
            right(self, page, format!("{} / {total}", page + 1), 36.0, 8.0, SOFT);
        }
    }
    fn write(self, title: &str, lang: Lang) -> Vec<u8> {
        let n = self.pages.len();
        // 1 catalogue, 2 page tree, 3 information, 4 bookmarks, 5.. pages and contents, then the others.
        let page_id = |i: usize| 5 + 2 * i;
        let mut objs: Vec<Vec<u8>> = vec![vec![]; 4 + 2 * n];
        fn stream(meta: &str, body: &[u8]) -> Vec<u8> {
            let mut o = format!("<< {meta} /Length {} >>\nstream\n", body.len()).into_bytes();
            o.extend_from_slice(body);
            o.extend_from_slice(b"\nendstream");
            o
        }
        fn packed(meta: &str, body: &[u8]) -> Vec<u8> {
            use std::io::Write;
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
            match z.write_all(body).and_then(|_| z.finish()) {
                Ok(v) => stream(&format!("{meta} /Filter /FlateDecode"), &v),
                Err(_) => stream(meta, body),
            }
        }
        let mut fonts = String::new();
        for (i, face) in self.faces.iter().enumerate() {
            let base = ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Courier", "Helvetica"][i];
            let Some(f) = &face.font else {
                objs.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>").into_bytes());
                let _ = write!(fonts, "/F{i} {} 0 R ", objs.len());
                continue;
            };
            if face.codes.is_empty() && face.wide.is_empty() {
                continue;
            }
            let name = format!("HXLRE{}+HexelSans{i}", ['A', 'B', 'C', 'D', 'E'][i]);
            let mut used: BTreeSet<u16> = face.wide.keys().copied().collect();
            let codes: Vec<(u8, u16)> = face.codes.iter().filter_map(|b| Some((*b, f.glyph(from_ansi(*b)?)?))).collect();
            used.extend(codes.iter().map(|c| c.1));
            let program = f.subset(&used);
            objs.push(packed(&format!("/Length1 {}", program.len()), &program));
            let file = objs.len();
            let em = |v: i16| (v as f64 * 1000.0 / f.units).round();
            objs.push(format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight 700 /StemV {} /FontFile2 {file} 0 R >>",
                em(f.bbox[0]), em(f.bbox[1]), em(f.bbox[2]), em(f.bbox[3]), if i == 2 { -9 } else { 0 }, em(f.ascent), em(f.descent), if i == 1 { 140 } else { 80 }
            ).into_bytes());
            let desc = objs.len();
            let widths: BTreeMap<u8, u16> = codes.into_iter().collect();
            let list: String = (32..=255u8).map(|b| format!("{:.0} ", widths.get(&b).map_or(0.0, |g| f.width(*g)))).collect();
            objs.push(format!("<< /Type /Font /Subtype /TrueType /BaseFont /{name} /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 255 /Widths [{list}] /FontDescriptor {desc} 0 R >>").into_bytes());
            let _ = write!(fonts, "/F{i} {} 0 R ", objs.len());
            if !face.wide.is_empty() {
                let list: String = face.wide.keys().map(|g| format!("{g} [{:.0}] ", f.width(*g))).collect();
                objs.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /CIDToGIDMap /Identity /W [{list}] /FontDescriptor {desc} 0 R >>").into_bytes());
                let cid = objs.len();
                let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /HexelU def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
                for part in face.wide.iter().collect::<Vec<_>>().chunks(100) {
                    let _ = writeln!(map, "{} beginbfchar", part.len());
                    for (g, c) in part {
                        let _ = writeln!(map, "<{g:04X}> <{:04X}>", **c as u32);
                    }
                    map.push_str("endbfchar\n");
                }
                map.push_str("endcmap end end");
                objs.push(stream("", map.as_bytes()));
                let unicode = objs.len();
                objs.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {unicode} 0 R >>").into_bytes());
                let _ = write!(fonts, "/G{i} {} 0 R ", objs.len());
            }
        }
        let mut images = String::new();
        for (i, p) in self.pictures.iter().enumerate() {
            let meta = format!("/Type /XObject /Subtype /Image /Width {} /Height {} /BitsPerComponent 8 /ColorSpace", p.width, p.height);
            objs.push(match (jpeg(&p.bytes), png_rgb(&p.bytes)) {
                (Some((_, _, 1)), _) => stream(&format!("{meta} /DeviceGray /Filter /DCTDecode"), &p.bytes),
                (Some(_), _) => stream(&format!("{meta} /DeviceRGB /Filter /DCTDecode"), &p.bytes),
                (None, Some(rgb)) => packed(&format!("{meta} /DeviceRGB"), &rgb),
                // A broken picture is shown empty and does not prevent the rest of the report.
                (None, None) => stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b""),
            });
            let _ = write!(images, "/P{i} {} 0 R ", objs.len());
        }
        for (i, page) in self.pages.iter().enumerate() {
            let mut notes = String::new();
            for (r, link) in &page.links {
                let action = match link {
                    Link::Url(u) if u.starts_with("https://") && u.is_ascii() => {
                        format!("/A << /S /URI /URI ({}) >>", u.replace('\\', "%5C").replace('(', "%28").replace(')', "%29"))
                    }
                    _ => match self.target(link) {
                        Some((p, y)) => format!("/Dest [{} 0 R /XYZ 0 {:.0} null]", page_id(p), y + 6.0),
                        None => continue,
                    },
                };
                let _ = write!(notes, "<< /Type /Annot /Subtype /Link /Border [0 0 0] /Rect [{:.2} {:.2} {:.2} {:.2}] {action} >> ", r[0], r[1], r[2], r[3]);
            }
            let id = page_id(i);
            objs[id - 1] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << {fonts}>> /XObject << {images}>> >> /Annots [{notes}] /Contents {} 0 R >>", id + 1).into_bytes();
            objs[id] = stream("", page.ops.as_bytes());
        }
        let first = objs.len() + 1;
        let marks = self.chapters.len();
        for (i, (name, page, y)) in self.chapters.iter().enumerate() {
            let mut o = format!("<< /Title {} /Parent 4 0 R /Dest [{} 0 R /XYZ 0 {:.0} null]", utf16(name), page_id(*page), y + 6.0);
            if i > 0 {
                let _ = write!(o, " /Prev {} 0 R", first + i - 1);
            }
            if i + 1 < marks {
                let _ = write!(o, " /Next {} 0 R", first + i + 1);
            }
            o.push_str(" >>");
            objs.push(o.into_bytes());
        }
        let kids: String = (0..n).map(|i| format!("{} 0 R ", page_id(i))).collect();
        objs[0] = format!("<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R /Lang ({}) /ViewerPreferences << /DisplayDocTitle true >> >>", lang.pick("fi-FI", "en-US")).into_bytes();
        objs[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").into_bytes();
        objs[2] = format!("<< /Title {} /Producer (Hexell Research) >>", utf16(title)).into_bytes();
        objs[3] = if marks > 0 {
            format!("<< /Type /Outlines /First {first} 0 R /Last {} 0 R /Count {marks} >>", first + marks - 1).into_bytes()
        } else {
            b"<< /Type /Outlines /Count 0 >>".to_vec()
        };
        let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = vec![];
        for (i, body) in objs.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            pdf.extend_from_slice(body);
            pdf.extend_from_slice(b"\nendobj\n");
        }
        let xref = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for off in offsets {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        pdf
    }
}
impl Report {
    pub fn pdf(&self) -> Vec<u8> {
        let mut l = Layout::new();
        l.pictures = self.pictures.clone();
        let (t, label) = (self.lang, self.kind().to_uppercase());
        l.para(&raw(&format!("{label} · HEXELL RESEARCH")), Style { size: 8.5, lead: 14.0, color: TEAL, bold: true, ..BODY }, 6.0);
        l.para(&raw(&self.title), Style { size: 24.0, lead: 31.0, bold: true, ..BODY }, 6.0);
        l.para(&raw(&say!(t, "Versio {}", "Version {}", self.revision)), SMALL, 6.0);
        if self.title != self.objective {
            l.para(&raw(t.pick("Tutkimuskysymys", "Research question")), Style { bold: true, ..SMALL }, 0.0);
            l.para(&raw(&self.objective), Style { size: 9.5, lead: 13.8, ..SMALL }, 4.0);
        }
        l.gap(5.0);
        let y = l.y;
        l.fill(LEFT, y, WIDTH, 1.2, TEAL);
        l.gap(10.0);
        if let Some(text) = &self.synthesis {
            l.para(&raw(self.origin_note()), if self.unsourced { Style { bold: true, ..BODY } } else { SMALL }, 0.0);
            if self.long_report().is_none() {
                l.heading(2, &raw(crate::long_report(t).trim_start_matches('#').trim()));
            }
            l.body(text);
        }
        self.evidence(&mut l);
        l.number(&self.title);
        l.write(&self.title, t)
    }
    /// The checked main sources of the themes and the share of confirmed ones.
    fn evidence(&self, l: &mut Layout) {
        l.heading(2, &raw(if self.synthesis.is_some() { self.themes_title() } else { self.lang.pick("Tarkistettu näyttö", "Checked evidence") }));
        let total = self.sections.len();
        let done = self.sections.values().filter(|s| !s.open).count();
        l.para(&raw(&format!("{} {done} / {total}", if self.unsourced {
            self.lang.pick("Teemoja, joissa väite kesti tarkistuksen", "Themes with a claim that survived checking")
        } else {
            self.lang.pick("Vahvistettuja teemoja", "Confirmed themes")
        })), SMALL, 0.0);
        l.need(20.0);
        let y = l.y - 8.0;
        l.fill(LEFT, y, WIDTH, 5.0, TINT);
        if done > 0 {
            l.fill(LEFT, y, WIDTH * done as f64 / total as f64, 5.0, TEAL);
        }
        l.y = y;
        l.gap(6.0);
        for s in self.order.iter().filter_map(|k| self.sections.get(k)) {
            l.heading(3, &raw(&s.heading));
            l.para(&raw(&s.claim), BODY, 3.0);
            let sources = s.sources.iter().map(|(loc, kind, reason)| (kind, None, loc, reason));
            let notes = s.notes.iter().map(|(claim, loc, kind, reason)| (kind, Some(claim), loc, reason));
            for (kind, claim, loc, reason) in sources.chain(notes) {
                let claim = claim.map_or(String::new(), |c| format!("{c} · "));
                let text = [
                    Span { text: format!("{kind} · "), bold: true, ..Default::default() },
                    Span { text: claim, ..Default::default() },
                    Span { text: loc.url.clone(), link: Some(Link::Url(loc.url.clone())), ..Default::default() },
                    Span { text: say!(self.lang, " · kappale {} · {reason}", " · paragraph {} · {reason}", loc.paragraph), ..Default::default() },
                ];
                l.marked("•", &text, SMALL, 14.0);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use crate::export::sample_report;
    fn has(pdf: &[u8], s: &str) -> bool {
        pdf.windows(s.len()).any(|w| w == s.as_bytes())
    }
    #[test]
    fn long_report_layout() {
        let mut rep = sample_report();
        let row = format!("| rivi | {} | 12 °C |\n", "sana ".repeat(60));
        let rows = row.repeat(40);
        rep.objective = "Pitkä kysymys, josta tehdään PDF".into();
        rep.title = "Lyhyt otsikko".into();
        rep.synthesis = Some(format!(
            "{}\n\nTeksti **vahva** [1] ≥ 5 ₂ ja 250 000 eläintä [9].\n\n## Sisällys\n\n1. Eka\n\n## 1. Eka\n\n| A | B | C |\n|---|---|---|\n{rows}\n{}\n\n## Lähdeluettelo\n\n1. <https://a.example/{}> · Otsikko\n",
            crate::LONG_REPORT,
            "Pitkä kappale jatkuu. ".repeat(400),
            "x".repeat(300)
        ));
        let pdf = rep.pdf();
        // The name is also written with two l's in the header of the PDF (D46, D55).
        assert!(has(&pdf, "HEXELL RESEARCH") && !has(&pdf, "HEXEL RESEARCH"));
        // Table marks do not leak into the text, a long table is divided over pages and the heading row is repeated.
        assert!(!has(&pdf, "|---") && !has(&pdf, "(| "));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.matches("/Type /Page ").count() > 6);
        assert!(text.matches("(A) Tj").count() > 3);
        assert!(has(&pdf, "250 000") && has(&pdf, "\\260C"));
        // The reference [1] leads to the list of sources and the table of contents to the chapter. A missing source gets no link.
        assert!(text.matches("/Dest [").count() >= 5 && has(&pdf, "/S /URI"));
        #[cfg(windows)]
        assert!(has(&pdf, "/FontFile2") && has(&pdf, "/ToUnicode") && !has(&pdf, "[1] ?"));
        // No line goes under the footer of the page.
        for line in text.lines().filter(|l| l.ends_with(" Td")) {
            let v: Vec<f64> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
            assert!(v[0] >= 60.0 && v[0] < 540.0 && (v[1] == 36.0 || v[1] > 60.0 && v[1] < 790.0), "{line}");
        }
    }
    #[test]
    fn pictures_are_embedded_once() {
        let rep = crate::picture::tests::illustrated();
        let pdf = rep.pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert_eq!(text.matches("/Subtype /Image").count(), 2);
        assert!(has(&pdf, "/Filter /DCTDecode") && has(&pdf, "/Width 320 /Height 180"));
        assert!(pdf.windows(crate::picture::tests::JPG.len()).any(|w| w == crate::picture::tests::JPG));
        assert_eq!((text.matches("/P0 Do").count(), text.matches("/P1 Do").count()), (1, 1));
        // The picture marking is not shown as text, the caption is shown.
        assert!(!has(&pdf, "kuvat/") && has(&pdf, "piirt\\344m\\344"), "{text}");
    }
    #[test]
    fn code_keeps_its_shape_in_every_format() {
        let mut rep = sample_report();
        let long = format!("    pitka = [{}]", "arvo, ".repeat(60));
        let many = "        askel += 1\n".repeat(150);
        rep.synthesis = Some(format!("{}\n\nTeksti ∈ joukko.\n\n```\nfor x ∈ X:  # [1]\n    y ← ⌊x[1] < 2⌋\n\n{long}\n{many}```\n\nLoppu.\n", crate::LONG_REPORT));
        let pdf = rep.pdf();
        let text = String::from_utf8_lossy(&pdf);
        // The indentation is kept, a long line continues indented and the block continues on the next page.
        assert!(has(&pdf, "(        askel += 1) Tj") && has(&pdf, "(      arvo, arvo") && text.matches("askel += 1").count() == 150);
        assert!(has(&pdf, "/F3 8.6 Tf") && !has(&pdf, "```") && !has(&pdf, "/Dest [5 0 R /XYZ 0 0"));
        // Characters that are not in the text font come from the symbol font and do not turn into question marks.
        #[cfg(windows)]
        assert!(has(&pdf, "/G4 8.6 Tf") && has(&pdf, "/G4 10.5 Tf") && !text.lines().any(|l| l.ends_with(") Tj") && l.contains('?')));
        for line in text.lines().filter(|l| l.ends_with(" Td")) {
            let v: Vec<f64> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
            assert!(v[1] == 36.0 || v[1] > 60.0 && v[1] < 790.0, "{line}");
        }
        let html = rep.html();
        assert!(html.contains("<pre>for x ∈ X:  # [1]\n    y ← ⌊x[1] &lt; 2⌋\n\n    pitka") && html.contains("askel += 1</pre><p>Loppu.</p>"));
        let mut word = zip::ZipArchive::new(std::io::Cursor::new(rep.docx().unwrap())).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut word.by_name("word/document.xml").unwrap(), &mut xml).unwrap();
        assert!(xml.contains("<w:pStyle w:val=\"Code\"/>") && xml.contains("<w:t xml:space=\"preserve\">    y ← ⌊x[1] &lt; 2⌋</w:t></w:r><w:r><w:br/></w:r>"));
        assert!(!xml.contains("```") && rep.markdown().contains("```\nfor x ∈ X:"));
        // Sample files to be looked at by eye when a folder is given.
        if let Some(dir) = std::env::var_os("HEXEL_SAMPLES") {
            std::fs::write(std::path::Path::new(&dir).join("koodi.pdf"), &pdf).unwrap();
            std::fs::write(std::path::Path::new(&dir).join("koodi.docx"), rep.docx().unwrap()).unwrap();
        }
    }
    #[test]
    fn empty_and_odd_input() {
        let mut rep = sample_report();
        rep.sections.clear();
        assert!(rep.pdf().ends_with(b"%%EOF\n"));
        rep.synthesis = Some("| a |\n\n# \n\n- \n\n|  |  |\n\n漢字 🙂 **\n\n![x](kuvat/puuttuu.jpg)\n\n![x](https://a.example/seuranta.png)\n".into());
        assert!(rep.pdf().ends_with(b"%%EOF\n") && rep.docx().is_ok());
    }
}
