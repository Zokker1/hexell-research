use super::*;
use windows::{
    Data::Pdf::PdfDocument,
    Graphics::Imaging::BitmapDecoder,
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream as Memory},
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};
fn stream(data: &[u8]) -> Result<Memory> {
    let m = Memory::new()?;
    let w = DataWriter::new()?;
    w.WriteBytes(data)?;
    m.WriteAsync(&w.DetachBuffer()?)?.join()?;
    m.Seek(0)?;
    Ok(m)
}
fn ocr(m: &Memory) -> Result<String> {
    m.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(m)?.join()?;
    if decoder.PixelWidth()? as u64 * decoder.PixelHeight()? as u64 > 24000000 {
        return Err("resolution".into());
    }
    let bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    Ok(engine.RecognizeAsync(&bitmap)?.join()?.Text()?.to_string())
}
pub fn read(kind: &str, data: &[u8]) -> Result<Vec<Value>> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    if kind != "pdf" {
        if !(kind == "png" && data.starts_with(b"\x89PNG\r\n\x1a\n")
            || matches!(kind, "jpg" | "jpeg") && data.starts_with(&[255, 216, 255]))
        {
            return Err("image".into());
        }
        let m = stream(data)?;
        let d = BitmapDecoder::CreateAsync(&m)?.join()?;
        let (width, height) = (d.PixelWidth()?, d.PixelHeight()?);
        let text = ocr(&m).unwrap_or_default();
        return Ok(vec![
            json!({"at":"kuva 1","kind":"image","width":width,"height":height,"text":text,"ocr":true,"uncertain":true}),
        ]);
    }
    if !data.starts_with(b"%PDF-") {
        return Err("signature".into());
    }
    let doc = lopdf::Document::load_mem(data)?;
    if doc.is_encrypted() {
        return Err("encrypted".into());
    }
    let mut out = vec![];
    let mut render = None;
    for n in doc.get_pages().keys().copied() {
        let text = doc.extract_text(&[n]).unwrap_or_default();
        let at = format!("sivu {n}");
        if text.trim().is_empty() {
            let scan = (|| -> Result<String> {
                if render.is_none() {
                    render = Some(PdfDocument::LoadFromStreamAsync(&stream(data)?)?.join()?)
                }
                let page = render.as_ref().unwrap().GetPage(n - 1)?;
                let pixels = Memory::new()?;
                page.RenderToStreamAsync(&pixels)?.join()?;
                ocr(&pixels)
            })();
            let text = scan.unwrap_or_default();
            out.push(json!({"at":at,"page":n,"kind":if text.trim().is_empty(){"unreadable"}else{"ocr"},"text":text,"uncertain":true}));
        } else {
            for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                let typ = if line.contains('|') || line.contains('\t') {
                    "table"
                } else if line.starts_with('*') {
                    "footnote"
                } else {
                    "text"
                };
                out.push(json!({"at":format!("{at} ¶{}",i+1),"page":n,"kind":typ,"text":line}))
            }
        }
    }
    Ok(out)
}
