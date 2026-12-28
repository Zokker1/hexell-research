use super::*;
pub fn extract(kind: &str, data: &[u8]) -> Result<Vec<Value>> {
    let mut out = vec![];
    match kind {
        "txt" | "md" => {
            for (i, line) in std::str::from_utf8(data)?.lines().enumerate() {
                if line.contains('\0') {
                    return Err("binary".into());
                }
                out.push(json!({"at":format!("rivi {}",i+1),"text":line,"kind":"text"}))
            }
        }
        "json" => {
            let v: Value = serde_json::from_slice(data)?;
            out.push(json!({"at":"$","text":v.to_string(),"kind":"json"}))
        }
        "csv" => {
            for (i, row) in csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(data)
                .records()
                .enumerate()
            {
                for (j, cell) in row?.iter().enumerate() {
                    out.push(json!({"at":format!("R{}C{}",i+1,j+1),"text":cell,"kind":"table"}))
                }
            }
        }
        "pdf" | "png" | "jpeg" | "jpg" => out = pages::read(kind, data)?,
        "docx" | "pptx" | "xlsx" | "epub" => out = package::read(kind, data)?,
        _ => return Err("unsupported".into()),
    }
    if out.is_empty() {
        return Err("empty".into());
    }
    Ok(out)
}
