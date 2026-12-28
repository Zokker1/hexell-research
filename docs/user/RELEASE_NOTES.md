# Hexell Research 0.1.0 — Julkaisutiedot

- **Tila**: Allekirjoittamaton Windows x64 -alfaversio (`signed: false`).
- **Kohteet**: `x86_64-pc-windows-msvc`, vaatii WebView2 Runtimen.
- **Testattu ilman verkkoa**: Hyväksyntäsarja T01–T24 (88 hyväksymiskoetta).
- **Kokeiltu oikeilla palveluilla**:
  - Kokonaisia tutkimuksia DeepSeekillä ja OpenRouterin malleilla, myös ilmaisella mallilla. Ajot kestivät noin 20 minuutista reiluun tuntiin.
  - Tiede- ja terveystietokannat OpenAlex, Europe PMC, arXiv (DataCiten kautta) ja ClinicalTrials.gov.
  - Laatu on mitattu vain neljällä kysymyksellä, ja arvioijana oli tekoälyavustaja.
- **Ei kokeiltu järjestelmällisesti**:
  - Mallipalvelut OpenAI, Anthropic, Gemini ja Mistral sekä paikalliset mallit.
  - Lean 4 ja SageMath.
  - Asennus puhtaaseen Windowsiin. NSIS- tai MSI-asennuspakettia ja koodiallekirjoitusta ei ole.
  - Keskeytyneen raportin kirjoittaminen loppuun oikealla mallilla.
- **Palautuminen**: Asennus ja päivitys eivät muokkaa tai poista olemassa olevaa `library.sqlite`-tietokantaa. Poisto (`uninstall.ps1`) säilyttää käyttäjän datan ilman erillistä `-PurgeData`-vahvistusta.
