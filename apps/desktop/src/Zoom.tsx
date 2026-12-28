import {useEffect,useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {t,told} from './lang'

// The same steps as in browsers. Rust limits the value to 0.5–3.
const steps=[.5,.67,.75,.8,.9,1,1.1,1.25,1.5,1.75,2,2.5,3]
const KEY='hexel.zoom'

function saved(){
 try{const n=Number(localStorage.getItem(KEY));return steps.includes(n)?n:1}catch{return 1}
}
function pressed(e:KeyboardEvent):-1|0|1|null{
 // AltGr shows in Windows as the combination Ctrl+Alt, and it is not zooming.
 if(!e.ctrlKey||e.altKey||e.metaKey)return null
 if(e.key==='+'||(e.key==='='&&e.code==='Equal'))return 1
 if(e.key==='-')return -1
 return e.key==='0'?0:null
}

export function Zoom(){
 const [shown,show]=useState('')
 useEffect(()=>{
  let level=saved(),wheel=0,timer=0
  const say=(text:string)=>{show(text);clearTimeout(timer);timer=window.setTimeout(()=>show(''),1500)}
  const apply=(next:number)=>invoke('zoom_set',{factor:next})
  const move=(way:-1|0|1)=>{
   const next=way?steps[Math.min(steps.length-1,Math.max(0,steps.indexOf(level)+way))]:1
   level=next
   try{localStorage.setItem(KEY,String(next))}catch{}
   apply(next).then(()=>say(t('Koko ','Size ')+Math.round(next*100)+t(' %','%'))).catch(e=>say(told(e)))
  }
  const key=(e:KeyboardEvent)=>{const way=pressed(e);if(way===null)return;e.preventDefault();move(way)}
  const roll=(e:WheelEvent)=>{
   if(!e.ctrlKey)return
   e.preventDefault()
   // A touchpad sends many small movements, a mouse one large one. Zooming reduces the reading.
   wheel+=e.deltaY*level
   if(Math.abs(wheel)<50)return
   move(wheel<0?1:-1);wheel=0
  }
  if(level!==1)apply(level).catch(e=>say(told(e)))
  window.addEventListener('keydown',key)
  window.addEventListener('wheel',roll,{passive:false})
  return()=>{clearTimeout(timer);window.removeEventListener('keydown',key);window.removeEventListener('wheel',roll)}
 },[])
 return <div role="status" aria-label={t('Näkymän koko','Size of the view')} className={shown?'zoom-note':undefined}>{shown}</div>
}
