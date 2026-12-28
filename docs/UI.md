# Windows-työtilan suunnittelu

Tavoite on ymmärtää yhdellä vilkaisulla mitä tutkija tekee, mikä on muuttunut ja miten työn saa loppumaan. Kaikki käyttötekstit, virheet ja näppäimistöohjeet ovat suomeksi ja englanniksi käyttäjän valinnan mukaan (D36). Nimessä Hexell Research. Käytä omaa typografista tunnusta ja yhdenmukaista viivakuvakkeistoa.

## Pääasettelu

~~~text
┌ Hexell Research   /   Kysynnän selvitys                ● Tutkii    37 min ┐
│ + Uusi tutkimus   │ Tutkimus   Raportti   Kartta   Kokeet │ Lähteet  18  │
│                   │                                        │               │
│ Hae kirjastosta   │ Mikä muuttui viimeksi?                 │ Tilastokeskus │
│ Tänään            │ Uusi aineisto muuttaa arviota…         │ taulu · vuosi │
│  Kysynnän selvitys│                                        │               │
│  Mallien vertailu │ Avoimet kysymykset                     │ Valittu kohta │
│                   │  ✓ Ongelman kuvaus                     │ Sivu 8, rivi 3│
│ Aiemmat           │  ◉ Maksuhalukkuus                      │               │
│                   │                                        │ Tukee väitettä│
│                   │ Tapahtumat          Näytä väliraportti │ Avaa alkuperä │
│ Työkalut          │ Anna lisäohje…                 Lähetä  │ Kulut ja rajat│
│ Asetukset         │ Tauko   Lopeta heti   Viimeistele 5 min ▾             │
└───────────────────┴────────────────────────────────────────────────────────┘
~~~

Käytä 8 px rytmiä, 24 px työtilamarginaalia, 224–264 px kirjastoa ja 320–420 px lähdepaneelia. Keskellä tärkein sisältö, lukuleveys noin 75 merkkiä. Alle 1180 px lähteet avautuvat vetolaatikkona, alle 940 px kirjasto supistuu. Ohjaimet säilyvät näkyvissä myös pitkällä sivulla ja suurennuksessa. Vältä päällekkäisiä paneeleja ja koko sivun vaakavieritystä.

Käytä järjestelmän Segoe UI -kirjasinta, 15–16 px leipätekstiä ja 24–28 px otsikoita. Tasalevyiset numerot kuluille, ajoille ja taulukoille. Vaalea tausta #F5F7FA, pinta #FFFFFF, teksti #182433, korostus #085E63. Tumma tausta #10151D, pinta #192230, teksti #EDF3F7, korostus #6CE3CF. Tarkista myös toissijainen teksti ja valittu rivi. Erota tila kuvakkeella ja tekstillä. Lyhyet 120–180 ms siirtymät, huomioi käyttäjän liikkeen vähentämisasetus.

## Käyttäjäpolut

1. **Uusi tutkimus**. Suuri tehtäväkenttä, liitteet ja lähderajaus. Profiili, automaattinen/avoin/määräaika, kulukatto ja hakukiintiö. Näytä lähetyskohteet ja maksullisuus ennen alkua. Ei pakollista valintaa Pythonista, agenttien määrästä tai tutkimuskierroksista.
2. **Tutkimus**. Näytä viimeisin merkittävä löydös, seuraava selvityskohde, tila, lähteet, kulut, aktiivinen ja kulunut aika. Ei keksittyä prosenttia tai ajatusten suoratoistoa. Tapahtumat suodatettavia. Älä siirrä lukijaa alas hänen tarkastellessaan vanhempia tapahtumia.
3. **Ohjaus**. Enter lähettää tarkennuksen, Shift+Enter tekee rivinvaihdon. Näytä vastaanotettu ja sovellettu erikseen. Tauko vaihtuu Jatka-painikkeeksi. Lopeta heti on erillään viimeistelystä. Viimeistele-valikossa nyt, 2, 5, 15 min ja oma aika. Näytä todellinen määräaika, jäljellä oleva aika ja viimeisin tallennettu raportti. Jos ehdotus tai valitut kokeet ovat vielä tekemättä, kysy vahvistus ennen viimeistelyä ja kerro, mitä raportista jää pois (D38). Ennen yhteenvetoa päättyneen tutkimuksen raportissa on painike, joka kirjoittaa raportin loppuun ilman uusia hakuja (D61).
4. **Kartta**. React Flow tai vastaava näkymä tavoitteisiin ja riippuvuuksiin. Solmusta tarkasteluun. Tarjoa vastaava puulista näppäimistölle. Ei selauspakkoa koko verkon läpi.
5. **Raportti ja evidenssi**. Valitse väite ja avaa vierestä lähdekohta, versio, tarkistuksen tila ja vastanäyttö. Näytä luonnos, vanhemman version ero, puutteet, vienti ja kopiointi. Pitkät kaavat ja taulukot vierivät omassa alueessaan.
6. **Kokeet**. Syötteet, eristystila, ajon kesto, tulos, kaavio ja uusinta. Tekstivastine kaaviolle. Erota suunnitelma toteutuneesta kokeesta.
7. **Kirjasto**. Haku, päivämäärä, tila, jatkaminen ja omistajuus. Asetuksissa malliprofiilit, käyttöoikeudet, hinnat, työkalut, teema ja paikallinen tallennus. Poisto vaatii kohteen nimeävän vahvistuksen.

## Tarkastus

T06 ja T21 käyttävät synteettistä aineistoa. Tarkista vähintään 1280×720 ja 1920×1080, vaalea ja tumma, 100 % ja 150 % skaalaus sekä yksi 200 % tekstikoe. Tarkista tyhjä, käynnissä, verkkovirhe, lupa puuttuu, keskeytetty, viimeistellään, osittainen ja valmis tila. Käytä Playwrightia selainpinnan testiin, Windows UI Automationia tai toimivaa WebView2-ajuria aidon ikkunan kokeeseen. Tarkista tarkennuksen säilyminen, tab-järjestys, kohdistus, vähintään 4,5:1 leipätekstikontrasti ja ruudunlukijan tilailmoitukset. Tallenna kuvat ja tarkastajan havainnot erikseen.
