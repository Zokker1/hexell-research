import {useEffect,useRef,useState} from 'react'
import {createPortal} from 'react-dom'
import {invoke} from '@tauri-apps/api/core'
import {Evidence,Link,Markdown,PictureSource} from './Markdown'
import {Menu} from './Icon'
import {Time,began,pauses,span} from './time'
import {locale,t,told} from './lang'
import {Config,Feed,feeds,listed,pictureCount,pictureCounts,usd} from './config'

/** Tokens read and written, and the requests whose usage is not known. */
type Tokens=[number,number,number]
type Loc={url:string,paragraph:number,version:string}
type Source=[Loc,string,string]
type Drawing={key:number,title:string,chapter:string,prompt:string,model:string,done:boolean,problem:string|null}
type ReportData={lang?:string,unsourced:boolean,pictures:Drawing[],synthesis:string|null,sections:{key:string,heading:string,claim:string,version:number,open:boolean,sources:Source[],notes:[string,Loc,string,string][]}[],partial:boolean,markdown:string,cost:number[],tokens:Tokens,changed:string[]|null,limit:number|null}
type Note={key:string,theme:string,claim:string,quote:string,source:Loc,title:string|null,support:string,reason:string}
type Page={key:string,status:string,url?:string,title?:string|null,notes?:number,origin?:string,notice?:string,why?:string|null}
const ORIGIN:Record<string,string>={oma:t('aiheen oma sivusto','the topic\'s own site'),tutkimus:t('tutkimus','research'),viranomainen:t('viranomainen','authority'),media:'media',muu:t('muu sivusto','other site'),kaupallinen:t('kaupallinen lähde','commercial source')}
const ENGINE:Record<string,string>={science:t('tiedetietokannat','science databases'),trials:t('kliiniset kokeet','clinical trials'),drugs:t('lääkkeiden valmisteselosteet','drug labels'),supplements:t('ravintolisät','dietary supplements')}
type Claim={claim:string,conflict:boolean,label:string,why:string|null,yes:number,no:number,queries:number}
type Sum={question:string,label:string,results:string[],ranges:string[],given:{label:string,value:string,url?:string,claim?:number,why?:string}[],method:string,code:string,problem:string|null}
/** The model's own claim in a study without sources. `from` = the claims on which it is based. */
type Thought={n:number,theme:string,claim:string,kind:string,stand:'kesken'|'kesti'|'epavarma'|'kumottu',firm:boolean,label:string,grounds:string,from:number[],breaks:string,why:string}
/** A computer experiment run by Hexell itself. The conditions were recorded before the run. */
type Trial={n:number,question:string,hypothesis:string,supports:string,refutes:string,plan:string,label:string,done:boolean,open:boolean,finding:string,why:string,limits:string,depends?:string,table:{name:string,mean:string,range:string}[],repeats:number,attempts:string[],problem:string|null,code:string,tools:string[],seconds:number,scale?:number|null,base:number|null,
 /** In invention mode: which version of the proposal the experiment concerns. */
 about?:string|null}
/** The ideas of invention mode and the versions developed from them, the newest first. */
type Kin={why:string,recall:string[],asked:number,matches:{part:string,same:string,differs:string,sources:{url:string,title:string|null}[]}[]}
type Version={title:string,best:boolean,summary:string,inputs:string,state:string,code:string,parts:{name:string,does:string}[],cost:string,rival:string,predicts:string,breaks:string,change:string,flaws:string[],cause:string,status:string,depends?:string,novelty:string,kin:Kin|null}
export type Made={problem:string|null,ideas:{n:number,name:string,what:string,why:string,rival:string,breaks:string,like:string,view:string,cause:string,label:string,chosen:boolean}[],versions:Version[]}
/** The overview of a theme. The number = how many notes the point uses. */
type Point={text:string,notes:number}
type Overview={theme:string,known:Point[],disputed:Point[],missing:string[]}
export type Library={ideas?:Made|null,
 /** What would be left out of the report if the study were finished now. */
 early?:'ehdotus'|'kokeet'|null,
 /** Did the study end before the summary although there is material. */
 unwritten?:boolean,overviews?:Overview[],asked?:{key:string,url:string,ask:string,chapter:string,found:number}[],trials?:Trial[],unsourced?:boolean,thoughts?:Thought[],deep:boolean,work:string,only_links:boolean,sources?:Feed[]|null,target:number|null,themes:{id:string,question:string,open:boolean}[],notes:Note[],pages:Page[],skipped?:{key:string,title?:string}[],aside?:{key:string,title?:string}[],claims?:Claim[],sums?:Sum[],queries:{key:string,query:string,status:string,hits:number,engine?:string,silent?:string}[],chapters:number,written:number}
const host=(u:string)=>{try{return new URL(u).host}catch{return u}}

export function useLibrary(id:string,seq:number){
 const [lib,set]=useState<[string,Library]>()
 useEffect(()=>{if(!id||!seq)return;let alive=true;invoke<Library>('library_get',{id}).then(l=>{if(alive)set([id,l])}).catch(()=>{});return()=>{alive=false}},[id,seq])
 // The information of the previous study is not shown with the new one.
 return lib?.[0]===id?lib[1]:undefined
}
/** What the opened study has cost. The report tells it, and the side column shows it on all tabs. */
export type Cost={id:string,spent:number,limit:number|null,tokens:Tokens}|undefined
const whole=(n:number)=>n.toLocaleString(locale)
function Meter({name,value,part,more}:{name:string,value:string,part?:number,more?:string}){
 return <div className="meter"><p><span>{name}</span><b>{value}</b></p>{part!==undefined&&<progress max={1} value={Math.min(1,part)} aria-label={name}/>}{more&&<small>{more}</small>}</div>
}
/** Tokens have no upper limit, so no bar is shown. A study made before the measurement is not claimed to be zero. */
function Used({tokens:[read,written,missing]}:{tokens:Tokens}){
 if(!read&&!written&&missing)return null
 return <Meter name={t('Tokenit','Tokens')} value={whole(read+written)} more={t('Luettu ','Read ')+whole(read)+t(' · kirjoitettu ',' · written ')+whole(written)+(missing?t('. Puuttuu ','. Missing ')+missing+(missing===1?t(' pyyntö',' request'):t(' pyyntöä',' requests')):'')}/>
}
/** The progress of a running study. The bar is shown only when the end is known. */
export function Meters({lib,cost,time}:{lib:Library,cost:Cost,time:Time}){
 const pages=lib.pages.filter(p=>p.status==='read'),part=(n:number,all:number|null)=>all?n/all:undefined
 return <>{measures(lib).map(([k,v,n,all])=><Meter key={k} name={k} value={v} part={part(n,all)}/>)}
 {cost&&<Meter name={t('Kulut','Costs')} value={usd(cost.spent/1e6)+(cost.limit===null?'':' / '+usd(cost.limit/1e6))} part={part(cost.spent,cost.limit)}/>}
 {cost&&<Used tokens={cost.tokens}/>}
 {time&&<Meter name={t('Aika','Time')} value={span(time.worked)} more={t('Aloitettu ','Started ')+began(time.start)+(time.breaks?' · '+pauses():'')}/>}
 {pages.length>0&&<section><h2>{t('Juuri luettu','Just read')}</h2><ul>{pages.slice(-4).reverse().map(p=><li key={p.key}><Link url={p.url??p.key}>{p.title||host(p.url??p.key)}</Link><small>{host(p.url??p.key)}{p.origin&&ORIGIN[p.origin]?' · '+ORIGIN[p.origin]:''}</small></li>)}</ul></section>}</>
}
/** The overview before the finished report: the same points as by theme on the Notes tab. */
function Standing({all}:{all:Overview[]}){
 const show=5,part=(kind:string,name:string,list:{text:string,notes?:number}[])=>list.length>0&&<section className={kind}><h2>{name}</h2><ul>{list.slice(0,show).map((p,i)=><li key={i}>{p.text}{p.notes!==undefined&&<small>{p.notes} {p.notes===1?t('muistiinpano','note'):t('muistiinpanoa','notes')}</small>}</li>)}</ul>
 {list.length>show&&<small>{t('Lisäksi ','Also ')}{list.length-show}{t(' kohtaa Muistiinpanot-välilehdellä.',' more on the Notes tab.')}</small>}</section>
 return <div className="standing">{part('known',t('Tiedetään','Known'),all.flatMap(o=>o.known))}{part('disputed',t('Lähteet ovat eri mieltä','The sources disagree'),all.flatMap(o=>o.disputed))}{part('missing',t('Puuttuu vielä','Still missing'),all.flatMap(o=>o.missing.map(text=>({text}))))}</div>
}
type Measure=[string,string,number,number|null]
export function Progress({lib,time}:{lib:Library,time:Time}){
 return <dl className="progress">{measures(lib).map(([k,v])=><div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}{time&&<div title={t('Aloitettu ','Started ')+began(time.start)+(time.breaks?' · '+pauses():'')}><dt>{t('Aika','Time')}</dt><dd>{span(time.worked)}</dd></div>}</dl>
}
function measures(lib:Library):Measure[]{
 const read=lib.pages.filter(p=>p.status==='read').length,digest=lib.work==='tiivistelma'||lib.work==='puhtaaksi',own=lib.thoughts??[]
 const plain=(name:string,n:number):Measure=>[name,String(n),n,null]
 const chapters:Measure=[digest?t('Sivuja kirjoitettu','Pages written'):t('Lukuja kirjoitettu','Chapters written'),lib.chapters?lib.written+' / '+lib.chapters:'–',lib.written,lib.chapters]
 const sources:Measure=[t('Lähteitä luettu','Sources read'),read+(lib.target?' / '+lib.target:''),read,lib.target]
 const claims=plain(t('Väitteitä','Claims'),own.length)
 if(lib.ideas)return [lib.unsourced?claims:sources,plain(t('Ideoita','Ideas'),lib.ideas.ideas.length),plain(t('Kokeita tehty','Experiments made'),(lib.trials??[]).filter(h=>h.done).length),chapters]
 if(lib.unsourced)return [claims,plain(t('Kesti tarkistuksen','Held in the check'),own.filter(h=>h.firm).length),plain(t('Kumottiin','Refuted'),own.filter(h=>h.stand==='kumottu').length),chapters]
 return [sources,plain(t('Muistiinpanoja','Notes'),lib.notes.length),...(digest||(lib.only_links&&!lib.queries.length)?[]:[plain(t('Hakuja','Searches'),lib.queries.length)]),chapters]
}
function Situation({o}:{o:Overview}){
 const part=(name:string,list:Point[])=>list.length>0&&<><strong>{name}</strong><ul>{list.map(p=><li key={p.text}>{p.text} <small>({p.notes} {p.notes===1?t('muistiinpano','note'):t('muistiinpanoa','notes')})</small></li>)}</ul></>
 return <section className="situation"><h3>{t('Tilannekuva','Overview')}</h3>{part(t('Tiedetään','Known'),o.known)}{part(t('Lähteet ovat eri mieltä','The sources disagree'),o.disputed)}
 {o.missing.length>0&&<><strong>{t('Puuttuu','Missing')}</strong><ul>{o.missing.map(m=><li key={m}>{m}</li>)}</ul></>}</section>
}
export function Notes({lib}:{lib:Library}){
 const [query,find]=useState('')
 const q=query.trim().toLowerCase(),hit=(n:Note)=>!q||(n.claim+n.quote+n.source.url).toLowerCase().includes(q)
 const own=lib.thoughts??[],caught=(h:Thought)=>!q||(h.claim+h.grounds).toLowerCase().includes(q)
 if(!lib.themes.length)return <article><p>{lib.unsourced?t('Väitteet ilmestyvät tähän, kun malli on jakanut kysymyksen osiin.','The claims appear here when the model has divided the question into parts.'):t('Muistiinpanot ilmestyvät tähän, kun ensimmäiset lähteet on luettu.','The notes appear here when the first sources have been read.')}</p></article>
 return <article><h2>{t('Muistiinpanot','Notes')}</h2><p>{lib.unsourced?t('Mallin omat väitteet teemoittain ja tarkistajan arvio kustakin. Raporttiin ei oteta kumottuja.','The model\'s own claims by theme and the checker\'s assessment of each. Refuted ones are not used in the report.'):t('Lähteistä kerätty tieto teemoittain. Raportti kirjoitetaan näistä.','Information collected from the sources by theme. The report is written from these.')+(lib.overviews?.length?t(' Laajoista teemoista Hexell pitää tilannekuvaa, joka suuntaa uusia hakuja.',' For broad themes Hexell keeps an overview that guides new searches.'):'')}</p>
 <input type="search" aria-label={t('Hae muistiinpanoista','Search the notes')} placeholder={t('Hae muistiinpanoista…','Search the notes…')} value={query} onChange={e=>find(e.target.value)}/>
 {!q&&!!lib.claims?.length&&<details className="theme"><summary>{t('Koetellut oletukset','Tested assumptions')} <small>({lib.claims.length})</small></summary>
 <p>{t('Väitteet, joiden varassa vastaus lepää. Hexell etsii niille vastanäyttöä ennen kirjoittamista.','Claims on which the answer rests. Hexell looks for counter-evidence to them before writing.')}</p>
 <ul>{lib.claims.map(c=><li key={c.claim}>{c.claim}<br/><small><strong>{c.label[0].toUpperCase()+c.label.slice(1)}</strong>{c.why!==null&&<> {t('· tukee','· for: ')} {c.yes}{t(', vastaan',', against:')} {c.no} {c.no===1?t('muistiinpano','note'):t('muistiinpanoa','notes')}<br/>{c.why}</>}</small></li>)}</ul></details>}
 {!q&&!!lib.asked?.length&&<details className="theme"><summary>{t('Kirjoittajan tarkennukset','The writer\'s follow-up questions')} <small>({lib.asked.length})</small></summary>
 <p>{t('Kirjoittaja pyysi näitä tietoja ennen lukujen kirjoittamista. Hexell luki lähteen uudelleen kysymyksen kannalta.','The writer asked for this information before writing the chapters. Hexell read the source again with the question in mind.')}</p>
 <ul>{lib.asked.map(a=><li key={a.key}>{a.ask}<br/><small><Link url={a.url}>{host(a.url)}</Link> {t('· luku ”','· chapter “')}{a.chapter}” · {a.found?a.found+(a.found===1?t(' uusi muistiinpano',' new note'):t(' uutta muistiinpanoa',' new notes')):t('lähde ei vastannut kysymykseen','the source did not answer the question')}</small></li>)}</ul></details>}
 {!q&&!!lib.sums?.length&&<details className="theme"><summary>{t('Laskelmat','Calculations')} <small>({lib.sums.length})</small></summary>
 <p>{lib.unsourced?t('Hexellin omat laskut. Lähtöluvut ovat mallin väitteitä ja oletuksia.','Hexell\'s own calculations. The starting figures are claims and assumptions of the model.'):t('Hexellin omat laskut lähteiden luvuista.','Hexell\'s own calculations from the figures in the sources.')} {t('Raporttiin pääsevät vain vahvistetut.','Only confirmed ones are used in the report.')}</p>
 <ul>{lib.sums.map((c,i)=><li key={i}>{c.question}<br/><small><strong>{c.label[0].toUpperCase()+c.label.slice(1)}</strong>{c.results.length>0&&' · '+c.results.join(' · ')}{c.problem&&<><br/>{c.problem}</>}<br/>{c.method}{c.results.length>0&&c.ranges.map(r=>' '+r)}<br/>{c.given.map((g,j)=><span key={j}>{j>0&&' · '}{g.label}: {g.value} ({g.url?new URL(g.url).host:g.claim?t('väite ','claim ')+g.claim:t('oletus','assumption')})</span>)}</small>
 <details><summary>{t('Koodi','Code')}</summary><pre>{c.code}</pre></details></li>)}</ul></details>}
 {lib.unsourced?lib.themes.map(m=>{const mine=own.filter(h=>h.theme===m.id&&caught(h));return <details key={m.id} className="theme" open={!!q&&!!mine.length||undefined}><summary>{m.question} <small>({mine.length})</small></summary>
 <ul>{mine.map(h=><li key={h.n}>{h.n}. {h.claim}<br/><small><strong>{h.label[0].toUpperCase()+h.label.slice(1)}</strong> · {h.kind}{h.from.length>0&&t(' · nojaa ',' · rests on ')+(h.from.length>1?t('väitteisiin ','claims '):t('väitteeseen ','claim '))+h.from.join(', ')}<br/>{h.grounds}{h.why&&<><br/>{t('Tarkistaja:','Checker:')} {h.why}</>}{h.breaks&&<><br/>{t('Väärä, jos:','False if:')} {h.breaks}</>}</small></li>)}</ul></details>}):lib.themes.map(m=>{const mine=lib.notes.filter(n=>n.theme===m.id&&hit(n)),view=!q&&lib.overviews?.find(o=>o.theme===m.id);return <details key={m.id} className="theme" open={!!q&&!!mine.length||undefined}><summary>{m.question} <small>({mine.length})</small></summary>{view&&<Situation o={view}/>}
 <ul>{mine.map(n=><li key={n.key}>{n.claim}{n.support!=='Direct'&&<em> {t('(osittainen tuki)','(partial support)')}</em>}<br/><small><Link url={n.source.url}>{n.title||host(n.source.url)}</Link> {t('· kappale','· paragraph')} {n.source.paragraph} · {t('”','“')}{n.quote}”</small></li>)}</ul></details>})}</article>
}
type Term=[string,string]
const Terms=({list}:{list:Term[]})=><dl className="terms">{list.filter(([,v])=>v).map(([k,v])=><div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
export function Proposals({made}:{made:Made}){
 return <article className="trials"><h2>{t('Ehdotukset','Proposals')}</h2><p>{t('Malli keksi samaan ongelmaan erilaisia ideoita, ja erillinen tarkistaja valitsi niistä kehitettävän. Uutuus tarkistetaan lähteistä, ja kokeet ratkaisevat, korjataanko ehdotusta vai siirrytäänkö seuraavaan.','The model came up with different ideas for the same problem, and a separate checker chose the one to develop. The novelty is checked from sources, and the experiments decide whether the proposal is corrected or the next idea is taken up.')}</p>
 {made.problem&&<p><strong>{t('Ratkaistava ongelma:','Problem to solve:')}</strong> {made.problem}</p>}
 {made.versions.map(v=><section key={v.title} aria-label={v.title}><h3>{v.title}{v.best&&<small> · {t('raportissa','in the report')}</small>}</h3><p>{v.summary}</p>
 {v.code&&<pre className="code">{v.code}</pre>}
 <Terms list={[[t('Kokeet','Experiments'),v.status],[t('Tulos riippuu oletuksesta','The result depends on the assumption'),v.depends??''],[t('Uutuus','Novelty'),upper(v.novelty)+(v.kin?.why?'. '+v.kin.why:'')+(v.kin?.asked?t(' Hakuja ',' Searches ')+v.kin.asked+'.':'')],[t('Muistetut vertailukohdat','Methods recalled for comparison'),v.kin?.recall.join(', ')??''],[t('Osat','Parts'),v.parts.map(p=>p.name+': '+p.does).join(' · ')],[t('Syötteet','Inputs'),v.inputs],[t('Muistettava tila','State kept'),v.state],[t('Kustannus','Cost'),v.cost],[t('Voitettava vaihtoehto','The alternative to beat'),v.rival],[t('Ennuste','Prediction'),v.predicts],[t('Kaatuu, jos','Fails if'),v.breaks],[t('Muutos edelliseen','Change from the previous one'),v.change],[t('Päätös','Decision'),v.cause]]}/>
 {!!v.kin?.matches.length&&<div className="table-scroll"><table><thead><tr><th>{t('Osa','Part')}</th><th>{t('Lähin löydetty','Closest found')}</th><th>{t('Ero','Difference')}</th><th>{t('Lähteet','Sources')}</th></tr></thead><tbody>{v.kin.matches.map((m,i)=><tr key={i}><td>{m.part}</td><td>{m.same}</td><td>{m.differs}</td><td>{m.sources.map(s=><div key={s.url}><Link url={s.url}>{s.title||host(s.url)}</Link></div>)}</td></tr>)}</tbody></table></div>}
 {v.flaws.length>0&&<details><summary>{t('Tarkistajan löytämät puutteet','Flaws found by the checker')} ({v.flaws.length})</summary><ul>{v.flaws.map((f,i)=><li key={i}>{f}</li>)}</ul></details>}</section>)}
 <section aria-label={t('Ideat','Ideas')}><h3>{t('Ideat','Ideas')}</h3>{made.ideas.map(h=><details key={h.n} className="theme"><summary>{h.n}. {h.name} <small>· {h.label}{h.chosen&&t(' · raportissa',' · in the report')}</small></summary><p>{h.what}</p>
 <Terms list={[[t('Miksi toimisi','Why it would work'),h.why],[t('Voitettava vaihtoehto','The alternative to beat'),h.rival],[t('Kaatuu, jos','Fails if'),h.breaks],[t('Lähin muistettu','Closest remembered'),h.like&&h.like+t(' (mallin muistista, ei tarkistettu)',' (from the model\'s memory, not checked)')],[t('Tarkistajan arvio','The checker\'s assessment'),h.view],[t('Päätös','Decision'),h.cause]]}/></details>)}</section></article>
}
const upper=(s:string)=>s&&s[0].toUpperCase()+s.slice(1)
export function Trials({lib}:{lib:Library}){
 const all=lib.trials??[]
 return <article className="trials"><h2>{t('Kokeet','Experiments')}</h2><p>{t('Malli suunnitteli kokeen ja kirjasi ehdot ennen ajoa. Hexell ajoi ohjelman tällä koneella eristettynä monta kertaa, ja erillinen tarkastaja arvioi tuloksen. Raporttiin pääsevät vain hyväksytyt kokeet.','The model designed the experiment and recorded the conditions before the run. Hexell ran the program many times on this computer in isolation, and a separate reviewer assessed the result. Only accepted experiments are used in the report.')}</p>
 {all.map(h=><section key={h.n} aria-label={t('Koe ','Experiment ')+h.n}><h3>{t('Koe','Experiment')} {h.n}. {h.question}</h3>
 <p><strong>{upper(h.label)}</strong>{h.done&&h.finding&&<> · {h.finding}</>}{!h.done&&h.problem&&<> · {h.problem}</>}</p>
 {h.table.length>0&&<div className="table-scroll"><table><thead><tr><th>{t('Mittari','Measure')}</th><th>{t('Keskiarvo','Mean')}</th><th>{t('Vaihtelu (','Range (')}{h.repeats} {h.repeats===1?t('ajo','run'):t('ajoa','runs')})</th></tr></thead><tbody>{h.table.map(m=><tr key={m.name}><td>{m.name}</td><td className="nums">{m.mean}</td><td className="nums">{m.range}</td></tr>)}</tbody></table></div>}
 <Terms list={[[t('Kokeiltu ehdotus','Proposal tried'),h.about??''],[t('Oletus','Hypothesis'),h.hypothesis],[t('Tukisi oletusta','Would support it'),h.supports],[t('Puhuisi vastaan','Would speak against it'),h.refutes],[t('Toteutus','Method'),h.plan+(h.base?t(' Jatkaa kokeesta ',' Continues from experiment ')+h.base+'.':'')],[t('Koko','Size'),h.scale!=null&&h.scale<1?(h.scale*100).toLocaleString(locale,{maximumFractionDigits:1})+t(' % täydestä kokeesta, koska täysi koko ei mahtunut aikarajaan',' % of the full experiment, because the full size did not fit the time limit'):''],[t('Arvio','Assessment'),h.why],[t('Tulos riippuu oletuksesta','The result depends on the assumption'),h.depends??''],[t('Rajoitus','Limitation'),h.limits]]}/>
 {h.attempts.length>0&&<details><summary>{t('Korjaukset ennen','Corrections before')} {h.done?t('hyväksyntää','acceptance'):t('tätä','this')} ({h.attempts.length})</summary><ol>{h.attempts.map((a,i)=><li key={i}>{a}</li>)}</ol></details>}
 {h.code&&<details><summary>{t('Ohjelma','Program')}</summary><pre>{h.code}</pre><small>{h.tools.join(' · ')}{h.seconds>0&&t(' · ajot kestivät ',' · the runs took ')+h.seconds.toLocaleString(locale,{maximumFractionDigits:1})+' s'}</small></details>}</section>)}</article>
}
export function Sources({lib}:{lib:Library}){
 const read=lib.pages.filter(p=>p.status==='read'),rest=lib.pages.filter(p=>p.status!=='read'),skipped=lib.skipped??[],aside=lib.aside??[]
 return <article><h2>{t('Lähteet','Sources')}</h2><ul className="tree-list">{read.map(p=><li key={p.key}><Link url={p.url??p.key}>{p.title||p.url}</Link><br/><small>{host(p.url??p.key)} · {p.origin&&ORIGIN[p.origin]?ORIGIN[p.origin]+' · ':''}{p.notes===1?t('1 muistiinpano','1 note'):p.notes+t(' muistiinpanoa',' notes')}{p.notice&&<strong> · {p.notice}</strong>}</small></li>)}</ul>
 {rest.length>0&&<details><summary>{t('Lukematta jääneet sivut (','Pages left unread (')}{rest.length})</summary><ul className="tree-list">{rest.map(p=><li key={p.key}><Link url={p.key}/><br/><small>{p.status==='duplicate'?t('Sama sisältö kuin toisessa lähteessä.','Same content as in another source.'):p.why?p.why[0].toUpperCase()+p.why.slice(1)+'.':t('Syytä ei tallennettu.','No reason was saved.')}</small></li>)}</ul></details>}
 {skipped.length>0&&<details><summary>{t('Aiheen ohi arvioidut hakutulokset (','Search results judged to be off topic (')}{skipped.length})</summary><ul className="tree-list">{skipped.map(p=><li key={p.key}><Link url={p.key}>{p.title||p.key}</Link></li>)}</ul></details>}
 {aside.length>0&&<details><summary>{t('Sivuseikoiksi arvioidut, lukematta jääneet hakutulokset (','Search results judged to be side issues and left unread (')}{aside.length})</summary><p><small>{t('Nämä olisi luettu vasta, kun muuta luettavaa ei olisi ollut.','These would have been read only once nothing else was left.')}</small></p><ul className="tree-list">{aside.map(p=><li key={p.key}><Link url={p.key}>{p.title||p.key}</Link></li>)}</ul></details>}
 <details><summary>{t('Tehdyt haut (','Searches made (')}{lib.queries.length})</summary>{lib.sources&&lib.sources.length>0&&<p>{t('Käytössä:','In use:')} {listed(lib.sources.map(f=>feeds[f].name.toLowerCase()))}.</p>}<ul>{lib.queries.map(q=><li key={q.key}>{q.query} <small>· {q.engine&&ENGINE[q.engine]?ENGINE[q.engine]+' · ':''}{q.status==='failed'?t('epäonnistui','failed'):q.hits+t(' tulosta',' results')}{q.silent?t(' · ei vastannut: ',' · no answer: ')+q.silent:''}</small></li>)}</ul></details></article>
}
function Reference({id,seq,k,index,source}:{id:string,seq:number,k:string,index:number,source:Source}){
 const [loc,kind,reason]=source,[text,show]=useState('')
 return <details className="source"><summary>{kind} · {host(loc.url)} {t('· kappale','· paragraph')} {loc.paragraph}</summary>
 <p>{reason}</p><small><Link url={loc.url}/><br/>SHA-256 · {loc.version}</small><br/>
 <button type="button" onClick={()=>{show(t('Luetaan…','Loading…'));invoke<string>('source_get',{id,seq,key:k,index}).then(show).catch(e=>show(told(e)))}}>{t('Lue lähdekohta verkosta','Read the passage from the web')}</button>
 {text&&<blockquote>{text}</blockquote>}</details>
}
/** Adding pictures to a finished report. A paid request leaves only from the button of this form. */
function AddPictures({id,config,done}:{id:string,config:Config,done:(text:string)=>void}){
 const [key,have]=useState<boolean>(),[wish,want]=useState(''),[count,many]=useState(1),[busy,lock]=useState(false)
 useEffect(()=>{invoke<{pictures:boolean}>('key_status',{profile:{provider:config.provider,address:config.address,route:config.route}}).then(k=>have(k.pictures)).catch(()=>have(false))},[config])
 if(key===undefined)return null
 if(!key||!config.pictures.price)return <p>{t('Lisää ensin asetuksissa OpenRouter-avain ja kuvan hinta kohtaan Kuvat.','First add an OpenRouter key and a price per picture in the settings, under Pictures.')}</p>
 async function make(e:React.FormEvent){
  e.preventDefault()
  if(!confirm(t('Tehdäänkö enintään ','Make at most ')+(count===1?t('yksi kuva','one picture'):count+t(' kuvaa',' pictures'))+t('? Kuvat maksavat enintään ','? The pictures cost at most ')+usd(count*config.pictures.price/1e6)+t(' ja niiden suunnittelu tutkimuksen tekstimallilla hieman lisää. Raportin teksti lähetetään tekstimallille ja piirto-ohjeet OpenRouterin kautta mallille ',' and planning them with the study\'s text model costs a little more. The text of the report is sent to the text model and the drawing instructions through OpenRouter to the model ')+config.pictures.model+'.'))return
  lock(true)
  try{const n=await invoke<number>('picture_add',{id,wish,images:{...config.pictures,count}});want('');done(n?(n===1?t('1 kuva','1 picture'):n+t(' kuvaa',' pictures'))+t(' lisätty raporttiin.',' added to the report.'):t('Uusia kuvia ei syntynyt. Syy näkyy kohdassa Kuvat, jos piirto epäonnistui.','No new pictures were made. If the drawing failed, the reason is shown under Pictures.'))}
  catch(e){done(told(e))}finally{lock(false)}
 }
 return <form className="add-pictures" onSubmit={make}>
 <label className="field"><b>{t('Mitä kuvan pitäisi selittää?','What should the picture explain?')}</b> <small>{t('Vapaaehtoinen. Tyhjänä malli valitsee kohdat itse.','Optional. If empty, the model chooses the places itself.')}</small>
 <input name="wish" maxLength={500} value={wish} disabled={busy} onChange={e=>want(e.target.value)} placeholder={t('Esimerkiksi: neuroverkon rakenne ja miten signaali kulkee','For example: the structure of a neural network and how the signal travels')}/></label>
 <span className="buttons"><label>{t('Enintään','At most')} <select aria-label={t('Kuvien määrä','Number of pictures')} value={count} disabled={busy} onChange={e=>many(Number(e.target.value))}>{pictureCounts.map(n=><option key={n} value={n}>{n}</option>)}</select></label>
 <button className="primary" disabled={busy}>{busy?t('Piirretään…','Drawing…'):t('Tee kuvat · ','Make pictures · ')+usd(count*config.pictures.price/1e6)}</button></span></form>
}
export function Reading({id,seq,config,ended,lib,bar,spent:tell,write}:{id:string,seq:number,config:Config,ended:boolean,lib?:Library,bar:HTMLElement|null,spent:(cost:Cost)=>void,write:()=>void}){
 const [version,choose]=useState(0),[msg,show]=useState(''),[report,set]=useState<ReportData>(),[round,again]=useState(0),[adding,add]=useState(false)
 const page=useRef<HTMLElement>(null),[contents,list]=useState<string[]>()
 const current=version||seq
 // The contents are read from the rendered report, so they always correspond to the visible headings.
 const chapters=()=>[...page.current?.querySelectorAll<HTMLElement>('.prose h2')??[]]
 useEffect(()=>{if(report)tell({id,spent:report.cost[1],limit:report.limit,tokens:report.tokens})},[report])
 useEffect(()=>{
  let alive=true
  invoke<ReportData>('report_get',{id,seq:current,older:current===seq?seq>1?seq-1:null:seq}).then(r=>{if(alive)set(r)}).catch(e=>{if(alive)show(told(e))})
  return()=>{alive=false}
 },[id,current,seq,round])
 if(!report)return <article><p>{msg||t('Avataan raporttia…','Opening the report…')}</p></article>
 const say=(p:Promise<string>,label:string)=>p.then(v=>show(label+v)).catch(e=>show(told(e)))
 const [,spent,held,searches]=report.cost
 const drawable=ended&&!version&&/^## \d+\. /m.test(report.synthesis??'')
 const refresh=(text:string)=>{show(text);again(n=>n+1)}
 const evidence=new Map((lib?.pages??[]).map(p=>[p.url??p.key,{title:p.title,notice:p.notice}]))
 const tools=<>{([['pdf',t('Tallenna PDF','Save as PDF')],['docx',t('Tallenna Word','Save as Word')]] as const).map(([format,l])=><button key={format} type="button" className={format==='pdf'&&ended?'primary':''} onClick={()=>say(invoke('report_export_format',{id,seq:current,format}),t('Tallennettu: ','Saved: '))}>{l}</button>)}
 <Menu label={t('Lisää toimintoja','More actions')}>{drawable&&<button type="button" aria-expanded={adding} onClick={()=>add(!adding)}>{t('Lisää kuvia','Add pictures')}</button>}
 <button type="button" onClick={()=>say(invoke('workspace_open',{id}),t('Avattu: ','Opened: '))}>{t('Avaa kansio','Open the folder')}</button>
 <button type="button" onClick={()=>navigator.clipboard.writeText(report.markdown).then(()=>show(t('Raportti kopioitu','Report copied'))).catch(()=>show(t('Kopiointi epäonnistui','Copying failed')))}>{t('Kopioi raportti','Copy the report')}</button>
 <button type="button" onClick={()=>say(invoke('report_export',{id,seq:current}),'')}>{t('Vie Markdown','Export Markdown')}</button></Menu></>
 return <article className="report" ref={page}>{bar&&createPortal(tools,bar)}
 <p className="eyebrow">{report.partial?t('Väliraportti','Interim report'):t('Tutkimusraportti','Research report')}</p>
 {msg&&<p role="status">{msg}</p>}
 {lib?.unwritten&&!version&&<div className="unwritten"><p><strong>{t('Raportti jäi kesken.','The report is unfinished.')}</strong> {t('Kerätty tieto on tallessa, joten puuttuvat osat voi kirjoittaa ilman uusia hakuja.','The information collected is saved, so the missing parts can be written without new searches.')}</p><button type="button" className="primary" onClick={write}>{t('Kirjoita raportti loppuun','Write the rest of the report')}</button></div>}
 {drawable&&adding&&<AddPictures id={id} config={config} done={refresh}/>}
 {report.synthesis?<>{report.unsourced?<p className="note"><strong>{t('Tämä raportti on tehty ilman lähteitä. Tekoäly kirjoitti sen omasta tiedostaan ja päättelystään, joten tarkista tärkeät asiat ennen kuin toimit niiden mukaan.','This report was made without sources. The AI wrote it from its own knowledge and reasoning, so check important things before you act on them.')}</strong></p>:<p><small>{t('Raportin on kirjoittanut tekoäly lähteistä kerätystä tiedosta. Päätelmät ovat mallin tulkintaa.','The report was written by an AI from information collected from the sources. The conclusions are the model\'s interpretation.')}</small></p>}<details className="contents" onToggle={e=>list(e.currentTarget.open?chapters().map(h=>h.textContent??''):undefined)}><summary>{t('Sisällys','Contents')}</summary>{contents&&<nav aria-label={t('Sisällys','Contents')}>{contents.map((c,i)=><button key={i} type="button" onClick={()=>chapters()[i]?.scrollIntoView({block:'start'})}>{c}</button>)}</nav>}</details>
 <PictureSource.Provider value={id}><Evidence.Provider value={evidence}><div lang={report.lang??'fi'}><Markdown text={report.synthesis}/></div></Evidence.Provider></PictureSource.Provider></>
 :<>{!!lib?.overviews?.length&&<Standing all={lib.overviews}/>}{!lib?.unwritten&&<p className="pending">{t('Raportti ilmestyy tähän luku kerrallaan, kun','The report appears here one chapter at a time when')} {report.unsourced?t('väitteet on tarkistettu','the claims have been checked'):t('lähteet on luettu','the sources have been read')}{t('. Kerätyt tiedot näet jo nyt välilehdeltä Muistiinpanot.','. You can already see the collected information on the Notes tab.')}</p>}</>}
 <h2>{report.unsourced?t('Teemojen päätelmät','Conclusions by theme'):t('Teemojen päälähteet','Main sources by theme')}</h2>
 {report.sections.map(s=><div key={s.key} className="finding"><h3>{s.heading}</h3><div className={s.open?'pending':'claim'}>{s.claim}</div>
 {s.sources.map((v,i)=><Reference key={current+'-'+i} id={id} seq={current} k={s.key} index={i} source={v}/>)}
 {s.notes?.length?<details className="source"><summary>{t('Lisälähteet (','Additional sources (')}{s.notes.length})</summary><ul>{s.notes.map(([claim,loc,kind,reason],i)=><li key={i}><b>{kind}</b> · {claim}<br/><small>{loc.url} {t('· kappale','· paragraph')} {loc.paragraph} · {reason}</small></li>)}</ul></details>:null}</div>)}
 {report.pictures.length>0&&<details className="source" open={report.pictures.some(p=>p.problem)||undefined}><summary>{t('Kuvat (','Pictures (')}{report.pictures.filter(p=>p.done).length})</summary><ul>{report.pictures.map(p=><li key={p.key}><b>{p.title}</b> · {p.done?p.chapter:<span className="pending">{p.problem??t('Odottaa piirtoa','Waiting to be drawn')}</span>}
 {p.prompt&&<details><summary>{t('Piirto-ohje mallille','Drawing instruction for the model')} {p.model}</summary><p lang="en">{p.prompt}</p></details>}
 {ended&&<button type="button" onClick={()=>confirm(p.done?t('Poistetaanko kuva raportista? Kuvaa ei voi palauttaa.','Remove the picture from the report? It cannot be restored.'):t('Poistetaanko merkintä?','Remove the entry?'))&&invoke('picture_remove',{id,key:p.key}).then(()=>refresh(t('Kuva poistettu.','The picture was removed.'))).catch(e=>show(told(e)))}>{t('Poista','Remove')}</button>}</li>)}</ul></details>}
 {report.changed?.length?<p>{t('Muuttuneet osiot ·','Changed sections ·')} {report.changed.join(', ')}</p>:null}
 <p className="nums">{!report.unsourced&&t('Hakuja ','Searches ')+searches+' · '}{t('Käytetty noin','Used about')} {usd(spent/1e6)}{held?t(' · varattu tai epäselvä ',' · reserved or unclear ')+usd(held/1e6):''} · {report.limit===null?t('ei kulurajaa','no spending limit'):t('raja ','limit ')+usd(report.limit/1e6)}{report.tokens[0]+report.tokens[1]>0&&' · '+whole(report.tokens[0]+report.tokens[1])+t(' tokenia',' tokens')+(report.tokens[2]?t(' (osa puuttuu)',' (some missing)'):'')}</p>
 <details><summary>{t('Muut vientimuodot ja aiemmat versiot','Other export formats and earlier versions')}</summary>
 <span className="buttons">{([['html','HTML'],['xlsx','Excel'],['csv','CSV'],['json','JSON'],['bundle',t('Toistopaketti','Reproduction package')]] as const).map(([format,l])=><button key={format} type="button" onClick={()=>say(invoke('report_export_format',{id,seq:current,format}),'')}>{l}</button>)}</span>
 <label>{t('Versio','Version')} <select aria-label={t('Versio','Version')} value={version} onChange={e=>choose(Number(e.target.value))}><option value={0}>{t('Uusin ·','Latest ·')} {seq}</option>{Array.from({length:seq-1},(_,i)=><option value={i+1} key={i}>{t('Versio','Version')} {i+1}</option>)}</select></label></details>
 </article>
}
