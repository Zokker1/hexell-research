import {Compose} from './Compose'
import {Settings} from './Settings'
import {Zoom} from './Zoom'
import {timeOf,working} from './time'
import {Cost,Library,Meters,Notes,Progress,Proposals,Reading,Sources,Trials,useLibrary} from './Report'
import {Config,loadConfig} from './config'
import {Lang,lang,locale,speak,t,told} from './lang'
import {createRoot} from 'react-dom/client'
import {useEffect,useRef,useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import './style.css'
import {Icon} from './Icon'
import mark from '../brand/mark.svg'
import {merge} from './events.mjs'

type Run={objective:string,report:string,phase:string,rev:number,observed_at:number,restart?:boolean,finish_by:number|null,reason:string,questions?:string[],facts?:Record<string,string>}
type Row=[number,Run]
type Tab='tutkimus'|'ehdotukset'|'muistiinpanot'|'lahteet'|'kokeet'|'tapahtumat'

const labels:Record<string,string>={running:t('Tutkii','Researching'),paused:t('Tauolla','Paused'),finalizing:t('Viimeistelee','Finishing'),completed:t('Valmis','Completed'),partial:t('Osittain valmis','Partly completed'),stopped:t('Pysäytetty','Stopped'),reviewing:t('Tarkistaa','Checking'),waiting:t('Odottaa','Waiting')}
const icons:Record<string,string>={running:'●',paused:'⏸',finalizing:'◷',completed:'✓',partial:'◒',stopped:'■',reviewing:'◎',waiting:'…'}
const EVENT_PAGE=25
const other:Lang=lang==='fi'?'en':'fi'

function initialTheme():'light'|'dark'{
 try{
  const saved=localStorage.getItem('hexel-theme')
  if(saved==='dark'||saved==='light')return saved
 }catch{}
 return window.matchMedia?.('(prefers-color-scheme: dark)').matches?'dark':'light'
}

/** The question of the study as the title. The beginning of a long question is shown, and the rest can be opened with a button. */
function Question({text}:{text:string}){
 const title=useRef<HTMLHeadingElement>(null),[open,set]=useState(false),[long,mark]=useState(false)
 useEffect(()=>{
  const h=title.current
  if(!h||open)return
  // The number of lines depends on the width of the window, so the need for the button is measured from the rendered title.
  const measure=()=>mark(h.scrollHeight>h.clientHeight+2),watch=new ResizeObserver(measure)
  measure();watch.observe(h)
  return()=>watch.disconnect()
 },[text,open])
 return <div className={'question'+(open?' open':'')}><h1 ref={title}>{text}</h1>
 {(long||open)&&<button type="button" className="quiet" aria-expanded={open} onClick={()=>set(!open)}>{open?t('Näytä vähemmän','Show less'):t('Näytä koko kysymys','Show the whole question')}</button>}</div>
}
function WebRun({id,seq,tab,lib,config,ended,bar,spent,write}:{id:string,seq:number,tab:Tab,lib?:Library,config:Config,ended:boolean,bar:HTMLElement|null,spent:(cost:Cost)=>void,write:()=>void}){
 return <>{tab==='tutkimus'&&<Reading id={id} seq={seq} config={config} ended={ended} lib={lib} bar={bar} spent={spent} write={write}/>}
 {tab==='muistiinpanot'&&(lib?<Notes lib={lib}/>:<article><p>{t('Luetaan…','Loading…')}</p></article>)}
 {tab==='ehdotukset'&&lib?.ideas&&<Proposals made={lib.ideas}/>}
 {tab==='kokeet'&&(lib?<Trials lib={lib}/>:<article><p>{t('Luetaan…','Loading…')}</p></article>)}
 {tab==='lahteet'&&(lib?<Sources lib={lib}/>:<article><p>{t('Luetaan…','Loading…')}</p></article>)}</>
}

function App(){
 const [theme,setTheme]=useState<'light'|'dark'>(initialTheme)
 const [version,setVersion]=useState(''),[id,select]=useState(''),[items,setItems]=useState<[string,Run][]>([]),[rows,setRows]=useState<Row[]>([]),[input,setInput]=useState(''),[error,fail]=useState(''),[seconds,set]=useState(300)
 const [query,setQuery]=useState(''),[tab,setTab]=useState<Tab>('tutkimus')
 const [eventPage,setEventPage]=useState(0),[phaseFilter,setPhaseFilter]=useState('all')
 const [page,turn]=useState<'uusi'|'asetukset'>('uusi'),[config,configure]=useState(loadConfig),[bar,dock]=useState<HTMLElement|null>(null),[cost,charge]=useState<Cost>()
 const web=id.startsWith('web-')
 const run=rows.at(-1)?.[1]
 const lib=useLibrary(web?id:'',rows.at(-1)?.[0]??0)

 useEffect(()=>{
  document.documentElement.setAttribute('data-theme',theme)
  try{localStorage.setItem('hexel-theme',theme)}catch{}
 },[theme])

 const load=async()=>{const ids=await invoke<string[]>('run_list');setItems(await Promise.all(ids.map(async key=>[key,await invoke<Run>('run_snapshot',{id:key})] as [string,Run])))}
 // A new view always starts from the top.
 useEffect(()=>{scrollTo(0,0)},[id,page])
 useEffect(()=>{invoke<{version:string}>('app_info').then(v=>setVersion(v.version)).catch(e=>fail(told(e)));load().catch(e=>fail(told(e)))},[])
 useEffect(()=>{
 if(!id)return
 let alive=true, state:Row[]=[]
 async function refresh(){try{
  // Fetch in 100-row backend pages until caught up (no cap on total run length).
  let batch:Row[]=[]
  do{
   batch=await invoke<Row[]>('run_events',{id,after:state.at(-1)?.[0]??0})
   if(!alive)return
   if(batch.length){state=merge(state,batch);setRows(state)}
  }while(alive&&batch.length===100)
  await load()
 }catch(e){if(alive)fail(told(e))}}
 refresh();const t=setInterval(refresh,700);return()=>{alive=false;clearInterval(t)}
 },[id])

 function visit(p:'uusi'|'asetukset'){turn(p);open('')}
 /** Permanent deletion asks for a confirmation. Background work is still writing to a running study, so it is stopped first (D54). */
 async function remove(key:string,r:Run){
 if(!confirm(t('Poistetaanko tutkimus pysyvästi?','Delete the study permanently?')+'\n\n'+(r.objective.length>200?r.objective.slice(0,200).trimEnd()+'…':r.objective)+'\n\n'+t('Raportti, muistiinpanot ja lähteet poistuvat sovelluksesta, eikä niitä voi palauttaa. Työkansioon tallennetut tiedostot säilyvät.','The report, notes and sources are removed from the app and cannot be restored. Files saved in the work folder are kept.')))return
 try{fail('');if(key===id)open('');await invoke('run_delete',{id:key,confirmation:key});setItems(v=>v.filter(([k])=>k!==key));await load()}catch(e){fail(told(e))}
 }
 function open(next:string){if(id===next)return;if(next.startsWith('web-'))set(600);setRows([]);select(next);fail('');setInput('');setTab('tutkimus');setEventPage(0);setPhaseFilter('all')}
 async function action(kind:string,payload:object={}){
 try{fail('')
 if(web&&['resume','steer'].includes(kind)&&!confirm(t('Jatketaanko verkkotutkimusta? Uusi pyyntö voi aiheuttaa uuden veloituksen, vaikka edellisen hinta olisi vielä epäselvä.','Continue the web research? A new request may cause a new charge even if the price of the previous one is still unclear.')))return
 const key=crypto.randomUUID()
 if(kind==='new'){await invoke('run_create',{id:key,objective:t('Kävijämäärän tarkistus','Checking a visitor count'),lang});open(key)}
 else{await invoke('run_command',{id,key,action:{kind,...payload}});setInput('')}
 }catch(e){fail(told(e))}
 }

 /** A study finished before the experiments is left incomplete, so a warning is given. The state is asked at the very moment of the press. */
 async function finish(){
 const early=web?(await invoke<Library>('library_get',{id}).catch(()=>lib))?.early:null
 const lost=early==='ehdotus'?t('Ehdotus ei ole vielä valmis. Jos viimeistelet nyt, raportista puuttuvat ehdotus ja kokeet. Viimeistelläänkö silti?','The proposal is not ready yet. If you finish now, the report will lack the proposal and the experiments. Finish anyway?'):early==='kokeet'?t('Kokeita ei ole vielä tehty. Jos viimeistelet nyt, raportti kirjoitetaan ilman koetuloksia. Viimeistelläänkö silti?','The experiments have not been made yet. If you finish now, the report is written without experiment results. Finish anyway?'):''
 if(!lost||confirm(lost))await action('finish',{within_s:seconds})
 }

 /** An unfinished report is written to the end from the saved material. */
 async function write(){
 if(confirm(t('Kirjoitetaanko raportti loppuun? Hexell kirjoittaa puuttuvat osat ja piirtää tutkimukseen valitut kuvat jo kerätystä tiedosta. Uutta tietoa ei haeta. Mallien käyttö voi maksaa, ja tutkimuksen kuluraja pysyy voimassa.','Write the rest of the report? Hexell writes the missing parts and draws the pictures chosen for the study from the information already collected. No new information is searched for. Using the models may cost money, and the spending limit of the study stays in force.')))await action('compose')
 }

 const filteredItems=items.filter(([k,r])=>{
  const q=query.trim().toLowerCase()
  return !q||r.objective.toLowerCase().includes(q)||k.toLowerCase().includes(q)||(labels[r.phase]??'').toLowerCase().includes(q)
 })
 const filteredEvents=phaseFilter==='all'?rows:rows.filter(([,r])=>r.phase===phaseFilter)
 const pageCount=Math.max(1,Math.ceil(filteredEvents.length/EVENT_PAGE))
 const safePage=Math.min(eventPage,pageCount-1)
 const pageStart=safePage*EVENT_PAGE
 const visibleEvents=filteredEvents.slice(pageStart,pageStart+EVENT_PAGE)
 // The clock advances because the library is read again at intervals of less than a second.
 const time=timeOf(rows,Date.now()/1000)
 const ended=run?.phase==='completed'||run?.phase==='partial'
 // The unfinished ones are at the top because they are returned to most often.
 const unfinished=(r:Run)=>!['completed','partial','stopped'].includes(r.phase)
 const groups=[[t('Kesken','In progress'),filteredItems.filter(([,r])=>unfinished(r))],[t('Valmiit','Finished'),filteredItems.filter(([,r])=>!unfinished(r))]] as const
 const active=run&&['running','paused','waiting','reviewing'].includes(run.phase)

 return <><aside aria-label={t('Tutkimuskirjasto','Research library')}>
 <div className="brand"><img alt="" src={mark}/>Hexell Research</div>
 <button className={'nav'+(!id&&page==='uusi'?' current':'')} aria-current={!id&&page==='uusi'?'page':undefined} onClick={()=>visit('uusi')}>{t('+ Uusi tutkimus','+ New study')}</button>
 <div className="side-search"><Icon name="search" size={16}/><input type="search" aria-label={t('Hae kirjastosta','Search the library')} placeholder={t('Hae kirjastosta…','Search the library…')} value={query} onChange={e=>setQuery(e.target.value)}/></div>
 <div className="run-list">
 <h2 className="side-title">{t('Kirjasto','Library')}</h2>
 {!items.length&&<p>{t('Ei vielä tutkimuksia','No studies yet')}</p>}
 {groups.map(([title,list])=>list.length>0&&<section key={title} aria-label={title}><h3 className="side-group">{title}</h3>
 {list.map(([key,r])=><div key={key} className="run-row" data-phase={r.phase} role="group" aria-label={r.objective}>
  <button className={'run-item '+(key===id?'selected':'')} aria-current={key===id?'page':undefined} title={r.objective} onClick={()=>open(key)}>
  <span className="run-name">{r.objective}</span><small className="phase">{labels[r.phase]??r.phase}{key.startsWith('web-')?'':t(' · demo',' · demo')}</small>
  </button>
  <button type="button" className="run-delete" aria-label={t('Poista tutkimus','Delete the study')} title={working(r.phase)?t('Pidä tauko tai lopeta tutkimus ennen poistamista','Pause or stop the study before deleting it'):t('Poista tutkimus','Delete the study')} disabled={working(r.phase)} onClick={()=>remove(key,r)}>
  <Icon name="trash" size={16}/>
  </button>
 </div>)}</section>)}
 </div>
 <div className="sidebar-foot">
  <button type="button" onClick={()=>setTheme(t=>t==='light'?'dark':'light')}><Icon name={theme==='light'?'moon':'sun'}/>{theme==='light'?t('Tumma teema','Dark theme'):t('Vaalea teema','Light theme')}</button>
  <button type="button" lang={other} onClick={()=>speak(other)}><Icon name="globe"/>{other==='en'?'In English':'Suomeksi'}</button>
  <button type="button" className={!id&&page==='asetukset'?'current':''} aria-current={!id&&page==='asetukset'?'page':undefined} onClick={()=>visit('asetukset')}><Icon name="sliders"/>{t('Asetukset','Settings')}</button>
  <small>{t('Paikallinen tila: tutkimukset ovat vain tällä koneella','Local mode: your studies are only on this computer')}</small>
  {version&&<small>{t('Versio','Version')} {version}</small>}
 </div>
 </aside>
 <main><div className={'workspace-inner '+(id?'study':page)}>
 {error&&<p role="alert" className="alert">{error}</p>}
 {!id?(page==='asetukset'?<Settings config={config} change={configure} demo={()=>action('new')}/>:<Compose config={config} open={open} settings={()=>turn('asetukset')}/>):run&&<>
 <header className="study-head"><div className="title-row"><Question key={id} text={run.objective}/><div className="study-actions" ref={dock}/></div>
 <div className="facts"> <p role="status" className="status-line"><span aria-hidden="true">{icons[run.phase]??''}</span> {!web?'DEMO':lib?.unsourced?t('ILMAN LÄHTEITÄ','WITHOUT SOURCES'):t('VERKKO','WEB')} · {labels[run.phase]??run.phase}{run.finish_by?' · '+new Date(run.finish_by*1000).toLocaleTimeString(locale):''}</p>
 {web&&<p className="now" aria-live="polite">{run.reason}</p>}
 {ended&&lib?.deep&&<Progress lib={lib} time={time}/>}</div>
 <nav className="tabs" role="tablist" aria-label={t('Tutkimuksen näkymät','Views of the study')}>
  {([['tutkimus',t('Raportti','Report')],...(web?[...(lib?.ideas?.ideas.length?[['ehdotukset',t('Ehdotukset','Proposals')+` (${lib.ideas.ideas.length})`]]:[]),['muistiinpanot',t('Muistiinpanot','Notes')],...(lib?.unsourced?[]:[['lahteet',t('Lähteet','Sources')]]),...(lib?.trials?.length?[['kokeet',t('Kokeet','Experiments')+` (${lib.trials.length})`]]:[])]:[]),['tapahtumat',t('Tapahtumat','Events')+` (${rows.length})`]] as [Tab,string][]).map(([k,lbl])=><button key={k} type="button" role="tab" aria-selected={tab===k} onClick={()=>setTab(k)}>{lbl}</button>)}
 </nav></header>

 <div className={web&&lib?.deep&&!ended?'study-grid':undefined}><div className="study-main">
 {web&&<WebRun key={id} id={id} seq={rows.at(-1)![0]} tab={tab} lib={lib} config={config} ended={ended} bar={bar} spent={charge} write={write}/>}
 {tab==='tutkimus'&&<>
 {!web&&<><article><b>{t('Väliraportti','Interim report')}</b><pre>{run.report}</pre><small>{run.reason}</small></article>
 <p>{t('Simuloitu aineisto · Ei malliyhteyttä · 0 €','Simulated material · No model connection · €0')}</p><button onClick={()=>navigator.clipboard.writeText(run.report).catch(()=>fail(t('Kopiointi epäonnistui','Copying failed')))}>{t('Kopioi väliraportti','Copy the interim report')}</button></>}
 </>}

 {tab==='tapahtumat'&&<article><h3>{t('Tapahtumat','Events')}</h3>
 <div className="event-toolbar">
  <span className="nums">{t('Näytetään','Showing')} {filteredEvents.length?pageStart+1:0}–{Math.min(pageStart+EVENT_PAGE,filteredEvents.length)} / {filteredEvents.length}</span>
  <select aria-label={t('Suodata tilan mukaan','Filter by status')} value={phaseFilter} onChange={e=>{setPhaseFilter(e.target.value);setEventPage(0)}}>
   <option value="all">{t('Kaikki tilat','All statuses')}</option>
   {Object.entries(labels).map(([k,v])=><option key={k} value={k}>{v}</option>)}
  </select>
 </div>
 <ul className="event-list">
  {visibleEvents.map(([n,r])=><li key={n}>{n} · {icons[r.phase]??''} {labels[r.phase]??r.phase} · {r.reason||r.report.split('\n').at(-1)}</li>)}
 </ul>
 <div className="event-toolbar">
  <button type="button" disabled={safePage===0} onClick={()=>setEventPage(p=>Math.max(0,p-1))}>{t('Edellinen sivu','Previous page')}</button>
  <span className="nums">{t('Sivu','Page')} {safePage+1} / {pageCount}</span>
  <button type="button" disabled={safePage>=pageCount-1} onClick={()=>setEventPage(p=>Math.min(pageCount-1,p+1))}>{t('Seuraava sivu','Next page')}</button>
  <button type="button" disabled={safePage>=pageCount-1} onClick={()=>setEventPage(pageCount-1)}>{t('Viimeisimmät','Latest')}</button>
 </div></article>}

 </div>
 {web&&lib?.deep&&!ended&&<section className="rail" aria-label={t('Eteneminen','Progress')}><Meters lib={lib} cost={cost?.id===id?cost:undefined} time={time}/></section>}
 </div>

 {(active||run.phase==='finalizing')&&<div className="dock-bar">
 {active&&tab==='tutkimus'&&<form className="steer-form" onSubmit={e=>{e.preventDefault();if(input.trim())action('steer',{text:input,retain:[]})}}><input aria-label={t('Uusi rajaus','New scope')} placeholder={web?t('Tarkenna kysymystä. Sopivat ','Refine the question. Matching ')+(lib?.unsourced?t('väitteet','claims'):t('muistiinpanot','notes'))+t(' säilyvät.',' are kept.'):t('Muuta demon otsikkoa ja aloita aineisto uudelleen','Change the title of the demo and start the material again')} value={input} onChange={e=>setInput(e.target.value)}/><button>{t('Lähetä','Send')}</button></form>}
 {(active||run.phase==='finalizing')&&<footer className="controls">
 {active&&(run.phase==='paused'?<button onClick={()=>action('resume')}>{t('Jatka','Continue')}</button>:<button onClick={()=>action('pause')}>{t('Tauko','Pause')}</button>)}
 <button className="danger" onClick={()=>action('stop')}>{t('Lopeta heti','Stop now')}</button>
 <select aria-label={t('Viimeistelyaika','Time for finishing')} value={seconds} onChange={e=>set(+e.target.value)}>{[300,600,900,0].map(v=><option key={v} value={v}>{v?v/60+t(' min yhteenvedolle',' min for the summary'):t('Heti ilman yhteenvetoa','At once, without a summary')}</option>)}</select>
 <button className="primary" onClick={finish}>{t('Viimeistele','Finish')}</button></footer>}
 </div>}
 </>}
 </div></main></>
}
createRoot(document.getElementById('root')!).render(<><App/><Zoom/></>)
