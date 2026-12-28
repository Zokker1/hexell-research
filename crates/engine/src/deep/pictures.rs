//! Illustrations for a finished report. The writer chooses the places and draws up the drawing requests,
//! the image model draws. A picture is not evidence: it does not change the text, sources or assessments of the report.
//!
//! Every picture costs money, so a request is marked as sent before sending. If the response is not
//! received, the same picture is not requested again by itself.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use hexel_providers::images::{Drawn, Refused};
use hexel_reports::picture::{chapters, inspect, label, Picture};

/// The image model accepted by the user, the price of one picture (micro-USD) and the maximum number of pictures.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Images {
    pub model: String,
    pub price: i64,
    pub count: usize,
}
impl Images {
    pub fn valid(&self) -> bool {
        hexel_providers::images::valid_model(&self.model) && self.price > 0 && (1..=20).contains(&self.count)
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum State {
    /// Planned, not yet sent.
    Planned,
    /// The request was sent. If it stays here, the cost is unclear.
    Sent,
    Done,
    Failed,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Drawing {
    chapter: String,
    title: String,
    caption: String,
    prompt: String,
    model: String,
    state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}
/// The largest picture that is stored. A 1K picture is usually less than a megabyte.
const LARGEST: usize = 6 << 20;
pub(super) const EDITOR: &str = concat!("Olet tietokirjan kuvatoimittaja. Etsit tekstistä kohdat, joissa selittävä piirros auttaa lukijaa ymmärtämään rakenteen, toimintaperiaatteen, vaiheet tai käsitteiden suhteet, ja kirjoitat kuvamallille tarkan piirtopyynnön. Vastaat yhtenä JSON-objektina.", plain!(fi));
pub(super) const EDITOR_EN: &str = concat!("You are the picture editor of a non-fiction book. You find the places in the text where an explanatory drawing helps the reader to understand a structure, a principle, the stages of a process or the relations between concepts, and you write a precise drawing request for an image model. You answer with one JSON object.", plain!(en));
/// The terms that concern every picture regardless of what the planner wrote.
fn brief(prompt: &str) -> String {
    format!("Educational explanatory diagram for a research report. {prompt}\n\nStyle: clean flat vector infographic in landscape format, plain white background, large legible dark sans-serif labels, generous spacing, restrained colours. Draw only the quoted texts, spelled exactly as given, and no other writing. No photorealism, no recognizable people, no logos, no watermark, no invented numbers.")
}

impl Controller {
    /// Draws pictures for the report and returns the number completed. Works at the end of a run and
    /// in a study that has ended. `more` asks for new pictures in addition to the earlier ones at the user's wish.
    /// The failure of a picture is recorded visibly, and it is not an error of the run.
    pub(super) fn illustrate<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        images: &Images,
        more: Option<&str>,
        s: &S,
        clock: &impl Fn() -> u64,
    ) -> Result<usize> {
        let goal = self.get(id)?.goal_rev;
        let mut all = self.drawings(id, goal)?;
        if all.is_empty() || more.is_some() {
            self.tell(id, epoch, t.lang.pick("Suunnitellaan kuvia", "Planning pictures"), clock())?;
            let next = all.iter().map(|(n, _)| *n).max().unwrap_or(0) + 1;
            let plan = match self.plan_pictures(id, epoch, t, images, more.unwrap_or(""), &all, s) {
                Ok(plan) => plan,
                Err(e) if e.to_string() == "vanhentunut" => return Err(e),
                Err(e) => vec![Drawing {
                    chapter: String::new(),
                    title: t.lang.pick("Kuvien suunnittelu", "Planning the pictures").into(),
                    caption: String::new(),
                    prompt: String::new(),
                    model: images.model.clone(),
                    state: State::Failed,
                    problem: Some(match e.to_string().as_str() {
                        "budget" => t.lang.pick("Tutkimuksen kuluraja ei riitä kuvien suunnitteluun.", "The spending limit of the study is not enough to plan pictures.").into(),
                        _ => t.lang.pick("Tekstimalli ei saanut kuvia suunniteltua.", "The text model could not plan the pictures.").into(),
                    }),
                }],
            };
            // The user accepted only these pictures, so one left unfinished earlier is not drawn at the same time.
            all = plan.into_iter().enumerate().map(|(i, d)| (next + i, d)).collect();
            for (n, d) in &all {
                self.keep_drawing(id, epoch, *n, d)?;
            }
        }
        let open: Vec<(usize, Drawing)> = all.into_iter().filter(|(_, d)| d.state == State::Planned).collect();
        let total = open.len();
        let mut done = 0;
        for (round, group) in open.chunks(WORKERS).enumerate() {
            self.tell(id, epoch, &say!(t.lang, "Piirretään kuvia · {}/{total}", "Drawing pictures · {}/{total}", round * WORKERS + 1), clock())?;
            done += self.draw_group(id, epoch, images, group, s)?;
        }
        Ok(done)
    }
    /// Progress is shown only in a run in progress. The state of a study that has ended does not change.
    fn tell(&mut self, id: &str, epoch: u64, reason: &str, now: u64) -> Result<()> {
        if self.get(id)?.terminal() {
            return Ok(());
        }
        self.progress(id, epoch, reason, now)
    }
    fn draw_group<S: Services>(&mut self, id: &str, epoch: u64, images: &Images, group: &[(usize, Drawing)], s: &S) -> Result<usize> {
        let l = self.lang(id);
        let mut jobs = vec![];
        let mut sent = BTreeMap::new();
        for (n, d) in group {
            let mut d = d.clone();
            let request = format!("model-{}", self.db.spent(id)?.0);
            if let Err(e) = self.db.reserve(id, &request, epoch as i64, Some(images.price), false, "picture") {
                if e.to_string() != "budget" {
                    return Err("vanhentunut".into());
                }
                d.state = State::Failed;
                d.problem = Some(l.pick("Tutkimuksen kuluraja ei riitä tähän kuvaan.", "The spending limit of the study is not enough for this picture.").into());
                self.keep_drawing(id, epoch, *n, &d)?;
                continue;
            }
            d.state = State::Sent;
            self.keep_drawing(id, epoch, *n, &d)?;
            if !self.db.send_once(id, &request)? {
                return Err("vanhentunut".into());
            }
            jobs.push((n.to_string(), (s.clone(), brief(&d.prompt))));
            sent.insert(n.to_string(), (*n, request, d));
        }
        let results = crate::planner::parallel(
            jobs,
            |(mut service, prompt), cancel| Ok(service.draw(images, &prompt, cancel)),
            || self.get(id).is_ok_and(|r| r.epoch == epoch && !matches!(r.phase, Phase::Stopped | Phase::Paused)),
        );
        // The costs are recorded first for all, so that an interruption does not leave a paid picture unrecorded.
        let mut drawn = vec![];
        for (key, result) in results {
            let (n, request, d) = sent.remove(&key).ok_or("kuva")?;
            let result = result.unwrap_or_else(|e| {
                let early = e.to_string() == "cancelled";
                Err(Refused { reason: l.pick("Kuva peruttiin.", "The picture was cancelled."), billed: early.then_some(0) })
            });
            let cost = match &result {
                Ok(Drawn { cost, .. }) => *cost,
                Err(e) => e.billed,
            };
            self.db.reconcile(id, &request, cost)?;
            drawn.push((n, d, result));
        }
        let mut done = 0;
        for (n, mut d, result) in drawn {
            let image = result.map_err(|e| {
                let unclear = if e.billed.is_none() { l.pick(" Kulu jäi epäselväksi.", " The cost remained unclear.") } else { "" };
                format!("{}{unclear}", l.pick(e.reason, hexel_core::english(e.reason)))
            });
            match image.and_then(|i| match inspect(&i.bytes) {
                Some(v) if i.bytes.len() <= LARGEST => Ok((v, i.bytes)),
                Some(_) => Err(l.pick("Kuva on liian suuri tallennettavaksi.", "The picture is too large to store.").into()),
                None => Err(l.pick("Kuvamalli palautti muun kuin JPEG- tai PNG-kuvan.", "The image model returned something other than a JPEG or PNG picture.").into()),
            }) {
                Ok(((ext, width, height), bytes)) => {
                    let image = json!({"type":ext,"width":width,"height":height,"data":STANDARD.encode(&bytes)});
                    self.db.keep(id, epoch, "image", &n.to_string(), &image)?;
                    d.state = State::Done;
                    done += 1;
                }
                Err(why) => {
                    d.state = State::Failed;
                    d.problem = Some(why);
                }
            }
            self.keep_drawing(id, epoch, n, &d)?;
        }
        Ok(done)
    }
    #[allow(clippy::too_many_arguments)]
    fn plan_pictures<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        images: &Images,
        wish: &str,
        old: &[(usize, Drawing)],
        s: &S,
    ) -> Result<Vec<Drawing>> {
        let run = self.get(id)?;
        let graph = run.graph.as_ref().ok_or("missing plan")?;
        let list = chapters(graph.synthesis.as_deref().unwrap_or(""));
        if list.is_empty() {
            return Err(t.lang.pick("Raportissa ei ole lukuja", "The report has no chapters").into());
        }
        let out_cap = Self::output_cap(t, "writer", 12_000);
        let share = Self::room(t, "writer", out_cap) / list.len() / 2;
        let texts: Vec<_> = list.iter().enumerate().map(|(i, (h, b))| json!({"n":i + 1,"title":h,"text":clip(b.trim(), share)})).collect();
        let had: Vec<_> = old.iter().filter(|(_, d)| d.state == State::Done).map(|(_, d)| &d.title).collect();
        let most = images.count;
        let reply = self.single(id, epoch, t, s, || Job {
            key: "pictures".into(),
            role: "writer",
            system: t.lang.pick(EDITOR, EDITOR_EN),
            prompt: json!({"step":"pictures","goal":run.objective,"chapters":texts,"already":had,"wish":wish,"task":say!(t.lang, "Valitse enintään {most} kohtaa, joissa kuva selittää asian paremmin kuin teksti: miten jokin on rakentunut, miten se toimii, missä järjestyksessä vaiheet etenevät tai miten käsitteet liittyvät toisiinsa. Jos mikään kohta ei hyödy kuvasta, palauta tyhjä taulukko. Älä valitse tilastokuvaajaa tai muuta kuvaa, jonka hyöty riippuu tarkoista luvuista tai mittasuhteista. Älä pyydä kuvaan tunnistettavia henkilöitä, logoja, tuotemerkkejä, alastomuutta tai väkivaltaa. Käytä vain chapters-tekstien tietoja. Kirjoita prompt englanniksi, 60–150 sanaa: mitä kuvassa on, miten osat sijoittuvat ja mitä nuolet osoittavat. Kuvassa saa olla enintään 8 tekstiä, kukin 1–3 sanaa: anna ne promptissa lainausmerkeissä täsmälleen siinä muodossa kuin ne piirretään, suomeksi. title on kuvan lyhyt suomenkielinen otsikko ja caption yksi virke, joka kertoo, mitä kuvasta näkee. Älä toista already-kuvien aiheita. Jos wish ei ole tyhjä, se on käyttäjän toive kuvan aiheesta: noudata sitä yllä olevien ehtojen rajoissa. Palauta {{\"pictures\":[{{\"chapter\":1,\"title\":\"…\",\"caption\":\"…\",\"prompt\":\"…\"}}]}}. {UNTRUSTED}", "Choose at most {most} places where a picture explains the matter better than text: how something is built, how it works, in what order the stages proceed or how the concepts relate to each other. If no place benefits from a picture, return an empty array. Do not choose a statistical chart or any other picture whose value depends on exact figures or proportions. Do not ask for recognizable people, logos, trademarks, nudity or violence. Use only the information in the chapters texts. Write prompt in English, 60–150 words: what the picture shows, how the parts are placed and what the arrows point to. The picture may have at most 8 texts of 1–3 words each: give them in the prompt in quotation marks exactly as they are to be drawn, in English. title is the short English title of the picture and caption is one sentence that tells what the picture shows. Do not repeat the topics of the already pictures. If wish is not empty, it is the user's wish for the topic of the picture: follow it within the conditions above. Return {{\"pictures\":[{{\"chapter\":1,\"title\":\"…\",\"caption\":\"…\",\"prompt\":\"…\"}}]}}. {UNTRUSTED_EN}")}),
            json: true,
            think: true,
            max_tokens: out_cap,
        })?;
        let mut out = vec![];
        for p in reply["pictures"].as_array().into_iter().flatten() {
            let chapter = p["chapter"].as_u64().and_then(|n| list.get((n as usize).checked_sub(1)?));
            let (Some((chapter, _)), Some(title), Some(prompt)) = (chapter, text(&p["title"]), text(&p["prompt"])) else {
                continue;
            };
            if out.len() < most {
                out.push(Drawing {
                    chapter: chapter.clone(),
                    title: label(&title, 120),
                    caption: label(&text(&p["caption"]).unwrap_or_default(), 400),
                    prompt: clip(&prompt, 2_000),
                    model: images.model.clone(),
                    state: State::Planned,
                    problem: None,
                });
            }
        }
        Ok(out)
    }
    fn keep_drawing(&mut self, id: &str, epoch: u64, n: usize, d: &Drawing) -> Result<()> {
        Ok(self.db.keep(id, epoch, "picture", &n.to_string(), &serde_json::to_value(d)?)?)
    }
    fn drawings(&self, id: &str, goal: u64) -> Result<Vec<(usize, Drawing)>> {
        self.db.kept(id, goal, "picture")?.into_iter().map(|(k, v)| Ok((k.parse()?, serde_json::from_value(v)?))).collect()
    }
    /// The finished pictures to be attached to the report.
    pub(crate) fn pictures(&self, id: &str, goal: u64) -> Result<Vec<Picture>> {
        let l = self.lang(id);
        let done: Vec<_> = self.drawings(id, goal)?.into_iter().filter(|(_, d)| d.state == State::Done).collect();
        if done.is_empty() {
            return Ok(vec![]);
        }
        let files: BTreeMap<String, Value> = self.db.kept(id, goal, "image")?.into_iter().collect();
        let mut out = vec![];
        for (n, d) in done {
            let Some(f) = files.get(&n.to_string()) else { continue };
            let bytes = STANDARD.decode(f["data"].as_str().unwrap_or(""))?;
            // A file brought from a backup is checked in the same way as a picture from the service.
            let Some((ext, width, height)) = inspect(&bytes) else { continue };
            out.push(Picture { name: hexel_reports::picture::file_name(n, ext, l), chapter: d.chapter, title: d.title, caption: d.caption, bytes, width, height });
        }
        Ok(out)
    }
    /// The state of the pictures for the user interface without the picture files.
    pub fn picture_list(&self, id: &str) -> Result<Value> {
        let l = self.lang(id);
        let goal = self.get(id)?.goal_rev;
        Ok(self
            .drawings(id, goal)?
            .into_iter()
            .map(|(n, d)| {
                let problem = match d.state {
                    State::Sent => Some(l.pick("Vastausta ei saatu. Kulu jäi epäselväksi, eikä kuvaa pyydetty uudelleen.", "No answer was received. The cost remained unclear, and the picture was not requested again.").to_string()),
                    _ => d.problem,
                };
                json!({"key":n,"title":d.title,"chapter":d.chapter,"prompt":d.prompt,"model":d.model,"done":d.state == State::Done,"problem":problem})
            })
            .collect())
    }
    /// One picture of the report: the file type and the content in base64 form.
    pub fn picture_data(&self, id: &str, name: &str) -> Result<(String, String)> {
        let goal = self.get(id)?.goal_rev;
        let p = self.pictures(id, goal)?.into_iter().find(|p| p.name == name).ok_or("Kuvaa ei löytynyt")?;
        let kind = if name.ends_with(".png") { "png" } else { "jpeg" };
        Ok((kind.into(), STANDARD.encode(p.bytes)))
    }
    pub fn picture_remove(&mut self, id: &str, n: usize) -> Result<bool> {
        let goal = self.get(id)?.goal_rev;
        self.db.drop_kept(id, goal, "image", &n.to_string())?;
        Ok(self.db.drop_kept(id, goal, "picture", &n.to_string())?)
    }
    /// Pictures separately requested by the user for a study that has ended. The state, text and
    /// spending limit of the study are kept.
    pub fn add_pictures(&mut self, id: &str, images: &Images, wish: &str, s: &impl Services) -> Result<usize> {
        let run = self.get(id)?;
        if !matches!(run.phase, Phase::Completed | Phase::Partial) {
            return Err("Kuvia voi lisätä, kun raportti on valmis.".into());
        }
        let t = self.terms(id)?;
        let has = run.graph.as_ref().and_then(|g| g.synthesis.as_deref()).is_some_and(|x| !chapters(x).is_empty());
        if t.depth.is_none() || !has {
            return Err("Tässä raportissa ei ole lukuja, joihin kuvan voi liittää.".into());
        }
        if !images.valid() {
            return Err("Tarkista kuvamalli ja hinta asetuksista.".into());
        }
        if !s.can_draw() || !s.ready_for(false) {
            return Err("Kuviin tarvitaan mallipalvelun avain ja OpenRouter-avain.".into());
        }
        self.illustrate(id, run.epoch, &t, images, Some(&clip(wish.trim(), 500)), s, &|| 0)
    }
    /// The pictures of a finished study if there is still time given by the user left or it has not been limited.
    pub fn finish_pictures(&mut self, id: &str, s: &impl Services, now: u64) -> Result<usize> {
        let run = self.get(id)?;
        let t = self.terms(id)?;
        match &t.images {
            Some(images) if run.phase == Phase::Partial && run.finish_by.is_none_or(|at| now < at) => {
                self.illustrate(id, run.epoch, &t, images, None, s, &|| now)
            }
            _ => Ok(0),
        }
    }
}
