# Mittauspenkki

Hexell Researchin laatu mitataan oikeilla ajoilla, ennalta kirjatuilla kysymyksillä ja kahta vertailukohtaa vastaan. Menetelmä on kuvattu [arviointisopimuksessa](../../docs/EVALUATION.md) (päätös D51).

| Varsi | Mitä tekee |
|---|---|
| A | Sama malli vastaa suoraan ilman hakua. |
| B | Yksinkertainen haku: enintään kolme hakua, samat ilmaiset tietokannat, 12 ensimmäistä osumaa luetaan ja malli kirjoittaa yhdellä kutsulla. |
| C | Hexell oikean sovelluksen kautta: Mukautettu, Tiivis, ilmaiset tiede- ja terveystietokannat, raja 0,80 $. |

## Kysymykset

[kysymykset.json](kysymykset.json) sisältää 16 kysymystä: lääketiede, tekoäly, ympäristö sekä talous ja yhteiskunta. Kysymystyyppejä ovat vaikutus, tilannekatsaus, vertailu, väärä oletus ja näytön puute. Jokaisella kysymyksellä on kuusi keskeistä kohtaa ja 1–4 perusteosta, joiden tunnisteet on tarkistettu Crossrefistä, arXivista tai julkaisijan sivulta. Keskeiset kohdat ja perusteokset ovat vain arvioijan aineistoa, eikä niitä lähetetä millekään varrelle.

Kahdeksan kysymystä on kehitysjoukossa ja kahdeksan testijoukossa. Neljää kehitysjoukon kysymystä on käytetty jo aiemmissa vertailuissa. Testijoukkoa ei käytetä korjausten ohjaamiseen.

## Ajo

PowerShellissä projektin juuresta. Python 3.12 ja Node.js. A- ja B-varsi tarvitsevat ohjelman `cargo build --locked -p hexel-bench`, C-varsi sovelluksen `hexel-research.exe`. Avaimet ovat sovelluksen omassa avainvarastossa, eikä penkki lue tai tulosta niitä.

~~~powershell
python -I -X utf8 benchmarks/live/penkki.py tarkista --verkko
python -I -X utf8 benchmarks/live/penkki.py lukitse
python -I -X utf8 benchmarks/live/penkki.py kuiva --malli nvidia/nemotron-3.5-super-vl:free
python -I -X utf8 benchmarks/live/penkki.py aja --varsi C --joukko kehitys --toistot 2 --malli nvidia/nemotron-3.5-super-vl:free --tunnus kehitys-1
python -I -X utf8 benchmarks/live/penkki.py valmistele kehitys-1
python -I -X utf8 benchmarks/live/penkki.py kohdat kehitys-1
python -I -X utf8 benchmarks/live/penkki.py yhteenveto kehitys-1 --ulos benchmarks/live/ajot/kehitys-1/TULOKSET.md
~~~

- `lukitse` vaatii, että kysymyssarjan tila on `hyväksytty`. Sen jälkeen ajo kieltäytyy, jos sarjaa muutetaan.
- Maksullinen malli vaatii valitsimen `--salli-maksu`. Sitä käytetään vain käyttäjän erillisellä luvalla.
- Valmis ajo ohitetaan, ja epäonnistunut ajo jää näkyviin eikä sitä toisteta hiljaa.
- `valmistele` tarkistaa lähdeluettelot rekistereistä, arpoo väiteotokset, laskee perusteosten suppilon ja tekee nimettömät raportit kattavuuden arviointiin.
- `kuiva` käynnistää sovelluksen väliaikaisella profiililla ja tarkistaa C-varren asetukset ja lupatekstin. Tutkimus ei käynnisty, eikä mallia kutsuta.
- `tuo` tuo penkin ulkopuolella tehdyn C-ajon samaan muotoon. Tuotu ajo merkitään, eikä sitä lasketa lukitun sarjan mittaukseksi.
- `kohdat` näyttää arvioijalle viitatun lähteen osuvimmat kohdat. Se näyttää myös Hexellin lähimmän muistiinpanon ja kertoo, löytyykö sen lainaus lähteestä. PDF-lähteet luetaan samalla eristetyllä lukijalla kuin sovelluksessa (`hexell-penkki pdf`). Lähteiden tekstit jäävät väliaikaiskansioon eivätkä tule repoon.

Ajojen raportit, lähdetarkistukset, arviot ja tulostaulukot tallentuvat kansioon `ajot/<tunnus>/`. Repossa ovat vain sarjan `c3-nemotron` raportit ja arviot. Kerätty raakadata (`aineisto.json`, `kirjasto.json` ja `lahdemuisti.json`) jää omalle koneelle, koska siinä on paljon lainauksia muiden julkaisuista.

## Arviointi

- **Väitteiden tuki** kirjataan tiedostoon `ajot/<tunnus>/<ajo>/arvio.json` lyhyen perustelun kanssa. Luokat ovat tukee, osittain, ei tue, puuttuu ja ei tarkistettavissa. Viimeinen tarkoittaa, ettei arvioija saanut lähteen tekstiä. Sellaiset väitteet jätetään osuuksien nimittäjästä pois, ja niiden määrä näytetään erikseen.
- **Kattavuus, asiavirheet ja väärän oletuksen korjaus** kirjataan nimettömästi tiedostoon `ajot/<tunnus>/sokko-arviot.json`.
- Avain nimettömiin raportteihin on tiedostossa `sokko-avain.json`, jota arvioija ei avaa ennen arviointia.

## Kokeet

~~~powershell
python -I -X utf8 -m unittest discover -s benchmarks/live -p "test_*.py"
cargo test --locked -p hexel-bench
~~~
