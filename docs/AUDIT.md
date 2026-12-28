# Suunnitelman toteutettavuustarkastus · versio 2

**19.12.2026 · Kohde** — suunnitelma, tehtäväkortit, hyväksymisrekisteri ja kehitystodisteiden keräys. Alkuperäisen ZIP-paketin 54 tiedostoa vastasivat työpuuta ennen korjauksia. Taustatutkimusta tai sen lähderekisteriä ei muutettu.

## Löydökset ja käsittely

| Havainto | Korjaus ja tarkistus |
|---|---|
| Rekisterin lyhentäminen yhteen tehtävään läpäisi vanhan check-komennon. | Tarkista kiinteä toimituslaajuus, tiedostot, tiekartta ja nimet. selftest katkaisee rekisterin ja odottaa virhekoodia 2. |
| Yksi ylimääräinen Dummy-testi, lokiteksti ja näennäinen liite riittivät T01:n hyväksyntään. | Testiajuri kirjaa toteutuneet unittest-tapahtumat. Harhaanjohtava konsolituloste ei tuota nimettyjä onnistumisia. |
| Yksi yhteinen tiedosto riitti useaan havaintoon. Lisättyjä tiedostoja ei havaittu jälkikäteen. | Liitteet ovat koekohtaisissa kansioissa. Inventaario tarkistetaan kokonaisena. Havaintojen sisältö tarkistetaan edelleen katselmoinnissa. |
| Ensimmäisen kortin toteuttajan olisi pitänyt itse ratkaista todisteiden kirjoittaminen ja kohdistetun ajon asetukset. | Valmis observe-apuri, focus-komento, tilapäinen moduulikohtainen testijuuri ja selvä ero kohdistettuun ja kumulatiiviseen testiin. |
| Pienet kortit saattoivat vaatia myöhemmän vaiheen valmiita osia. | Kaikkiin kortteihin lisätty osajärjestys. Demototeutus, testikuljetus, parserin eristys, laskentatyökalu ja oikea palvelukoe erotettiin. |
| Stop ja finish saattoivat kilpailla, ja tauon, odotuksen sekä myöhäisen veloituksen käyttäytyminen jäi osittain auki. | Tapahtumien etusija, pysyvä aikaraja, versiot ja hyväksyntä kuvattu CONTROL-, DATA- ja CONTRACTS-ohjeissa. |
| Viimeinen portti saattoi edellyttää omaa kuittiaan. | T24:n offline-koe, lopullinen verify ja live-arvio suoritetaan eri vaiheissa. |
| Vanha luovutus ei erottanut seuraavan tehtävän toteuttamista ja jo syntyneen regression korjaamista. | Käynnistysohje, tilannekomento ja [jatkopolku](EXECUTION.md) nimeävät korjausvuoron. |

## Itsenäinen uusinta

Aja juuresta Python 3.12:lla `python scripts/selftest.py --full`. Synteettinen testi käyttää tilapäistä työhakemistoa, jossa on välilyönti ja ääkkösiä. Se kokeilee myös ohituksia, puuttuvia tiedostoja, muutettuja syötteitä, viimeistä porttia ja lokin muutosta. Se ei tuota yhtään oikeaa sovelluskuittia.

Rajaus on tärkeä. Tarkistin ei pysty havaitsemaan kaikkia huonoja testejä, tahallista väärentämistä tai pelkkää vakioarvoa toimivan toteutuksen sijasta. Tarkista kriittiset testit katselmoinnissa ja toista puhtaassa ympäristössä. Tuotteen oikea käyttö, valitun Flash-mallin toiminta, maksulliset rajapinnat, pitkäkestoinen tutkimus ja asennuspaketti on osoitettava toteutuksen yhteydessä. Vanha ZIP sisältää yksityisiä viitteitä, samoin uusi siirtopaketti.
