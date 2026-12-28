# Seuraavan mallin ensimmäiset minuutit

1. Lue [AGENTS.md](AGENTS.md), jos et ole jo lukenut. Tarkista [CURRENT.md](CURRENT.md) ja nykyiset paikalliset tiedostot. Työ ei edellytä Git-palvelua.
2. Aja `python scripts/gate.py check` ja `python scripts/gate.py status`. Ensimmäisellä kerralla aja myös `python scripts/selftest.py`. Käytä Python 3.12:ta. Jos Python ei löydy, kokeile `py -3.12`. Älä käynnistä maksullista tutkimusta.
3. Lue [käytännön eteneminen](docs/EXECUTION.md) etenkin T01:ssä ja virheestä palautuessa. Avaa [tehtäväjärjestys](ROADMAP.md) ja statuksen osoittama kortti. Ensimmäinen on [T01](tasks/T01.md). Jos edellinen näyttö vanheni ja työ on kesken, katso ensin CURRENT. Historiassa läpäistyt kortit testataan seuraavan portin mukana uudelleen. Korjaa aiempi regressio ennen etenemistä.
4. Lue [näyttöohje](docs/EVIDENCE.md) ja kortin vaatimat lyhyet dokumentit. Tee puuttuvat toteutukset. Siirry seuraavaan tehtävään vasta läpäisyn jälkeen.
5. Kun konteksti käy vähiin, tiivistä vain mitä muuttui, mikä testi epäonnistui, mikä päätös tehtiin ja mitä tehdään seuraavaksi. Säilytä tämä [CURRENTissa](CURRENT.md). Luota toistettaviin tuloksiin.

**Ensimmäinen kehitystavoite** on käynnistyvä Windows-ikkuna, jonka käyttöliittymä hakee sovelluksen version oikean Rust-komennon kautta. Aloita ympäristön ja WebView2:n tarkistuksesta. Jätä pilvipalvelut myöhemmäksi. T06:n demossa käyttöliittymän kuuluu jo toimia myös ilman verkkoa.
