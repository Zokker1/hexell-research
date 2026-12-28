# Palvelusovittimet

Profiilissa on tunniste, nimi, tarjoaja, tarkistettu base URL, valittu malli, avainviite, voimassa oleva kyvykkyyskuvaus, hintatiedon lähde ja päivä, lähetysoikeudet ja tarvittaessa päättelyasetus. Roolit perivät oletusmallin tai valitsevat profiilin. Mallilista voi olla manuaalinen, jos palvelu ei tue listausta. Älä kovakoodaa muuttuvia hintoja, kontekstikokoja, mallinimiä tai ilmaiskiintiöitä.

## Sovitinkohtainen toteutus

Tarkista linkitetyt palveludokumentit toteutushetkellä ja tallenna käytetyn protokollan päivätty kuvaus sekä synteettinen testivaste. Testaa erikseen kunkin palvelun autentikointi, järjestelmäohje, työkalun syöte, työkaluvastaus, suoratoiston päättyminen, virhe ja kustannustieto.

| Palvelu | Aloituskohta ja testattava ero |
|---|---|
| [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode/) | Chat Completions, thinking-asetus, nykyisen työkaluketjun jatkaminen, [lopetussyy](https://api-docs.deepseek.com/api/create-chat-completion) |
| [OpenAI](https://platform.openai.com/docs/api-reference/responses) | Responses, tapahtumatyypit, tulosalkiot ja työkalukutsun tunnus |
| [Anthropic](https://docs.anthropic.com/en/api/messages) | Messages, sisältölohkot sekä tool_use ja tool_result |
| [Google Gemini](https://ai.google.dev/gemini-api/docs/function-calling) | Generointiosat, työkaluvastauksen sidonta ja palvelukohtainen jatkotila |
| [OpenRouter](https://openrouter.ai/docs) | Reititys ja taustamallikohtainen kyvykkyystarkistus |
| [Mistral](https://docs.mistral.ai/) | Chat ja tarjolla olevan mallin toimintojen tunnistus |
| [Ollama](https://docs.ollama.com/api/) | Paikallisen palvelun JSON-virta ja asennetut mallit |
| [LM Studio](https://lmstudio.ai/docs/developer) | Paikallinen yhteensopivuusportti ja ladattu malli |
| Mukautettu | Käyttäjän erikseen hyväksymä OpenAI Chat Completions -osoite, erillinen avain ja kykyjen testaus |

DeepSeek on ensimmäinen oikea adapteri. Tunnista pirstoutunut UTF-8, yhdistä SSE-tapahtumat ja kokoa argumentit kutsutunnisteen mukaan. Vahvista syntaksi, skeema, oikeudet ja idempotenssi ennen työkalua. Palauta saman kutsuketjun palvelun vaatima jatkotila vain kyseiselle palvelulle sen protokollan mukaan. Pidä palvelukohtainen välitila erillään todennettavista löydöksistä. Jos istunto katoaa, käynnistä uusi keskustelu hyväksytyistä havainnoista.

`stop` tarkoittaa mallivuoron päättymistä. Tyhjä sisältö, keskeneräinen JSON, puuttuva loppupala ja `length` käsitellään virhe- tai kontekstinvaihtopolulla. Älä konstruoi puuttuvaa työkalutulosta. 401 odottaa käyttäjää. 429 noudattaa palvelun odotusta ja vapauttaa työpaikan. 5xx ja verkon katkeaminen arvioidaan suhteessa jo lähetettyyn työhön. Vältä päällekkäisiä SDK- ja ajomoottoriuusintoja.

Testaa yhteys erikseen mallilistalle ja aidolle vähäkuluiselle mallikierrokselle. Näytä jälkimmäisen maksullisuus. Tila on määrittämättä, määritetty, yhteys testattu, työkaluketju testattu tai häiriö. Merkitse testattu malli ja aika. Muutos osoitteeseen tai avainviitteeseen mitätöi tuloksen. Älä vaihda palveluntarjoajaa, maantieteellistä reittiä tai lähetysoikeuksia käyttäjän tietämättä.
