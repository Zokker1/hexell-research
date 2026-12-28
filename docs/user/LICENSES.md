# Lisenssit ja alkuperä — Hexell Research 0.1.0

## Oma koodi (MIT, tiedosto LICENSE)
- `hexel-core`, `hexel-storage`, `hexel-engine`, `hexel-policy`, `hexel-providers`, `hexel-tools`, `hexel-reports`, `hexel-sandbox`, `hexel-experiments`, `hexel-documents`, `hexel-compute`, `hexel-bench`, `hexel-research`.

## Keskeiset ulkoiset riippuvuudet
- **Tauri 2** (MIT / Apache-2.0) — Windows WebView2 -sovelluskuori.
- **React 19 / Vite 7** (MIT) — paikallinen käyttöliittymä.
- **rusqlite** (MIT, bundled SQLite public domain) — paikallinen tietokanta.
- **reqwest** (MIT / Apache-2.0) — HTTP-kuljetin tiukalla SSRF-politiikalla.
- **zip / flate2 / sha2 / serde / serde_json / roxmltree / scraper / csv** (MIT / Apache-2.0).
- **lopdf** (MIT) — puhdas Rust-PDF-lukija. **PyMuPDF:ia ei sisällytetä** jakelupakettiin (lisenssirajaus vältetty).
- **playwright-core** (Apache-2.0) — vain kehitys- ja valinnainen selainajuri; ei niputeta `hexel-research.exe`-binääriin.

- Muut Rust-riippuvuudet ovat pääosin MIT- tai Apache-2.0-lisensoituja. Mukana on myös MPL-2.0 (esim. `cssparser`), Unicode-3.0, BSD-3-Clause, ISC ja Zlib. GPL-lisensoituja ei ole. Lisenssitekstejä ei ole vielä koottu jakelupakettiin.

Tarkat versiot on lukittu tiedostoihin `Cargo.lock` ja `apps/desktop/package-lock.json`.
