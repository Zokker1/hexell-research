#![windows_subsystem = "windows"]
fn main() {
    if std::env::args().nth(1).as_deref() != Some("--hexel-document") {
        std::process::exit(13)
    }
    if hexel_documents::worker().is_err() {
        std::process::exit(14)
    }
}
