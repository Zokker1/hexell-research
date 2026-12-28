# Työkalurekisteri

Toteuta hakemisto, josta malli saa aluksi vain sallitut nimet ja lyhyet kuvaukset. tools.search etsii käyttötarkoituksella ja tools.describe palauttaa valitun skeeman. Lomake ja mallikutsut käyttävät samaa rekisteriä. Isäntä myöntää rajatun, työpyyntöön sidotun valtuuden vasta parametrien tarkistuksen jälkeen.

Työkalukuvaus sisältää nimen, version, syöte- ja tulosskeeman, paikallisuuden, verkkoalueet, tiedostooikeuden, hintatavan, peruutustuen, sivutuksen, välimuistiehdon ja saatavuuden syyn. Erota installed, configured, tested ja unavailable. Käyttöliittymä näyttää syyn. Pelkkä nimi ei osoita toteutettua liitäntää.

## Toimitusmatriisi

Kukin mainittu liitin tarvitsee pyynnön muodostuksen, normalisoidun vastauksen, aidon virhepolun ja päivätyn protokollatestin. Palvelukohtainen avain tai lisenssi voi estää käytön. Silloin näytä puuttuva edellytys ja jätä live-kuitti avoimeksi. Älä kierrä käyttöehtoja tai kirjautumista.

| Kortti | Työkalut ja tulos |
|---|---|
| T09 web | Brave Search tai Tavily, HTTP-lukija, artikkelipoiminta, linkit, sitemap, RSS, Wayback-saatavuus ja sivuvertailu. Tuloksena luvallinen sivuversio, päivä, paikannin, tyyppi ja mahdolliset aukot. |
| T15 files | PyMuPDF tai lisenssiltään sopiva PDF-lukija, Docling, OCR, toimistoasiakirjat, EPUB, CSV, JSON, Markdown, kuvat. Paikannin on sivu ja alue, dia, taulukko ja solu tai tekstiväli. |
| T16 science | OpenAlex viittauksiin, Crossref ja sen Retraction Watch -tiedot, Semantic Scholar, arXiv, PubMed, Europe PMC, Unpaywall, DataCite ja Zenodo. Erota viittaaminen, lähteen tukeminen, korjaus ja takaisinvetotieto. |
| T17 data | StatFin/PxWeb, Eurostat, World Bank, OECD, FRED, Our World in Data, Avoindata.fi, Hugging Face Datasets ja Kaggle. Erota metatietohaku ja aineiston lataus. |
| T17 market | GitHub repositoriot, julkaisut, issues ja PR, npm, PyPI, Hacker News, Stack Exchange ja luvallinen Reddit-rajapinta. Hinnoittelusivut ja muutokset web-työkalun kautta. |
| T18–19 compute | Eristetty Python, NumPy, SciPy, SymPy, pandas, Matplotlib, DuckDB, mpmath ja Pint. Toteuta kokeen luonti, suoritus, toisto ja vertailu. |
| T19 valinnaiset analyysipaketit | NetworkX, OR-Tools, statsmodels, scikit-learn, SimPy, Z3, Lean 4 ja SageMath erillisinä kykyinä. Tunnista versio ja aja oikea esimerkkikoe asennetulle paketille. Yhteensopimaton ympäristö merkitään avoimeksi. |
| T20 browser | Playwright vain, jos tavallinen lukija ei riitä. Eristetty konteksti, rajattu selaus ja kuvakaappaus. |
| T20 MCP | Rajattu asiakas, palvelimen ja työkalujen hyväksyntä, listaus, kuvaus, kutsu, peruutus ja aikakatkaisu. |

## Työn valinta

Käytä suoraan alkuperäistä tilastoa kun käyttäjä kysyy lukua. Hae ennen dataa muuttujat, yksiköt, ajanjakso ja revisio. Älä luovuta koko aineistoa mallille, jos paikallinen rajattu lasku riittää. Tutkimusjulkaisuissa seuraa viittauksia molempiin suuntiin päätösvaikutuksen mukaan ja katkaise syklit identiteetin perusteella. Markkinatutkimuksessa pidä tunnisteet ja koonnit, vältä henkilötietoja.

Tarkista [Braven](https://brave.com/search/api/) tai [Tavilyn](https://docs.tavily.com) ehdot ennen pysyvää tallennusta. Hakuvastausten tallennus oletuksena pois. Hae alkuperäinen lähde sen omilla ehdoilla. Estä automaattinen kokotekstin arkistointi puuttuvalla luvalla. Lähteen katoaminen jättää näkyviin tarkistustilan. Lue sivutettu aineisto jatkotunnisteella. Toistuva sama tunniste on virhe. Näytä todellinen kattavuus.

Dokumenteissa erilliset tilat löydetty, purettu, analysoitu, tarkistettu ja virhe. Laske yksilölliset alueet, älä yhteenlaskettuja toistokertoja. OCR-epävarmuus ja tekstin puuttuminen näkyvät viitteessä. Lähetä kuva vain siihen kykenevälle sallitulle profiilille.

Sisäinen tutkimusrekisteri tarjoaa operaatiot objective.add, hypothesis.compare, evidence.link, conflict.open, assumption.track, gap.review, experiment.replay, branch.merge, citation.check ja report.patch. Nämä ovat isännän validoituja toimintoja. Malli ei saa muuttaa laskutus-, lupa- tai todistusrekisteriä suoraan.
