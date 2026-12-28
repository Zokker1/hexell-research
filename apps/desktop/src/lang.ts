import english from '../../../crates/core/src/english.json'

export type Lang='fi'|'en'
const KEY='hexel.lang'
export const languages:Record<Lang,string>={fi:'Suomi',en:'English'}
/** Valittu kieli. Ensimmäisellä kerralla ennestään käytössä ollut sovellus jatkaa suomeksi, uusi seuraa Windowsin kieltä. */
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
/** Suomen- ja englanninkielinen teksti kirjoitetaan aina vierekkäin, jotta toinen ei jää jälkeen. */
export const t=(fi:string,en:string)=>lang==='en'?en:fi
/** Lukujen, kellonaikojen ja luetteloiden esitystapa. */
export const locale=t('fi','en-GB')
/** Ikkuna ladataan uudelleen, joten jokainen teksti vaihtuu kerralla. Tutkimukset jatkuvat taustalla. */
export function speak(next:Lang){
 localStorage.setItem(KEY,next)
 localStorage.removeItem('hexel.report-lang')
 location.reload()
}
const plain=english as Record<string,string>
const patterns=Object.entries(plain).filter(([fi])=>fi.includes('{}')).map(([fi,en])=>[fi.split('{}'),en.split('{}')] as const)
/** Taustan ilmoitus käyttöliittymän kielellä. Tausta vastaa suomeksi, ja vastineet ovat yhteisessä luettelossa. */
export function told(e:unknown){
 const fi=String(e)
 if(lang==='fi'||plain[fi])return lang==='fi'?fi:plain[fi]
 for(const [[a,b],[x,y]] of patterns)if(fi.startsWith(a)&&fi.endsWith(b))return x+fi.slice(a.length,fi.length-b.length)+y
 return fi
}
