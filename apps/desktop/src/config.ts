import {invoke} from '@tauri-apps/api/core'
import {locale,t} from './lang'

export const providers:Record<string,string>={deepseek:'DeepSeek',openai:'OpenAI',anthropic:'Anthropic',gemini:'Gemini',mistral:'Mistral',openrouter:'OpenRouter',ollama:t('Ollama (paikallinen)','Ollama (local)'),lm_studio:t('LM Studio (paikallinen)','LM Studio (local)'),custom:t('Muu yhteensopiva palvelu','Another compatible service')}
export const roleNames:Record<string,string>={director:t('Suunnittelija','Planner'),researcher:t('Lukija','Reader'),reviewer:t('Tarkistaja','Checker'),writer:t('Kirjoittaja','Writer')}
/** The prices in micro-USD / million tokens, as in the engine. */
export type Spec={model:string,context:number,max_output:number,input:number,output:number,source:string,
 /** The price of input read from the cache and the levels of reasoning. `null` = not known, missing = saved before this information. */
 cached?:number|null,thinking?:{light:string,deep:string}|null}
export type Profile={provider:string,address:string,route:string}
/** The image model and the price of one picture in micro-USD. */
export type Pictures={model:string,price:number}
export type Config=Profile&{model:string,roles:Record<string,string>,specs:Record<string,Spec>,engine:Engine,prices:Partial<Record<Engine,number>>,pictures:Pictures}
export type Depth='tiivis'|'perusteellinen'|'laaja'|'avoin'
/** `own` and `tasks` concern a study without sources: the rounds and an estimate of the number of reasoning tasks. */
export const depths:Record<Depth,{name:string,hint:string,sources:number,chapters:number,own:string,tasks:number}>={
 tiivis:{name:t('Tiivis','Brief'),hint:t('noin 12 lähdettä, 5–8 sivua','about 12 sources, 5–8 pages'),sources:12,chapters:4,own:t('enintään 2 kierrosta, lyhyt raportti','at most 2 rounds, a short report'),tasks:8},
 perusteellinen:{name:t('Perusteellinen','Thorough'),hint:t('noin 40 lähdettä, 20–25 sivua','about 40 sources, 20–25 pages'),sources:40,chapters:8,own:t('enintään 3 kierrosta','at most 3 rounds'),tasks:18},
 laaja:{name:t('Laaja','Broad'),hint:t('noin 90 lähdettä, jopa 50 sivua','about 90 sources, up to 50 pages'),sources:90,chapters:14,own:t('enintään 5 kierrosta, pitkä raportti','at most 5 rounds, a long report'),tasks:44},
 avoin:{name:t('Avoin','Open'),hint:t('ei lähderajaa, jatkuu kunnes uutta ei löydy','no source limit, continues until nothing new is found'),sources:150,chapters:14,own:t('ei kierrosrajaa, jatkuu kunnes uutta ei synny','no round limit, continues until nothing new comes up'),tasks:60},
}
/** The scope of invention mode: ideas at a time, versions to try, chapters and themes of the background. The same limits as in the engine. */
export const making:Record<Depth,{hint:string,sources:string,tries:number,chapters:number,themes:number}>={
 tiivis:{hint:t('vertaa 3 ideaa ja kokeilee yhden','compares 3 ideas and tries one'),sources:t('noin 12 lähdettä','about 12 sources'),tries:1,chapters:3,themes:4},
 perusteellinen:{hint:t('vertaa 5 ideaa ja kokeilee enintään 2 versiota','compares 5 ideas and tries at most 2 versions'),sources:t('noin 40 lähdettä','about 40 sources'),tries:2,chapters:5,themes:6},
 laaja:{hint:t('vertaa 7 ideaa ja kokeilee enintään 4 versiota','compares 7 ideas and tries at most 4 versions'),sources:t('noin 90 lähdettä','about 90 sources'),tries:4,chapters:8,themes:8},
 avoin:{hint:t('ei versiorajaa, jatkuu kunnes ehdotus ei enää parane','no version limit, continues until the proposal no longer improves'),sources:t('ei lähderajaa','no source limit'),tries:6,chapters:8,themes:8},
}
/** The sources and checks that the user can switch. The same identifiers as in the engine's Feed type. */
export type Feed='web'|'papers'|'arxiv'|'trials'|'drugs'|'supplements'|'retractions'
/** `to` = to whom the search words or identifiers are sent. The permission is asked for and remembered by recipient. */
export const feeds:Record<Feed,{name:string,hint:string,to:string[]}>={
 web:{name:t('Verkkohaku','Web search'),hint:t('Etsii koko verkosta: uutiset, viranomaiset, yritykset ja muut sivustot.','Searches the whole web: news, authorities, companies and other sites.'),to:[]},
 papers:{name:t('Tiedejulkaisut','Scientific publications'),hint:t('OpenAlex ja Europe PMC, kaikki tieteenalat. Maksuton.','OpenAlex and Europe PMC, all fields of science. Free.'),to:['julkaisut']},
 arxiv:{name:t('arXiv-esijulkaisut','arXiv preprints'),hint:t('Tekoälyn, tietotekniikan, matematiikan ja fysiikan uusin tutkimus, ei välttämättä vertaisarvioitu. Haku tehdään DataCiten luettelosta ja artikkeli luetaan arXivista. Maksuton.','The latest research in AI, computer science, mathematics and physics, not necessarily peer reviewed. The search uses the DataCite registry and the article is read from arXiv. Free.'),to:['datacite']},
 trials:{name:t('Kliiniset kokeet','Clinical trials'),hint:t('ClinicalTrials.gov, terveysaiheisiin. Maksuton.','ClinicalTrials.gov, for health topics. Free.'),to:['kokeet']},
 drugs:{name:t('Lääkkeiden valmisteselosteet','Drug labels'),hint:t('Yhdysvaltain viralliset selosteet: openFDA ja DailyMed. Maksuton.','Official labels in the United States: openFDA and DailyMed. Free.'),to:['openfda']},
 supplements:{name:t('Ravintolisät','Dietary supplements'),hint:t('Pakkausmerkinnät ja haittailmoitukset: NIH DSLD ja openFDA. Maksuton.','Product labels and adverse event reports: NIH DSLD and openFDA. Free.'),to:['openfda','dsld']},
 retractions:{name:t('Takaisinvetojen tarkistus','Retraction check'),hint:t('Kysyy Crossrefistä, onko luettu tutkimus vedetty takaisin. Maksuton.','Asks Crossref whether a study that was read has been retracted. Free.'),to:['crossref']},
}
/** The services of the web search. The price is the default price of one search in micro-USD: Tavily's monthly quota is free of charge. */
export type Engine='brave'|'tavily'
export const engines:Record<Engine,{name:string,about:string,price:number}>={
 brave:{name:'Brave Search',about:t('Avaimen saa osoitteesta brave.com/search/api. Haku on maksullinen.','You can get a key at brave.com/search/api. Searches cost money.'),price:5000},
 tavily:{name:'Tavily',about:t('Avaimen saa osoitteesta app.tavily.com. Maksuton tili sisältää 1 000 hakua kuukaudessa ilman maksukorttia. Jos olet ottanut Tavilyssa käyttöön käytön mukaisen laskutuksen, anna haun hinta kohdassa Lisäasetukset. Muuten kuluraja ei laske hakuja.','You can get a key at app.tavily.com. A free account includes 1,000 searches a month without a payment card. If you have turned on pay-as-you-go billing in Tavily, enter the price of a search under Advanced settings. Otherwise the spending limit does not count the searches.'),price:0},
}
/** The name in compound words: Brave-avain, Tavily-hakuun. */
export const short=(e:Engine)=>engines[e].name.split(' ')[0]
export const searchPrice=(c:Config)=>c.prices[c.engine]??engines[c.engine].price
/** The recipients of a source. The recipient of the web search is the chosen service, so changing it asks for permission again. */
export const recipients=(f:Feed,c:Config)=>f==='web'?[c.engine]:feeds[f].to
export const allFeeds=Object.keys(feeds) as Feed[]
/** The saved switches: those on by name, those switched off with a minus. A switch that did not yet exist when saving
 * is on if the user was then searching somewhere. The permission for a new recipient is still asked for. */
const later:Feed[]=['arxiv']
export const savedFeeds=(saved:string):Feed[]=>{const list=saved.split(','),on=allFeeds.filter(f=>list.includes(f));return finds(on)?allFeeds.filter(f=>on.includes(f)||later.includes(f)&&!list.includes('-'+f)):on}
export const storeFeeds=(on:Feed[])=>allFeeds.map(f=>on.includes(f)?f:'-'+f).join(',')
/** Does any of the chosen sources look for something to read. The retraction check does not search. */
export const finds=(list:Feed[])=>list.some(f=>f!=='retractions')
export const listed=(names:string[])=>new Intl.ListFormat(locale,{type:'conjunction'}).format(names)
/** A permission given before the source switches named several services with one identifier. */
const bundles:Record<string,string[]>={tiede:['brave','julkaisut'],terveys:['kokeet','openfda','dsld','crossref']}
export const grantsOf=(saved:string)=>saved.split('|').flatMap((v,i)=>i<3?[v]:bundles[v]??[v])
export type Mode='sivut'|'analyysi'|'tutkimus'|'keksi'|'mukautettu'
export const modes:Record<Mode,{name:string,hint:string,placeholder:string}>={
 sivut:{name:t('Tiivistä tai kirjoita uudelleen','Summarise or rewrite'),hint:t('Anna sivujen osoitteet. Saat yhteenvedon tai uuden version.','Give the addresses of the pages. You get a summary or a new version.'),placeholder:t('Vapaaehtoinen toive, esimerkiksi: painota historiaa ja kirjoita selkokielellä.','Optional request, for example: focus on the history and write in plain language.')},
 analyysi:{name:t('Analysoi lähteet','Analyse sources'),hint:t('Vertailee noin 10 lähdettä ja tekee päätelmät.','Compares about 10 sources and draws conclusions.'),placeholder:t('Mitä lähteistä pitäisi selvittää? Esimerkiksi: Missä asioissa nämä sivut ovat eri mieltä etätyön vaikutuksista?','What should be found out from the sources? For example: On what do these pages disagree about the effects of remote work?')},
 tutkimus:{name:t('Syvätutkimus','Deep research'),hint:t('Etsii lähteet laajasti ja kirjoittaa pitkän raportin.','Searches widely for sources and writes a long report.'),placeholder:t('Kuvaa aihe ja mihin tarvitset tietoa. Esimerkiksi: Miten Suomen sähkön hinta muodostuu, miksi se vaihtelee ja miten kotitalous voi varautua?','Describe the topic and what you need the information for. For example: How is the price of electricity formed, why does it vary and how can a household prepare for it?')},
 keksi:{name:t('Keksi uutta','Invent something new'),hint:t('Kehittää yhden täsmällisen ehdotuksen, tarkistaa onko se jo julkaistu ja kokeilee sitä.','Develops one precise proposal, checks whether it has already been published and tries it out.'),placeholder:t('Kuvaa ongelma, johon haluat uuden ratkaisun. Esimerkiksi: Keksi uusi tapa, jolla kielimalli muistaa pitkän keskustelun alun ilman lisämuistia.','Describe the problem you want a new solution to. For example: Invent a new way for a language model to remember the start of a long conversation without extra memory.')},
 mukautettu:{name:t('Mukautettu','Custom'),hint:t('Valitset itse lähteet ja työkalut. Toimii myös ilman lähteitä, mallin omalla päättelyllä.','You choose the sources and tools yourself. Also works without sources, using the model\'s own reasoning.'),placeholder:t('Kuvaa aihe ja mihin tarvitset tietoa.','Describe the topic and what you need the information for.')},
}
/** Picks the addresses from the text. An old http address is opened as a secured one. */
export function linksIn(text:string){
 const out:string[]=[]
 for(const raw of text.match(/https?:\/\/[^\s<>"]+/gi)??[]){
  let u=raw.replace(/#.*$/,'').replace(/^http:/i,'https:').replace(/[.,;:!?'\]]+$/,'')
  if(u.endsWith(')')&&!u.includes('('))u=u.slice(0,-1)
  if(!out.includes(u))out.push(u)
 }
 return out
}
const blank:Config={provider:'deepseek',address:'',route:'',model:'deepseek-flash',roles:{},specs:{},engine:'brave',prices:{},pictures:{model:'meta/muse-image-2',price:10000}}
export const isLocal=(c:Profile)=>c.provider==='ollama'||c.provider==='lm_studio'
/** A free model in OpenRouter. The same rule as in the engine's `Profile::free` function. */
/** OpenRouter's free model (`author/model:free`), the same rule as the service layer's `Profile::free`. */
export const isFreeModel=(m:string)=>/^[^:]+\/[^:]+:free$/.test(m)
export const isFree=(c:Config)=>c.provider==='openrouter'&&Object.values(rolesOf(c)).some(isFreeModel)
export type Route={slug:string,name:string}
export const profileOf=(c:Profile):Profile=>({provider:c.provider,address:c.address,route:c.route})
export const rolesOf=(c:Config)=>Object.fromEntries(Object.keys(roleNames).map(k=>[k,c.roles[k]||c.model]))
export function loadConfig():Config{
 try{
  // The search price saved before the choice of search service was Brave's.
  const {search,...saved}=JSON.parse(localStorage.getItem('hexel.model')??'{}')
  return {...blank,...typeof search==='number'?{prices:{brave:search}}:{},...saved}
 }catch{return blank}
}
export function saveConfig(c:Config){try{localStorage.setItem('hexel.model',JSON.stringify(c))}catch{}}
export const catalog=(c:Profile,model:string|null)=>invoke<Spec[]>('model_catalog',{profile:profileOf(c),model})
/** The limits of the models of the roles: saved or fetched from the service. A missing one is left out, it is not guessed. */
export async function specsFor(c:Config):Promise<Record<string,Spec>>{
 const out:Record<string,Spec>={}
 for(const m of new Set(Object.values(rolesOf(c)))){
  const saved=c.specs[m],full=saved&&(saved.source==='Käsin annettu'||'thinking' in saved)
  // The missing information of an old saved setting is fetched, but a break does not prevent the start.
  const known=full?saved:await catalog(c,m).then(all=>all.find(s=>s.model===m)).catch(e=>{if(saved)return saved;throw e})
  if(known??saved)out[m]=(known??saved)!
 }
 return out
}
/** The model reasons even in the light stages because the reasoning cannot be switched off. Reasoning is billed as output. */
export const alwaysThinks=(s?:Spec)=>!!s?.thinking&&!['off','none','minimal'].includes(s.thinking.light)
/** A rough estimate, USD. A study page about 32 000 tokens read in parts and checked, a chapter about 15 000. */
export function estimate(c:Config,specs:Record<string,Spec>,mode:Mode,depth:Depth,links:number,search:boolean,web:boolean,inquiry:boolean,compute:boolean,own:boolean,lab:boolean){
 const spec=specs[rolesOf(c).researcher],writer=specs[rolesOf(c).writer]
 if(!spec||!writer)return null
 // The extra tokens of compulsory reasoning in the light stages from the actual costs of the INTELLECT-4 trial run (25.12.2026):
 // about 27 000 per source, 12 500 per writing stage and 6 500 per other light request.
 const read=alwaysThinks(spec)?27000:0,pen=alwaysThinks(writer)?12500:0
 if(mode==='sivut')return links*(25000*spec.input+(3500+read)*spec.output+60000*writer.input+(14000+pen)*writer.output)/1e12
 const create=mode==='keksi',tries=create?making[depth].tries:0
 const plan=mode==='analyysi'?{sources:10,chapters:5,tasks:0}:create?{sources:depths[depth].sources,chapters:making[depth].chapters,tasks:making[depth].themes}:depths[depth]
 const sources=search?Math.max(plan.sources,links):links,chapters=plan.chapters
 // Includes the overviews and the writer's clarifications. The figures of invention mode are from the actual costs of a real run (24.12.2026).
 const pages=own?0:sources*(create?40000*spec.input+(9500+read)*spec.output:36000*spec.input+(7200+read)*spec.output)/1e12
 const writing=(chapters+2)*(15000*writer.input+((create?10000:6000)+pen)*writer.output)/1e12
 // The choice of claims and two assessments for each. The pages of counter-evidence are included in the number of sources.
 const claims=mode==='analyysi'||depth==='tiivis'?3:depth==='perusteellinen'?5:8,judge=specs[rolesOf(c).reviewer]??spec,director=specs[rolesOf(c).director]??spec
 const weigh=alwaysThinks(judge)?6500:0
 const testing=inquiry?(40000*director.input+8000*director.output+claims*2*(12000*judge.input+(1500+weigh)*judge.output))/1e12:0
 // The suggestions, the other model's own calculation of each and one correction. The calculating itself is free.
 const sums=mode==='analyysi'||depth==='perusteellinen'?3:depth==='tiivis'?2:5
 const counting=compute?(35000*director.input+10000*director.output+(sums+1)*(4000*judge.input+4000*judge.output))/1e12:0
 // Without sources every task is the building of claims and a separate attempt to refute them.
 const thinking=own?plan.tasks*(9000*director.input+6000*director.output+5000*judge.input+4500*judge.output)/1e12:0
 // A round of experiments: the planning and the experiments, each of which has about three program versions and two checks.
 const [rounds,trials]=depth==='tiivis'?[own?2:1,1]:depth==='perusteellinen'?[own?3:1,2]:depth==='laaja'?[own?5:2,3]:[own?6:3,3]
 // The ideas and the choice, then for every version a description, the correction of deficiencies, an assessment of novelty and a decision.
 const inventing=create?(20000*director.input+21000*director.output+10000*judge.input+6000*judge.output+tries*(26000*director.input+45000*director.output+28000*judge.input+28000*judge.output))/1e12:0
 const trying=lab?(create?tries:rounds)*(30000*director.input+17500*director.output+trials*(30000*director.input+66000*director.output+18000*judge.input+29000*judge.output))/1e12:0
 return pages+thinking+testing+counting+inventing+trying+writing+(web?sources*0.7*searchPrice(c)/1e6:0)
}
/** How many pictures at most. The user's latest choice is kept. */
export const pictureCounts=[1,2,3,5,8]
export const pictureCount=()=>{const n=Number(localStorage.getItem('hexel.pictures.count'));return pictureCounts.includes(n)?n:3}
export const usd=(n:number)=>n.toLocaleString(locale,{minimumFractionDigits:2,maximumFractionDigits:2})+' USD'
