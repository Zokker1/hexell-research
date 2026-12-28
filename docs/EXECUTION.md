# Toteutusjärjestys yhden istunnon sisällä

## Ensimmäinen kortti ilman arvailua

1. Aja [alkutarkistus](../START_HERE.md). Tarkista lisäksi `node --version`, `npm.cmd --version`, `rustup show active-toolchain` ja `cargo --version`. Windowsissa varmista MSVC:n linkitys pienellä tilapäisellä Rust-ohjelmalla ja WebView2:n saatavuus. Älä korvaa koko projektikansiota generaattorilla. Luo sovellus tyhjään apps/desktop-alikansioon. Älä nimeä juurta uudelleen.
2. Luo ensin workspace, Tauri-isäntä ja pieni hexel-core-versiotesti. T01:n tyhjä kirjasto ei tarvitse kantaa. Sovelluksen versio johdetaan Cargo-paketista. Tarkista myös Tauri-konfiguraation version yhdenmukaisuus. Vasta T02 kytkee levytallennuksen.
3. Toteuta Vite-frontend, npm-skriptit ja app_info. Luo riippuvuuslukot. Hae lukitut riippuvuudet ennen offline-koetta. Jos Tauri generoi skeematiedostoja, generoi vakaa versio ennen porttia. Älä poista tai piilota testin aikana muuttuvia tuotantotiedostoja.
4. Tee hyväksymistestille erillinen debug-käännös, joka käyttää tyhjää profiilia ja suljettua testikuljetusta. Käynnistä paketoitua paikallista fronttia käyttävä ikkuna. Lue käyttöliittymän todella näyttämä versionumero Windowsin automaatiorajapinnasta, vertaa Cargo-versioon ja sulje ikkuna hallitusti. Älä testaa pelkkää Rust-funktiota tai anna itse syötettyä odotusarvoa tuotteen mitattuna tuloksena. Käynnistysdiagnostiikka ei saa olla julkaisu-IPC.
5. Tee ensin pieni yksikkötesti, sitten yksi nimetty Gate-metodi kerrallaan. Keskeneräinen focus on odotetusti punainen, kunnes kaikki nimet on toteutettu. Aja portti vasta koko kortin valmistuttua. Uusi T01:n README-osiot ennen hyväksyntäajoa.

## Pieni konteksti, monta työjaksoa

Käytä yhden istunnon aikana tarvittaessa useita pieniä muutoksia. Rajoita yksi työjakso yhteen tuotepolkuun ja sen koetapaukseen. Esimerkiksi T14:n työtunniste voi olla T14/Gemini/tool-turn. Se on CURRENTin työmuisti, ei uusi portti. Älä lataa kaikkia 24 tehtävää tai alkuperäisiä tutkimusmuistioita kerralla.

| Kortit | Kytke ensin | Pidä myöhempi vastuu erillään |
|---|---|---|
| T01–T02 | versio ja tyhjä kirjasto → SQLite → tilakuva | ei verkkoa eikä oikeaa mallia |
| T03–T05 | toistin → ohjain → komennot → kulut | käytä synteettistä aikaa ja työnkulutusta |
| T06 | oikea ikkuna ohjaa samaa moottoria | vain käyttäjän valitsema demo käyttää toistinta |
| T07–T09 | palvelusovitin → työkalujen käyttöoikeudet → lähteet | ulkoinen palvelu korvataan kokeessa protokollatasolla |
| T10–T12 | näyttö → muisti → raportti | yksittäinen päätutkija riittää. Rinnakkaisuus vasta T13:ssa |
| T13–T17 | järjestys ja oikeudet → sovitin kerrallaan | toista jo tehty pystypolku jokaiselle sovittimelle |
| T18–T20 | eristys → oikea laskenta → valinnaiset kirjastot → selain ja MCP | puuttuva eristys on este, ei ohituslupa |
| T21–T24 | ulkoasu → vienti → vertailut → jakelu | viimeiset ihmisen ja live-palvelujen tarkastukset erillään |

Kullekin liittimelle pidä versionhallittu kyvykkyysluettelo, josta näkee toteutusmoduulin, autentikointitavan, testivasteen, onnistumis- ja virhetestin sekä rajoitteet. Testaa listan täydellisyys [työkalumatriisia](TOOLS.md) ja [palvelumatriisia](PROVIDERS.md) vasten. Älä päättele vaadittujen liittimien joukkoa pelkästään jo toteutetusta rekisteristä. Jos virallinen palvelu on lakannut tai pääsy on estynyt, kirjaa tarkka havainto ja vaikutus, älä keksi palveluvastausta.

## Esteen käsittely

- **Live-avain tai maksulupa puuttuu**. Jatka oikean sovittimen toteutusta ja synteettistä protokollakoetta. Live-taso jää avoimeksi. Älä merkitse liitäntää toimivaksi tuotantopalvelussa.
- **Pakollinen koe tarvitsee puuttuvan Windows-ympäristön**. Kirjaa syy, oikea koe ja sen käynnistyskomento CURRENTiin. Älä avaa hyväksytyksi seuraavaa korttia. Riippumattomia toteutuksia voi tehdä ja kokeilla focus-komennolla. Palaa ensimmäiseen hyväksymättömään korttiin heti kun este poistuu.
- **Aiempaan korttiin tulee regressio**. Paikanna ensimmäinen viallinen moduuli kuitin checks-kentästä. Korjaa siihen kohdistetulla focus-ajolla. Aja lopuksi alkuperäinen kumulatiivinen portti uudelleen. Älä luo rinnakkaisrekisteriä.
- **Aiempi hyväksyntä vanheni lähdemuutoksesta**. Varmista tarkoitettu muutos työmuistiosta. Työn alla olevan seuraavan kortin kumulatiivinen ajo kelpaa uudelleentarkistukseksi. Jos edellinen kortti on ainoa muokattu, aja se uudelleen.
- **Istunto vaihtuu**. Kirjaa CURRENTiin viimeinen hyväksytty kortti, nykyinen osatehtävä, testatut ja puuttuvat liittimet, muutetut polut, viimeisin vika ja seuraava komento. Älä kopioi lokeja kokonaisina. Älä muokkaa todisteita käsin.
