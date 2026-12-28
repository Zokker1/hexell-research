# Luottamusrajat ja epäonnistumiset

Suojaa API-avaimet, käyttäjän dokumentit, tutkimusaineisto, maksulliset resurssit ja Windows-profiili. Malli, verkko, työkaluvastaukset, MCP-palvelimet ja tuodut tiedostot ovat epäluotettuja. Paikallinen tallennus ei itsessään tarkoita salattua tallennusta. Kerro mitä pilvipalveluun lähtee. Rajaa oletusprofiili paikalliseen käyttöön, kunnes käyttäjä määrittää yhteydet.

| Raja | Toteutus ja vaadittu kielteinen koe |
|---|---|
| WebView → isäntä | Käytä [Tauri capabilities](https://v2.tauri.app/security/capabilities/)-oikeuksia vain tarvittavissa paikallisissa ikkunoissa. Rajaa myös omat komennot. Tiukka CSP, ei etäsivua pääikkunassa, ei shell- tai yleistä tiedosto-IPC:tä. Testaa vieraasta ikkunasta. |
| Salaisuudet | [Windows Credential Manager](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credwritew), erillinen tunniste per profiili. Ei salaisuuden lukua takaisin UI:hin. Maskaa ennen lokitusta. Testaa synteettisellä tunnisteella kaikki lokit, virheet ja viennit. |
| HTTP | Noudata [OWASP SSRF -ohjetta](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html). Rajaa protokollat ja portit. Tarkista kaikki A- ja AAAA-vastaukset ja myös todellinen yhteyskohde. Estä ei-julkiset kohteet ja metadatapalvelut. Tarkista jokainen uudelleenohjaus, älä välitä tunnisteita uuteen kohteeseen. Paikallismallille erillinen kiinnitetty yhteys. |
| Selain | Käytä hävitettävää profiilia ilman käyttäjän evästeitä. Reititä myös alipyyntöjen, latausten ja muiden yhteyskanavien liikenne pakotetusti sallitun välittäjän läpi tai estä ne. Ei automaattista kirjautumista, lomakkeen lähettämistä tai julkaisua. |
| Tiedostot | Sidottu natiivi valinta ja muuttumaton tuontikopio. Tarkista koko, MIME, purettu määrä ja polku myös junctionien jälkeen. Estä makrot ja ulkoiset viitteet. Pidä epäluotettu parseri erillään salaisuuksista. |
| Raportit | Puhdista Markdown ja HTML, estä skriptit, etäkuvat oletuksena pois, turvalliset ulkoiset linkit. Vie epäluotettavat laskentataulukkokentät tekstinä ja estä kaavojen suoritus. |
| MCP | Oletuksena pois. Käyttäjän sallimat palvelimet ja työkalut. Ei automaattista paketinhakua. Paikallinen stdio ajettava eristetysti hyväksytyllä ohjelmalla ja rajatulla ympäristöllä. Muuttunut skeema tai oikeus pyydetään uudelleen. |
| Kehitysympäristö | Testit omalla profiililla ja synteettisillä tunnuksilla. Ei käyttäjän oikeaa selainprofiilia, levydataa, tunnisteita tai verkkoa offline-porttiin. |

## Aiemmat tehtävät ja testirajat

T07 lisää jo palveluosoitteen kiinnityksen, valtuuksien erottelun ja suoran verkkoliikenteen oletuskiellon. T08 keskittää säännöt, vasta sen jälkeen käyttäjän syöttämiä osoitteita voidaan avata. Testivälittäjä ja väliaikainen profiilijuuri ovat saatavilla vain erikseen rakennetussa testiversiossa. Hylkää testitoimintojen kääntäminen julkaisuun. Testaa T24:ssä myös normaali oletuspolku puhtaalla Windows-käyttäjällä.

T15 ei odota T18:n mallikoodityökalua. Tuo parserin vähäoikeuksinen prosessivalvoja jo T15:ssä ja testaa luvattoman lukemisen, verkkoliikenteen ja uloskirjoituksen esto. T18 laajentaa samaa valvojaa mallikoodille ja todentaa eristyksen uudelleen. Myös selaimen ja stdio-palvelimen oikeudet tarkistetaan erikseen. Turvallinen oletus on antaa aiemmille työvaiheille vain niiden omat testisyötteet.

## Laskennan eristys

Toteuta paikallinen työnvalvoja ja [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) ilman verkkokyvykkyyksiä, erillinen identiteetti ja tiedosto-oikeudet. Syötteet vain lukuun, rajattu tuloskansio kirjoitettavaksi. Käynnistä keskeytettynä, kiinnitä valvottuun Windows Job Objectiin ja tarkista toteutunut eristys ennen ajoa. Rajaa prosessit, muisti, suoritusaika, levykäyttö ja tuloste. Sulje periytyvät kahvat rajattuja kanavia lukuun ottamatta. Ei avaimia, käyttäjän kotihakemiston sisältöä, isännän tietokantaa tai verkkoa. Salli vain tarkistetut kirjastot lukituista ympäristöistä. Tarkista tulokset isännällä ennen tuontia.

Job Object, venv, komentojen suodatus tai kehote yksin ei ole turvallisuusraja. Jos eristys ei toimi kyseisellä Windowsilla, pidä mallin tuottaman koodin suoritus pois käytöstä, näytä esto ja jatka muita tutkimusmenetelmiä. T18:n suojauskokeita ei kuitata onnistuneiksi puuttuvalla ympäristöllä. Testaa deny-polut vain omilla synteettisillä kohteilla. Tee erillinen turvallisuusarvio ennen jakelua.

Jokainen ulkoinen toiminto tarvitsee isännän myöntämän luvan tiettyyn ajokontekstiin. Verkkosivu voi ehdottaa uutta lähdettä, mutta se ei voi korottaa lupia, muuttaa budjettia, lukea käyttäjän tiedostoja tai hyväksyä omaa tulostaan.
