# Valinnaiset tieteelliset laskentapaketit

Laskelmat (T18, D31) toimivat ilman ulkoisia kirjastoja käyttäen vain Pythonin vakiokirjastoa (`statistics`, `decimal`, `fractions`, `random`, `json`, `csv`, SVG-generointi).

Laboratorio (D34) käyttää lisäksi koneen Pythoniin asennettuja kirjastoja `numpy`, `scipy`, `pandas`, `scikit-learn`, `sympy`, `networkx` ja `statsmodels`. Muita ei vielä käytetä. Hexell kopioi ne ja niiden tarvitsemat osat omaan kansioonsa `laboratorio`, kirjaa versiot ja uusii kopion, kun versiot vaihtuvat.

Sovellus **ei asenna** paketteja automaattisesti verkosta. Alla luetellut valinnaiset paketit ovat käyttäjän erikseen asennettavissa. Jos paketti puuttuu, käyttöliittymä ja diagnostiikka ilmoittavat sen tilan rehellisesti muodossa `unavailable`.

## Python-paketit

| Paketti | Käyttötarkoitus |
|---|---|
| `numpy` | Numeerinen taulukko- ja matriisilaskenta |
| `scipy` | Optimointi, integrointi, jakaumat ja testit |
| `sympy` | Symbolinen algebra ja yhtälönratkaisu |
| `pandas` | Taulukkoaineistojen muokkaus |
| `matplotlib` | Kuvaajat ja visualisoinnit |
| `duckdb` | Paikallinen analyyttinen SQL-moottori |
| `mpmath` | Mielivaltaisen tarkkuuden laskenta |
| `pint` | Fysikaalisten yksiköiden tarkistus |
| `networkx` | Graafi- ja verkkoanalyysi |
| `ortools` | Yhdistelmäoptimointi ja rajoiteratkaisu |
| `statsmodels` | Tilastomallit ja regressioanalyysi |
| `scikit-learn` | Koneoppiminen ja ristiinvalidointi |
| `simpy` | Tapahtumapohjainen simulointi |
| `z3-solver` | SMT-ratkaisija ja vastaesimerkkien haku (`unknown` ei ole todistus) |

Käyttäjän `site-packages`-hakemistoa ei anneta eristetylle ohjelmalle. Mallin kirjoittama ohjelma näkee vain Hexellin tekemän kopion, johon se ei voi kirjoittaa. Asennetut versiot kirjataan jokaisen kokeen tietoihin.

## Ulkoiset työkalut

- **Lean 4** (`lean`): muodollinen todistustarkistin. Puuttuva binääri merkitään aina `unavailable`, eikä keskeneräistä `sorry`-todistusta hyväksytä todistukseksi.
- **SageMath** (`sage`): algebrallinen laskentaympäristö. Yhteensopimaton tai puuttuva asennus merkitään `unavailable`.
