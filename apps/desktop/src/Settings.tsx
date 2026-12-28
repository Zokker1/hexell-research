import {useEffect,useRef,useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {locale,t,told} from './lang'
import {catalog,Config,Engine,engines,searchPrice,short,isFree,isFreeModel,isLocal,profileOf,providers,roleNames,rolesOf,Route,saveConfig,Spec,usd} from './config'

type Tool={name:string,label:string,status:string,network_domains:string[],status_reason:string,limitations:string}
type Cap={id:string,label:string,status?:string,version?:string|null,purpose?:string,reason:string,default_enabled?:boolean}
const statuses:Record<string,string>={configured:t('Määritetty','Configured'),installed:t('Asennettu','Installed'),tested:t('Testattu','Tested'),unavailable:t('Ei käytettävissä','Not available')}
function Listing({title,command,note}:{title:string,command:string,note:string}){
 const [items,set]=useState<(Tool&Cap)[]>([]),[err,fail]=useState('')
 useEffect(()=>{invoke<(Tool&Cap)[]>(command).then(set).catch(e=>fail(told(e)))},[command])
 return <details><summary>{title} ({items.length})</summary><p>{note}</p>{err&&<p role="alert">{err}</p>}
 <ul>{items.map(v=><li key={v.name??v.id}><b>{told(v.label)}</b> · {v.default_enabled===false?t('Pois päältä','Off'):statuses[v.status??'']??v.status}{v.version?' · v'+v.version:''}<br/><small>{[v.purpose,v.status_reason??v.reason,v.limitations].filter(Boolean).map(told).join(' · ')}</small></li>)}</ul></details>
}
/** The price of a free model is in the information and the limits. They are told before the start, not only in the report. */
export function FreeNote({config}:{config:Config}){
 const [day,count]=useState<{used:number,limit:number}|null>(null)
 useEffect(()=>{let on=true;count(null);invoke<{used:number,limit:number}|null>('free_quota',{profile:profileOf(config)}).then(v=>{if(on)count(v)}).catch(()=>{});return()=>{on=false}},[config.provider,config.route,config.model])
 return <p className="pending">{t('Ilmainen malli: tarjoaja voi tallentaa lähetetyt tekstit ja käyttää niitä koulutukseen. Älä käytä sitä henkilökohtaisiin tai luottamuksellisiin asioihin.','Free model: the provider may store the texts sent to it and use them for training. Do not use it for personal or confidential matters.')} {t('Pyyntöjä voi tehdä 20 minuutissa','You can make 20 requests per minute')}{day?t(', ja tänään jäljellä on ',', and today ')+Math.max(0,day.limit-day.used).toLocaleString(locale)+t(' / ',' of ')+day.limit.toLocaleString(locale)+t('',' are left'):t(' ja päivässä 50, tai 1\u00a0000, jos olet ostanut OpenRouterin saldoa vähintään 10 dollarilla',' and 50 per day, or 1,000 if you have bought at least 10 dollars of OpenRouter credit')}. {t('Ruuhkassa Hexell odottaa, joten tutkimus voi kestää tavallista kauemmin.','When the model is overloaded, Hexell waits, so a study can take longer than usual.')}</p>
}
function SecretField({label,saved,shared,save,remove}:{label:string,saved:boolean,shared?:string,save:(v:string)=>Promise<void>,remove:()=>Promise<void>}){
 const [value,set]=useState(''),[msg,show]=useState('')
 const act=async(f:()=>Promise<void>,ok:string)=>{try{await f();set('');show(ok)}catch(e){show(told(e))}}
 return <div className="secret"><label>{label} <span className={saved||shared?'ok':'missing'}>{saved?t('✓ Tallennettu','✓ Saved'):shared?'✓ '+shared:t('Puuttuu','Missing')}</span>
 <input type="password" autoComplete="off" aria-label={label} placeholder={saved?t('Korvaa avain liittämällä uusi','Paste a new key to replace the saved one'):t('Liitä avain tähän','Paste the key here')} value={value} onChange={e=>set(e.target.value)}/></label>
 <button type="button" disabled={!value.trim()} onClick={()=>act(()=>save(value.trim()),t('Avain tallennettu Windowsin suojattuun säilöön.','The key was saved in the protected store of Windows.'))}>{t('Tallenna avain','Save the key')}</button>
 {saved&&<button type="button" onClick={()=>confirm(t('Poistetaanko ','Remove ')+label+'?')&&act(remove,t('Avain poistettu.','The key was removed.'))}>{t('Poista','Remove')}</button>}
 <p role="status">{msg}</p></div>
}
export function Settings({config,change,demo}:{config:Config,change:(c:Config)=>void,demo:()=>void}){
 const [models,setModels]=useState<Spec[]>([]),[note,tell]=useState(''),[keys,setKeys]=useState({model:false,own:false,brave:false,tavily:false,pictures:false}),[routes,offer]=useState<Route[]>([]),[drawer,name]=useState(config.pictures.model),[tag,price]=useState(''),[endpoint,at]=useState('')
 // Of the couple of hundred models of OpenRouter only the free ones can be shown. The chosen model stays visible even if it is a paid one.
 const [freeOnly,narrow]=useState(()=>localStorage.getItem('hexel.freeOnly')==='1')
 const free=models.filter(m=>isFreeModel(m.model)),shown=config.provider==='openrouter'&&freeOnly?free:models
 const choices=(current:string)=>[...(current&&!shown.some(m=>m.model===current)?[current]:[]),...shown.map(m=>m.model)]
 // The price and the list of models arrive at different times. Each updates the latest setting, not an old copy.
 const latest=useRef(config);latest.current=config
 const update=(part:Partial<Config>)=>{const next={...latest.current,...part};latest.current=next;saveConfig(next);change(next)}
 const status=()=>invoke<{model:boolean,own:boolean,brave:boolean,tavily:boolean,pictures:boolean}>('key_status',{profile:profileOf(config)}).then(setKeys).catch(e=>tell(told(e)))
 useEffect(()=>{status()},[config.provider,config.address,config.route])
 async function refresh(){
  // A slow response of the previous service must not replace the list of the new service.
  const old=()=>latest.current.provider!==config.provider
  if(config.provider==='custom'){setModels([]);tell(t('Tämän palvelun rajoja ei voi hakea. Täytä ne kohdassa Lisäasetukset.','The limits of this service cannot be fetched. Fill them in under Advanced settings.'));return}
  tell(t('Haetaan malleja…','Fetching models…'))
  try{const list=await catalog(config,config.model||null);if(old())return;setModels(list);tell(list.length?'':t('Palvelu ei palauttanut yhtään mallia.','The service did not return any models.'))}
  catch(e){if(old())return;setModels([]);tell(t('Mallilistaa ei saatu: ','The list of models could not be fetched: ')+told(e))}
 }
 useEffect(()=>{refresh()},[config.provider,keys.model])
 useEffect(()=>{at('');if(config.model)invoke<{endpoint:string}>('adapter_info',{profile:profileOf(config),model:config.model}).then(x=>at(x.endpoint)).catch(()=>{})},[config.provider,config.address,config.route,config.model])
 // OpenRouter's backend provider belongs to the model: the only alternative fills in by itself, from several the user chooses.
 useEffect(()=>{
  offer([])
  const model=config.model
  if(config.provider!=='openrouter'||!model.includes('/'))return
  const wait=setTimeout(()=>invoke<Route[]>('model_routes',{model}).then(list=>{
   const now=latest.current
   if(now.provider!=='openrouter'||now.model!==model)return
   offer(list)
   if(list.length&&!list.some(r=>r.slug===now.route.split('/')[0]))update({route:list.length===1?list[0].slug:''})
  }).catch(()=>{}),300)
  return()=>clearTimeout(wait)
 },[config.provider,config.model])
 // The chosen model brings its limits and prices with it. A value given by hand is kept until the list of models knows the model.
 useEffect(()=>{
  const found=Object.values(rolesOf(config)).flatMap(m=>models.filter(s=>s.model===m))
  if(found.some(s=>JSON.stringify(config.specs[s.model])!==JSON.stringify(s)))update({specs:{...config.specs,...Object.fromEntries(found.map(s=>[s.model,s]))}})
 },[models,config.model,config.roles])
 // The price of a picture comes from the service. A price given by hand stays in force if the service does not tell the price per picture.
 async function quote(model:string){
  if(model!==latest.current.pictures.model)update({pictures:{model,price:0}})
  price(t('Haetaan hintaa…','Fetching the price…'))
  try{
   const now=await invoke<number|null>('picture_price',{model})
   if(model!==latest.current.pictures.model)return
   if(now)update({pictures:{model,price:now}})
   price(now?t('Hinta haettu OpenRouterista.','The price was fetched from OpenRouter.'):t('OpenRouter ei kerro tämän mallin hintaa kuvaa kohden. Anna itse enimmäishinta.','OpenRouter does not state the price of this model per picture. Enter a maximum price yourself.'))
  }catch(e){price(t('Hintaa ei saatu: ','The price could not be fetched: ')+told(e))}
 }
 useEffect(()=>{quote(config.pictures.model)},[])
 const spec=config.specs[config.model]
 const manual=(field:'context'|'max_output'|'input'|'output',v:number)=>update({specs:{...config.specs,[config.model]:{...(spec??{model:config.model,context:0,max_output:0,input:0,output:0}),[field]:v,source:'Käsin annettu'}}})
 const local=isLocal(config)
 return <><h1>{t('Asetukset','Settings')}</h1>
 <article className="settings"><div className="about"><h2>{t('Malli','Model')}</h2><p>{t('Kirjoittaa raportin ja arvioi lähteet.','Writes the report and assesses the sources.')}</p></div><div className="fields">
 <label>{t('Mallipalvelu','Model service')} <select value={config.provider} onChange={e=>update({provider:e.target.value,address:'',route:'',model:e.target.value==='deepseek'?'deepseek-flash':'',roles:{},specs:{}})}>{Object.entries(providers).map(([k,v])=><option key={k} value={k}>{v}</option>)}</select></label>
 {config.provider==='custom'&&<label>{t('Osoite','Address')} <input value={config.address} onChange={e=>update({address:e.target.value.trim()})} placeholder="https://…/v1/chat/completions"/></label>}
 {!local&&<SecretField key={config.provider+config.address+config.route} label={(config.provider==='custom'?t('Palvelun','Service'):providers[config.provider])+t('-avain',' key')} saved={keys.own} shared={config.provider==='openrouter'&&keys.pictures&&!keys.own?t('Käytetään kuville tallennettua avainta','Using the key saved for pictures'):undefined} save={async v=>{await invoke('adapter_key',{profile:profileOf(config),secret:v});await status()}} remove={async()=>{await invoke('adapter_key',{profile:profileOf(config),secret:null});await status()}}/>}
 {config.provider==='openrouter'&&models.length>0&&<label className="check"><input type="checkbox" name="free-only" checked={freeOnly} onChange={e=>{narrow(e.target.checked);localStorage.setItem('hexel.freeOnly',e.target.checked?'1':'0')}}/> {t('Näytä vain ilmaiset mallit','Show only free models')} ({free.length.toLocaleString(locale)}{t(' / ',' of ')}{models.length.toLocaleString(locale)})</label>}
 {models.length?<label>{t('Malli','Model')} <select value={config.model} onChange={e=>update({model:e.target.value,roles:{}})}>{!config.model&&<option value="">{t('Valitse malli','Choose a model')}</option>}{choices(config.model).map(m=><option key={m} value={m}>{m}</option>)}</select></label>
 :<label>{t('Malli','Model')} <input value={config.model} onChange={e=>update({model:e.target.value.trim(),roles:{}})} placeholder={t('Mallin tunniste','Model identifier')}/></label>}
 {config.provider==='openrouter'&&(routes.length>1?<label>{t('Taustapalvelu','Backend provider')} <select value={config.route} onChange={e=>update({route:e.target.value})}>{!routes.some(r=>r.slug===config.route)&&<option value={config.route}>{config.route||t('Valitse taustapalvelu','Choose a backend provider')}</option>}{routes.map(r=><option key={r.slug} value={r.slug}>{r.name}</option>)}</select></label>
 :<label>{t('Taustapalvelu','Backend provider')} <input value={config.route} onChange={e=>update({route:e.target.value.trim()})} placeholder={t('Täyttyy itse, kun valitset mallin','Filled in by itself when you choose a model')}/></label>)}
 {isFree(config)&&<FreeNote config={config}/>}
 {spec?<p className="spec">{t('Rajat ja hinnat tulevat mallista automaattisesti: konteksti','The limits and prices come from the model automatically: context')} {spec.context.toLocaleString(locale)} {t('tokenia','tokens')}{local?t(', ei hintaa',', no price'):!spec.input&&!spec.output?t(', maksuton',', free of charge'):t(', syöte ',', input ')+usd(spec.input/1e6)+t(' ja vastaus ',' and output ')+usd(spec.output/1e6)+t(' miljoonalta tokenilta',' per million tokens')}. <small>{t('Lähde:','Source:')} {told(spec.source)}.</small></p>
 :<p className="pending">{t('Mallin rajoja ei vielä tiedetä.','The limits of the model are not known yet.')} {config.provider==='custom'?t('Täytä ne kohdassa Lisäasetukset.','Fill them in under Advanced settings.'):t('Tallenna avain tai tarkista mallin nimi.','Save a key or check the name of the model.')}</p>}
 {note&&<p role="status">{note} <button type="button" onClick={refresh}>{t('Yritä uudelleen','Try again')}</button></p>}
 </div></article>
 <article className="settings"><div className="about"><h2>{t('Verkkohaku','Web search')}</h2><p>{t('Valitse palvelu, jolla lähteet etsitään verkosta.','Choose the service that searches the web for sources.')} {engines[config.engine].about} {t('Ilman avainta voit käyttää Mukautettu-tilaa ja sen maksuttomia tietokantoja.','Without a key you can use the Custom mode and its free databases.')}</p></div><div className="fields">
 <label>{t('Hakupalvelu','Search service')} <select value={config.engine} onChange={e=>update({engine:e.target.value as Engine})}>{Object.entries(engines).map(([k,v])=><option key={k} value={k}>{v.name}</option>)}</select></label>
 <SecretField key={config.engine} label={short(config.engine)+t('-avain',' key')} saved={keys[config.engine]} save={async v=>{await invoke('search_key',{engine:config.engine,secret:v});await status()}} remove={async()=>{await invoke('search_key',{engine:config.engine,secret:null});await status()}}/></div></article>
 <article className="settings"><div className="about"><h2>{t('Kuvat','Pictures')}</h2><p>{t('Kuvamalli piirtää raporttiin havainnekuvia, esimerkiksi miten neuroverkko toimii. Kuvat tehdään OpenRouterin kautta. Avaimen saa osoitteesta openrouter.ai/keys.','The image model draws illustrations for the report, for example how a neural network works. The pictures are made through OpenRouter. You can get a key at openrouter.ai/keys.')}</p></div><div className="fields">
 <SecretField label={t('OpenRouter-avain kuville','OpenRouter key for pictures')} saved={keys.pictures} save={async v=>{await invoke('picture_key',{secret:v});await status()}} remove={async()=>{await invoke('picture_key',{secret:null});await status()}}/>
 <label>{t('Kuvamalli','Image model')} <input value={drawer} onChange={e=>name(e.target.value.trim())} onBlur={()=>{if(drawer&&drawer!==config.pictures.model)quote(drawer)}} placeholder={t('tekijä/malli','maker/model')}/></label>
 <label>{t('Hinta kuvaa kohden enintään (USD)','Highest price per picture (USD)')} <input type="number" min={0} step="any" value={config.pictures.price?config.pictures.price/1e6:''} onChange={e=>update({pictures:{...config.pictures,price:Math.ceil(Number(e.target.value)*1e6)}})}/></label>
 {tag&&<p role="status">{tag} <button type="button" onClick={()=>quote(drawer)}>{t('Hae hinta uudelleen','Fetch the price again')}</button></p>}</div></article>
 <details className="settings"><summary>{t('Lisäasetukset','Advanced settings')}</summary>
 <p>{t('Näitä ei yleensä tarvitse muuttaa.','These do not usually need to be changed.')}{endpoint&&<> {t('Pyynnöt lähtevät osoitteeseen','Requests are sent to the address')} <code>{endpoint}</code>.</>}</p>
 {config.model&&([['context',t('Konteksti (tokenia)','Context (tokens)'),1],['max_output',t('Pisin vastaus (tokenia)','Longest reply (tokens)'),1],['input',t('Syötteen hinta (USD / miljoona tokenia)','Price of input (USD / million tokens)'),1e6],['output',t('Vastauksen hinta (USD / miljoona tokenia)','Price of output (USD / million tokens)'),1e6]] as const).map(([f,l,k])=><label key={f}>{l} <input type="number" min={0} step="any" value={spec?spec[f]/k:''} disabled={!!spec&&spec.source!=='Käsin annettu'&&models.some(m=>m.model===config.model)} onChange={e=>manual(f,Math.ceil(Number(e.target.value)*k))}/></label>)}
 <label>{t('Yhden haun hinta (USD)','Price of one search (USD)')} <input type="number" min={0} step="any" value={searchPrice(config)/1e6} onChange={e=>update({prices:{...config.prices,[config.engine]:Math.ceil(Number(e.target.value)*1e6)}})}/></label>
 {models.length>1&&<><h3>{t('Eri malli eri tehtäviin','A different model for different tasks')}</h3>{Object.entries(roleNames).map(([k,v])=><label key={k}>{v} <select value={config.roles[k]??''} onChange={e=>update({roles:{...config.roles,[k]:e.target.value}})}><option value="">{t('Sama kuin yllä','Same as above')}</option>{choices(config.roles[k]??'').map(m=><option key={m}>{m}</option>)}</select></label>)}</>}
 </details>
 <details className="settings"><summary>{t('Muut toiminnot ja testaus','Other features and testing')}</summary>
 <Listing title={t('Tiedeliitännät','Science connections')} command="science_list" note={t('Kun valitset tietokannat etusivulla, tutkimusajo hakee julkaisuja OpenAlexista, Europe PMC:stä ja arXivin osalta DataCitesta ja tarkistaa takaisinvedot Crossrefistä. Muita se ei vielä käytä itsenäisesti.','When you choose the databases on the start page, a study searches OpenAlex, Europe PMC and, for arXiv, DataCite for publications and checks retractions in Crossref. It does not use the others by itself yet.')}/>
 <Listing title={t('Tilasto- ja markkinaliitännät','Statistics and market connections')} command="data_market_list" note={t('Tutkimusajo ei vielä käytä näitä itsenäisesti.','A study does not use these by itself yet.')}/>
 <Listing title={t('Laskentaympäristö','Calculation environment')} command="compute_list" note={t('Eristetty Python. Laboratorio käyttää näistä asennettuja: NumPy, SciPy, pandas, scikit-learn, SymPy, NetworkX ja statsmodels. Puuttuvia paketteja ei asenneta automaattisesti.','Isolated Python. The laboratory uses those of these that are installed: NumPy, SciPy, pandas, scikit-learn, SymPy, NetworkX and statsmodels. Missing packages are not installed automatically.')}/>
 <Listing title={t('Selain ja laajennukset','Browser and extensions')} command="extensions_list" note={t('Oletuksena pois päältä.','Off by default.')}/>
 <h3>{t('Kokeile ilman verkkoa','Try it without the network')}</h3><p>{t('Lyhyt esimerkkiajo keksityllä kävijätilastolla. Se ei käytä mallia eikä maksa mitään.','A short example run with invented visitor statistics. It does not use a model or cost anything.')}</p><button type="button" onClick={demo}>{t('Aloita demo','Start the demo')}</button>
 </details></>
}
