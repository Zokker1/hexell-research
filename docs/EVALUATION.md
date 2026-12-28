# Tutkimuslaadun osoittaminen

Lukitse tehtävä, odotetut olennaiset havainnot, sallittu aineisto ja arviointitapa ennen ajoa. Pidä vastausavain mallin ulottumattomissa. Säilytä lähdeversiot, ajurin versio, malliasetukset, työkalut, ajat, epäonnistumiset ja hinnat. Käytä [testiaineistoa](../benchmarks/cases.json) lähtökohtana. Eristä arvioijan tiedot syötteistä.

Tiedosto cases.json on vain arvioijan kokoelma. Ajuri erottaa kysymyksen, sallitut aineistot, kesken ajon lähetettävät komennot ja salaiset arviointikriteerit jo ennen ajon käynnistystä. Älä lähetä fixture-kuvausta sellaisenaan mallille. Muodosta siitä lähdedokumentit niin, että tunnisteet ja sivupaikantimet ovat todennettavissa. steer-tehtävässä ensimmäinen kysymys päättyy ensimmäiseen pisteeseen ja rajaus lähetetään omana steer-komentona ensimmäisen raporttiluonnoksen jälkeen. Anna ajolle oikeus vain syötteisiin.

## Koeasetelma

A on saman mallin suora vastaus. B saa tavallisen työkaluketjun ilman omaa laatuohjainta. C on tutkimusmoottori. D lisää itsenäisen tarkastuksen. E vaihtelee käyttäjäbudjettia. Anna sama aineisto ja kirjoitustila, jos tehtävä sen sallii. Jos pääsy lähteisiin poikkeaa, näytä ero tulosten vieressä. Vertaa ensin jäädytetyllä aineistolla, sitten oikealla haulla erillisenä kokeena. Satunnaista arviointijärjestys ja peitä järjestelmien nimet. Toista valituilla eri siemenillä, kirjaa hajonta ja tehtäväkohtaiset erot. Älä rajaa heikkoja ajoja pois.

Haarauta sama tallennettu tutkimustila hetkellä, jolloin tutkija haluaa jatkaa tai lopettaa. Ensimmäinen kirjoittaa heti ja toinen suorittaa ehdotetun testin. Vertaa korjaantuiko virhe, tuliko uusi olennainen tieto, menetettiinkö oikea johtopäätös ja mitä lisätyö maksoi. Arvioi myös palautteen aiheuttama vanhan tiedon katoaminen.

## Mittarit

- Kattavuus = täyttyneet ennakkokriteerit / soveltuvat kriteerit.
- Viitteiden osuvuus = todella väitettä tukevat tarkistetut viitteet / tarkistetut viitteet. Kattavuus erikseen = tuetut olennaiset faktaväitteet / kaikki olennaiset faktaväitteet.
- Haitallinen jatko = oikeasta vääräksi muuttuneiden vastausten määrä ja osuus vertailukelpoisista pareista. Näytä myös väärästä oikeaksi muuttuneet.
- Säilyvyys = edelleen oikein katetut ennestään pätevät kohdat / aiemmin oikein käsitellyt yhä soveltuvat kohdat.
- Näytä aika, kustannukset, määräajan ylitykset, onnistuneet ja epäselvät työpyynnöt, lähdeperheet sekä erikseen esityksen arvio. Nollanimittäjä on ei sovellu. Arvioi tärkeimmät lähteet käsin. Älä yleistä pientä otosta muihin malleihin.

## Oikeat kokeet luvallisella budjetilla

1. Aja oikea DeepSeek-työkalukierros ja Brave-haku alkuperäissivun lukemiseen asti. Tarkista avattava lähdekohta ja vertaa palvelun kulutietoon. Pelkkä tervehdys tai mallilista ei riitä.
2. Tee luonnollisesti laaja avoin tutkimus. Kerää välitilat 10, 30, 60 ja 120 minuutin kohdalla vain jos ajo jatkuu. Säilytä aikaisin valmistunut tulos vertailussa. Älä pidennä odottamalla. Kahden tunnin kyky jää käytännössä vahvistamatta, jos aidosti hyödyllistä tutkimusta ei kestä niin pitkään.
3. Aja erikseen kesken työn annettava rajaus, pysäytys ja viiden minuutin viimeistely. Mittaa komennon vastaanotto ja varsinainen julkaisu. Pitkä palvelukutsu ei saa estää käyttäjän komentoa. Testaa myös koneen lepo ja palautuminen.
4. Arkistoi [tarkastus](../evidence/REVIEW_TEMPLATE.md) versiokohtaisesti. Tee negatiivisten tulosten perusteella korjaus ja uusinta. Offline-kokeet eivät korvaa näitä.

## Mittauspenkki (D51)

Oikeat ajot mitataan [mittauspenkillä](../benchmarks/live/README.md). Se toteuttaa yllä olevasta asetelmasta varret A, B ja C:
- **A** on saman mallin suora vastaus.
- **B** on yksinkertainen haku: malli muotoilee enintään kolme hakua, samat ilmaiset tietokannat palauttavat osumat, 12 ensimmäistä luetaan sovelluksen omalla lukijalla ja malli kirjoittaa raportin yhdellä kutsulla.
- **C** on Hexell oikean sovelluksen kautta.

A ja B käyttävät samaa palvelukerrosta, mallikutsua, ilmaismallin tahtia, tietokantahakuja ja sivunlukijaa kuin C. Ero syntyy siis vain tutkimusmoottorista.

- **Ennakkokirjaus.** Kysymykset, keskeiset kohdat ja ennalta nimetyt perusteokset kirjataan tiedostoon [kysymykset.json](../benchmarks/live/kysymykset.json). Käyttäjä hyväksyy ne, ja `lukitse` tallentaa tiivisteen. Ajo kieltäytyy, jos sarja on muuttunut lukituksen jälkeen. Perusteosten tunnisteet tarkistetaan rekistereistä ennen lukitusta.
- **Kehitys- ja testijoukko.** Kummassakin on kahdeksan kysymystä neljältä alalta. Kummassakin on väärä oletus -kysymys, näytön puute -kysymys ja vähintään yksi kysymys, jonka keskeinen näyttö on vuodelta 2025 tai myöhemmin. Korjauksia ohjataan vain kehitysjoukolla. Testijoukko ajetaan vasta, kun korjaus on valmis.
- **Mittarit:**
  - Kattavuus arvioidaan sokkona ilman järjestelmän nimeä ja menetelmäosiota.
  - Väitteiden tuki arvioidaan 15 väitteen siemenotoksella.
  - Lähteiden olemassaolo tarkistetaan rekistereistä.
  - Asiavirheet luokitellaan vakaviin ja lieviin.
  - Väärän oletuksen korjaus kirjataan.
  - Lisäksi kirjataan kulut, kesto ja valmistuminen.

  Luottamusväli lasketaan kysymysten uudelleenotannalla, ja toistot keskiarvoistetaan kysymyksittäin.
- **Missä tieto katoaa.** Jokaisesta perusteoksesta katsotaan testiprofiilin kirjastosta, löytyikö se hakutuloksista, karsittiinko se, luettiinko se, onko siitä muistiinpanoja ja onko se raportissa. Puuttuva keskeinen kohta kohdistetaan vaiheeseen, johon sen perusteos viimeksi pääsi: haku, karsinta, lukujono, lukeminen tai kirjoitus.
- **Kulut.** Ilmaismalli ei maksa. Maksullinen malli vaatii käyttäjän luvan ja valitsimen `--salli-maksu`. Epäonnistunut ajo jää näkyviin eikä sitä toisteta hiljaa.
- **Rajat.** Arvioija on malli, ellei toisin kirjata. Siksi käyttäjä tarkistaa osan väitteistä itse, ja yhtäpitävyys raportoidaan. Yhden mallin tulosta ei yleistetä muihin malleihin.
