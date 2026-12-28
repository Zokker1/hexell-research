import {useEffect,useRef,type ReactNode} from 'react'

/** The line icons of the user interface. They are decorations: the meaning is always in the text beside them or in the name of the button. */
const paths={
 search:'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14M20 20l-4-4',
 moon:'M20 14.5A8 8 0 1 1 9.5 4 6.5 6.5 0 0 0 20 14.5',
 sun:'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M18.7 5.3l-1.4 1.4M6.7 17.3l-1.4 1.4',
 globe:'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
 sliders:'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4',
 link:'M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1',
 clip:'M8 12l6-6a3 3 0 0 1 4 4l-8 8a5 5 0 0 1-7-7l8-8',
 check:'M5 12l5 5 9-10',
 trash:'M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3',
}
export function Icon({name,size=18}:{name:keyof typeof paths,size?:number}){
 return <svg className="icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true"><path d={paths[name]} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"/></svg>
}
/** A list of actions that opens. Closes on a choice, on the Esc key and when the user moves elsewhere. */
export function Menu({label,children}:{label:string,children:ReactNode}){
 const box=useRef<HTMLDetailsElement>(null)
 useEffect(()=>{
  const away=(e:Event)=>{if(box.current?.open&&!box.current.contains(e.target as Node))box.current.open=false}
  document.addEventListener('pointerdown',away);document.addEventListener('focusin',away)
  return()=>{document.removeEventListener('pointerdown',away);document.removeEventListener('focusin',away)}
 },[])
 return <details className="menu" ref={box} onKeyDown={e=>{if(e.key==='Escape'&&box.current?.open){box.current.open=false;box.current.querySelector('summary')?.focus()}}}>
 <summary>{label}</summary><div onClick={()=>{if(box.current)box.current.open=false}}>{children}</div></details>
}
