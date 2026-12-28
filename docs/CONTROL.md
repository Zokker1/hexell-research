# Ohjaimen toteutussopimus

## Kuka päättää?

Malli ehdottaa tutkittavaa kysymystä, työkalua, koetta, haaran sulkemista tai viimeistelyä. Isäntä tarkistaa päätöksen ja ainoana muuttaa pysyvää tilaa. Tyhjään vastaukseen, puuttuvaan työkaluun tai silmukkavirheeseen ei liity hiljaista onnistumista.

Asetus `mode` on auto, open tai deadline. Auto pyrkii pienimpään riittävään näyttöön. Open sallii myös perustellun vaihtoehtojen ja vastanäytön tutkimisen. Malli voi päättää molemmat ajoissa. Deadline asettaa viimeisen toimitusajan UTC:ssa. Käyttäjän raha- ja hakurajat ovat erillisiä. Puuttuva raja on null, nolla estää kyseisen kulutuksen. Älä korvaa nullia suurella kokonaisluvulla. Ilman kustannusrajaa maksullinen ajo vaatii tietoisen käyttäjävalinnan.

## Tilat ja tapahtumat

| Lähtö | Tapahtuma | Seuraus |
|---|---|---|
| created | start hyväksytty | running, ensimmäinen tavoiteversio ja suunnittelutyö |
| running | riittävyysesitys | reviewing, varaa arvio ja pysäytä ristiriitainen lisätyö |
| reviewing | nimetty puute ja hyödyllinen testi | running, korjaava työ |
| reviewing | todennettu tai aidosti ratkaisematon | finalizing, ehdotettu complete tai partial |
| running, reviewing | lupa, resurssi tai olennainen tieto puuttuu kaikilta poluilta | waiting, syy ja jatkotoimi |
| running, reviewing, waiting | pause | pausing ja paused, jäädytä jakelu ja tallenna jatkokohta |
| paused, waiting | resume ja este poistettu | running tai aiempi tarkistus, sovita keskeneräiset työt |
| running, reviewing, waiting, pausing, paused, finalizing | finish | finalizing, jäädytä uusien haarojen jako |
| finalizing | raportti on tallennettu | completed tai partial, vaikuttanut syy mukaan |
| partial, stopped | compose, kun yhteenveto puuttuu ja aineistoa on | finalizing ilman määräaikaa, vain kirjoittaminen ja valitut kuvat (D61) |
| mikä tahansa aktiivinen tila | stop | stopping ja stopped, estä uudet työt heti |
| mikä tahansa aktiivinen tila | palautumaton fault | failed ja viimeisin ehjä versio luettavaksi |

Valmiit, osittaiset, pysäytetyt ja virheeseen päättyneet versiot ovat muuttumattomia. Tutkimuksen jatkaminen näistä luo uuden ajon, jolla on parent_run_id ja valittu lähtötilanne. Kesken jääneen raportin kirjoittaminen loppuun (compose) on poikkeus: se lisää samaan ajoon uuden version eikä hae uutta tietoa. Jos kirjoittaminen katkeaa tai sovellus suljetaan, ajo palaa tilaan partial syyn kanssa. Tarkennus aktiiviseen ajoon kasvattaa goal_rev-arvoa. Kesken viimeistelyn uusi tutkimussuunta tarjotaan jatkotutkimuksena. Ajan pidennys ennen viimeistelyä muuttaa määräaikaa, ei itsestään aktivoi uutta tutkimusta.

## Työjakso

~~~text
odota komentoa, työn tulosta, erääntyvää kelloa tai valmista tehtävää
käsittele jo saapunut lopetus ennen uuden työn hyväksymistä
lue tilanne ja revisionumero
sovita tulos vain oikeaan työhön ja voimassa olevaan sukupolveen
kirjaa myös vanhentuneen vastauksen mahdollinen veloitus kerran
päivitä riippuvuudet ja raportin paikallinen versio
valitse vain tehtävä, jolla on tavoite, menetelmä ja päätösvaikutus
tarkista oikeus, määräaika, varaus ja rinnakkaiskapasiteetti
kirjaa päätös ja lähtevä työ atomisesti
vapauta lukot, tarkista peruutus ja lähetä työ
~~~

Automaattinen päättyminen kulkee reviewing-tilan kautta. Käyttäjän finish tai alkuperäinen määräaika voi ohittaa sen vain osittaisen tuloksen toimittamiseksi, ellei hyväksyntä ole jo voimassa. Käytä tallennustilana completed ja sitä vastaavana arviointipäätöksenä complete. Paikallinen ensimmäinen yhteenveto syntyy jo run_create-vaiheessa. Sitä ei saa kutsua valmiiksi vastaukseksi.

- snapshot_report on tilaa muuttamaton pyyntö mille tahansa olemassa olevalle ajolle. resolve kohdistuu nimettyyn estettyyn työhön ja voi avata sen uudelleen vasta syyn tarkistuksen jälkeen.
- pause ei siirrä UTC-määräaikaa. Tauon tai waiting-tilan aikana erääntyminen tallentaa viimeisimmän paikallisen tuloksen ilman uusia verkkokutsuja. extend muuttaa tulevaa määräaikaa myös tauolla. Aikaan sidotussa ajossa isäntä aloittaa viimeistelyn jo ennen erääntymistä kirjoitusvaran perusteella.
- steer on sallittu running-, reviewing-, waiting- ja paused-tiloissa. Tee siitä uusi tavoiteversio, säilytä aiempi teksti ja sido uudelleenkäytettävät havainnot uudelleen tarkistettuun versioon. Tauko ei pääty eikä lupaa myönnetä. Pausing hyväksyy vain stop-, finish- ja tilannepyynnöt.
- Stop mitätöi tulosten julkaisuoikeuden heti. Lukitse lopullinen tilasiirtymä tietokannassa odotetulla rev-arvolla. Jo julkaistu lopputulos säilyy, jos komento saapuu vasta terminaalitilaan. Toistuva stop palauttaa tilan. Muut laittomat siirtymät palauttavat conflict-koodin ilman sivuvaikutuksia.
- Tauolle siirtyminen vapauttaa työntekijät. Tallenna palautuskohta ja merkitse epäselvät yritykset ennen paused-tilaa. Älä odota rajattomasti palvelun kuittausta. Palautuksessa käsittele ensin stop-pyyntö, sitten mahdollinen määräaika ja vasta lopuksi työn jatkaminen.

Jokaisella komennolla on idempotenssitunnus. Kahdesta yhtäaikaisesta viimeistelystä lyhyempi määräaika voittaa. Stop on aina etusijalla. Älä hylkää stop-komentoa yksinomaan vanhentuneen näkymärevision takia. Jo lähetettyä työtä ei aina voida perua palvelimella. Kasvata epoch-arvoa peruutuksessa ja tavoitteen vaihdossa. Käynnissä oleva työ tunnistetaan myös yritystunnuksella. Epäkelpo tulos ei muuta uutta raporttia. Kirjaa lokiin miksi se sivuutettiin.

## Viimeistele nyt tai N minuutissa

1. Kuittaa komento paikallisesti ennen seuraavaa mallikutsua. Laske ja tallenna finish_by = min(alkuperäinen määräaika, aiempi finish_by, vastaanotto + within_s sekunteina). Ohita puuttuvat ajat. Käyttöliittymä muuntaa minuutit sekunneiksi. Käytä juoksevassa prosessissa monotonista kelloa ja levyllä UTC-aikaa. Käsittele umpeutunut aika ennen uusien töiden jakoa myös lepotilasta palatessa.
2. Jäädytä ajosta vakaa paikallinen väliraportti ensin. Nolla tarkoittaa julkaisua nyt ilman riippuvuutta verkosta. Älä nollaa näyttöä, jos viimeistely epäonnistuu.
3. Viimeistely saa käynnistää vain valmiin havaintoaineiston tarkistuksia ja kirjoittamista, kun arvioidun keston, tallennusvaran ja kulujen perusteella ne ehtivät. Käytä havaittuja viiveitä ja konservatiivista alkutilaa. Tuntemattomalla viiveellä säilytä paikallinen vaihtoehto.
4. Isännän ajastin julkaisee ehjän version viimeistään määräajalla normaalisti toimivalla koneella. Hylkää tämän jälkeen saapuvat sisällöt. Merkitse osittaiseksi, jos vaadittava näyttö jäi auki. Jos kone oli pois päältä, palauta ja kirjaa todellinen myöhästyminen.

## Jonot ja jumit

Rinnakkaisuus on yhtäaikaisen käytön raja. Laita ylittävä työ jonoon. Käytä vuorottelevaa haarojen valintaa ja ikääntymistä. Sama kysymys, toimenpide, aineistoversio ja tulos eivät kasvata näyttöä. Vaadi muuttunut syöte, uusi menetelmä tai perusteltu toistokoe. Paikallinen virheen uusinta saa olla rajattu, viivästetty ja peruttava. Jos kaikki vaihtoehdot ovat estyneet, odota tapahtumaa tekemättä mallikutsuja. Älä kutsu kriitikkoa arvioimaan omaa hyväksyntäänsä loputtomasti.
