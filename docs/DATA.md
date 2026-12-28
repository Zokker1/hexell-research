# Paikallinen tietomalli

Profiilikohtainen sovellusdata käyttäjän LocalAppData-kansiossa. Testeillä on oma tilapäinen juuri. SQLite, ulkoavaimet käytössä jokaisessa yhteydessä, WAL, sopiva busy timeout ja kestävä kirjoitustila. Kirjoittaja vastaa versioista. Käytä migraatioita numerojärjestyksessä ja transaktiota. Ota testatusti palautettava varmistus ennen rikkovaa muutosta. Uudempi tuntematon skeema avataan korkeintaan lukuun.

## Taulut

Jokaisella oliolla on tunnus ja luontiaika. Tutkimuskohtaiset viitteet sidotaan run_id:hen myös tietokantatasolla. Tapahtumat ja versiot ovat lisättäviä. Koontinäkymät saa rakentaa uudelleen. Rakenna taulut niitä käyttävissä korteissa.

| Kokonaisuus | Vähintään nämä tiedot ja ehdot |
|---|---|
| runs, goals | run_id, parent, state, rev, epoch, goal_rev, mode, deadline_utc, finish_by, active_ms, limits, profile_ref, stop_reason. Goals yksilöity (run_id,goal_rev), teksti ja muutoksen syy. |
| commands, events | UNIQUE(run_id,command_id), payload_hash, ack. PRIMARY KEY(run_id,seq), event_id UNIQUE, v, kind, rev, payload, at. Tilamuutos ja tapahtuma samassa transaktiossa. |
| objectives, dependencies, branches | kysymys, hyväksyttävä näyttö, required, owner, method, status, goal_rev. Tarkista syklit ennen lisäystä. |
| jobs, attempts | tavoite, väline, argumenttien tiiviste, epoch, deadline, lease, state, idempotency_key, provider_request_ref. UNIQUE(job_id,attempt_no). |
| ledger, quotas | yritys, laskutapa, valuutta, hintaversio, varaus, toteuma, tuntematon osuus, haku- ja tokenkäyttö, aikaväli. UNIQUE(attempt_id,entry_kind,external_id), käytä ei-null-tunnusta. |
| sources, source_versions, fragments | alkuperäinen ja kanoninen osoite, tiedostoviite, hankinta-aika, näkyvyys, tekijä, lähdeperhe, sisältötiiviste jos sallittu, paikannin, käsittelytila. |
| claims, evidence_edges, assessments | väiteversio, luokka, status, tukeva tai vastakkainen lähdekohta tai koe, suora tai välillinen tuki, epävarmuus, arvioija ja perustelu. |
| experiments, artifacts | syöte- ja tulostiiviste, koodi, ympäristö, siemen, työkalun versio, status, koko, MIME ja suhteellinen sisältöviite. |
| sections, reports, report_refs | osioiden versiot, tavoiteversio, järjestys, viittaukset väiteversioihin, snapshot_seq, partial, avoimet kohdat ja renderöidyn tiedoston viite. |
| profiles, permissions | palvelu, malli, avainviite, käyttöalue, luvan lähde ja voimassaolo. Ei salaisia arvoja. |
| memory_fts | johdettu FTS5-indeksi sallituista kohdista. Rajaa haku run_id:llä ja voimassa olevilla luvilla ennen tulosten luovutusta. |

## Työn ja maksun elinkaari

Yhdessä transaktiossa tarkista ajon tila, valtuus, epoch, jäljellä oleva summa ja kiintiö. Varaa yläraja ja luo queued-työ. Työntekijä lunastaa työn ja merkitsee sending-tilan ennen ulkoista vaikutusta. Suorita I/O transaktion ulkopuolella. Hyväksy lähetys yhden ajokohtaisen jonon kautta. Tarkista uusimmat komennot ja epoch juuri ennen luovutusta sovittimelle. Jos peruuntuminen edeltää lähetystä, vapauta käyttämätön varaus atomisesti. Jos lähetys alkoi, käsittele veloitus erikseen tuloksen hyväksynnästä. Kirjaa toteuma tai epäselvyys, työtilan päivitys, havainnot ja tapahtuma atomisesti. Suojaa kaksoisvastaukset uniikeilla avaimilla.

Käytä kokonaislukuisia valuutan miljardisosia, tarkistettua aritmetiikkaa ja pyöristä varaus ylöspäin. Saman valuutan käytettävissä oleva summa = käyttäjäraja − toteutuneet − sidotut varaukset. Älä laske epäselvää varausta kahdesti tai vapauta sitä automaattisesti. Eri valuuttoja ei summata ilman nimettyä kurssia ja ajankohtaa. Tuntematon hinta estää kovan raharajan alaisen uuden maksullisen työn. Älä oleta nollahintaa.

Käynnistyksessä palauta queued ilman uutta varausta. Sending ilman tulosta on unknown, kunnes palveluntarjoajalta tai käyttäjältä saadaan täsmäytys. Tarkista idempotenssituen todellinen laajuus. Lähetyksen jälkeinen aikakatkaisu ei osoita, ettei pyyntöä vastaanotettu.

## Palautuksen yksiselitteiset ehdot

Erota rev (käyttäjän komentojen kannalta merkittävä tilarevisio), seq (jokainen tapahtuma), goal_rev (merkityksen muutos) ja epoch (käynnissä olevan työn julkaisulupa). Tavallinen etenemistapahtuma ei aiheuta komentoristiriitaa. Tallenna komentotunnisteen lisäksi koko normalisoidun komennon tiiviste. Työntekijällä ei ole omaa oikeutta kirjoittaa tilaa. Jokainen hyväksytty tietomuutos saa samassa transaktiossa vastaavan järjestysnumeron. Uniikkius per ajotunnus. Tilakuva ilmoittaa viimeisen siihen sisältyvän seq:n. Suojaa samanaikaiset päivitykset WHERE rev = odotettu -ehdolla.

SQLite-taulut ovat ensisijainen palautuslähde. Tapahtumaloki on tarkistus- ja liittymispolku. T02:ssa testaa tapahtumista koottavan julkisen tilakuvan yhtäpitävyys. Älä toista ulkoisia vaikutuksia tapahtumahistoriasta. Merkitse aiemman prosessin aktiivinen ajo palautettavaksi tauolle, selvitä epäselvät pyynnöt ja käsittele jo erääntynyt toimitus myös ilman verkkoyhteyttä.

Kun myöhäinen veloitus varmistuu, kirjaa muutos samaan yritykseen kerran ja korvaa varaus toteumalla. Jos vastaus puuttuu edelleen, näytä tiedon laatu. Limiitin ylitys estää uudet kulut, mutta käyttäjä saa paikallisen raportin. Ajan, kutsujen ja tietueiden määrät ovat mittareita. Sivuta koko historia ja käytä 64-bittisiä laskureita, älä rajaa tallennetun ajon kokonaiskokoa muisti-ikkunan perusteella.

## Tiedostot ja jatkuvuus

Kirjoita saman levyn tilapäistiedostoon, sulje, tarkista koko ja SHA-256, nimeä sisältötunnukselle ja kytke tietueeseen. Käytä profiili- ja tutkimuskohtaisia polkuja. Siivoa vailla viitettä jääneet kohteet hallitusti. Älä julkaise viitettä ennen onnistunutta tallennusta. Varmuuskopioi SQLite sen varmuuskopiointirajapinnalla ja sisällöt yhden loogisen version mukaan. Testaa palautus väliaikaiseen kansioon ennen vaihtoa. Käyttäjän poisto koskee myös hakuindeksiä, välimuistia ja artefakteja. Kerro erillisiksi jäävistä vienneistä ja varmistuksista.

Kontekstin rakennusjärjestys: käyttäjän tavoite ja viimeisimmät rajaukset, avoin kysymys, tunnetut rajoitteet, vastanäyttö, olennaiset alkuperäiskohdat, lähihistoria. Varaa tilaa vastaukselle ja työkalutulokselle. Varmista työkaluparien eheys. Jos paketti ei mahdu, supista haettua aineistoa tai pilko osatehtävä. Älä typistä viimeisiä havaintoja mekaanisesti.
