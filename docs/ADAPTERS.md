# Palvelusopimukset 19.12.2026

Ajon asetukset ja hintaylärajat säilyvät ajon mukana. Palvelua ei vaihdeta virheessä. Isäntä pyytää JSON-päätöksiä ja suorittaa työkalut. Mallien natiiveja työkalukutsuja ei luvata. Yhden pyynnön varaus on konteksti kertaa käyttäjän ylärajahinta. Kulun arvio käyttää toteutuneita tokeneita samalla enimmäishinnalla. Puuttuva laskutustieto estää jatkamisen automaattisesti.

- [Ollama](https://docs.ollama.com/api/chat) käyttää paikallista NDJSON-virtaa, done-merkintää ja syötteen sekä tuloksen laskureita. [LM Studio](https://lmstudio.ai/docs/developer/openai-compat/chat-completions) käyttää paikallista Chat Completions -porttia. Paikallinen palvelin on käyttäjän hallinnassa. Käytä paikallisesti ladattua mallia. Sovellus ei voi vahvistaa palvelimen sisäistä verkkokäyttäytymistä.
- [OpenRouter](https://openrouter.ai/docs/api/reference/streaming) rajataan yhteen valittuun reittiin. Mallin päätteistä sallitaan vain `:free`, jonka jokaisen hinnan pitää olla luettelossa nolla. Pyyntöjä lähtee enintään yksi 3,1 sekunnissa, minuuttiraja odotetaan ja [päiväraja](https://openrouter.ai/docs/api-reference/limits) pysäyttää työn (D42). [Mistral](https://docs.mistral.ai/api/endpoint/chat), [DeepSeek](https://api-docs.deepseek.com/api/create-chat-completion) ja käyttäjän hyväksymä HTTPS-osoite käyttävät Chat Completions -tapahtumia. Lopetus tarvitsee stop-, käyttö- ja DONE-tiedot.
- [OpenAI Responses](https://platform.openai.com/docs/api-reference/responses-streaming) käyttää tekstideltat ja valmistuneen vastauksen kokonaiskulutuksen. Tallennuspyyntö on pois päältä.
- [Anthropic](https://platform.claude.com/docs/en/build-with-claude/streaming) käyttää tekstilohkoja sekä viestin alku- ja lopputapahtumia. Enintään 4096 vastaustokenia yksittäistä JSON-päätöstä kohti.
- [Gemini](https://ai.google.dev/api/generate-content) käyttää sisältöosia, STOP-tilaa ja usageMetadata-kenttää. Sisäiset ajatteluosat jätetään pois.

Synteettiset vastaukset ovat tiedostossa crates/providers/src/contracts.rs. Kokeet ajetaan erikseen ja lokit tallennetaan kuitin T14/test_matrix-hakemistoon. Nämä eivät mittaa oikean palvelun yhteensopivuutta.
