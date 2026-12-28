# Ohjelmiston todentaminen

Tämä näyttö koskee rakennettua tuotetta. Käyttäjän tutkimuslähteet tallennetaan [eri järjestelmään](QUALITY.md).

## Portin käyttö

Python 3.12, projektin juuresta. Aseta tarvittaessa PowerShellissä `$env:PYTHONUTF8='1'`. Aja koodi vain tarkastetusta paikallisesta työpuusta. Kehitystesti suorittaa projektin omaa koodia normaalin käyttäjän oikeuksilla. Se ei ole eristysympäristö.

~~~powershell
python scripts/gate.py check
python scripts/selftest.py
python scripts/gate.py status
python scripts/gate.py focus T01
python scripts/gate.py run T01
python scripts/gate.py verify
~~~

- check tarkistaa 24 kortin ja 88 nimetyn hyväksymiskokeen kokonaisuuden, paikalliset dokumenttiviitteet sekä korttien nimet, järjestyksen ja testit suhteessa [rekisteriin](../acceptance/gates.json).
- selftest luo erillisen testihankkeen, jossa on kaikki kortit ja synteettiset koetulokset. Lisää --full koko 24 portin harjoitukseen. Se ei avaa tuotteen portteja.
- status näyttää historiallisen etenemisen sekä vastaako viimeisin koko siihenastinen hyväksyntä nykyistä työpuuta. Käytä myös CURRENTia.
- focus Tnn ajaa vain yhden moduulin identtisin offline-asetuksin ja kirjaa tuloksen evidence/private/focus-kansioon. Tulos on vianrajausta varten, eikä kasvata hyväksyntähistoriaa.
- run Tnn sallii seuraavan tai aiemman kortin ja ajaa T01–Tnn järjestyksessä. Se pysähtyy ensimmäiseen epäonnistuvaan moduuliin. Korjaa vika ja aja sama komento uudelleen. Tarkistuksen jälkeen syntyneet muutokset vanhentavat aiemman kuitin nykytilan todisteena.
- verify palauttaa nollan vain, kun kaikki kortit on ajettu samasta, yhä voimassa olevasta työpuusta ja viimeisin portti kattaa koko suunnitelman. Muussa tapauksessa koodi 1. Virheellinen rekisteri, rikkinäinen kuitti tai väärä suoritusjärjestys tuottaa koodin 2. Live-todisteet tarkastetaan erikseen.

## Testin kirjoitussopimus

Moduuli on `acceptance/test_t01.py`, luokka `Gate(unittest.TestCase)`, julkiset metodinimet suoraan kortista. [Testiajuri](../scripts/run_suite.py) kerää oikeasti käynnistyneiden ja läpäisseiden testien nimet unittest-rajapinnalta. Testien nimiä muistuttavaa tulostetta ei hyväksytä. Skipped, expectedFailure, kaksoistesti tai puuttuva metodi estävät hyväksynnän. Kirjoita havainto jokaisesta nimetystä kokeesta vasta todellisten tarkistusten jälkeen. Lisätestit sijoitetaan erilliseen luokkaan. Ne eivät saa ohittaa porttia. Älä korvaa testiajuria tai muuta sen tuloksia.

### Eristä kaikki testiympäristöt

Komennot focus ja run asettavat HEXEL_OFFLINE=1, CARGO_NET_OFFLINE=true, NPM_CONFIG_OFFLINE=true, HEXEL_TEST_HOME (uusi väliaikainen hakemisto moduulille) ja HEXEL_EVIDENCE_DIR. Valmistele lukitut riippuvuudet ennen porttia. Tee kullekin testitapaukselle oma tyhjä alipolku profiilia ja WebView2:n dataa varten. Älä käytä Windowsin oikeita tallennettuja avaimia. Salaisuuksia sisältäviä ympäristömuuttujia suodatetaan nimien mukaan, mutta älä luota suodattimeen. Muuttujat eivät ole verkkopalomuuri tai eristysraja. Kytke pilvipalvelujen sijaan rajatut testikuljetukset. Sulje lapsiprosessit ennen tilapäiskansion poistoa.

### Havaintoaineisto

Käytä valmista [observe-apuria](../acceptance/proof.py) kerran jokaista nimettyä testimetodia kohti. Apuri kirjoittaa ajetun tehtävän alle observations.json-tiedoston ja testikohtaiset liitteet. Tiedostopolut ovat esimerkiksi T01/test_boot/boot.json. Anna apurille jo tarkistetut puhtaat tavut. Tarkista aliohjelman paluukoodi ja itse vaikutus. Alitestin suodatuksessa varmista myös, että oikea testi suoritettiin. Tallenna epäonnistumisesta turvallinen diagnostiikka testilokiin. Testeissä käytetään vain synteettisiä tai jakeluun soveltuvia aineistoja.

~~~python
# Toteuta launch_test_profile_and_read_version sekä read_cargo_version T01:ssä.
import json
import unittest
from acceptance.proof import observe

class Gate(unittest.TestCase):
    def test_boot(self):
        actual = launch_test_profile_and_read_version()
        version = read_cargo_version()
        self.assertTrue(version)
        self.assertEqual(actual["ipc_version"], version)
        self.assertEqual(actual["exit"], 0)
        observe(self, stimulus="Puhdas paikallinen profiili",
                expected=f"app_info {version}, exit 0",
                observed=f"app_info {actual['ipc_version']}, exit {actual['exit']}",
                method="Windows-ikkuna, IPC ja hallittu sulkeminen",
                files={"boot.json": json.dumps(actual).encode()})
~~~

Älä käytä pelkkää lähdekoodin tekstihakua tuotetestinä. Tarkistin vaatii kentät ja testikohtaisen liitteen sekä tarkistaa eheyden. Arvioija varmistaa, että testi todella mittaa nimettyä ominaisuutta.

## Kuitin tarkistaminen

Kuitin skeemaversio on 2. Aja vain yksi portti kerrallaan. Jos vaatimukset muuttuvat tulevaisuudessa, päivitä kortti, rekisteri, tiekartta ja tarkistimen laajuustesti samalla dokumentoidulla päätöksellä. Aiemman kuittiskeeman versioita ei tulkita nykyisiksi. Työkalu tallentaa `evidence/runs/<aika>-<kortti>-<id>/`-hakemistoon syötetiedostojen SHA-256-luettelon, testilokit, liitteiden tarkisteet, komennot, paluukoodit, tuloksen, ajat ja kuitin oman tarkisteen. Vain uusien hakemistojen lisääminen kuuluu normaalikäyttöön. Kesken katkennut ajo ilman lopullista tarkistetta lukitsee auditoinnin. Tarkista syy, säilytä kyseinen hakemisto erillään evidence/incomplete-kansiossa ja dokumentoi siirto CURRENTiin. Älä poista tai korjaa tuloksia käsin.

Kuitin työpuu ei sisällä CURRENT.md:tä, evidence-puun ajonaikaisia runs-, live-, incomplete- ja private-kansioita, .env-salaisuuksia tai generoituja ja riippuvuuskansioita. Tarkka rajaus on [tarkistimen snapshot-funktiossa](../scripts/gate.py). Pidä tuotantokoodi, migraatiot ja testisyötteet seuratuissa lähdekansioissa. Lukitustiedostojen päivittyminen ajon aikana edellyttää uutta testiä. Testit eivät saa tehdä perusteettomia muutoksia projektiin.

Hashit paljastavat muutoksia. Paikallinen tarkistin tai loki ei takaa väärentämättömyyttä, testin mielekkyyttä tai onnistunutta tuotantokäyttöä. Tarkista itse testi, raakatulos ja johdettu johtopäätös. Tee julkaisuun puhdas uusinta. Yksityisiä ajohakemistoja ei versionhallita oletuksena. Kun työ siirtyy toiselle koneelle, siirrä tarkastetut kuitit turvallisesti tai aja hyväksynnät alusta. Älä kirjoita salaisuuksia lokiin. Suodatus on vain lisäsuoja.

## Näytön tasot

| Taso | Mitä voi sanoa |
|---|---|
| Suunnitelma | Käyttäytyminen on määritelty |
| Offline-portti | Nimetyt kokeet läpäisivät kyseisellä paikallisella versiolla |
| Live | Nimetty palvelu ja malli toimivat yksilöidyllä syötteellä |
| Pitkä ajo | Todellinen kesto, käyttäjän ohjaus ja raportti on mitattu |
| Arvioitu laatu | Ennalta määritetyt vertailut, puutteet ja tulokset on tarkastettu |

Käytä [tarkastusmallia](../evidence/REVIEW_TEMPLATE.md) live- ja ihmistarkistuksiin. Täyttämätön lomake, pelkkä PASS-sana tai kansion olemassaolo ei ole hyväksyntä.
