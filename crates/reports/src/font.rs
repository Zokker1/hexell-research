//! Reading a Windows TrueType font and embedding the characters used in the PDF.
use std::collections::{BTreeMap, BTreeSet};

pub struct Font {
    data: Vec<u8>,
    tables: BTreeMap<[u8; 4], (usize, usize)>,
    cmap: BTreeMap<u32, u16>,
    advances: usize,
    pub units: f64,
    pub bbox: [i16; 4],
    pub ascent: i16,
    pub descent: i16,
}
fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}
impl Font {
    /// The first font found in the Windows font folder.
    pub fn system(names: &[&str]) -> Option<Self> {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
        names.iter().find_map(|n| Self::parse(std::fs::read(dir.join(n)).ok()?))
    }
    pub fn parse(data: Vec<u8>) -> Option<Self> {
        let mut tables = BTreeMap::new();
        for i in 0..u16_at(&data, 4)? as usize {
            let at = 12 + i * 16;
            let (from, len) = (u32_at(&data, at + 8)?, u32_at(&data, at + 12)?);
            data.get(from..from.checked_add(len)?)?;
            tables.insert(data.get(at..at + 4)?.try_into().ok()?, (from, len));
        }
        let at = |t: &[u8; 4]| tables.get(t).map(|v: &(usize, usize)| v.0);
        let (head, hhea, cm) = (at(b"head")?, at(b"hhea")?, at(b"cmap")?);
        at(b"glyf")?;
        at(b"loca")?;
        at(b"hmtx")?;
        let mut cmap = BTreeMap::new();
        for i in 0..u16_at(&data, cm + 2)? as usize {
            let rec = cm + 4 + i * 8;
            let sub = cm + u32_at(&data, rec + 4)?;
            if (u16_at(&data, rec)?, u16_at(&data, rec + 2)?) != (3, 1) || u16_at(&data, sub)? != 4 {
                continue;
            }
            let seg = u16_at(&data, sub + 6)? as usize;
            for k in (0..seg).step_by(2) {
                let end = u16_at(&data, sub + 14 + k)?;
                let start = u16_at(&data, sub + 16 + seg + k)?;
                let delta = u16_at(&data, sub + 16 + 2 * seg + k)?;
                let ro = sub + 16 + 3 * seg + k;
                let range = u16_at(&data, ro)? as usize;
                for c in start..=end {
                    let gid = if range == 0 {
                        c.wrapping_add(delta)
                    } else {
                        match u16_at(&data, ro + range + 2 * (c - start) as usize) {
                            Some(g) if g != 0 => g.wrapping_add(delta),
                            _ => 0,
                        }
                    };
                    if gid != 0 && c != 0xffff {
                        cmap.insert(c as u32, gid);
                    }
                }
            }
        }
        if cmap.is_empty() {
            return None;
        }
        let i16_at = |p| u16_at(&data, p).map(|v| v as i16);
        Some(Self {
            units: u16_at(&data, head + 18).filter(|v| *v > 0)? as f64,
            bbox: [i16_at(head + 36)?, i16_at(head + 38)?, i16_at(head + 40)?, i16_at(head + 42)?],
            ascent: i16_at(hhea + 4)?,
            descent: i16_at(hhea + 6)?,
            advances: u16_at(&data, hhea + 34).filter(|v| *v > 0)? as usize,
            tables,
            cmap,
            data,
        })
    }
    pub fn glyph(&self, c: char) -> Option<u16> {
        self.cmap.get(&(c as u32)).copied()
    }
    /// The width of a character in thousandths.
    pub fn width(&self, gid: u16) -> f64 {
        let at = self.tables[b"hmtx"].0 + 4 * (gid as usize).min(self.advances - 1);
        u16_at(&self.data, at).unwrap_or(0) as f64 * 1000.0 / self.units
    }
    fn outline(&self, gid: u16) -> Option<&[u8]> {
        let long = u16_at(&self.data, self.tables[b"head"].0 + 50)? != 0;
        let (loca, len) = self.tables[b"loca"];
        let g = gid as usize;
        let size = if long { 4 } else { 2 };
        if (g + 2) * size > len {
            return None;
        }
        let read = |i: usize| if long { u32_at(&self.data, loca + i * 4) } else { Some(u16_at(&self.data, loca + i * 2)? as usize * 2) };
        let (from, to) = (read(g)?, read(g + 1)?);
        let (base, glyf_len) = self.tables[b"glyf"];
        (from < to && to <= glyf_len).then(|| &self.data[base + from..base + to])
    }
    /// A font that has only the shapes of the given characters. The numbers of the characters are kept.
    pub fn subset(&self, used: &BTreeSet<u16>) -> Vec<u8> {
        let mut keep: BTreeSet<u16> = used.clone();
        keep.insert(0);
        let mut todo: Vec<u16> = keep.iter().copied().collect();
        while let Some(g) = todo.pop() {
            let Some(o) = self.outline(g).filter(|o| u16_at(o, 0).is_some_and(|n| (n as i16) < 0)) else { continue };
            let mut at = 10;
            while let (Some(flags), Some(part)) = (u16_at(o, at), u16_at(o, at + 2)) {
                if keep.insert(part) {
                    todo.push(part);
                }
                at += 4 + if flags & 1 != 0 { 4 } else { 2 };
                at += if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
        let count = u16_at(&self.data, self.tables[b"maxp"].0 + 4).unwrap_or(0);
        let (mut glyf, mut loca) = (vec![], vec![]);
        for g in 0..count {
            loca.extend((glyf.len() as u32).to_be_bytes());
            if keep.contains(&g) {
                glyf.extend_from_slice(self.outline(g).unwrap_or(&[]));
                glyf.resize(glyf.len().next_multiple_of(4), 0);
            }
        }
        loca.extend((glyf.len() as u32).to_be_bytes());
        let mut parts: Vec<([u8; 4], Vec<u8>)> = vec![];
        for tag in [b"cmap", b"cvt ", b"fpgm", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"prep"] {
            let Some(&(from, len)) = self.tables.get(tag) else { continue };
            let mut body = self.data[from..from + len].to_vec();
            match tag {
                b"glyf" => body = std::mem::take(&mut glyf),
                b"loca" => body = std::mem::take(&mut loca),
                b"head" => {
                    body[8..12].fill(0);
                    body[50..52].copy_from_slice(&1u16.to_be_bytes());
                }
                _ => {}
            }
            parts.push((*tag, body));
        }
        let n = parts.len() as u16;
        let power = n.ilog2() as u16;
        let range = 16 * (1 << power);
        let mut out = vec![0, 1, 0, 0];
        for v in [n, range, power, n * 16 - range] {
            out.extend(v.to_be_bytes());
        }
        let sum = |d: &[u8]| {
            d.chunks(4).fold(0u32, |s, c| {
                let mut w = [0; 4];
                w[..c.len()].copy_from_slice(c);
                s.wrapping_add(u32::from_be_bytes(w))
            })
        };
        let mut at = 12 + parts.len() * 16;
        for (tag, body) in &parts {
            out.extend(tag);
            for v in [sum(body), at as u32, body.len() as u32] {
                out.extend(v.to_be_bytes());
            }
            at += body.len().next_multiple_of(4);
        }
        let mut head = 0;
        for (tag, body) in &parts {
            if tag == b"head" {
                head = out.len();
            }
            out.extend(body);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        let fix = 0xB1B0AFBAu32.wrapping_sub(sum(&out));
        out[head + 8..head + 12].copy_from_slice(&fix.to_be_bytes());
        out
    }
}
