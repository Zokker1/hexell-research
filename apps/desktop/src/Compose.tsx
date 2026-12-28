import {useEffect,useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {FreeNote} from './Settings'
import {Icon} from './Icon'
import {Lang,lang,languages,locale,t,told} from './lang'
import {allFeeds,alwaysThinks,Config,Depth,depths,engines,estimate,Feed,feeds,finds,grantsOf,isFree,isLocal,linksIn,listed,making,Mode,modes,pictureCount,pictureCounts,profileOf,providers,recipients,rolesOf,savedFeeds,searchPrice,short,Spec,specsFor,storeFeeds,usd} from './config'

type Region={at:string,text:string,kind:string,page?:number,uncertain?:boolean}
type Import={type:string,version:string,document:{regions:Region[]}}
const kinds:Record<string,string>={text:t('teksti','text'),table:t('taulukko','table'),image:t('kuva','picture'),ocr:t('tekstintunnistus','text recognition'),unreadable:t('lukukelvoton','unreadable'),footnote:t('alaviite','footnote'),json:'JSON'}
function Switch({name,title,hint,on,off,set}:{name:string,title:string,hint:string,on:boolean,off?:boolean,set:(on:boolean)=>void}){
 return <label className="switch"><span><b>{title}</b><small>{hint}</small></span><input type="checkbox" role="switch" name={name} disabled={off} checked={on} onChange={e=>set(e.target.checked)}/></label>
}
/** An unfinished text is kept when the user visits the settings or changes the language. It disappears with the window. */
const draft=(name:string)=>sessionStorage.getItem('hexel.draft.'+name)??''
/** The sources can be chosen in the Custom and Invent something new modes. Each has its own remembered choice. */
const picks=['','.keksi'] as const
type Slot=typeof picks[number]
const remembered=(slot:Slot):Feed[]=>{const s=localStorage.getItem('hexel.sources'+slot);return s===null?allFeeds:savedFeeds(s)}
const opening:Record<Lang,[string,string]>={fi:['Uusi versio: ','Yhteenveto: '],en:['New version: ','Summary: ']}
export function Compose({config,open,settings}:{config:Config,open:(id:string)=>void,settings:()=>void}){
 const [mode,choose]=useState<Mode>(()=>{const m=localStorage.getItem('hexel.mode');return m&&m in modes?m as Mode:'tutkimus'})
 const [pages,paste]=useState(()=>draft('pages')),[only,restrict]=useState(false),[fresh,rewrite]=useState(false)
 const [goal,write]=useState(()=>draft('goal')),[depth,deepen]=useState<Depth>(()=>{const d=localStorage.getItem('hexel.depth');return d&&d in depths?d as Depth:'perusteellinen'})
 const [specs,setSpecs]=useState<Record<string,Spec>>({}),[keys,setKeys]=useState<{model:boolean,brave:boolean,tavily:boolean,pictures:boolean,compute:boolean}>()
 const [limit,setLimit]=useState(''),[unlimited,toggle]=useState(false),[folder,setFolder]=useState<string|null>(null)
 const [files,pickFiles]=useState<string[]>(()=>(localStorage.getItem('hexel.files')??'').split(',').filter(f=>f==='pdf'||f==='docx'))
 const [msg,show]=useState(''),[busy,lock]=useState(false),[adding,add]=useState(false)
 const [report,speakIn]=useState<Lang>(()=>{const s=localStorage.getItem('hexel.report-lang');return s==='fi'||s==='en'?s:lang})
 useEffect(()=>{sessionStorage.setItem('hexel.draft.goal',goal);sessionStorage.setItem('hexel.draft.pages',pages)},[goal,pages])
 const [doc,load]=useState<Import>(),[index,region]=useState(0),[allow,permit]=useState(false)
 const [papers,study]=useState(()=>localStorage.getItem('hexel.science')!=='ei')
 const [picked,pick]=useState<Record<Slot,Feed[]>>(()=>({'':remembered(''),'.keksi':remembered('.keksi')}))
 const [probe,test]=useState(()=>localStorage.getItem('hexel.inquiry')!=='ei')
 const [sums,reckon]=useState(()=>localStorage.getItem('hexel.compute')!=='ei')
 const [bench,equip]=useState<Record<Slot,boolean>>(()=>({'':localStorage.getItem('hexel.lab')!=='ei','.keksi':localStorage.getItem('hexel.lab.keksi')!=='ei'}))
 const [draw,paint]=useState(()=>localStorage.getItem('hexel.pictures')!=='ei'),[count,many]=useState(pictureCount)
 const service=providers[config.provider]+(config.address?' '+config.address:'')
 useEffect(()=>{
  specsFor(config).then(setSpecs).catch(()=>setSpecs({}))
  invoke<{model:boolean,brave:boolean,tavily:boolean,pictures:boolean,compute:boolean}>('key_status',{profile:profileOf(config)}).then(setKeys).catch(()=>{})
  invoke<string|null>('workspace_get').then(setFolder).catch(()=>{})
 },[config])
 const digest=mode==='sivut',custom=mode==='mukautettu',create=mode==='keksi',free=custom||create,slot:Slot=create?'.keksi':'',links=[...new Set([...linksIn(pages),...linksIn(goal)])]
 // All modes use the same list of sources. In the Custom and Invent something new modes the user chooses it themselves.
 const keyless=keys?.[config.engine]===false
 const chosen:Feed[]=digest?[]:free?picked[slot].filter(f=>f!=='web'||!keyless):only&&links.length?[]:papers?allFeeds:['web']
 // All sources off: the answer is built from the model's own knowledge and reasoning.
 const search=finds(chosen),own=free&&!search&&!links.length,uses:Feed[]=own?[]:chosen
 // Testing belongs to ordinary studies. It can be switched off in the Custom mode. Without sources the checker replaces it.
 // Invention mode checks the novelty and tries out the proposal, so it does not include testing or calculations.
 const inquiry=!digest&&!own&&!create&&(!custom||probe)
 // The calculation is done on this computer and requires Python. Without it the study is made without calculations.
 const compute=!digest&&!create&&!!keys?.compute&&(!custom||sums)
 // The laboratory belongs to a study, not to the analysis of given sources. It can be switched off in the modes where the tools are chosen by oneself.
 const lab=!digest&&mode!=='analyysi'&&!!keys?.compute&&(!free||bench[slot])
 const web=uses.includes('web')
 const turn=(f:Feed,on:boolean)=>{const next=allFeeds.filter(v=>v===f?on:picked[slot].includes(v));pick({...picked,[slot]:next});localStorage.setItem('hexel.sources'+slot,storeFeeds(next))}
 // The consent is remembered by recipient: a new recipient is asked about again, one that drops out is not.
 const art=draw&&!!keys?.pictures&&config.pictures.price>0
 const scope=[config.provider,config.address,config.route,...new Set(uses.flatMap(f=>recipients(f,config))),...(art?['kuvat',config.pictures.model]:[]),...(isFree(config)?['ilmaismalli']:[])]
 const [agreed,agree]=useState(()=>localStorage.getItem('hexel.consent')??''),given=grantsOf(agreed),consent=scope.slice(0,3).every((v,i)=>v===given[i])&&scope.slice(3).every(v=>given.slice(3).includes(v))
 // A line on which no address is found is told to the user and not silently skipped.
 const odd=pages.split('\n').filter(l=>l.trim()&&!linksIn(l).length)
 // The price of every scope is shown before the choice.
 const price=(d:Depth)=>{const text=estimate(config,specs,mode,d,links.length,search,web,inquiry,compute,own,lab);return text===null?null:text+(art?count*config.pictures.price/1e6:0)}
 const cost=price(depth),suggested=cost===null?'':String(Math.max(digest?0.2:1,Math.ceil(cost*20)/10))
 const regions=doc?.document.regions??[],current=regions[index]
 async function folderPick(){try{setFolder(await invoke<string|null>('workspace_pick'));show('')}catch(e){if(!String(e).includes('peruttiin'))show(told(e))}}
 async function filePick(){
  lock(true);permit(false);load(undefined);region(0)
  try{await invoke('document_clear');load(await invoke<Import>('document_pick'));show('')}catch(e){show(told(e))}finally{lock(false)}
 }
 async function start(e:React.FormEvent){
  e.preventDefault()
  if(unlimited&&!confirm(t('Käynnistetäänkö maksullinen tutkimus ILMAN kulurajaa? Kulut voivat kasvaa rajatta.','Start a paid study WITHOUT a spending limit? The costs can grow without limit.')))return
  if(odd.length){show(t('Tämä ei ole verkko-osoite: ','This is not a web address: ')+odd[0]);return}
  if(digest&&!links.length){show(t('Lisää vähintään yksi sivun osoite.','Add the address of at least one page.'));return}
  lock(true);show('')
  try{
   const all=await specsFor(config),roles=rolesOf(config)
   const missing=Object.values(roles).find(m=>!all[m])
   if(missing!==undefined)throw t('Mallin ','The limits of the model ')+(missing||'')+t(' rajoja ei tiedetä. Tarkista malli asetuksista.',' are not known. Check the model in the settings.')
   const list=Object.values(all),id='web-'+crypto.randomUUID()
   const terms={lang:report,profile:profileOf(config),roles,specs:all,depth,work:digest?(fresh?'puhtaaksi':'tiivistelma'):create?'keksinto':custom?'tutkimus':mode,links,only_links:!search&&!own,sources:uses,inquiry,compute,lab,unsourced:own,formats:files,...(art?{images:{model:config.pictures.model,price:config.pictures.price,count}}:{}),context:Math.min(...list.map(s=>s.context)),micro_per_token:Math.ceil(Math.max(...list.map(s=>Math.max(s.input,s.output)))/1e6),engine:config.engine,micro_per_search:searchPrice(config),limit:unlimited?null:Math.floor(Number(limit||suggested)*1e6),consent}
   const names=[...new Set(links.map(u=>new URL(u).host))].slice(0,3).join(', ')
   const objective=goal.trim()||opening[report][fresh?0:1]+names
   await invoke('research_start',{id,objective,terms,attachment:!digest&&allow&&doc?[doc.version,index,true]:null})
   localStorage.setItem('hexel.consent',agreed)
   write('');paste('')
   open(id)
  }catch(e){show(told(e))}finally{lock(false)}
 }
 const ready=!keys||((keys.model||isLocal(config))&&(keys[config.engine]||!web))
 const amount=<label>{t('enintään','at most')} <select name="count" aria-label={t('Kuvien määrä','Number of pictures')} value={count} onChange={e=>{many(Number(e.target.value));localStorage.setItem('hexel.pictures.count',e.target.value)}}>{pictureCounts.map(n=><option key={n} value={n}>{n}</option>)}</select> <small>{usd(count*config.pictures.price/1e6)}</small></label>
 const sketch=(on:boolean)=>{paint(on);localStorage.setItem('hexel.pictures',on?'kyllä':'ei')}
 const bases=[uses.includes('papers')&&'OpenAlex',uses.includes('papers')&&'Europe PMC',uses.includes('arxiv')&&'DataCite (arXiv)',uses.includes('trials')&&'ClinicalTrials.gov',(uses.includes('drugs')||uses.includes('supplements'))&&'openFDA',uses.includes('supplements')&&'NIH DSLD'].filter(v=>typeof v==='string')
 const asked=[web&&(t(short(config.engine)+'-hakuun',engines[config.engine].name)),bases.length>0&&(bases.length>1?t('tietokantoihin ','the databases '):t('tietokantaan ','the database '))+listed(bases)].filter(Boolean).join(t(' sekä ',' and '))
 const base=folder?.split(/[\\/]/).filter(Boolean).at(-1)
 return <><form className="composer" aria-label={t('Uusi tutkimus','New study')} onSubmit={start}>
 <h1>{t('Mitä haluat selvittää?','What would you like to find out?')}</h1>
 {!ready&&<div className="callout"><p>{t('Tutkimus tarvitsee vielä:','The study still needs:')} {[config.provider==='openrouter'&&!config.route.trim()?t('OpenRouterin taustapalvelun','a backend provider for OpenRouter'):!keys.model&&!isLocal(config)&&service+t('-avain',' key'),!keys[config.engine]&&web&&short(config.engine)+t('-hakuavain',' search key')].filter(Boolean).join(t(' ja ',' and '))}.</p><button type="button" onClick={settings}>{t('Lisää avaimet asetuksissa','Add the keys in the settings')}</button></div>}
 <div className="ask-area">
 <fieldset className="modes"><legend className="unseen">{t('Mitä tehdään','What to do')}</legend>{(Object.keys(modes) as Mode[]).map(m=><label key={m} className={m===mode?'chosen':''}><input type="radio" name="mode" value={m} checked={m===mode} onChange={()=>{choose(m);localStorage.setItem('hexel.mode',m)}}/>{modes[m].name}</label>)}</fieldset>
 <div className="ask">
 <textarea name="goal" required={!digest} rows={digest?2:3} aria-label={t('Tutkimuskysymys','Research question')} value={goal} onChange={e=>write(e.target.value)} placeholder={modes[mode].placeholder}/>
 {(digest||pages||adding)&&<label className="own-pages"><b>{t('Sivut','Pages')}</b> <small>{digest?t('Yksi osoite riville','One address per line'):t('Nämä luetaan aina ensin, yksi osoite riville.','These are always read first, one address per line.')}</small>
 <textarea name="links" autoFocus={adding&&!pages} rows={digest?3:2} aria-label={t('Sivujen osoitteet','Addresses of the pages')} value={pages} onChange={e=>paste(e.target.value)} placeholder={t('https://fi.wikipedia.org/wiki/…','https://en.wikipedia.org/wiki/…')}/></label>}
 {links.length>0&&<p className="nums">{links.length===1?t('1 sivu','1 page'):links.length+t(' sivua',' pages')} {t('luettavana','to read')}</p>}
 {!digest&&!free&&links.length>0&&<label className="check"><input type="checkbox" name="only" checked={only} onChange={e=>restrict(e.target.checked)}/> {t('Käytä vain näitä sivuja, älä etsi lisää','Use only these pages, do not search for more')}</label>}
 {!digest&&<div className="extras">{!pages&&!adding&&<button type="button" className="quiet" onClick={()=>add(true)}><Icon name="link" size={16}/>{t('Lisää omia sivuja','Add your own pages')}</button>}
 {!doc&&<button type="button" className="quiet" disabled={busy} title={t('PDF, Word, Excel, teksti tai kuva, enintään 64 Mt','PDF, Word, Excel, text or picture, at most 64 MB')} onClick={filePick}><Icon name="clip" size={16}/>{t('Liitä tiedosto','Attach a file')}</button>}</div>}
 {!digest&&doc&&current&&<div className="attachment"><p>{doc.type.toUpperCase()} · {regions.length} {t('kohtaa · Lukematta','parts · Unreadable')} {regions.filter(v=>!v.text.trim()).length}</p>
 <label>{t('Kohta','Part')} <input aria-label={t('Kohta','Part')} type="number" min={1} max={regions.length} value={index+1} onChange={e=>{permit(false);region(Math.max(0,Math.min(regions.length-1,Number(e.target.value)-1)))}}/></label>
 <b>{current.at}</b> · {kinds[current.kind]}{current.uncertain&&<p>{t('Tekstintunnistus saattaa sisältää virheitä.','The text recognition may contain errors.')}</p>}<pre>{current.text||t('Ei tekstiä','No text')}</pre>
 <label className="check"><input type="checkbox" disabled={!current.text.trim()} checked={allow} onChange={e=>permit(e.target.checked)}/> {t('Käytä tätä kohtaa tutkimuksessa. Se lähetetään palvelulle','Use this part in the study. It is sent to the service')} {service}{search&&t(' ja voi vaikuttaa hakusanoihin',' and may affect the search terms')}.</label>
 <button type="button" onClick={()=>{load(undefined);permit(false);invoke('document_clear').catch(e=>show(told(e)))}}>{t('Poista liite','Remove the attachment')}</button></div>}
 </div>
 <p className="mode-hint">{modes[mode].hint}</p></div>
 {digest&&<fieldset className="choice"><legend>{t('Lopputulos','Result')}</legend><label><input type="radio" name="result" checked={!fresh} onChange={()=>rewrite(false)}/> {t('Yhteenveto','Summary')}</label><label><input type="radio" name="result" checked={fresh} onChange={()=>rewrite(true)}/> {t('Uusi versio omin sanoin, kaikki asiat mukana','New version in its own words, with everything included')}</label></fieldset>}
 {(mode==='tutkimus'||free)&&<fieldset className="depths"><legend>{t('Kuinka perusteellisesti','How thoroughly')}</legend><div>{(Object.keys(depths) as Depth[]).map(d=>{const c=price(d);return <label key={d} className={d===depth?'chosen':''}><input type="radio" name="depth" value={d} checked={d===depth} onChange={()=>{deepen(d);localStorage.setItem('hexel.depth',d)}}/><b>{depths[d].name}{d===depth&&<Icon name="check" size={16}/>}</b><small>{create?making[d].hint+(search?', '+making[d].sources:''):own?depths[d].own:search?depths[d].hint:t('enintään ','at most ')+depths[d].chapters+t(' lukua annetuista sivuista',' chapters from the given pages')}</small>{c!==null&&<small className="price">{d==='avoin'&&!unlimited&&c>0?t('kulurajaan asti','up to the spending limit'):c>0?t('noin ','about ')+usd(c):t('maksuton','free of charge')}</small>}</label>})}</div></fieldset>}
 {free&&<fieldset className="choice switches"><legend>{t('Lähteet ja työkalut','Sources and tools')}</legend>
 {allFeeds.map(f=><Switch key={f} name={f} title={feeds[f].name} hint={f==='web'?feeds.web.hint+(keyless?t(' Tarvitsee ',' Needs a ')+short(config.engine)+t('-avaimen, jonka voit lisätä asetuksissa.',' key, which you can add in the settings.'):searchPrice(config)?t(' Noin ',' About ')+(searchPrice(config)/1e6).toLocaleString(locale,{maximumFractionDigits:4})+t(' USD haulta.',' USD per search.'):''):feeds[f].hint} on={picked[slot].includes(f)&&!(f==='web'&&keyless)} off={f==='web'&&keyless} set={on=>turn(f,on)}/>)}
 {custom&&<><Switch name="inquiry" title={t('Oletusten koettelu','Testing of assumptions')} hint={own?t('Ilman lähteitä aina päällä: erillinen tarkistaja yrittää kumota jokaisen väitteen.','Always on without sources: a separate checker tries to refute every claim.'):t('Hexell poimii aineistosta keskeiset väitteet, etsii niille vastanäyttöä ja kertoo, mitkä kestävät. Käyttää noin kolmasosan lähteistä.','Hexell picks out the key claims of the material, looks for counter-evidence and tells which ones hold. Uses about a third of the sources.')} on={own||probe} off={own} set={on=>{test(on);localStorage.setItem('hexel.inquiry',on?'kyllä':'ei')}}/>
 <Switch name="compute" title={t('Laskenta','Calculation')} hint={(own?t('Hexell koettelee päättelyä laskemalla ja simuloimalla','Hexell tests the reasoning by calculating and simulating'):t('Hexell laskee lähteiden luvuista asioita, joita lähteet eivät kerro valmiina,','Hexell uses the figures in the sources to calculate things that the sources do not state,'))+t(' ja tarkistaa laskut toisella ohjelmalla. Laskut tehdään tällä koneella.',' and checks the calculations with a second program. They are run on this computer.')+(keys&&!keys.compute?t(' Vaatii Python 3:n, jota ei löytynyt.',' Requires Python 3, which was not found.'):'')} on={sums&&!!keys?.compute} off={!keys?.compute} set={on=>{reckon(on);localStorage.setItem('hexel.compute',on?'kyllä':'ei')}}/></>}
 <Switch name="lab" title={t('Laboratorio','Laboratory')} hint={(create?t('Malli kirjoittaa ohjelmat, jotka vertaavat ehdotusta yksinkertaisempaan vaihtoehtoon ja kokeilevat, mikä sen osa auttaa. Hexell ajaa ne tällä koneella eristettynä, ilman verkkoa ja omia tiedostojasi, ja erillinen tarkastaja arvioi tulokset.','The model writes programs that compare the proposal with a simpler alternative and try which part of it helps. Hexell runs them on this computer in isolation, without the network or your own files, and a separate reviewer assesses the results.'):t('Malli suunnittelee kokeita ja kirjoittaa niihin ohjelmat: simulaatioita, tilastotestejä, koneoppimista tai uuden menetelmän vertailua vanhaan. Hexell ajaa ne tällä koneella eristettynä, ilman verkkoa ja omia tiedostojasi, ja erillinen tarkastaja arvioi tulokset.','The model designs experiments and writes programs for them: simulations, statistical tests, machine learning or comparing a new method with an old one. Hexell runs them on this computer in isolation, without the network or your own files, and a separate reviewer assesses the results.'))+(keys&&!keys.compute?t(' Vaatii Python 3:n, jota ei löytynyt.',' Requires Python 3, which was not found.'):'')} on={bench[slot]&&!!keys?.compute} off={!keys?.compute} set={on=>{equip({...bench,[slot]:on});localStorage.setItem('hexel.lab'+slot,on?'kyllä':'ei')}}/>
 <Switch name="pictures" title={t('Havainnekuvat','Illustrations')} hint={keys&&!keys.pictures?t('Kuvamalli piirtää raporttiin selittäviä kuvia. Tarvitsee OpenRouter-avaimen, jonka voit lisätä asetuksissa.','The image model draws explanatory pictures for the report. Needs an OpenRouter key, which you can add in the settings.'):t('Kuvamalli piirtää raporttiin selittäviä kuvia. ','The image model draws explanatory pictures for the report. ')+usd(config.pictures.price/1e6)+t(' kuvalta.',' per picture.')} on={art} off={!keys?.pictures} set={sketch}/>
 {art&&<div className="amount">{t('Kuvia','Pictures:')} {amount}</div>}
 {create?<>{!search&&<p role="status" className="note"><b>{t('Uutuutta ei tarkisteta.','The novelty is not checked.')}</b> {own?t('Ilman lähteitä malli kehittää ehdotuksen omasta tiedostaan, eikä Hexell voi tarkistaa, onko idea jo julkaistu.','Without sources the model develops the proposal from its own knowledge, and Hexell cannot check whether the idea has already been published.'):t('Hexell lukee vain antamasi sivut, joten se ei voi tarkistaa, onko idea jo julkaistu.','Hexell only reads the pages you gave, so it cannot check whether the idea has already been published.')}</p>}
 {!lab&&<p role="status" className="note"><b>{t('Ehdotusta ei kokeilla.','The proposal is not tried out.')}</b> {t('Ilman laboratoriota raportti kertoo idean ja pseudokoodin, mutta ei sitä, toimiiko se.','Without the laboratory the report gives the idea and the pseudocode, but not whether it works.')}</p>}</>
 :own?<p role="status" className="note"><b>{t('Tutkimus ilman lähteitä.','Research without sources.')}</b> {t('Malli rakentaa vastauksen omasta tiedostaan ja päättelystään: se tekee väitteitä, tarkistaja yrittää kumota ne ja seuraava kierros jatkaa kestäneistä. Verkosta ei haeta mitään, joten tieto voi olla vanhaa tai väärin muistettua.','The model builds the answer from its own knowledge and reasoning: it makes claims, a checker tries to refute them, and the next round continues from those that held. Nothing is fetched from the web, so the information may be old or misremembered.')}</p>:!search?<p role="status" className="note">{t('Hexell lukee vain antamasi sivut eikä etsi lisää.','Hexell only reads the pages you gave and does not search for more.')}</p>:!web&&<p role="status" className="note">{t('Ilman verkkohakua Hexell ei löydä uutisia, viranomaisten sivuja eikä aiheen omaa sivustoa.','Without web search Hexell does not find news, pages of authorities or the topic\'s own site.')}</p>}</fieldset>}
 <section className="options" aria-labelledby="options-title"><h2 id="options-title">{t('Asetukset','Options')}</h2><div className="chips">
 <button type="button" className="chip" title={t('Vaihda malli asetuksissa','Change the model in the settings')} onClick={settings}>{t('Malli','Model')} <b>{config.model||t('Valitse','Choose')}</b></button>
 <div className="chip"><label htmlFor="report-lang">{t('Raportin kieli','Language of the report')}</label>
<select id="report-lang" name="report-lang" value={report} onChange={e=>{const v=e.target.value as Lang;speakIn(v);localStorage.setItem('hexel.report-lang',v)}}>{(Object.keys(languages) as Lang[]).map(l=><option key={l} value={l} lang={l}>{languages[l]}</option>)}</select></div>
 {search&&!free&&<label className="chip"><input type="checkbox" name="science" checked={papers} onChange={e=>{study(e.target.checked);localStorage.setItem('hexel.science',e.target.checked?'kyllä':'ei')}}/><b>{t('Avoimet tietokannat','Open databases')}</b></label>}
 {!free&&<div className="chip"><label><input type="checkbox" name="pictures" disabled={!keys?.pictures} checked={art} onChange={e=>sketch(e.target.checked)}/><b>{t('Havainnekuvat','Illustrations')}</b></label>{art&&amount}</div>}
 <div className="chip" role="group" aria-label={t('Valmiista raportista tehdään myös','Also make from the finished report')}><span>{t('Tiedostot','Files')}</span>{([['pdf','PDF'],['docx','Word']] as const).map(([f,name])=><label key={f}><input type="checkbox" name={f} disabled={!folder} checked={files.includes(f)} onChange={e=>{const next=e.target.checked?[...files,f]:files.filter(v=>v!==f);pickFiles(next);localStorage.setItem('hexel.files',next.join(','))}}/><b>{name}</b></label>)}</div>
 <button type="button" className="chip" onClick={folderPick}>{t('Kansio','Folder')} <b>{base??t('Valitse','Choose')}</b></button>
 {(!isLocal(config)||searchPrice(config)>0)&&<div className="chip"><label htmlFor="limit">{t('Kuluraja','Spending limit')}</label><input id="limit" name="limit" type="number" min="0.01" step="0.01" disabled={unlimited} value={limit} placeholder={suggested} onChange={e=>setLimit(e.target.value)} required={!suggested&&!unlimited}/> USD</div>}
 </div>
 <ul className="hints">
 {!free&&keys&&!keys.pictures&&<li>{t('Havainnekuvat: tarvitsee OpenRouter-avaimen.','Illustrations: needs an OpenRouter key.')} <button type="button" className="link" onClick={settings}>{t('Lisää se asetuksissa','Add it in the settings')}</button></li>}
 <li>{folder?<>{t('Tiedostot tallentuvat kansioon','Files are saved in the folder')} {folder+'\\Hexell Research'}. <button type="button" className="link" onClick={()=>invoke('workspace_open',{id:null}).catch(e=>show(told(e)))}>{t('Avaa','Open')}</button></>:t('Kansiota ei ole valittu. Raportti näkyy sovelluksessa, ja voit tallentaa sen valmiina PDF- tai Word-tiedostoksi.','No folder is chosen. The report is shown in the app, and you can save it as a PDF or Word file when it is finished.')}</li>
 {(!isLocal(config)||searchPrice(config)>0)&&<li>{cost===null?t('Hinta-arvio näkyy, kun malli on valittu.','The estimate is shown when a model has been chosen.'):digest&&!links.length?t('Hinta-arvio näkyy, kun lisäät sivut.','The estimate is shown when you add pages.'):<>{t('Arvioitu kulu noin ','Estimated cost about ')+usd(cost)}. {t('Kuluraja pysäyttää ','The spending limit stops ')+(create?t('kehittämisen','the development'):own?t('päättelyn','the reasoning'):t('lähteiden keruun','the collecting of sources'))+t(' ja jättää rahaa raportin kirjoittamiseen.',' and leaves money for writing the report.')+(alwaysThinks(specs[rolesOf(config).researcher])?t(' Malli harkitsee jokaisessa vaiheessa, ja se on arviossa mukana.',' The model reasons at every step, and the estimate includes it.'):'')}</>}</li>}
 </ul>
 {isFree(config)&&<FreeNote config={config}/>}
 <details><summary>{t('Lisää vaihtoehtoja','More options')}</summary>
 <label className="check"><input type="checkbox" checked={unlimited} onChange={e=>toggle(e.target.checked)}/> {t('Ei kulurajaa. Kulut voivat kasvaa rajatta.','No spending limit. The costs can grow without limit.')}</label></details></section>
 <div className="start-bar">
 {msg&&<p role="alert" className="alert">{msg}</p>}
 <label className="consent"><input type="checkbox" required name="consent" checked={consent} onChange={e=>agree(e.target.checked?scope.join('|'):'')}/><span>{(own?t('Kysymyksen saa lähettää palvelulle ','The question may be sent to the service ')+service:search?t('Kysymys ja lähteiden tekstit saa lähettää palvelulle ','The question and the texts of the sources may be sent to the service ')+service+t(' ja hakusanat ',' and the search terms to ')+asked:(digest?t('Toive','The request'):t('Kysymys','The question'))+t(' ja sivujen tekstit saa lähettää palvelulle ',' and the texts of the pages may be sent to the service ')+service)+'.'+(uses.includes('retractions')?t(' Luettujen julkaisujen tunnisteet saa tarkistaa Crossrefistä.',' The identifiers of the publications that were read may be checked in Crossref.'):'')}{art&&t(' Kuvien piirto-ohjeet saa lähettää OpenRouterin kautta kuvamallille ',' The drawing instructions of the pictures may be sent through OpenRouter to the image model ')+config.pictures.model+'.'}{isFree(config)&&t(' Ilmaisen mallin tarjoaja voi tallentaa lähetetyt tekstit ja käyttää niitä koulutukseen.',' The provider of the free model may store the texts sent to it and use them for training.')}</span></label>
 <button className="primary" disabled={busy||(digest?!links.length:!goal.trim())}>{digest?t('Aloita kirjoitus','Start writing'):mode==='analyysi'?t('Aloita analyysi','Start the analysis'):create?t('Aloita keksiminen','Start inventing'):t('Aloita tutkimus','Start the study')}</button>
 </div>
 </form></>
}
