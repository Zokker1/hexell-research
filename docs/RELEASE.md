# Windows-version luovutus

Kehitysversio, testattu paketti ja julkaistu tuote ovat eri asioita. Oletus on paikallinen toimitus. Älä julkaise GitHubiin, lähetä raportteja tai allekirjoita käyttäjän nimellä ilman valtuutusta.

## Ennen luovutusta

- Tarkista tuettu Windows-versio ja arkkitehtuuri, WebView2, asennuspolut, resurssit, käyttöoikeudet ja suojausasetukset. Kirjaa testattu Windows-koonti. Testaa puhdas käyttäjäprofiili ja polku, jossa on välilyöntejä ja ääkkösiä.
- Lukitse riippuvuudet ja tarkista lisenssit, runtime-jakelu, haavoittuvuusraportin havainnot sekä oman ja ulkopuolisen koodin alkuperä. PyMuPDF:n ja muiden pakettien jakeluehdot on arvioitava ennen valintaa. Älä niputa kehittäjän omia aineistoja, avaimia, testipalvelimia tai tutkimuskansioita.
- Tuota NSIS- tai MSI-paketti. Testaa Windowsin erillisessä koeprofiilissa asennus, aloitus ilman avaimia, paikallinen demo, yhteyksien määrittely, tauko, palautuminen, vienti, päivitys, varmuuskopion palautus ja poisto. Älä poista käyttäjän tietoja oletuksena. Älä väitä allekirjoittamatonta pakettia allekirjoitetuksi.
- Tee suomenkielinen pikaohje, vianhaku, tietosuoja- ja käyttöoikeuskuvaus, hinnat ja tuntemattomat kulut, palautus sekä tunnettujen rajoitteiden lista. Kerro, milloin aineisto poistuu laitteelta.
- Toteuta T24:n kokeet ja aja lopuksi `python scripts/gate.py verify`. Säilytä paketti ja sen tarkiste kuitin liitteessä tai tarkistetussa paikallisessa jakelukansiossa. Älä muuta lähteitä tämän jälkeen ilman uusintaa.

## T24:n järjestys ilman kehäriippuvuutta

Valmistele T23:n jälkeen puhdas hävitettävä Windows-ympäristö ja lukittu pakkaustyökaluvälimuisti. Ensimmäisen version päivitystestiä varten rakenna erillinen alemman version asennuspaketti vanhimmalla tuetulla testiskeemalla ja synteettisellä kirjastolla. Pidä versioero erillisessä rakennuskopiossa. Älä muokkaa portin syötetiedostoja testin aikana. Tallenna kummankin paketin tarkisteet ja havainnot omiin liitteisiinsä.

T24:n test_handoff saa lukea edellisten korttien kuitit, version mukana toimitettavan staattisen ominaisuusluettelon sekä olemassa olevat live-tulokset. Se ei kutsu verify-komentoa tai vaadi vielä keskeneräistä T24-kuittia. Portti kirjaa ulkoiset kokeet tarvittaessa NOT_RUN. Vasta run T24:n jälkeen ajetaan verify, minkä jälkeen arvioija täydentää paikallisen julkaisuarvion. Älä vaadi lähdepuuhun lisättävän käyttöohjeen sisältävän oman tulevan tarkisteensa.

## Julkaisuarvio

Tee evidence/live-kansioon versiokohtainen matriisi. Rivit ovat kaikki mallipalvelut, työkaluliittimet, dokumenttimuodot, laskentakyvyt, käyttöliittymä, palautus, tietoturva, Windows-asennus, käyttäjän kontrollit ja pitkä tutkimusajo. Sarakkeet ovat toteutettu, offline, live tai oikea paikallinen koe, viimeisin aika, versio, kuittipolku ja puute. Merkitse testaamaton NOT_RUN ja puuttuva edellytys BLOCKED.

Kriittinen tietovuoto, eristyksen ohitus, kaksoisveloitus, kadonnut tutkimus, valmistumisen väärä hyväksyntä tai rikkinäinen pysäytys estää julkaisuvalmiuden. Testaamattomia lisäosia ei mainosteta toimivina. Täyden tavoitteen hyväksyntä vaatii myös [oikeat kokeet](EVALUATION.md) ja käyttöliittymän ihmistarkistuksen. Jos lupia puuttuu, luovuta rajattu testiversio ja nimeä täsmällisesti todentamatta jääneet väitteet. Sovelluksen versiohistoriassa säilytetään myös migraatioreitti ja toimiva paluu aiempaan versioon sekä sen tietokantavarmistukseen.
