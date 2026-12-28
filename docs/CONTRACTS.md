# Rajapinnat v1

[Sanomaesimerkit](../contracts/examples.json) ovat kulta-aineistoa. Määrittele varsinaiset DTO:t Rustin serde-tyyppeinä. Johda skeemat ja TypeScript-tyypit samasta lähteestä. Testaa meno-paluu sekä tuntematon versio. Mallipäätösten ja komentojen tuntemattomat kentät hylätään. Tapahtumien tulevat tyypit asiakas ohittaa cursorin säilyttäen. Käytä UTF-8:aa, UTC-aikoja RFC3339-muodossa, merkkijonotunnisteita ja merkkijonoiksi koodattuja suuria rahalukuja.

## IPC

| Pyyntö | Syöte | Tulos |
|---|---|---|
| zoom_set | factor (0,5–3) | tyhjä tai virhe; muuttaa vain ikkunan näkymän kokoa |
| app_info | tyhjä | versio, skeema, käytettävissä olevat ominaisuudet |
| run_create | v, request_id, objective, mode, deadline_utc, limits, profile_refs, grant_ids, file_ids | run_id, rev, cursor |
| run_command | v, command_id, run_id, expected_rev, kind, payload | accepted, rev, seq, reason |
| run_snapshot | run_id | tila, goal_rev, epoch, raporttiviite, ajankäyttö, kulut, cursor, avoimet kysymykset |
| run_events | run_id, after_seq, page_size | nouseva sivu, next_seq, has_more |
| run_list, report_get, source_get, experiment_get | profiilin omistama tunniste tai sivutus | versionumeroitu näkymä |
| provider_list, provider_models, provider_test, profile_save, secret_set, secret_delete | profiili ja tarkoituskohtainen syöte | peitetty tila, ominaisuudet, ei avaimen palautusta |
| tool_list, tool_grant, import_select, export_select, backup, restore, run_delete | natiivi valinta tai sidottu valtuus | työtunnus ja kuitti |

Komennot ovat pause, resume, stop, finish {within_s}, steer {text}, extend {deadline_utc}, snapshot_report ja resolve {block_id, choice}. Varmista aina run_id:n omistajuus. Älä hyväksy mallilta hallintakomentoja. Vanhentunut muokkaus tuottaa conflict-virheen ja ajantasaisen revision. Sama command_id ja sisältö palauttaa saman kuittauksen. Sama tunnus eri sisällölle on virhe.

Työpöydän push-viesti on heräte. Pysyvä tapahtuma sisältää v, event_id, run_id, seq, rev, at, kind, goal_rev, epoch, payload. Käytä tapahtumia goal.changed, job.queued, job.started, job.finished, job.unknown, source.read, claim.changed, review.decided, cost.changed, report.saved, run.state. Älä siirrä valtavia dokumentteja tapahtumissa. Liity kanavalle, hae tilannekuva, lue sen cursorin jälkeiset rivit, yhdistä tunnuksilla ja korjaa aukot sivutuksella.

## Malli ja työkalut

Malliadapteri ottaa malliviitteen, kyvykkyydet, rajatun kontekstin, pyydetyn skeeman, työkalukuvaukset ja peruutussignaalin. Virta on delta, tool_fragment, usage, end tai error. Jäsennä kutsu vasta kun se on kokonainen. Natiivikutsu ja rakenteinen toimintoehdotus käyvät saman validoinnin läpi.

Päätöksen yhteiset kentät ovat v, goal_rev, kind, objective_id, purpose ja payload. Hyväksytyt variantit:

- plan {objectives[{id, question, required, evidence_needed, depends_on}]} ja branch {question, method, impact, depends_on}.
- tool {name, args, expected_observation}, experiment {protocol, input_ids, expected_observation}, review {claim_ids, check}.
- finding {statement, evidence_ids, relation, caveat}, close_branch {result, gaps} ja propose_finish {criterion_results, unresolved, recommendation}.
- blocked {reason, missing_input}. Ohjain päättää odottamisesta.

Työkalulle välitetään job_id, attempt_id, run_id, epoch, goal_rev, nimi, validoidut parametrit, rajattu valtuus ja peruutussignaali. Paluu on success, empty, denied, unavailable, retryable, invalid, cancelled tai unknown. Mukana ovat observation_ids, artifact_ids, provenance, usage ja turvallinen virhekoodi. Vain onnistunut todennettava havainto kelpaa evidenssiksi. Isäntä tuottaa tunnukset, kustannukset ja käyttöoikeudet.

Virheet luokitellaan invalid_input, conflict, unavailable, denied, quota, timeout, transport, provider, interrupted, storage, corrupt ja unknown_billing. Palauta käyttäjälle selitys sovelluksen kielellä (suomi tai englanti, D36), mahdollinen korjaustoimi ja korrelaatiotunnus. Älä vuoda raakaa HTTP-vastausta.

## Tulkintasäännöt ja rajatestit

- Käytä JSON-kentissä snake_casea. v=1. Tunnukset ovat palvelimella sidottuja merkkijonoja. Tila- ja sivutuslaskurit kulkevat tarkkoina kokonaislukuina. Estä JavaScriptin pyöristyminen häviöttömällä jäsennyksellä, jos valitset yli 53 bitin esityksen. Hinta on ei-negatiivinen kokonaisluku merkkijonona, valuutta erillinen. Ei liukulukuja hinnan vertailuun.
- run_create luo tavoiteversion 1 ja root-tavoitteen. deadline vaatii tulevan deadline_utc-arvon. auto ja open käyttävät null-arvoa. limits.money_nano ja limits.search_calls voivat olla null. Maksullinen rajaton ajo vaatii erillisen voimassa olevan luvan. Raharajan suurentaminen vaatii uuden käyttäjäkomennon resolve {block_id, choice} ja isännän hyväksymän asetuksen. Malli ei aseta lupia.
- request_id yksilöi luontipyynnön, command_id muutokset. Pause, resume, stop ja snapshot_report saavat tyhjän objektin. within_s on ei-negatiivinen kokonainen sekuntimäärä. Tarkista ajan ylivuoto. Kiintiöeste ratkaistaan valinnalla retry, skip tai finalize. Retry ei yksin saa toistaa tuntemattomaksi jäänyttä veloitusta.
- Työvaiheen ehdottamat id:t ovat suunnitelman sisäisiä nimiä. Isäntä sitoo ne pysyviin tunnisteisiin, tarkistaa juuren, puuttuvat riippuvuudet ja syklit. Ratkaise moniosainen natiivikutsu yhdeksi vahvistettavaksi eräksi. Säilytä alkuperäiset työkalutunnisteet ja palauta yksi protokollavastaus kutakin kohden, myös luvan epäämisestä. Älä käsittele virhettä todisteena.
- propose_finish vaatii täsmälleen yhden tuloksen jokaista voimassa olevaa pakollista osatavoitetta kohti. Kentät ovat objective_id, status (met, unmet tai unknown), claim_ids ja basis. Älä hyväksy tyhjää listaa. Jos juurta ei jaettu, arvioi root. Jokainen met tarvitsee nykyiseen tavoitteeseen sidotun perustelun ja väitetunnisteet. Tehtävässä ilman ulkoisia lähteitä käytä käyttäjän syötettä, tarkistettua laskua tai selvästi merkittyä perusteltua arviota. recommendation on complete tai partial. Pelkkä vastausteksti ei muuta tilaa ilman erillistä isännän päätöstä.
- Esimerkit ovat eri vaiheiden yksikkötestejä. T02 tarkistaa event-kentät, T03 create- ja decision-sanomat, T04 command- ja ack-parin sekä T10 proposal-, claim- ja evidence-ketjun. Käytä esimerkin q2:ta ainoana pakollisena lehtitavoitteena, versiota 2 ja rekisteröityä lähdeversiota s2v1. Hylkää invalid-esimerkit omalla rajallaan. Tuntematon työkalu hylätään rekisterissä silloinkin, kun sanoma on syntaktisesti ehjä.
