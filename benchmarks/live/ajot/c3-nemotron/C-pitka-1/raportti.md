# Pitkän kontekstin kielimallien keskiosan tiedon hyödyntäminen

Tutkimusraportti · tavoite 1 · versio 83

**Tutkimuskysymys:** Kuinka hyvin suuret kielimallit käyttävät pitkän tekstin keskiosassa olevaa tietoa, ja mitkä keinot parantavat sitä?

*Raportin on kirjoittanut tekoäly lähteistä kerätystä tiedosta. Päätelmät ovat mallin tulkintaa.*

## Yhteenveto ja päätelmät

### Vastaus lyhyesti

Pitkän kontekstin kielimallit käyttävät heikosti syötteen keskiosassa olevaa tietoa. Kun relevantti tieto sijoitetaan keskelle, tarkkuus laskee, ja ilmiö on toistuvasti havaittu useissa kokeissa [1][2]. Suurtenkin mallien, kuten GPT-4-Turbon ja Mistralin, suorituskyky heikkenee, kun kontekstin pituus kasvaa 128k:n tai 32k:n syöttöelementin pituuteen [1]. Huomio kohdistuu U-muotoisesti syötön alkuun ja loppuun riippumatta sisällön merkityksellisyydestä [3].

Parannuskeinoja on testattu useita. Huomion kalibrointi on osoittautunut tehokkaaksi erityisesti kontrolloiduissa asetelmissa: synteettisessä kokeessa se nosti keskiosassa olevan kohteen tunnistamisen noin 23,47 prosentista keskimäärin 99 prosenttiin [koe 1], ja hakuun perustuvissa tehtävissä parannus on ollut jopa 15 prosenttiyksikköä [3]. Hakuun perustuva RAG auttaa erityisesti pieniä malleja ja pitkissä konteksteissa [4]. Sijaintitietoiset adapterit [5], kartta-reduktio [6], toistuva muisti [1] ja kontekstin pakkaus [2] tarjoavat vaihtoehtoja, mutta niiden soveltuvuus riippuu tehtävästä ja mallista, ja yksikään keino ei ole yleisesti ylivoimainen.

### Tärkeimmät havainnot

- GPT-4-Turbo ratkaisee kontekstittomat tehtävät lähes 100-prosenttisella tarkkuudella, mutta tarkkuus laskee kaikissa testatuissa tehtävissä, kun syöttöpituus kasvaa 128k:n syöttöelementin pituuteen [1]. Mistralin (32k) kohdalla havaittiin sama kuvio [1].
- Tarkkuus riippuu vahvasti syötteen ensimmäisestä 25 prosentista GPT-4:ssä ja hakuun perustuvissa järjestelmissä [1].
- Sijaintiharha on U-muotoinen: syötön alun ja lopun syöttöelementeille kohdistuu suurempi huomiotoiminto riippumatta niiden merkityksellisyydestä [3].
- Pienet mallit, kuten Qwen2.5-7B ja Llama-3.1-8B, unohtivat keskiosan tietoa useammin ja käyttäytyivät epävakaammin kuin suuremmat mallit, kuten GPT-4o ja Qwen-max [4].
- Todellisissa RAG-kokeissa, joissa haetaan viisi tai kymmenen katkelmaa, sijainnilla on vain vähäinen tai tilastollisesti epämerkitsevä vaikutus vastauksen tarkkuuteen [1][7][8].
- Kontrolloiduissa sijoituskokeissa sama sijaintiero voi heikentää tarkkuutta selvästi ja muodostaa U-muotoisen positiosta riippuvuuden, jossa keskiosa on heikoin [1][3].
- Kokeessa 1 kalibroidun huomion tarkkuus keskiosassa olevan kohteen tunnistamisessa oli keskiarvo 99 prosenttia (vaihtelu 98,8–99,1 prosenttia), kun raaalla huomioilla tarkkuus oli keskiarvo 23,47 prosenttia (vaihtelu 22,6–24,3 prosenttia). Ero oli yli 5 prosenttiyksikköä kaikissa kolmessa toistossa [koe 1]. Koe koskee vain keinotekoista asetelmaa, ei todellisia kielimalleja tai pitkiä tekstejä [koe 1].
- Kalibroitu huomio paransi hakuun perustuvan menetelmän suorituskykyä jopa 15 prosenttiyksikköä NaturalQuestions-aineistossa verrattuna vakio-generaatioon [3].
- RAG paransi suorituskykyä puhtaita kielimalleja paremmin, ja hyöty kasvoi kontekstin pituuden myötä, erityisesti pienissä malleissa [4].
- Toistuva muisti (RMT/RMT-R) säilytti laadun jopa miljoonissa syöttöelementeissä, mutta joissakin vertailuissa transformer-arkkitehtuuria käyttävät mallit ovat suoriutuneet paremmin kuin toistuvia malleja edustavat RWKV- ja Mamba-mallit [1].

### Johtopäätökset ja suositukset

Johtopäätös on tulkinta, ja se perustuu luvuissa esitettyihin tuloksiin.

Kadonnut keskiosa on todellinen ilmiö, mutta sen merkitys riippuu sovelluksesta. Kontrolloiduissa sijoituskokeissa sijaintiharha on vahva, ja keskiosan tieto jää helposti vaille painotusta [1][3]. Todellisissa lyhyissä RAG-hauissa, joissa haetaan viisi tai kymmenen katkelmaa, sijainnin vaikutus on kuitenkin vähäinen tai tilastollisesti epämerkitsevä [1][7][8]. Tulkintana on, että yhtä yleistä korjausta ei voida suositella kaikille pitkän kontekstin sovelluksille.

Jos sovellus käyttää vain pientä määrää haettuja katkelmia, sijaintijärjestelyllä on todennäköisesti vain vähäinen vaikutus [1][7][8]. Jos konteksti on erittäin pitkä ja relevantti tieto voi sijaita missä tahansa, huomion kalibrointi on perusteltu lisäkeino, koska se parantaa keskiosassa olevan tiedon tunnistamista [koe 1][3]. Kalibrointi vahvistaa olemassa olevia hakuun perustuvia menetelmiä, mutta se lisää laskennallista kustannusta eikä sovi kaikkiin tehtäviin [3].

Pienille malleille hakuun perustuva RAG on suositeltavampi kuin erittäin pitkä konteksti, koska pitkä konteksti tuottaa ylimääräistä häiriötä [4]. Suuremmat mallit voivat käyttää pitkää kontekstia suoraviivaisissa tehtävissä, mutta RAG on parempi monimutkaisissa tilanteissa [4].

Sijaintitietoiset adapterit [5] ja kartta-reduktio [6] voivat parantaa tarkkuutta tietyissä asetelmissa, mutta niiden yleistävä hyöty on heikosti osoitettu [5][6]. Toistuva muisti [1] ja kontekstin pakkaus [2] ovat lupaavia, mutta ne eivät kumoa transformer-arkkitehtuuria käyttävien mallien etua, ja joissakin vertailuissa nämä mallit ovat suoriutuneet paremmin kuin toistuvia malleja edustavat RWKV- ja Mamba-mallit [1].

### Epävarmuudet

- Todellisten hakuun perustuvien järjestelmien sijaintiharhan vahvuudesta on osittain ristiriitaista näyttöä: kontrolloiduissa kokeissa vaikutus on selvä, mutta merkityksellisten ja häiritsevien katkelmien välinen vuorovaikutus voi neutraloida sijaintijärjestyksen edut [7][8].
- Vanhojen tulosten suora yleistäminen nykyaikaisiin malleihin on epävarmaa aineiston käsittelyn ja dokumenttirakenteen erojen vuoksi [8].
- Kokeen 1 tulokset koskevat vain keinotekoista synteettistä asetelmaa, eivät todellisia kielimalleja tai pitkiä tekstejä, eikä kolme toistoa tue laajaa yleistettävyyttä [koe 1].
- Toistuvan muistin mallien (RMT/RMT-R) ylivoimasta ei voida tehdä yleistä johtopäätöstä, koska joissakin vertailuissa transformer-arkkitehtuuria käyttävät mallit ovat suoriutuneet paremmin kuin toistuvia malleja edustavat RWKV- ja Mamba-mallit [1].
- Kontekstin pakkauksen rekonstruktion laatu heikkenee pitkillä syötteillä, ja samanaikainen kontekstin ja ohjeen pakkaus voi aiheuttaa konteksti-ohje-sekaannusta [2].
- Keinoista ei ole riittävän vahvaa vertailunäyttöä siitä, mikä parantaa tarkkuutta luotettavimmin eri tehtävissä [6].
- Sijaintiharhan tarkkaa syytä ei ole yhteisesti sovittettu; se voi johtua asetelman, mallin, aineiston tai otoskoon eroista [1][7][8].

## Sisällys

1. Pitkän kontekstin kielimallit ja kadonnut keskiosa
2. Empiirinen näyttö keskiosassa olevan tiedon käytöstä
3. Miksi tarkkuus laskee tekstin keskiosassa
4. Keinot parantaa keskiosassa olevan tiedon hyödyntämistä

## 1. Pitkän kontekstin kielimallit ja kadonnut keskiosa

Pitkän kontekstin kielimallit ovat generatiivisia transformermalleja, joiden syöttöikkuna on laajentunut sadoista satoihin tuhansiin syöttöelementtiin [1]. Jatkokasvua rajoittaa itse-huomion neliöllinen laskentakustannus [1]. Joidenkin lähteiden mukaan kontekstikäntöjä tuetaan noin 32 000:sta 2 miljoonaan tokeneihin, ja eräät mallit väitetään kykenevän käsittelemään miljoonia tokeneja [9]. Toinen tutkimus asettaa pitkälle kontekstille vähimmäisrajaksi 32 000 ja mieluiten 128 000 kontekstiesimerkkiä [10]. Näiden rajojen tarkkaa rajausta ei ole yhteisesti sovitettu [2].

### Keskiosassa olevan tiedon käyttö

"Lost in the middle" tarkoittaa ilmiötä, jossa kielimallien tarkkuus laskee, kun relevantti tieto sijaitsee syötteen keskiosassa ensimmäisten ja viimeisten sijaintien sijaan [1]. Liu et al. (2024) nimittävät tätä ilmiöksi, jossa mallit keskittyvät kehotteen alkuun ja loppuun [7]. Myöhemmin julkaistu tutkimus kuvailsee sitä U-muotoisena ilmiönä: tarkkuus on korkeimmillaan, kun todiste sijaitsee kontekstin alussa tai lopussa, ja laskee keskiosassa [8]. Lähteet ovat eri mieltä siitä, määritteleekö alkuperäinen lähde ilmiötä itse [7][6].

### Syy keskiosan heikkoon käyttöön

Kielimallit osoittavat U-muotoista positiosta riippuvaa huomioharhaa: syötteen alun ja lopun tokeneille kohdistuu suurempi huomiotoiminto riippumatta niiden merkityksellisyydestä [3]. Tämä selittää osittain, miksi keskiosan tiedot jäävät hyödyntämättä [3]. Huomio ohjautuu sijainnin eikä sisällön relevanssin perusteella [3].

### Keinot parantaa keskiosassa olevan tiedon hyödyntämistä

Huomion kalibrointi, joka suoraan muokkaa mallin huomiokäsitettä, mahdollistaa huomion kohdentamisen kontekstin relevanssin eikä sijainnin perusteella [3]. Tämän kokeelliset tulokset osoittavat parannusta keskiosassa olevan tiedon käytössä [3].

## 2. Empiirinen näyttö keskiosassa olevan tiedon käytöstä

Pitkän kontekstin kielimallit menettävät tarkkuutta, kun relevantti tieto sijaitsee syötteen keskiosassa. Ilmiötä kutsutaan kadonneeksi keskiosaksi, ja se on toistuvasti havaittu useissa kokeellisissa asetelmissa.

### Pitkän kontekstin kielimallit ja kadonnut keskiosa

GPT-4-Turbo ratkaisee ilman kontekstia tehtävät qa1, qa4 ja qa5 lähes 100-prosenttisella tarkkuudella, mutta tarkkuus laskee kaikissa testatuissa tehtävissä, kun kontekstin pituus kasvaa 128k tokeniin [1]. Sama kuvio toistuu Mistral-mallilla, jonka konteksti-ikkuna on 32k tokenia: molemmat mallit alkavat epäonnistua kontekstin pituuden kasvaessa [1]. Tämä osoittaa, etteivät suuret konteksti-ikkunat takaa tehokasta tiedon löytämistä äärimmäisen pitkissä teksteissä.

GPT-4:n ja RAG-järjestelmien suorituskyky riippuu vahvasti syötteen ensimmäisestä 25 prosentista [1]. Yleiset menetelmät ovat tehokkaita vain sekvensseihin asti, jotka ovat noin 10 000 elementtiä pitkiä, kun taas toistuva muistilaajennettu GPT-2 kykenee käsittelemään jopa 11 miljoonaa elementtiä sisältäviä tehtäviä [1]. BABILong-testauksessa täyden testijoukkoa käytetään jopa miljoonan tokenin sekvensseissä, mutta 10 miljoonan tokenin kohdalla tulokset raportoidaan vain ensimmäisille 100 näytteelle [1]. Tämä rajoittaa luotettavien johtopäätösten tekemistä äärimmäisen pitkistä konteksteista.

Tukitietojen sijainti syötteessä merkitsee. GPT-4-Turbon suorituskyky vaihtelee sijainnin mukaan, ja vaikein sijainti on kontekstin keskiosa [1]. Tästä on konkreettisia esimerkkejä: kun muistettava avain on sijoitettu tekstin keskelle, malli antaa virheellisen vastauksen sen sijaan, että löytäisi oikean tiedon [2].

### Empiirinen näyttö keskiosassa olevan tiedon käytöstä

Sijaintiharha on havaittu monilla malleilla ja tehtävillä. Longchat-13b-16k -mallin alkuperäinen keskiarvotarkkuus suosittelutehtävässä on 0,251, ja tarkkuus vaihtelee välillä 0,171–0,341 eri sijainteilla. Vaihtelua on 27,78 prosenttia [5]. Vicuna-13b-v1.5-16k -mallin vastaavat arvot ovat keskiarvo 0,311 ja vaihteluväli 0,083–0,855, ja vaihtelua on 89,76 prosenttia [5]. Linkkien ennusteustehtävässä Longchat-13b-16k:n keskiarvotarkkuus on 0,086 ja vaihtelu 75,97 prosenttia, kun Vicunan arvot ovat 0,158 ja 40,58 prosenttia [5]. Nämä erot osoittavat selkeän sijaintiharhan: tarkkuus vaihtelee suuresti riippuen siitä, missä kohdassa syötettä ehdokassijainti esiintyy.

Kontrolloidussa asetelmassa yhden relevantin katkelman kiertäminen eri paikkoihin voi vaihdella vastauksen tarkkuutta jopa viisi prosenttiyksikköä [7]. Todellisissa RAG-skenaarioissa, joissa haetaan vain viisi tai kymmenen katkelmaa, sijainnilla on vain vähäinen tai tilastollisesti epämerkitsevä vaikutus tarkkuuteen [1][7][8]. Kontrolloiduissa sijoituskokeissa sama sijaintiero voi kuitenkin heikentää tarkkuutta selvästi ja muodostaa U-muotoisen positiosta riippuvuuden, jossa keskiosan sijoittaminen on heikoin [1][3]. Eroa ei selitä aineistossa tarkemmin; se voi johtua asetelman, mallin, aineiston tai otoskoon eroista.

NaturalQuestions-kokeessa 20 asiakirjan joukossa, kun oikea vastaus sisältävä asiakirja sijoitettiin keskelle 10. sijalle, Vicuna-7b-v1.5-16k -mallin suorituskyky heikkeni merkittävästi verrattuna alun tai lopun sijoitukseen [3]. Malli tarkastelee ensisijaisesti ensimmäisen asiakirjan sisältöä riippumatta sen oikeasta merkityksellisyydestä, ja tämä riippuvuus säilyy jopa satunnaisen sekoituksen jälkeen [3]. Itsetarkastuspainot muodostavat U-kuvion: sekä alku- että loppuosan asiakirjat saavat korkeammat painot, kun taas keskiosan asiakirjat saavat matalammat [3].

U-NIAH-tutkimuksessa kymmenen suurta kielimallia arvioitiin konteissa 1 000–128 000 tokenia ja neulojen syvyydellä 10 prosentin välein 10:stä 100 prosenttiin [4]. Kaikissa malleissa havaittiin selvä suorituskyvyn lasku ja vaihtelu keskisyvyydellä, erityisesti pitkissä konteissa [4]. Pienemmät mallit, kuten Qwen2.5-7B ja Llama-3.1-8B, unohtivat keskiosan tietoa useammin ja käyttäytyivät epävakaammin kuin suuremmat mallit, kuten GPT-4o ja Qwen-max [4].

### Miksi tarkkuus laskee tekstin keskiosassa

Kadonneen keskion syitä on tarkasteltu useista näkökulmista. Yksi selitys on sijaintiharha, joka johtuu siitä, että malli antaa suurempia painoja syötteen alun ja lopun tiedoille kuin keskiosan tiedoille [3]. Huomio jakautuu kahteen päätekijään: asiakirjan sijainti syötteessä ja asiakirjan merkityksellisyys kysymykseen [3].

Toinen selitys liittyy arviointitehtävien rakenteeseen. Monissa olemassa olevissa tehtävissä irrelevantti konteksti on erittäin poikkeavaa jakautumalta, kuten esseitä tai toistettuja fraaseja, mikä tekee tehtävistä helpompia ja muuntaa ne lähinnä hakutehtäviksi [10]. Lyhytkiertyminen tarkoittaa tilannetta, jossa arviointitehtävä ei huomioi koulutusdatasta tai syötteen myöhemmästä osasta saatavaa tietoa, jonka avulla malli voi välttää koko kontekstin käyttämisen [10]. Tämä tarkoittaa, että malli voi vastata oikein käyttämättä koko syötettä.

LongICLBench-tutkimuksessa kielimallit osoittavat ennakkoluuloa myöhemmässä sijainnissa olevia luokkia kohtaan, ja joidenkin mallien suorituskyky on herkkä esimerkkien sijainnille kehotteessa [9]. Vaikeimmassa Discovery-tehtävässä 174 luokalla kaikki arvioidut mallit epäonnistuivat paitsi Gemini-1.5-Pro, joka saavutti 14 prosentin tarkkuuden [9]. Kysymys-vastaus-tehtävissä mallit voivat oikaista lukemalla vain lyhyen otteen, eikä ne lue koko asiakirjaa [9].

### Keinot parantaa keskiosassa olevan tiedon hyödyntämistä

Kalibroitu huomio, jossa sijaintiperusteinen harha vähennetään huomioarvoista, tunnistaa keskiosassa olevan kohteen tarkemmin kuin raaka huomio. Rekisteröidyssä kokeessa 1 (koe 1) kalibroidun tarkkuus oli keskimäärin 99 prosenttia, kun raakana tarkkuus oli noin 23,47 prosenttia. Ero oli vähintään 5 prosenttiyksikköä jokaisessa kolmessa toistossa: kalibroitu vaihteli 98,8–99,1 prosenttiin ja raaka 22,6–24,3 prosenttiin [koe 1]. Koe ei kuitenkaan koske todellisia kielimalleja tai pitkiä tekstejä, ja sijaintiharha oletetaan tarkalleen lineaariseksi ja tunnetuksi [koe 1].

Found in the Middle -tutkimuksessa kalibroitu huomio paransi suorituskykyä 6–15 prosenttiyksikköä vertailumittakaavaan nähden, kun kultainen asiakirja sijoitettiin keskelle [3]. Kalibroitu huomio ohitti jatkuvasti vertailun paitsi kahdessa 24 tapauksesta [3].

RAG voi lieventää pitkän kontekstin ongelmia. U-NIAH-tutkimuksessa RAG paransi suorituskykyä puhtaita kielimalleja paremmin: keskimääräinen tulos oli 9,04, kun puhtailla malleilla tulos oli 8,67, ja voitto-osuus oli 82,58 prosenttia kokeiluista [4]. RAG:n hyöty kasvoi kontekstin pituuden myötä ja oli erityisen selvää pienissä malleissa, kuten Qwen2.5-7B:ssä ja Llama-3.1-8B:ssä [4]. Suurten mallien kohdalla RAG ei aina parantanut tulosta; esimerkiksi Qwen2.5-72B:n tapauksessa havaittiin vaihtelua, eikä RAG takannut parempaa lopputulosta [4].

Kevyille malleille suositellaan pitkien kontekstien sijaan hakuun perustuvaa RAG:ia, sillä pitkä konteksti tuottaa ylimääräistä häiriötä [4]. Voimakkaammat mallit voivat käyttää pitkää kontekstia suoraviivaisissa tehtävissä, mutta RAG on parempi monimutkaisissa tilanteissa [4].

Lähteet ovat osittain eri mieltä siitä, kuinka vahva sijaintiharha on todellisissa RAG-järjestelmissä. Kontrolloiduissa kokeissa vaikutus on selvä, mutta todellisissa hakutuloksissa merkityksellisten ja häiritsevien kappaleiden välinen vuorovaikutus neutraloi strategisen kappalejärjestyksen mahdolliset edut [7]. Myöhemmin julkaistussa toistotutkimuksessa sijaintivaikutus ei ole suoraviivaisesti toistettavissa nykyaikaisilla malleilla, koska absoluuttiset pistemäärät poikkesivat alkuperäisistä tutkimuksista dataset-käsittelyn ja dokumenttirakenteen erojen vuoksi [8]. Tämä tarkoittaa, että vanhojen tulosten suora yleistäminen nykyisiin malleihin on epävarmaa.

## 3. Miksi tarkkuus laskee tekstin keskiosassa

Pitkän kontekstin kielimallien tarkkuus laskee, kun keskeinen tieto sijoittuu tekstin keskiosaan. Ilmiötä kutsutaan kadonneeksi keskiosaksi, ja se johtuu pääasiassa positiosta johtuvasta huomioharhasta. Mallit allokoivat enemmän huomiota kontekstin alkuun ja loppuun, jolloin keskiosan avaintieto voi jäädä vaille painotusta. This phenomenon is known as lost-in-the-middle [6].

Empiirinen näyttö vahvistaa ilmiön. Sijaintiharhan malli sopii havaittuihin huomioarvoihin hyvin: sekä lineaarinen että log-lineaarinen muoto tuottavat sijoituskorrelaation yli 0,75 [3]. Suorituskyky heikkenee, kun kontekstissa on enemmän asiakirjoja, vaikka sama avainasiakirja olisi mukana; lyhyttä kontekstia hyödynnetään pidempää tehokkaammin [6]. Pienet mallit keskittyvät vahvasti alkutietoihin, ja alussa oleva epäolennainen tieto häiritsee kokonaiskuvan ymmärtämistä [4].

Mekanismeja on useita. Itseilme on additiivinen, joten häiriötekstin kasvu heikentää harvojen tukitietojen paikallistamista [1]. Lisäksi mallit voivat luottaa parametriseen tietoonsa ja suosia omaa tietoaan kontekstitodisteiden sijasta, jos merkityksellinen kappale on ei-suotuisassa sijainnissa [7]. Positionaalinen attention-biä ilmenee vain, kun avainasiakirjat eivät erotu muista tekstiupotteiden perusteella [6]. Näiden näkemysten välillä on eroja: toiset lähteet pitävät harhaa yleisenä sijainti-ilmiönä, toiset kytkevat sen tiiviisti hakuosuman erottuvuuteen.

Keinoja on testattu. Huomioittelulajittelu järjestää asiakirjoja uudelleen ongelman kiertämiseksi, mutta suhde itseilmeistämiseen on ollut heikosti tutkittu [3]. Täsmällisempi keino on erottaa segmenttiupotusten vaikutus positiivisista upotuksista, jotta sijaintiin liittyvät mekanismit voidaan tarkastella erikseen [6]. Näistä keinoista ei kuitenkaan ole vielä riittävän vahvaa vertailunäyttöä siitä, mikä parantaa tarkkuutta luotettavimmin.

## 4. Keinot parantaa keskiosassa olevan tiedon hyödyntämistä

### Toistuva muisti ja lineaarinen skaalautuvuus

Toistuvissa malleissa syöte jaetaan segmentteihin, ja kunkin segmentin jälkeen malli päivittää pysyvän muistitilansa. Tämän avulla tietoa ei tarvitse säilyttää koko syötteen kokoisena huomiorakenteena, vaan malli voi viitata menneisiin muistitiloihin käsitellessään uutta osaa. RMT-lähestymistapa käyttää erillisiä muistitokenkeja, jotka käsitellään yhdessä segmenttien kanssa. Laskentakustannus skaalautuu lineaarisesti syötön pituuden suhteen [1]. RMT-R -variantti säilyttää kaikki aiemmat muistitilat ja hakee niistä ristiinohjatulla huomioilla nykyisen käsittelyvaiheen tueksi, mikä vastaa käsitteellisesti toistuvien verkkojen huomio-mekanismia [1]. Sekvensiaalinen luonne heikentää rinnakkaistettavuutta, mutta muistivaatimukset pysyvät vakioina, vaikka mallin tallennuskapasiteetti on rajallinen [1].

Kokeissa RMT ja RMT-R koulutettiin GPT-2-rungolla 512 tokentin segmenttikoolla ja 16 muistitokenilla kullakin tehtävällä erikseen. Opetussuunnitelmastrategiassa sekvenssin pituutta kasvatettiin asteittain [1]. Molemmat mallit ylittivät merkittävästi GPT-4:n suorituskyvyn ja säilyttivät laadun jopa 128k tokentin sekvensseissä, vaikka koulutus tapahtui vain noin 16k tokentin pituisille sekvensseille [1]. Toistuvat mallit säilyttivät suorituskykynsä jopa miljoonan ja 10 miljoonan tokentin konteksteissa, mikä on yli 600 kertaa koulutuspituutta, ja ohittivat RAG:ta käyttävät suuremmat vastinpalansa [1]. RMT-muistitilat oppivat erottamaan tärkeät tosiasiat häiriötekstistä ja säilyttämään ne muistissa, kunnes kysymys ilmenee. Muistin kirjoitus- ja lukuoperaatiot näkyvät erottuvina kuvioina huomiokartoissa [1]. Toistuvan funktion avulla konteksti hajotetaan pienempiin segmentteihin, ja menneiden segmenttien tieto aggregoidaan toistuvaan piilotettuun tilaan, mikä tekee muistiin kohdistuvasta huomioimisesta halvempaa kuin koko kontekstin käsittelystä [1].

Toisaalta toistuvien mallien ylivallasta ei voida tehdä yleistä johtopäätöstä. Joissakin vertailuissa transformer-pohjaiset mallit ovat suoriutuneet johdonmukaisesti paremmin kuin RNN-pohjaiset RWKV- ja Mamba-mallit kaikissa arvioiduissa aineistoissa. Ero johtuu todennäköisesti arvioitavista malleista ja mittareista, mutta tarkempaa selitystä ei anneta. Näin ollen RMT- ja RMT-R -tulokset ovat lupaavia, mutta ne eivät kumoa transformer-pohjaisten mallien etua.

### Kontekstin pakkaus ja tilatehokkuus

Kontekstin pakkaustekniikat tiivistävät kontekstin tai kehotteet lyhyempiin muotoihin säilyttäen hyvän suorituskyvyn, mikä mahdollistaa pidempien kontekstien päättelyn rajatuissa resursseissa [2]. RCC käyttää automaattikoodaimeen pohjautuvaa rakennetta, joka purkaa pitkät sekvenssit kiinteän pituisiin lyhyisiin jaksoihin ja pakkaa ne iteraatiivisesti tila-vektoreiksi [2]. Kahden vaiheen koulutuksessa ensin tehdään täyden parametrien hienosäätö lyhyillä sekvensseillä, jonka jälkeen enkoderi fiksataan ja dekoderia koulutetaan pidemmillä sekvensseillä [2].

RCC-malli saavuttaa lähes 100 prosentin tarkkuuden avaimen hakutehtävissä jopa 1000k tokenin kontekstissa, kun encoderilla on vain 8k:n ikkuna ja malli on hienosäädetty kahdessa vaiheessa enintään 32k:n sekvensseillä [2]. RCC-Transformer-FT-32k saavutti 98–100 prosentin tarkkuuden passkey-hakutehtävässä kontekstipituuksissa 32K–1M [2]. RCC-Mamba-FT-32k saavutti pääosin 100 prosentin tarkkuuden, mutta yhdessä 1M-tapauksessa tulos oli 99 [2]. Näiden väitteiden tuki on osittainen, koska kontekstipituuksia ei ole määritelty yksityiskohtaisesti lähdeotteessa [2].

Pakkausmenetelmien tehokkuudella on rajoituksia. ICAE 14B -parametrilla kärsii merkittävästä suorituskyvyn pudotuksesta yli 8x pakkauskertoimella [2]. Lyhyillä sekvensseillä koulutetut kontekstin pakkauskielimallit suoriutuvat huonosti, kun niitä suoraan jatketaan pitkiin sekvensseihin [2]. Kun sekä konteksti että ohje pakataan samanaikaisesti, malli kärsii konteksti-ohje-sekaannuksesta ja noudattaa ohjeita huonosti, mikä heikentää vasteen laatua [2]. RCC-Ins-Compress sai keskimäärin vain 19,61 pistettä LongBench-arvioinnissa, kun sekä konteksti että ohje pakattiin samanaikaisesti [2]. Todellisten ohjetekstien syöttäminen suoraan dekooderiin (RCC-Ins-Human) parantaa vakauden pitkissä teksteissä, koska se ei riipu ohjeiden rekonstruktion laadusta [2].

RCC säästää jopa lähes 32x tallennustilaa tekstin pituuden kasvaessa 32x pakkaussuhteen ansiosta, ja GPU-muistin käyttö kasvaa vain noin 0,5 GB, kun teksti kasvaa 16k:een, kun alkuperäisen Pythia-1.4b:n muistin käyttö kasvaa 2 GB jo 2k:n teksteissä [2].

### Sijaintitietoiset adapterit ja sijaintiharha

Suuret kielimallit kärsivät usein sijaintiharhasta: niiden tarkkuus laskee, kun keskeinen tieto sijoitetaan kontekstin keskiosaan. PAPEFT-kehys yhdistää ehdokkaiden järjestyksen permutoivaa datalaajennusta ja sijaintitietoista parametritehokasta hienosäätöä [5]. PAPEFT-LE lisää syötteeseen sijaintikoodaavan soft-prompt-adapterin, joka muuntaa jokaisen asiakirjan suhteellisen sijainnin token-upotusavaruuteen. Muunnetut sijaintitokenit liitetään alkuperäisiin tekstitokenkeihin [5]. PAPEFT-LE käyttää vain 5 250 048 koulutettavaa parametria (0,04 % alkuperäisestä mallista), mikä on 23,87 kertaa vähemmän kuin PAPEFT-LoRA, jossa on 125 173 760 koulutettavaa parametria (0,95 %) [5].

PAPEFT vähensi sijaintivaihtelua keskimäärin 54,19 prosentin suosittelutehtävissä ja 58,72 prosentin linkkien ennusteustehtävissä verrattuna alkuperäisiin malleihin [5]. Tämä osoittaa, että sijaintitietoisuus voidaan tuoda tehokkaasti ilman koko mallin uudelleenkoulutusta.

### Kartta-reduktio ja kontekstin jakaminen

BriefContext on kartta-redukti-strategia, joka muuttaa pitkän kontekstin päättelyn useaksi lyhyen kontekstin päättelytehtäväksi ilman mallipainojen muuttamista [6]. Se jakaa noutetut asiakirjat osioihin, käytti useita LLM-istuntoja ja tiivistää vastaukset lopulliseksi vastaukseksi [6]. BriefContextissa on neljä moduulia: haku, ennaltaistarkistus, kontekstin mapaus ja kontekstin reduktio [6].

Ennaltaistarkistus ennustaa kadonneen keskiosan ongelmaa vertaamalla MedCPT:n ja BM25:n sijoitusten päällekkäisyyttä. Se saavutti 50,18 prosentin tarkkuuden, 92,61 prosentin herkkyyden ja 65,09 pistettä F1-mittarilla. Noin 35,7 prosenttia totuudenmukaisista negatiivisista tapauksista suodatetaan oikein, mikä voi vähentää ylimääräisiä menettelykutsuja enintään 35 prosentilla [6].

Kontrolloidussa kokeessa Mixtral-7x8b:n tarkkuus parani keskimäärin 57,66:sta 60,41:een, kun avaintieto sijoitettiin kontekstin keskiosaan ja top_k oli 16. Muutos oli tilastollisesti merkitsevä (p &lt;&lt; 0,05) [6]. GPT-3.5-turbo:n tarkkuus parani 54,82:sta 58,11:een top_k 8:lla ja 52,12:sta 58,51:een top_k 16:lla, kun avaintieto oli kontekstin keskiosassa. Molemmat parannukset olivat merkitseviä (p &lt;&lt; 0,01) [6].

Todellisten hakutulosten integraatiotestauksessa BriefContext paransi tarkkuutta kaikilla testatuilla kielimallipohjilla: Llama2-70B-chat 55,81:stä 66,47:ään, Llama3-70B-instruct 76,75:stä 79,03:een, Mixtral-7x8b 70,52:sta 72,20:een ja GPT-3.5-turbo-0125 69,19:stä 72,51:een [6]. Neljää avoimen lääketieteellisen kysymyksen arvioineista asiantuntijoista koskevassa arvioinnissa BriefContext tuotti parempia vastauksia kuin perus-RAG 29,2 prosentissa 48 kysymyksestä ja huonompia 12,5 prosentissa. Lopuissa 58,3 prosentissa vastaukset olivat samat [6].

Decoder-only -mallit eivät voi kohdistaa huomiota kysely-tokeneihin, jos kysely sijoitetaan kontekstin jälkeen, koska ne käsittelevät vain aiempia tokeneja jokaisella aikavakilla. Tämän korjaamiseksi käytetään kyselytietoista kontekstualisointia, jossa kysely sijoitetaan kontekstin eteen [6]. BriefContextin lisäkustannus on pieni suhteessa kontekstin pituuteen, koska ohje- ja vastausrajat ovat paljon lyhyempiä kuin konteksti [6].

### Huomion kalibrointi ja sijaintiharhan poisto

Kun kielimallit käsittelevät pitkiä konteksteja, ne painottavat usein syötön alkua ja loppua, jolloin keskiosan tieto jää huomiotta. Tätä kutsutaan kadonneeksi keskiosaksi (lost in the middle). Huomion kalibrointi arvioi viiteasiakirjan huomion ja vähentää sen varsinaisen asiakirjan huomiosta, jolloin positiotehosta poistettu tosi merkityksellisyys saadaan esiin [3]. Tätä kutsutaan found-in-the-middle -mekanismiksi [3].

Kalibroitu huomio korreloi paremmin asiakirjan todellisen merkityksellisyyden kanssa käyttäjän kysymykseen nähden kuin avoimen domainin kysymys-vastaustehtävissä käytetyt suositut olemassa olevat menetelmät; parannus jopa 48 Recall@3 pistettä [3]. Found-in-the-middle -käsittely paransi RAG-suorituskykyä kahdella eri konteksti-ikkunan pituudella varustetulla mallilla kahdessa RAG-tehtävässä, ja parannus oli jopa 15 prosenttiyksikköä NaturalQuestions-datassa verrattuna vakio-generaatioon [3].

Kalibroitu huomio on puhdas päättelymenetelmä, joka kohdistetaan viimeisiin 16 dekoderikerrokseen kaikissa niiden huomioissa. Varhaisiin kerroksiin puuttuminen voi johtaa epävakaaseen generaatioon [3]. Lämpötilaparametri asetetaan vakioon t = 5e−5 kaikissa kokeissa, ja menetelmä on robusti tämän parametrin suhteen [3].

NaturalQuestionsissa 20 asiakirjan ryhmässä kalibroitu huomio parantaa Vicunan keskiarvotarkkuutta 56,64 prosentista 58,11 prosenttiin, kun taas huomion lajittelu nostaa sen 62,89 prosenttiin [3]. Tulu-2-7B:llä NaturalQuestionsissa 10 asiakirjan ryhmässä kalibroitu huomio nostaa keskiarvon 56,19 prosentista 64,06 prosenttiin, ja huomion lajittelu yltää 60,71 prosenttiin [3]. SynthWikissä 20 asiakirjan ryhmässä kalibruitu huomio parantaa Vicunan keskiarvoa 52,52 prosentista 59,25 prosenttiin, ja huomion lajittelu yltää 57,82 prosenttiin [3]. Tulu-2-7B:n kanssa SynthWikissä 20 asiakirjan ryhmässä huomion lajittelu saavuttaa korkeimman keskiarvon 94,20 prosenttiin, ja kalibroidulla huomioilla tulos on 84,50 prosenttiin; tekstipromptin uudelleenjärjestely yltää 95,55 prosenttiin [3].

Menetelmä vaatii ylimääräisiä O(K) eteenpäin suuntautuvaa mallin läpikäyntiä kussakin asennossa verrattuna vanilla-mallin tuottamiseen, mikä lisää laskennallista yleiskustannusta [3]. Vaihtoehtoiset menetelmät, kuten asiakirjojen uudelleenjärjestys ja sijoittaminen alkuun tai loppuun, edellyttävät yleensä lisävalvontaa tai omistettua hienosäätöä eivätkä paranna mallin kykyä hyödyntää syötteen sisältöä perusteellisemmin [3]. Kalibroitu huomio tehostaa olemassa olevia RAG-putkia, ja se voi toimia yhdessä uudelleenjärjestysmenetelmien kanssa tuoden lisäparannuksia [3].

Sijoittamisharha voi olla hyödyllinen tiettyissä tehtävissä, joissa syötteen alku ja loppu ovat luontaisesti tärkeämpiä, joten kalibroinnin käyttöönotto edellyttää tehtävän ja sovelluksen ymmärtämistä [3].

### Vertailu ja koe 1

| Menetelmä | Pääominaisuus | Kustannus | Rajat |
|---|---|---|---|
| Toistuva muisti (RMT/RMT-R) | Segmentoitu muisti, lineaarinen skaalautuvuus [1] | Sekvensiaalinen, heikko rinnakkaistettavuus [1] | Koulutus vaaditaan, pienemmät mallit testattu [1] |
| Kontekstin pakkaus (RCC) | Automaattikoodain, 32x pakkaus [2] | Matala muistijalanjälki [2] | Rekonstruktion laatu heikkenee pitkillä syötteillä [2] |
| Sijaintitietoiset adapterit (PAPEFT) | Sijaintikoodaus, vähän parametreja [5] | Tehokas hienosäätö [5] | Rajattu testausjoukko [5] |
| Kartta-reduktio (BriefContext) | Pitkä konteksti lyhyiksi osiksi [6] | Useita LLM-istuntoja [6] | Ennaltaistarkistuksen tarkkuus rajoitettu [6] |
| Huomion kalibrointi [3] | Sijaintiharhan poisto [3] | O(K) ylimääräinen läpikäynti [3] | Ei sovi kaikkiin tehtäviin [3] |

RMT- ja RMT-R -mallit ovat ylittäneet GPT-4:n ja säilyttäneet laadun erittäin pitkissä konteksteissa (jopa 128k:n ja jopa miljoonien tokenttien konteksteissa) vaikka koulutus on tapahtunut vain noin 16k:n sekvensseillä [1]. Toisaalta joissakin vertailuissa transformer-pohjaiset mallit ovat suoriutuneet paremmin kuin RNN-pohjaiset RWKV- ja Mamba-mallit. Ero johtuu todennäköisesti arvioitavista malleista ja mittareista, mutta tarkempaa selitystä ei annetta.

Ohjeen rekonstruinti pakatusta kontekstivektorista voi säilyttää korkealaatuisen päättelyn jopa 32x:n pakkaussuhteella lyhyillä syötteillä [2]. Sen sijaan samanaikainen kontekstin ja ohjeen pakkaus voi aiheuttaa konteksti-ohje-sekaannusta, ja rekonstruktion laatu heikkenee pitkillä syötteillä [2]. Näin ollen rekonstruktiopohjainen pakkaus ei ole yleisesti kestävä, vaan riippuu syötön pituudesta ja pakkausstrategiasta [2].

Koe 1 osoittaa, että sijaintiharhan poistaminen huomioarvoista parantaa keskiosassa olevan tiedon tunnistamista verrattuna raakaa huomioa käyttävään menetelmään. Kokeessa luotiin synteettinen syöte, jossa yksi relevantti kohde sijoitettiin keskelle ja häiriökohteet reunille. Kullekin kohteelle laskettiin huomioarvo, joka koostui sisällön samankaltaisuudesta ja sijaintiharhasta. Sijaintiharha arvioitiin reunakohteiden keskiarvosta ja vähennettiin kaikista arvoista ennen suurimman arvon valintaa [1].

Keskiosan kohteen tunnistamisen tarkkuus kalibroidulla huomioilla oli keskiarvo 99 prosenttia, vaihtelu 98,8–99,1 prosenttia. Raaalla huomioilla vertailukohdan tarkkuus oli keskiarvo 23,47 prosenttia, vaihtelu 22,6–24,3 prosenttia [1]. Päätulos oli vertailukohtaa parempi 3/3 toistossa [1]. Koe koskee vain keinotekoista asetelmaa, ei todellisia kielimalleja tai pitkiä tekstejä, eikä se tue laajaa yleistettävyyttä [1].

## Oletusten koettelu

Hexell poimi aineistosta 3 väitettä, joiden varassa vastaus lepää, ja etsi niille vastanäyttöä 8 haulla. Arviot ovat tekoälyn tulkintaa luetuista lähteistä, eivät kaikesta tutkimuksesta. Se, ettei vastanäyttöä löytynyt, ei todista väitettä oikeaksi.

**1. Todellisissa RAG-kokeissa, joissa haetaan vain viisi tai kymmenen katkelmaa (k=5 tai k=10), merkityksellisen katkelman sijainnilla kontekstissa on vain vähäinen tai tilastollisesti epämerkitsevä vaikutus vastauksen tarkkuuteen, kun taas kontrolloiduissa sijoituskokeissa sama sijaintiero heikentää tarkkuutta selvästi (U-muotoinen positiosta riippuvuus).**

*Arvio: näyttö tukee väitettä osittain.* Lähteet sanoivat tästä eri tavalla. Todellisissa RAG-kokeissa k=5 ja k=10 sijainnin vaikutus on vähäinen ja tilastollisesti epämerkitsevä, kuten todetaan suoraan kokeissa [1] ja [1] ja myöhemmässä laajemmassa arvioinnissa [8] ja [8]. Sen sijaan kontrolloiduissa sijoituskokeissa on havaittu U-muotoista positiosta riippuvuutta, jossa keskiosan sijoittaminen heikentää tarkkuutta [1], ja itse-tarkastuspainot muodostavat saman U-kuvion [3]. Eroa ei selitä aineistossa tarkemmin; se voi johtua asetelman, mallin, aineiston tai otoskoon eroista.

Tukee: [8]. Vastaan: [3]. Väite kumoutuisi, jos: Jos kontrolloidussa RAG-asetelmassa k=5 tai k=10 katkelman sijainnin vaihtaminen aiheuttaa suuria, tilastollisesti merkitseviä tarkkuuseroja (useita prosenttiyksiköitä) ja riippumaton meta-analyysi vahvistaa positiosta johtuvan vaikutuksen, oletus kumoutuu.

Tarkempi muotoilu (tulkinta): Todellisissa RAG-kokeissa, joissa haetaan vain viisi tai kymmenen katkelmaa, merkityksellisen katkelman sijainnilla on vain vähäinen tai tilastollisesti epämerkitsevä vaikutus vastauksen tarkkuuteen. Kontrolloiduissa sijoituskokeissa sama sijaintiero voi heikentää tarkkuutta selvästi ja muodostaa U-muotoisen positiosta riippuvuuden.

**2. Toistuvan muistin mallit (RMT ja RMT-R) väitetään ylittävän GPT-4:n ja suurempien RAG-mallien suorituskyvyn erittäin pitkissä konteksteissa (128k–10 miljoonan syöttöelementin pituisissa syötteissä) vaikka koulutus on tapahtunut vain lyhyillä sekvensseillä (noin 16k), mutta suoraan vertailevissa arvioinneissa transformer-mallit ovat voittaneet RNN-pohjaiset RWKV- ja Mamba-mallit kaikissa arvioiduis…**

*Arvio: näyttö tukee väitettä osittain.* Lähteet sanoivat tästä eri tavalla. Lähteet 10 ja 11 tukevat RMT- ja RMT-R -mallien kykyä ylittää GPT-4 ja säilyttää laatu jopa 128k:n ja jopa miljoonien tokenttien konteksteissa, vaikka koulutus on tapahtunut vain noin 16k:n sekvensseillä. Lähde 171 puolestaan osoittaa, että transformer-pohjaiset mallit suoriutuivat johdonmukaisesti paremmin kuin RNN-pohjaiset RWKV- ja Mamba-mallit kaikissa arvioiduissa aineistoissa. Tämä heikentää yleistä väitettä toistuvien mallejen ylivallasta, vaikka se ei suoraan kumoa RMT:tä. Ero johtuu todennäköisesti arvioitavista malleista ja mittareista, mutta tarkempaa selitystä ei anneta.

Tukee: [1]. Vastaan: [9]. Väite kumoutuisi, jos: Jos riippumaton toisto osoittaa, ettei RMT/RMT-R (tai vastaava toistuva muisti) ylitä transformereita tai GPT-4:ää 128k:n konteksteissa, tai jos transformer-etu yleistää muistivahvistettuihin malleihin, oletus kumoutuu.

Tarkempi muotoilu (tulkinta): RMT- ja RMT-R -mallit ovat ylittäneet GPT-4:n ja säilyttäneet laadun erittäin pitkissä konteksteissa (jopa 128k–10 miljoonaa syöttöelementtiä) vaikka koulutus on tapahtunut vain noin 16k:n sekvensseillä, mutta joissakin vertailuissa transformer-pohjaiset mallit ovat suoriutuneet paremmin kuin RNN-pohjaiset RWKV- ja Mamba-mallit.

**3. Ohjeen rekonstruointi pakatusta kontekstivektorista säilyttää korkealaatuisen päättelyn jopa noin 32x pakkaussuhteella, mutta toiset tulokset osoittavat rekonstruktion laadun heikkenevän pitkillä syötteillä (yli 8k:n pituisilla syötteillä) ja samanaikaisen kontekstin ja ohjeen pakkauksen aiheuttavan konteksti-ohje-sekaannusta; siksi rekonstruktiopohjainen pakkaus ei ole yleisesti kestävä, vaan rii…**

*Arvio: näyttö tukee väitettä osittain.* Lähteet sanoivat tästä eri tavalla. Väite on osittain tuettu. Muistio [2] vahvistaa, että ohjeen rekonstruinti pakatusta kontekstivektorista säilyttää korkealaatuisen päättelyn jopa 32x:n pakkaussuhteella. Sen sijaan [2] osoittaa, että kun sekä konteksti että ohje pakataan samanaikaisesti, suorituskyky heikkenee merkittävästi keskiarvolla 19,61 ja ohjeiden ja kontekstin tunnistaminen kärsii. [2] puolestaan kertoo rekonstruktion laadun heikkenemisestä pitkissä näytteissä rajoitetun ikkunan vuoksi, ja [2] vahvistaa samanaikaisen pakkauksen aiheuttaman konteksti-ohje-sekaannuksen ja huonon ohjeiden noudattamisen. Nämä vastaavat direktiivisesti väitteen rajoituksia, joten väite kestää vain osittain.

Tukee: [2]. Vastaan: [2]. Väite kumoutuisi, jos: Jos ohjeen rekonstruinti pakatusta vektorista toimii yhtä hyvin yli 32x pakkauksella ja pitkillä syötteillä ilman konteksti-ohje-sekaannusta riippumattomissa kokeissa, oletus kumoutuu.

Tarkempi muotoilu (tulkinta): Ohjeen rekonstruinti pakatusta kontekstivektorista voi säilyttää korkealaatuisen päättelyn jopa 32x:n pakkaussuhteella lyhyillä syötteillä, mutta sen luotettavuus heikkenee pitkillä syötteillä, ja samanaikainen kontekstin ja ohjeen pakkaus voi aiheuttaa konteksti-ohje-sekaannusta.

## Laskelmat

2 laskelmaa jätettiin pois, koska lähtöluku, laskutapa tai tulos ei läpäissyt tarkistusta.

## Kokeet

Hexell teki nämä kokeet itse: se kirjoitti ohjelman, ajoi sen eristettynä tällä koneella useita kertoja ja antoi erillisen tarkastajan arvioida tuloksen. Ehdot tuloksen tulkinnalle kirjattiin ennen ajoa. Tietokonekoe osoittaa, mitä sen oletuksista ja aineistosta seuraa. Se ei korvaa mittausta todellisuudessa. Tarkastaja on sama malli eri pyynnössä, joten sama virhe voi jäädä molemmilta huomaamatta.

**Koe 1. Parantaako sijaintiharhan poistaminen huomioarvoista keskiosassa olevan tiedon tunnistamista verrattuna raakaa huomioa käyttävään menetelmään?**

*Tulos: Kaikissa kolmessa toistossa kalibroidun tarkkuus (99 %) oli yli 5 prosenttiyksikköä korkeampi kuin raakan (noin 23,5 %). Vaihtelu oli pientä: kalibroitu 98,8–99,1 % ja raaka 22,6–24,3 %.*

Oletus ennen koetta: Kalibroitu huomio, jossa sijaintiperusteinen harha vähennetään huomioarvoista, tunnistaa keskiosassa olevan kohteen tarkemmin kuin raaka huomio, ja ero on vähintään 5 prosenttiyksikköä joka toistossa. Oletusta tukisi: kalibroitu on vähintään 5 prosenttiyksikköä suurempi kuin raaka jokaisessa kolmessa toistossa. Sitä vastaan puhuisi: kalibroitu ei ole vähintään 5 prosenttiyksikköä suurempi kuin raaka ainakin yhdessä toistossa tai se on pienempi.

| Mittari | Keskiarvo | Vaihtelu (3 ajoa) |
|---|---|---|
| keskiosan kohteen tunnistamisen tarkkuus kalibroidulla huomioilla | 99 % | 98,8–99,1 % |
| keskiosan kohteen tunnistamisen tarkkuus raaalla huomioilla (vertailukohta) | 23,47 % | 22,6–24,3 % |

Arvio: tulos tukee oletusta. Aiemmat tietovuoto- ja suunnitelmavirheet on korjattu: sijaintiharha arvioidaan nyt erillisestä viiteaineistosta reunakohteiden keskiarvona, eikä testiaineisto vaikuta korjaukseen. Ennalta rekisteröity viiden prosenttiyksikön ero ylittyy selvällä marginaalissa kaikissa kolmessa toistossa. Päätulos oli vertailukohtaa parempi 3/3 ajossa.

Toteutus: Ohjelma luo synteettisen syötteen, jossa yksi relevantti kohde sijoitetaan keskelle ja häiriökohteet reunille. Se laskee kullekin kohteelle huomioarvon, joka koostuu sisällön samankaltaisuudesta ja sijaintiharhasta. Sijaintiharha arvioidaan reunakohteiden keskiarvosta ja vähennetään kaikista arvoista ennen suurimman arvon valintaa. Kokeen tulos on osuus toistoista, joissa kohde saa suurimman huomion, ja se lasketaan kolmella eri siemenluvulla. Ohjelmaa korjattiin 3 kertaa ennen hyväksyttyä ajoa.

Tulos riippuu tästä oletuksesta: Tulos riippuu siitä, että sijaintiharhan muoto on tarkalleen lineaarinen ja sen reuna-arvo saadaan tarkasti erillisestä viiteaineistosta; ilman tätä oletusta kalibrointi ei poista harhaa lähes täysin ja ero pienenee oleellisesti.

Rajoitus: Kokeen päätös koskee vain tätä keinotekoista asetelmaa, ei todellisia kielimalleja tai pitkiä tekstejä. Sijaintiharha oletetaan tarkalleen lineaariseksi ja tunnetuksi keskipisteestä, ja kalibrointi edellyttää suurta erillistä viiteaineistoa. Kolme toistoa ei myöskään tue laajaa yleistettävyyttä.

## Miten tutkimus tehtiin

29 hakua (joista 29 tiedetietokantoihin), 12 luettua lähdettä ja 303 tarkistettua muistiinpanoa. Jokainen muistiinpano verrattiin lähteen kappaleeseen ennen käyttöä. Raportissa viitataan 10 lähteeseen. Viitatuista lähteistä: tutkimus 10. Tyyppi kuvaa julkaisijaa, ei yksittäisen väitteen luotettavuutta. Takaisinvedot tarkistettiin Crossref-tietokannasta 1 julkaisulta, 11 julkaisua ei löytynyt sieltä. Merkinnän puuttuminen ei takaa, että julkaisu on virheetön. Kirjoittaja pyysi tarkennuksia 2 lähteestä. Ne luettiin uudelleen, ja niistä saatiin 5 uutta muistiinpanoa. Tiedetietokannat vastasivat vain osittain: 1/29 haussa ainakin yksi palvelu ei vastannut (OpenAlex), joten olennaisia julkaisuja voi puuttua. Palvelu voi rajoittaa tunnuksettomia hakuja kuormituksen vuoksi tai sen maksuton kiintiö voi olla täynnä. Tutkimuksesta rajattiin pois: verkkohaku.

## Lähdeluettelo

1. <https://arxiv.org/html/2402.10790> · In Search of Needles in a 11M Haystack: Recurrent Memory Finds What LLMs Miss · 2024-02 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
2. <https://arxiv.org/html/2406.06110> · Recurrent Context Compression: Efficiently Expanding the Context Window of LLM · 2024-06 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
3. <https://arxiv.org/html/2406.16008> · Found in the Middle: Calibrating Positional Attention BiasImproves Long Context Utilization · 2024-06 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
4. <https://arxiv.org/html/2503.00353> · U-NIAH: Unified RAG and LLM Evaluation for Long Context Needle-In-A-Haystack · 2025-03 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
5. <https://arxiv.org/html/2404.01430> · Position-Aware Parameter Efficient Fine-Tuning Approach for Reducing Positional Bias in LLMs · 2024-04 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
6. <https://pmc.ncbi.nlm.nih.gov/articles/PMC12048518/> · Leveraging long context in retrieval augmented language models for medical question answering - PMC · 2025 May 2 · tutkimus
7. <https://arxiv.org/html/2505.15561> · Do RAG Systems Really Suffer From Positional Bias? · 2025-05 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
8. <https://arxiv.org/html/2605.27105> · Lost in the Evidence? Reproducing Document Position and Context Size Effects in RAG · 2026-05 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
9. <https://arxiv.org/html/2404.02060> · LongICLBench: Long-context LLMs Struggle with Long In-context Learning · 2024-04 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa
10. <https://arxiv.org/html/2409.12640> · Michelangelo: Long Context Evaluations Beyond Haystacks via Latent Structure Queries · 2024-09 · tutkimus · avoin julkaisuarkisto, vertaisarviointi ei tiedossa

---

# Teemojen päälähteet

## Mitä pitkän kontekstin kielimallit ovat ja miten "lost in the middle" -ilmiö määritellään? · v1

Pitkän kontekstin kielimallit ovat generatiivisia transformermalleja, joiden syöttöikkuna on laajentunut sadoista satoihin tuhansiin syöttöelementtiin, mutta jatkokasvu rajoittuu itse-huomion neliölliseen laskentakustannukseen.

- Tuki · <https://arxiv.org/html/2402.10790> · kappale 5 · SHA-256 `c2e63dbb8e16e41173a38132be0cd566429d43a706093b6b7b14d92f2e3fdefb` · Lähdeote vahvistaa pitkän kontekstin laajentumisen sadoista satoihin tuhansiin sekä neliöllisen laskentakustannuksen rajoittavan jatkokasvua.

## Mitä empiiristä näyttöä on siitä, kuinka hyvin suuret kielimallit löytävät ja käyttävät pitkän tekstin keskiosassa olevaa tietoa? · v1

GPT-4-Turbo ratkaisee ilman kontekstia tehtävät qa1, qa4 ja qa5 lähes 100-prosenttisella tarkkuudella, mutta tarkkuus laskee kaikissa testatuissa tehtävissä, kun kontekstin pituus kasvaa 128k tokeniin.

- Tuki · <https://arxiv.org/html/2402.10790> · kappale 32 · SHA-256 `c2e63dbb8e16e41173a38132be0cd566429d43a706093b6b7b14d92f2e3fdefb` · Lähdeote sanoo suoraan, että GPT-4 ratkaisee tehtävät qa1, qa4 ja qa5 lähes 100-prosenttisella tarkkuudella ilman kontekstia ja että tarkkuus laskee kaikissa testatuissa tehtävissä kontekstin kasvaessa 128k tokeniin.

## Miksi kielimallit menettävät tarkkuuden tekstin keskiosassa ja mitkä mekanismit selittävät ilmiötä? · v1

Itse-huomion additiivinen luonne tarkoittaa, että häiriötekstin kasvu heikentää mallin kykyä paikallistaa harvoja tukitietoja pitkässä syötteessä.

- Tuki · <https://arxiv.org/html/2402.10790> · kappale 31 · SHA-256 `c2e63dbb8e16e41173a38132be0cd566429d43a706093b6b7b14d92f2e3fdefb` · Lähdeote sanoo suoraan, että häiriötekstin kasvu vaikuttaa suorituskykyyn, kun malli yrittää paikallistaa harvoja tukitietoja itsensähuomion additiivisen luonteen vuoksi.

## Mitkä keinot parantavat suurten kielimallien kykyä käyttää pitkän tekstin keskiosassa olevaa tietoa, ja kuinka ne eroavat toisistaan? · v1

Toistuva muistimuunnin \(RMT\) jakaa syötteen segmenteihin ja käsittelee ne toistuvasti muistitokenien avulla, jolloin laskentakustannus skaalautuu lineaarisesti syötön pituuden suhteen.

- Tuki · <https://arxiv.org/html/2402.10790> · kappale 42 · SHA-256 `c2e63dbb8e16e41173a38132be0cd566429d43a706093b6b7b14d92f2e3fdefb` · Lähdeote kuvaa RMT:n jakavan syötteen segmenteihin, käsittelevän ne toistuvasti muistitokenien avulla ja skaalautuvan lineaarisesti syötön pituuden suhteen.
