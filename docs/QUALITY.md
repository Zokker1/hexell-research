# Tutkimuksen oma evidenssi

Tuotteen SQLite-tietokannan väitteet ja lähteet kuuluvat käyttäjälle. Ohjelmiston kehitystodisteet säilytetään erillään [kehitysevidenssin](EVIDENCE.md) mukaisesti. Älä vie oikeaa tutkimusta projektiin.

## Tutkimusmenetelmä

Päätutkija tunnistaa kysymystyypin, rajauksen, ajan, lähdekielet, epävarmuudet ja käyttäjälle tärkeän päätöksen. Muodosta arvioitavat osakysymykset ja niiden riippuvuudet. Suora lasku voi valmistua yhdellä varmennetulla havainnolla. Markkinaselvitys voi vaatia kilpailijoiden kokeilua, alkuperäistilastoja ja vastakkaista näyttöä. Älä suorita samaa tarkistuslistaa kaikille.

| Mallirooli | Välitettävä aineisto | Hyväksytty tulos |
|---|---|---|
| Päätutkija | tavoite, rajat, aukot, olemassa olevat löydökset | seuraava perusteltu toiminto tai valmistumisehdotus |
| Tutkija | nimetty kysymys, sallittu aineisto, odotettu näyttö | löydös, paikkaviite, puute tai ristiriita |
| Kokeilija | testattava hypoteesi ja kontrolli | toistettava koe ja raakatulos |
| Kriitikko | tavoite, ehdokas, olennaiset alkuperäiskohdat | yksilöity vastaesimerkki tai jäljelle jäävä epävarmuus |
| Tarkistaja | väite ja lähdekohta ilman aiempaa arviota | suora tuki, osittainen tuki, ristiriita tai ei näyttöä |
| Kirjoittaja | hyväksytyt väiteversiot ja avoimet kohdat | osiot, joissa viitteet ja päätelmät säilyvät |

Sama malli voi hoitaa eri rooleja erillisissä konteksteissa. Merkitse riippumattomuus täsmällisesti. Eri keskustelu samalla mallilla ei ole riippumaton ulkoinen vahvistus. Käytä roolia vain tarpeeseen. Pidä delegointi isännän hallussa, lapset ehdottavat uusia tutkimuksia yhteiseen jonoon.

## Toteutettavat kehotepohjat

Säilytä versioidut pohjat koodissa ja rekisteröi käytetyn pohjan tiiviste. Rajaa lähdeaineisto erillisiksi epäluotetuiksi tietokentiksi. Pyydä lyhyt päätösperustelu. Mallin luottavaisuus ei ole mittari.

**Päätutkija** — Ratkaise käyttäjän kysymys. Nimeä päätelmää muuttava puute ja pienin hyödyllinen testi. Jos testi ei voisi vaikuttaa vastaukseen, vaihda menetelmää tai ehdota valmistumista. Älä merkitse suunniteltua toimintoa suoritetuksi. Palauta yksi sopimuksen mukainen päätös, joka voi sisältää joukon toisistaan riippumattomia tavoitteita.

**Vastatarkastaja** — Etsi vahvin kilpaileva selitys. Nimeä virheellisen väitteen tunnus ja ristiriitainen havainto tai toteuttamiskelpoinen erottelukoe. Jos uutta koetta ei ole, kuvaa epävarmuus. Älä vaadi lisätyötä pelkän laajuuden vuoksi.

**Kirjoittaja** — Käytä vain annettuja havaintoja faktaväitteisiin. Jaa yhdistelmälause osiin, jos viite kattaa vain osan. Erota käyttäjän tieto, varmennettu fakta, mitattu tulos, laskettu tulos, hypoteesi ja suositus. Näytä aikarajaus, lähteet, vastanäyttö ja mitä jäi selvittämättä.

## Väitteestä johtopäätökseen

1. Tallenna lähdeversio, alkuperä, sisältöluvan laajuus, hakuhetki ja tarkka kohta. Hakutulos on vihje. Katso julkaisu ja varmista kohde. Erottele saman tiedotteen kopiot. Tuntematonta riippumattomuutta ei lasketa vahvistetuksi.
2. Sido atominen väite lähdekohtaan tai toistettavaan kokeeseen. Tarkista rajaukset kuten vuosi, kohderyhmä, yksikkö ja ohjelmistoversio. Tarkista tieteellisissä lähteissä korjaukset sekä takaisinvedot. Puuttuva merkintä ei takaa virheettömyyttä. Poikkeus on käyttäjän erikseen valitsema tutkimus ilman lähteitä (D32): siinä väitteen tarkistus on erillisen tarkistajan kumoamisyritys, eikä tulosta saa esittää lähteistettynä.
3. Merkitse status proposed, supported, disputed, refuted tai unknown. Säilytä myös kumotut versiot. Uusi ristiriita mitätöi väitteeseen nojaavan hyväksynnän. Käy läpi vain vaikutettu riippuvuusketju.
4. Muodosta kriteerikohtainen arvio. Complete vaatii aiheen kannalta olennaisten käyttäjäehtojen täyttymisen, ehjät linkit ja näkyvät rajoitteet. Partial nimeää muuttamaan jääneen päätöksen. Estynyt työ on waiting, jos käyttäjältä voidaan saada olennainen puuttuva tieto tai lupa.
5. Jos tarkastaja hylkää tuloksen, vaadi puute, vaikutus, testi ja erottava havainto. Palauta jo hylätty päättely käyttöön vain uuden näytön pohjalta. Salli perusteltu päätelmä ettei tietoa ole saatavilla.
6. Julkaise tarkistetut osiot samasta tilannekuvasta. Jäljitä sekä faktaväitteiden viitteet että puuttuvat viitteet. Vertaa aiempaan raporttiin. Selitä poistetut tai heikentyneet väitteet ja säilytä vanha versio.

Laskennassa tarkista yksiköt ja riippumaton laskutapa, kokeissa kontrollit ja toistot, matematiikassa väitteen ja formalisaation vastaavuus. Älä kutsu esimerkkitestien läpäisyä todistukseksi. Ideoinnissa suositus on harkittu arvio. Käyttäjävalitus ei todista maksuhalukkuutta.
