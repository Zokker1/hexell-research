use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::Path,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const MAX: u64 = 64 << 20;
pub struct Selected {
    data: Vec<u8>,
    kind: String,
}
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
extern "C" {
    fn hexel_isolated() -> bool;
    fn hexel_pick(buf: *mut u16, count: u32) -> bool;
    fn hexel_pick_folder(buf: *mut u16, count: u32) -> bool;
    fn hexel_sandbox(root: *const u16, unique: *const u16) -> u32;
}
/// Opens the native Windows folder dialog and returns a validated local folder.
pub fn pick_folder() -> Result<std::path::PathBuf> {
    let mut buf = vec![0u16; 32768];
    if !unsafe { hexel_pick_folder(buf.as_mut_ptr(), buf.len() as u32) } {
        return Err("Valinta peruttiin".into());
    }
    let n = buf.iter().position(|v| *v == 0).ok_or("path")?;
    local_folder(Path::new(&String::from_utf16(&buf[..n])?))
}
/// Accepts only an existing local, absolute folder without links or junctions on the path.
pub fn local_folder(p: &Path) -> Result<std::path::PathBuf> {
    let name = p.to_str().ok_or("path")?;
    if name.starts_with("\\\\") || !p.is_absolute() || name.get(2..).is_none_or(|s| s.contains(':')) {
        return Err("Valitse paikallinen kansio".into());
    }
    use std::os::windows::fs::MetadataExt;
    for part in p.ancestors() {
        if fs::symlink_metadata(part)?.file_attributes() & 0x400 != 0 {
            return Err("Linkkiä ei sallita".into());
        }
    }
    if !fs::metadata(p)?.is_dir() {
        return Err("Valitse kansio".into());
    }
    Ok(p.to_path_buf())
}
impl Selected {
    pub fn pick() -> Result<Self> {
        let mut buf = vec![0u16; 32768];
        if !unsafe { hexel_pick(buf.as_mut_ptr(), buf.len() as u32) } {
            return Err("Valinta peruttiin".into());
        }
        let n = buf.iter().position(|v| *v == 0).ok_or("path")?;
        let name = String::from_utf16(&buf[..n])?;
        if name.starts_with("\\\\") || name.get(2..).is_none_or(|s| s.contains(':')) {
            return Err("Valitse paikallinen tiedosto".into());
        }
        let p = Path::new(&name);
        use std::os::windows::fs::MetadataExt;
        for part in p.ancestors() {
            if fs::symlink_metadata(part)?.file_attributes() & 0x400 != 0 {
                return Err("Linkkiä ei sallita".into());
            }
        }
        Self::capture(p)
    }

    pub fn capture(path: &Path) -> Result<Self> {
        let kind = path
            .extension()
            .and_then(|v| v.to_str())
            .ok_or("type")?
            .to_ascii_lowercase();
        if !matches!(
            kind.as_str(),
            "pdf"
                | "docx"
                | "pptx"
                | "xlsx"
                | "txt"
                | "md"
                | "epub"
                | "json"
                | "csv"
                | "jpg"
                | "jpeg"
                | "png"
        ) {
            return Err("unsupported".into());
        }
        let file = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .custom_flags(0x00200000)
            .open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX || meta.len() == 0 || meta.file_type().is_symlink() {
            return Err("size/type".into());
        }
        let mut data = vec![];
        file.take(MAX + 1).read_to_end(&mut data)?;
        if data.len() as u64 != meta.len() {
            return Err("changed".into());
        }
        Ok(Self { data, kind })
    }
    /// A file read from the network. The content is parsed only in the isolated reader like the user's attachment.
    pub fn from_bytes(kind: &str, data: &[u8]) -> Result<Self> {
        if kind != "pdf" || data.is_empty() || data.len() as u64 > MAX {
            return Err("unsupported".into());
        }
        Ok(Self {
            data: data.to_vec(),
            kind: kind.into(),
        })
    }
    pub fn parse(&self, reader: &Path) -> Result<Value> {
        let temp = tempfile::Builder::new()
            .prefix("hexel-")
            .rand_bytes(20)
            .tempdir()?;
        let dir = temp.path();
        fs::copy(reader, dir.join("reader.exe"))?;
        let mut f = fs::File::create(dir.join("input"))?;
        writeln!(f, "{}", self.kind)?;
        f.write_all(&self.data)?;
        drop(f);
        fs::File::create(dir.join("result"))?;
        fs::write(dir.join("private"), b"deny")?;
        #[cfg(debug_assertions)]
        let _probe = if std::env::var_os("HEXEL_OFFLINE").is_some() {
            let socket = std::net::TcpListener::bind("127.0.0.1:0")?;
            let mut f = OpenOptions::new().append(true).open(dir.join("input"))?;
            f.write_all(&socket.local_addr()?.port().to_le_bytes())?;
            fs::write(dir.join("probe"), b"1")?;
            Some(socket)
        } else {
            None
        };
        let name = format!(
            "Hexel.Reader.{}",
            dir.file_name().unwrap().to_string_lossy()
        );
        let code = unsafe {
            hexel_sandbox(
                wide(dir.as_os_str()).as_ptr(),
                wide(OsStr::new(&name)).as_ptr(),
            )
        };
        if code != 0 {
            return Err(format!("Eristetty lukija keskeytyi ({code})").into());
        }
        let output = fs::File::open(dir.join("result"))?;
        if output.metadata()?.len() > 16 << 20 {
            return Err("result too large".into());
        }
        let v: Value = serde_json::from_reader(output)?;
        if v["isolated"] != true
            || v["regions"].as_array().is_none_or(|items| {
                items.is_empty()
                    || items.iter().any(|r| {
                        !r["text"].is_string() || !r["at"].is_string() || !r["kind"].is_string()
                    })
            })
        {
            return Err("invalid output".into());
        }
        Ok(
            json!({"type":self.kind,"version":format!("{:x}",Sha256::digest(&self.data)),"document":v}),
        )
    }
}
pub fn worker() -> Result<()> {
    if !unsafe { hexel_isolated() } {
        return Err("isolation".into());
    }
    let path = std::env::current_exe()?.parent().unwrap().to_path_buf();
    if fs::File::open(path.join("private")).is_ok()
        || fs::File::create(path.join("escape")).is_ok()
        || OpenOptions::new()
            .write(true)
            .open(path.join("input"))
            .is_ok()
    {
        return Err("not isolated".into());
    }
    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut data = fs::read(path.join("input"))?;
    #[cfg(debug_assertions)]
    if std::env::args().nth(2).as_deref() == Some("probe") {
        let port = u16::from_le_bytes(data[data.len() - 2..].try_into()?);
        data.truncate(data.len() - 2);
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        if std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_secs(2)).is_ok()
        {
            return Err("network".into());
        }
    }
    let i = data.iter().position(|b| *b == 10).ok_or("type")?;
    let kind = std::str::from_utf8(&data[..i])?;
    let regions = parse::extract(kind, &data[i + 1..])?;
    let encoded = serde_json::to_vec(&json!({"regions":regions,"isolated":true}))?;
    if encoded.len() > 16 << 20 {
        return Err("size".into());
    }
    OpenOptions::new()
        .write(true)
        .open(path.join("result"))?
        .write_all(&encoded)?;
    Ok(())
}
pub fn permitted(
    document: &Value,
    version: &str,
    index: usize,
    approved: bool,
) -> Result<(String, String)> {
    if !approved || document["version"] != version {
        return Err("Lähetyslupa puuttuu tai aineisto muuttui".into());
    }
    let region = &document["document"]["regions"][index];
    let text = region["text"]
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .ok_or("Tyhjä kohta")?;
    let at = region["at"].as_str().ok_or("Kohta puuttuu")?;
    Ok((format!("{version} {at}"), text.into()))
}
mod package;
mod pages;
mod parse;
