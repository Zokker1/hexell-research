import english from '../../../crates/core/src/english.json'

export type Lang='fi'|'en'
const KEY='hexel.lang'
export const languages:Record<Lang,string>={fi:'Suomi',en:'English'}
/** The chosen language. The first time, an application already in use continues in Finnish, a new one follows the language of Windows. */
function chosen():Lang{
 try{
  const saved=localStorage.getItem(KEY)
  if(saved==='fi'||saved==='en')return saved
  const first:Lang=localStorage.length||navigator.language.toLowerCase().startsWith('fi')?'fi':'en'
  localStorage.setItem(KEY,first)
  return first
 }catch{return 'fi'}
}
export const lang=chosen()
document.documentElement.lang=lang
/** The Finnish and English text are always written side by side, so that neither falls behind. */
export const t=(fi:string,en:string)=>lang==='en'?en:fi
/** The presentation of numbers, times and lists. */
export const locale=t('fi','en-GB')
/** The window is loaded again, so every text changes at once. The studies continue in the background. */
export function speak(next:Lang){
 localStorage.setItem(KEY,next)
 localStorage.removeItem('hexel.report-lang')
 location.reload()
}
const plain=english as Record<string,string>
const patterns=Object.entries(plain).filter(([fi])=>fi.includes('{}')).map(([fi,en])=>[fi.split('{}'),en.split('{}')] as const)
/** A message of the backend in the language of the user interface. The backend answers in Finnish, and the counterparts are in a shared list. */
export function told(e:unknown){
 const fi=String(e)
 if(lang==='fi'||plain[fi])return lang==='fi'?fi:plain[fi]
 for(const [[a,b],[x,y]] of patterns)if(fi.startsWith(a)&&fi.endsWith(b))return x+fi.slice(a.length,fi.length-b.length)+y
 return fi
}
