# Licences and origin — Hexell Research 0.1.0

## Own code (MIT, file LICENSE)
- `hexel-core`, `hexel-storage`, `hexel-engine`, `hexel-policy`, `hexel-providers`, `hexel-tools`, `hexel-reports`, `hexel-sandbox`, `hexel-experiments`, `hexel-documents`, `hexel-compute`, `hexel-bench`, `hexel-research`.

## Main external dependencies
- **Tauri 2** (MIT / Apache-2.0) — Windows WebView2 application shell.
- **React 19 / Vite 7** (MIT) — local user interface.
- **rusqlite** (MIT, bundled SQLite public domain) — local database.
- **reqwest** (MIT / Apache-2.0) — HTTP transport with a strict SSRF policy.
- **zip / flate2 / sha2 / serde / serde_json / roxmltree / scraper / csv** (MIT / Apache-2.0).
- **lopdf** (MIT) — a pure Rust PDF reader. **PyMuPDF is not included** in the distribution package (licence restriction avoided).
- **playwright-core** (Apache-2.0) — only a development and optional browser driver; not bundled into the `hexel-research.exe` binary.

- Other Rust dependencies are mostly MIT or Apache-2.0 licensed. MPL-2.0 (e.g. `cssparser`), Unicode-3.0, BSD-3-Clause, ISC and Zlib are also included. There are none under the GPL. The licence texts have not yet been gathered into the distribution package.

The exact versions are locked in the files `Cargo.lock` and `apps/desktop/package-lock.json`.
