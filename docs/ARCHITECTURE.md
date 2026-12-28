# Arkkitehtuuri ja rajat

Tuote on yhden käyttäjän paikallinen tutkimustyötila. Yksi asennus voi hallita useita tutkimuksia. Käyttöliittymä on suomeksi. Hakukieli saa vaihdella lähteen mukaan, lopputulos seuraa käyttäjän kieltä. Tutkija tuottaa näyttöä ja ratkaisuja. Käyttäjän koneen vapaa ohjaaminen ei kuulu tuotteeseen.

## Tavoitepuu

~~~text
Cargo.toml, Cargo.lock, rust-toolchain.toml
apps/desktop/             package.json, package-lock.json, src/, src-tauri/
crates/core/              tyypit, päätökset, validointi ja puhdas tilakone
crates/engine/            työnjako, ajokohtainen ohjain, kellot ja portit
crates/storage/           SQLite, tiedostosisällöt, migraatiot ja palautus
crates/policy/            oikeudet ja resurssien hyväksyntä
crates/providers/         sovittimet, mittaus, avainviitteet
crates/tools/             rekisteri, haku, lukeminen ja liittimet
crates/sandbox/           eristetyn työn valvonta
crates/experiments/       kokeet, syötteet ja toistot
crates/reports/           raporttiversiot, paikallinen koonti ja vienti
workers/                  erilliset Python-, dokumentti- ja selainprosessit
contracts/                sanomaesimerkit ja myöhemmin tuotetut skeemat
acceptance/               Python-adapterit, julkiset/synteettiset aineistot
benchmarks/               vertailuajuri ja erillinen arviointiaineisto
~~~

Luo moduulit vasta niiden tehtävässä. Tauri-isäntä kokoaa riippuvuudet. React ei ota suoraa yhteyttä tietokantaan, mallipalveluun tai tiedostojärjestelmään. Core ei tunne Tauri-, HTTP- tai SQLite-tyyppejä. Engine käyttää portteja Clock, Store, Model, Tool, Policy ja Reporter. Sovittimet toteuttavat portit. Vältä kehämäiset crate-riippuvuudet. Tee tyypitetyt virheet ja käännä käyttäjäviestit vasta esityskerroksessa.

## Ensimmäinen käynnistys

Tarkista [Windowsin Tauri-edellytykset](https://v2.tauri.app/start/prerequisites/), MSVC-työkalut ja WebView2. Käytä vakaata Rustia ja soveltuvaa Node-versiota, paketinhallintana npm. Kirjaa testatut versiot ja tarkat komennot. Tee Tauri 2 -projekti nimellä Hexell Research, tunniste fi.hexel.research. Tauri CLI paikallisena kehitysriippuvuutena. Käytä Viteä, Reactia ja tiukkaa TypeScriptiä. Kytke IPC-versiokysely ennen muuta UI-työtä. Tavoitekomennot juuresta:

~~~powershell
npm.cmd --prefix apps/desktop ci
npm.cmd --prefix apps/desktop run tauri dev
cargo test --workspace --locked
npm.cmd --prefix apps/desktop run check
npm.cmd --prefix apps/desktop run build
npm.cmd --prefix apps/desktop run tauri build
~~~

Käytä juuren Cargo-workspacessa jäseniä apps/desktop/src-tauri ja crates/* vain olemassa oleville crateille. Nimeä ydinpaketti hexel-core, jotta se ei varjosta Rustin core-kirjastoa. Testaa Rust-portit T01:ssä ensin app_info-versiolla, T02:ssa tilan avauksella ja T03:ssa deterministisellä ajolla. Pakkaa testattavan debug-ikkunan Vite-dist mukaan komennolla npm.cmd --prefix apps/desktop run tauri build -- --debug --no-bundle. Varmista valitun CLI-version tuki ennen lukitusta. Älä jätä testejä riippuvaisiksi erikseen käynnistetystä kehityspalvelimesta.

Toteuta npm-skriptit itse. Asenna riippuvuudet ennen offline-porttia. Testit eivät saa edellyttää olemassa olevaa käyttäjäprofiilia. Toimita vain tarvittavat runtimet, ei kehittäjän Python-polkuja.

## Ajomalli

Yksi Rust-isäntä per profiili, erillinen ajokohtainen ohjain, Tokio-työt ja yksi sarjallistettu SQLite-kirjoittaja. Varaa hallintakomennoille oma jono. Lyhyet transaktiot, ei verkkopyyntöä lukon sisällä. CPU- ja tiedostotyö irti käyttöliittymän säikeestä. Suorita työ vasta pysyvän varauksen jälkeen. Käyttöliittymä liittyy takaisin ottamalla tilakuvan ja sen jälkeen puuttuvat tapahtumat.

Ikkunan sulkeminen aktiivisessa työssä tarjoaa pienentämisen ilmoitusalueelle tai tallentavan tauon. Sovelluksen lopetus pysäyttää paikalliset työt. Ei piilotettua palvelua. Käynnistyksessä näytä palautettavat tutkimukset ennen maksullisen liikenteen jatkoa. Varaa levyllä tilaa paikalliselle raportille. Levyvirheen aikana älä lupaa tallentamista.
