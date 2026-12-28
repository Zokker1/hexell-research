//! The working folder chosen by the user. The reports and exports of a study are written
//! to the folder `<working folder>/Hexell Research/<date>-<topic>-<identifier>/`.
//! Without a working folder the exports go to the application's own data folder as before.
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Workspace {
    file: PathBuf,
    root: Mutex<Option<PathBuf>>,
}

impl Workspace {
    pub fn load(home: &Path) -> Self {
        let file = home.join("workspace.json");
        let root = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v["root"].as_str().map(PathBuf::from))
            .and_then(|p| hexel_documents::local_folder(&p).ok());
        Self {
            file,
            root: Mutex::new(root),
        }
    }
    pub fn root(&self) -> Option<PathBuf> {
        self.root.lock().ok().and_then(|r| r.clone())
    }
    pub fn set(&self, root: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
        let root = match root {
            Some(p) => Some(hexel_documents::local_folder(&p).map_err(|e| e.to_string())?),
            None => None,
        };
        let body = serde_json::json!({ "root": root.as_ref().and_then(|p| p.to_str()) });
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&body).map_err(|e| e.to_string())?)
            .and_then(|_| std::fs::rename(&tmp, &self.file))
            .map_err(|_| "Työkansion tallennus epäonnistui")?;
        *self.root.lock().map_err(|_| "Lukittu")? = root.clone();
        Ok(root)
    }
}

/// A short topic suitable for a file name: letters and digits are kept, anything else becomes a dash.
pub fn slug(objective: &str) -> String {
    let mut out = String::new();
    for c in objective.trim().chars() {
        if out.chars().count() >= 40 {
            break;
        }
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "tutkimus".into()
    } else {
        out
    }
}

fn day(secs: u64) -> String {
    // The Gregorian date from UNIX time (UTC), no external dependencies.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The study's own subfolder in the working folder. The name is formed only from the cleaned
/// topic and the hexadecimal characters of the identifier, so it cannot point outside the working folder.
pub fn run_dir(root: &Path, id: &str, objective: &str, created: u64) -> Result<PathBuf, String> {
    let tag: String = id
        .trim_start_matches("web-")
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(8)
        .collect();
    let base = root.join("Hexell Research");
    // The same study always uses the same folder even if the day changes. A study started before the change of name (D46)
    // continues in the old folder `Hexel Research`.
    for entries in [&base, &root.join("Hexel Research")].into_iter().filter_map(|b| std::fs::read_dir(b).ok()) {
        for e in entries.flatten() {
            let name = e.file_name();
            if !tag.is_empty()
                && name.to_str().is_some_and(|n| n.ends_with(&format!("-{tag}")))
                && e.file_type().is_ok_and(|t| t.is_dir())
            {
                return Ok(e.path());
            }
        }
    }
    let dir = base.join(format!("{}-{}-{}", day(created), slug(objective), tag));
    std::fs::create_dir_all(&dir).map_err(|_| "Työkansioon ei voi kirjoittaa")?;
    Ok(dir)
}

/// Writes a file atomically (temporary file + renaming).
pub fn write_replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension("hexel-tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|_| "Työkansioon ei voi kirjoittaa")?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| "Tallennus epäonnistui")?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|_| "Tallennus epäonnistui".into())
}

/// Writes a new file. An earlier export that the user may have edited is not replaced:
/// the same content returns the existing file, otherwise a number is added to the name.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    let stem = path.file_stem().and_then(|s| s.to_str()).ok_or("Tiedostonimi")?;
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    for n in 1..1000 {
        let target = if n == 1 { path.to_path_buf() } else { path.with_file_name(format!("{stem} ({n}).{ext}")) };
        match std::fs::File::create_new(&target) {
            Ok(mut f) => {
                return f
                    .write_all(bytes)
                    .and_then(|_| f.sync_all())
                    .map(|_| target)
                    .map_err(|_| "Tallennus epäonnistui".into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&target).is_ok_and(|old| old == bytes) {
                    return Ok(target);
                }
            }
            Err(_) => return Err("Kansioon ei voi kirjoittaa".into()),
        }
    }
    Err("Kansiossa on liikaa samannimisiä vientejä".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slug_and_day() {
        assert_eq!(slug("Kävijämäärän tarkistus 2025!"), "kävijämäärän-tarkistus-2025");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("   "), "tutkimus");
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_797_724_800), "2026-12-20");
    }
    #[test]
    fn workspace_roundtrip_and_run_dir() {
        let home = std::env::temp_dir().join(format!("hexel-ws-{}", std::process::id()));
        let root = home.join("projekti");
        std::fs::create_dir_all(&root).unwrap();
        let ws = Workspace::load(&home);
        assert!(ws.root().is_none());
        assert!(ws.set(Some(PathBuf::from("suhteellinen"))).is_err());
        assert!(ws.set(Some(root.join("puuttuu"))).is_err());
        ws.set(Some(root.clone())).unwrap();
        assert_eq!(Workspace::load(&home).root(), Some(root.clone()));
        let dir = run_dir(&root, "web-0123abcd-ffff", "Aihe / ..\\x", 1_797_724_800).unwrap();
        assert!(dir.starts_with(root.join("Hexell Research")));
        assert_eq!(dir.file_name().unwrap(), "2026-12-20-aihe-x-0123abcd");
        assert_eq!(run_dir(&root, "web-0123abcd-ffff", "muu", 1_900_000_000).unwrap(), dir);
        // A study started before the change of name continues in the old folder, a new one goes to the new folder.
        let old = root.join("Hexel Research").join("2026-12-19-vanha-4567cdef");
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(run_dir(&root, "web-4567cdef-0000", "vanha", 1_900_000_000).unwrap(), old);
        assert!(run_dir(&root, "web-89abcdef-0000", "uusi", 1_900_000_000).unwrap().starts_with(root.join("Hexell Research")));
        write_replace(&dir.join("raportti.md"), b"a").unwrap();
        write_replace(&dir.join("raportti.md"), b"b").unwrap();
        assert_eq!(std::fs::read(dir.join("raportti.md")).unwrap(), b"b");
        let file = dir.join("raportti-v3.docx");
        assert_eq!(write_new(&file, b"a").unwrap(), file);
        assert_eq!(write_new(&file, b"a").unwrap(), file);
        std::fs::write(&file, b"oma muokkaus").unwrap();
        assert_eq!(write_new(&file, b"a").unwrap(), dir.join("raportti-v3 (2).docx"));
        assert_eq!(std::fs::read(&file).unwrap(), b"oma muokkaus");
        ws.set(None).unwrap();
        assert!(Workspace::load(&home).root().is_none());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
