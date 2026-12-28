import {createContext,memo,useContext,useEffect,useState,type ReactNode} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {t,told} from './lang'

/** Opens the source in the user's own browser. The application's window does not move to the web page. */
export function Link({url,children}:{url:string,children?:ReactNode}){
 return <button type="button" className="link" title={url} onClick={()=>invoke('open_link',{url}).catch(()=>{})}>{children??url}</button>
}
/** The study whose own pictures may be loaded into the report. Pictures from the network are never loaded. */
export const PictureSource=createContext('')
function Picture({name,alt}:{name:string,alt:string}){
 const id=useContext(PictureSource),[src,set]=useState(''),[lost,lose]=useState('')
 useEffect(()=>{let alive=true;if(id)invoke<string>('picture_get',{id,name}).then(v=>{if(alive)set(v)}).catch(e=>{if(alive)lose(told(e))});return()=>{alive=false}},[id,name])
 return src?<img className="picture" src={src} alt={alt}/>:<p className="pending">{lost||t('Avataan kuvaa…','Opening the picture…')}</p>
}
/** The titles and remarks of the pages read, by address. */
export const Evidence=createContext<Map<string,{title?:string|null,notice?:string}>>(new Map())
type Cited={n:string,url:string,kind:string}
const shown=6
/** The sources of a paragraph beside it. The number leads to the list of sources and the name opens the page. */
function Margin({list}:{list:Cited[]}){
 const known=useContext(Evidence)
 return <ul className="margin" aria-label={t('Kappaleen lähteet','Sources of the paragraph')}>{list.slice(0,shown).map(({n,url,kind})=>{const page=known.get(url);return <li key={n}><span aria-hidden="true">{n}</span><div><Link url={url}>{page?.title||new URL(url).host}</Link><small>{[page?.title&&new URL(url).host,kind].filter(Boolean).join(' · ')}</small>{page?.notice&&<strong>{page.notice}</strong>}</div></li>})}
 {list.length>shown&&<li><small>{t('ja ','and ')}{list.length-shown}{t(' muuta',' more')}</small></li>}</ul>
}
/** The rows of the list of sources: `1. <address> · kind · …`. */
function sourcesIn(lines:string[]){
 const out=new Map<string,Cited>(),sources=['Lähdeluettelo','Sources'],from=lines.findIndex(l=>sources.some(h=>l.trim()==='## '+h))
 if(from<0)return out
 for(const l of lines.slice(from+1)){
  if(/^## /.test(l))break
  const m=/^(\d+)\. (?:<|\[[^\]]*\]\()(https:\/\/[^\s>)]+)[>)](?: · ([^*·]+))?/.exec(l.trim())
  if(m)out.set(m[1],{n:m[1],url:m[2],kind:(m[3]??'').trim()})
 }
 return out
}
const clean=(s:string)=>s.replaceAll('&lt;','<').replace(/\\([\\`*{}[\]<>_()#!|~&])/g,'$1')
function inline(text:string):ReactNode[]{
 const out:ReactNode[]=[],re=/<(https:\/\/[^\s>]+)>|\[([^\]]+)\]\((https:\/\/[^\s)]+)\)|\[(\d+)\]|\*\*(.+?)\*\*|`([^`]+)`|\*([^*\s][^*]*)\*/g
 let at=0,m:RegExpExecArray|null
 while((m=re.exec(text))){
  if(m.index>at)out.push(clean(text.slice(at,m.index)))
  const key=m.index
  if(m[1])out.push(<Link key={key} url={m[1]}/>)
  else if(m[3])out.push(<Link key={key} url={m[3]}>{clean(m[2])}</Link>)
  else if(m[4]){const n=m[4];out.push(<button key={key} type="button" className="cite" aria-label={t('Viite ','Reference ')+n} onClick={()=>document.getElementById('lahde-'+n)?.scrollIntoView({block:'center'})}>{n}</button>)}
  else if(m[5])out.push(<strong key={key}>{inline(m[5])}</strong>)
  else if(m[6])out.push(<code key={key}>{clean(m[6])}</code>)
  else out.push(<em key={key}>{inline(m[7])}</em>)
  at=re.lastIndex
 }
 if(at<text.length)out.push(clean(text.slice(at)))
 return out
}
const cells=(l:string)=>l.trim().replace(/^\||\|$/g,'').split(/(?<!\\)\|/).map(c=>c.trim())
/** The report's Markdown without HTML interpretation: all content goes as text, so the code of a source cannot run. */
export const Markdown=memo(function Markdown({text}:{text:string}){
 const lines=text.split('\n'),out:ReactNode[]=[]
 let i=0,sources=false
 const known=sourcesIn(lines)
 // The sources cited by a paragraph are shown beside it. The list of sources does not cite itself.
 const beside=(key:number,raw:string,node:ReactNode)=>{
  const list=sources?[]:[...new Set([...raw.matchAll(/\[(\d+)\]/g)].map(m=>m[1]))].flatMap(n=>known.get(n)??[])
  out.push(list.length?<div key={key} className="cited"><div>{node}</div><Margin list={list}/></div>:node)
 }
 while(i<lines.length){
  const l=lines[i].trim(),key=i
  if(!l){i++;continue}
  const fence=/^(`{3,})[^`]*$/.exec(l)
  if(fence){
   // An unclosed block must not swallow the rest of the report: then only the opening line is left out.
   const end=lines.findIndex((x,n)=>n>i&&/^`+$/.test(x.trim())&&x.trim().length>=fence[1].length)
   if(end>0)out.push(<pre key={key} className="code">{lines.slice(i+1,end).join('\n')}</pre>)
   i=end>0?end+1:i+1;continue
  }
  const head=/^(#{1,6})\s+(.*)$/.exec(l)
  if(head){
   sources=['Lähdeluettelo','Päättelyn väitteet','Sources','Claims of the reasoning'].includes(head[2])
   const T=(['h2','h2','h3','h4','h5','h5'] as const)[head[1].length-1]
   out.push(<T key={key}>{inline(head[2])}</T>);i++;continue
  }
  if(/^(-{3,}|\*{3,})$/.test(l)){out.push(<hr key={key}/>);i++;continue}
  const pic=/^!\[([^\]]*)\]\((?:kuvat|pictures)\/([\w.-]+)\)$/.exec(l)
  if(pic){out.push(<Picture key={'k-'+pic[2]} name={pic[2]} alt={clean(pic[1])}/>);i++;continue}
  if(l.startsWith('|')&&/^\|?[\s:|-]+\|?$/.test(lines[i+1]?.trim()??'')&&lines[i+1].includes('-')){
   const top=cells(l),rows:string[][]=[]
   i+=2
   while(lines[i]?.trim().startsWith('|'))rows.push(cells(lines[i++]))
   beside(key,[l,...rows.flat()].join(' '),<div className="table-scroll" key={key}><table><thead><tr>{top.map((c,n)=><th key={n}>{inline(c)}</th>)}</tr></thead><tbody>{rows.map((r,n)=><tr key={n}>{r.map((c,k)=><td key={k}>{inline(c)}</td>)}</tr>)}</tbody></table></div>)
   continue
  }
  const item=/^([-*+]|(\d+)[.)])\s+(.*)$/
  if(item.test(l)){
   const list:{n:string,text:string}[]=[],ordered=/^\d/.test(l)
   while(i<lines.length){
    const m=item.exec(lines[i].trim())
    if(m)list.push({n:m[2],text:m[3]})
    else if(lines[i].trim()&&/^\s/.test(lines[i])&&list.length)list[list.length-1].text+=' '+lines[i].trim()
    else break
    i++
   }
   const body=list.map((x,n)=><li key={n} id={sources?'lahde-'+x.n:undefined}>{inline(x.text)}</li>)
   beside(key,list.map(x=>x.text).join(' '),ordered?<ol key={key} start={Number(list[0].n)}>{body}</ol>:<ul key={key}>{body}</ul>);continue
  }
  if(l.startsWith('>')){out.push(<blockquote key={key}>{inline(l.replace(/^>\s*/,''))}</blockquote>);i++;continue}
  const para=[l];i++
  while(i<lines.length&&lines[i].trim()&&!/^(#{1,6}\s|\||>|`{3}|[-*+]\s|\d+[.)]\s)/.test(lines[i].trim()))para.push(lines[i++].trim())
  beside(key,para.join(' '),<p key={key}>{inline(para.join(' '))}</p>)
 }
 return <div className={known.size?'prose noted':'prose'}>{out}</div>
})
