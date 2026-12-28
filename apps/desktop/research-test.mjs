import {session,home,log} from './session.mjs'
import path from 'node:path'
import {mkdir,readFile,readdir,rm,writeFile} from 'node:fs/promises'
import {setTimeout as pause} from 'node:timers/promises'
const mode=process.argv[2]
if(mode==='broken')process.env.HEXEL_BREAK_WRITER='yes'
// The writer is cut off for as long as the file exists.
const cut=path.join(home,'katko')
if(mode==='kesken'){await writeFile(cut,'');process.env.HEXEL_BREAK_WRITER=cut}
if(mode==='models')process.env.HEXEL_FIXTURE_CATALOG='yes'
await session(mode,async({page,see,press})=>{
 const folder=path.join(home,'Työkansio')
 if(mode==='folder'){
 await mkdir(folder)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),folder)
 await page.reload()
 await see(folder+'\\Hexell Research')
 }
 if(mode==='normal'){
 await see('Tutkimus tarvitsee vielä')
 await press('Asetukset')
 // The limits and prices come from the model, the user does not enter them.
 await see('Rajat ja hinnat tulevat mallista automaattisesti')
 await see('1 048 576'.replaceAll(' ','\u00a0'))
 // The sidebar stays in place when a long page is scrolled (D54).
 await page.evaluate(()=>window.scrollTo(0,document.documentElement.scrollHeight))
 const side=await page.evaluate(()=>({y:window.scrollY,top:document.querySelector('aside').getBoundingClientRect().top}))
 // Display scaling may round the position by a fraction of a pixel. The fault shows as a shift of the whole length of the scroll.
 if(!(side.y>0&&Math.abs(side.top)<1))throw Error('Sivupalkki vierii sivun mukana: '+JSON.stringify(side))
 await page.evaluate(()=>window.scrollTo(0,0))
 await page.getByLabel('Mallipalvelu').selectOption('ollama')
 await page.getByLabel('Malli',{exact:true}).fill('testi')
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 await see('127.0.0.1:11434/api/chat')
 // The image model and its price are ready, the key is missing.
 if(await page.getByLabel('Kuvamalli').inputValue()!=='meta/muse-image-2')throw Error('Kuvamallin oletus puuttuu')
 await page.getByLabel('OpenRouter-avain kuville').waitFor()
 await page.screenshot({path:path.join(home,'providers.png'),fullPage:true})
 await page.getByLabel('Mallipalvelu').selectOption('deepseek')
 await press('+ Uusi tutkimus')
 await see('Tarvitsee OpenRouter-avaimen')
 if(await page.locator('[name=pictures]').isEnabled())throw Error('Kuvat valittavissa ilman avainta')
 // Without a Brave key the web search is off, but the databases can be chosen.
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 await see('Tarvitsee Brave-avaimen')
 const web=page.getByRole('switch',{name:/Verkkohaku/})
 if(await web.isEnabled()||await web.isChecked()||!await page.getByRole('switch',{name:/Tiedejulkaisut/}).isChecked())throw Error('Kytkimet ilman avaimia')
 if(await page.getByText('Brave-hakuavain').count())throw Error('Brave-avainta vaaditaan turhaan')
 // Changing the search service: its own key and its own price, and the front page names the chosen service.
 await press('Asetukset')
 const engine=page.getByLabel('Hakupalvelu'),fee=page.getByLabel('Yhden haun hinta (USD)')
 await page.getByLabel('Brave-avain').waitFor()
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 if(await engine.inputValue()!=='brave'||await fee.inputValue()!=='0.005')throw Error('Hakupalvelun oletus')
 await fee.fill('0.004')
 await engine.selectOption('tavily')
 await page.getByLabel('Tavily-avain').waitFor();await see('1 000 hakua kuukaudessa')
 if(await fee.inputValue()!=='0'||await page.getByLabel('Brave-avain').count())throw Error('Tavilyn hinta tai avain')
 await page.evaluate(()=>window.scrollTo(0,0))
 await page.screenshot({path:path.join(home,'tavily.png'),fullPage:true})
 await press('+ Uusi tutkimus')
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 await see('Tarvitsee Tavily-avaimen')
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 await see('Tavily-hakuavain')
 // The choice and the price of each are kept. The old saved price was Brave's.
 await page.reload();await press('Asetukset')
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 if(await engine.inputValue()!=='tavily')throw Error('Hakupalvelu ei säily')
 await engine.selectOption('brave')
 if(await fee.inputValue()!=='0.004')throw Error('Braven hinta katosi')
 await page.evaluate(()=>{const c=JSON.parse(localStorage.getItem('hexel.model'));delete c.engine;delete c.prices;c.search=3000;localStorage.setItem('hexel.model',JSON.stringify(c))})
 await page.reload();await press('Asetukset')
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 if(await engine.inputValue()!=='brave'||await fee.inputValue()!=='0.003')throw Error('Vanhan asetuksen hinta')
 await fee.fill('0.005')
 await press('+ Uusi tutkimus')
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 await page.screenshot({path:path.join(home,'custom-keyless.png'),fullPage:true})
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 }
 if(mode==='compute'){
 // The model's responses are recordings, but the calculations are run in a real isolated Python.
 await page.locator('[name=goal]').fill('Laske kävijämäärä vuodelle 2026')
 await page.locator('[name=pictures]').uncheck()
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await page.getByText('VERKKO · Valmis').first().waitFor({timeout:40000})
 await see('Laskelma 1. Montako kävijää on odotettavissa vuonna 2026?')
 await see('Tulos: Kävijöitä vuonna 2026: 40\u00a0170.')
 await see('Jos vuosikasvu on 1–5\u00a0%, Kävijöitä vuonna 2026 on 39\u00a0390–40\u00a0950.')
 await page.getByText('Laskelma 1.').scrollIntoViewIfNeeded()
 await page.screenshot({path:path.join(home,'compute.png')})
 await page.getByRole('tab',{name:'Muistiinpanot'}).click()
 await page.getByText('Laskelmat (1)').click();await page.getByText('Koodi',{exact:true}).click()
 await see('Vahvistettu');await see("return {'arvio': v['nyt'] * (1 + v['kasvu'] / 100)}")
 await page.screenshot({path:path.join(home,'compute-notes.png'),fullPage:true})
 return
 }
 if(mode==='lab'){
 // The model's responses are recordings, but the faulty and the corrected program are run in real isolation.
 await mkdir(folder)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),folder)
 await page.reload()
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 const lab=page.getByRole('switch',{name:/Laboratorio/}),price=()=>page.locator('[name=limit]').getAttribute('placeholder')
 if(!await lab.isChecked())throw Error('Laboratorio ei ole oletuksena päällä')
 const dear=Number(await price());await lab.setChecked(false)
 if(!(Number(await price())<dear))throw Error('Arvio ei huomioi laboratoriota')
 await lab.setChecked(true)
 await lab.scrollIntoViewIfNeeded();await page.screenshot({path:path.join(home,'lab-start.png')})
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 await page.locator('[name=goal]').fill('Kokeile, kannattaako kolmen oven pelissä vaihtaa ovea')
 await page.locator('[name=pictures]').uncheck()
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 // The libraries are copied the first time.
 await page.getByText('VERKKO · Valmis').first().waitFor({timeout:80000})
 await see('Koe 1. Kannattaako kolmen oven pelissä vaihtaa ovea?');await see('Päätulos oli vertailukohtaa parempi 5/5 ajossa.');await see('Ohjelmaa korjattiin kerran ennen hyväksyttyä ajoa.')
 await page.getByText('Koe 1.').first().scrollIntoViewIfNeeded();await page.screenshot({path:path.join(home,'lab.png')})
 await page.getByRole('tab',{name:'Kokeet (1)'}).click()
 await see('Tulos tukee oletusta');await see('Puhuisi vastaan')
 for(const d of await page.locator('.trials details > summary').all())await d.click()
 await see("NameError: name 'pelit' is not defined (rivi 5");await see('return {\'vaihto\': 100 * (pelit - pysy) / pelit')
 await page.screenshot({path:path.join(home,'lab-tab.png'),fullPage:true})
 const [h]=(await page.evaluate(async()=>{const i=window.__TAURI_INTERNALS__.invoke,[id]=await i('run_list');return i('library_get',{id})})).trials
 const share=Number(h.table[0].mean.replace(',','.').replace(/[^0-9.]/g,''))
 if(!(share>64&&share<69)||h.repeats!==5||!h.tools[0].startsWith('Python 3.'))throw Error('Tulos ei ole ajettu: '+JSON.stringify(h.table))
 // The corrected program supports a size. The trial run raised the size to full because the program is fast, and the output of the trial runs is not shown to the checker.
 if(h.scale!==1)throw Error('Esiajo ei valinnut täyttä kokoa: '+h.scale)
 const base=path.join(folder,'Hexell Research'),[dir]=await readdir(base),code=await readFile(path.join(base,dir,'kokeet','koe-1.py'),'utf8')
 if(!code.includes('Kannattaako kolmen oven')||!code.includes('def run(seed, scale=1.0):'))throw Error('Kokeen ohjelma puuttuu kansiosta')
 return
 }
 if(mode==='invent'){
 // Invention mode: one proposal, its novelty and an experiment. The model's responses are recordings, but the program of the experiment is really run.
 await mkdir(folder)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),folder)
 await page.reload()
 await page.getByRole('radio',{name:/Keksi uutta/}).check()
 const turn=(name,on)=>page.getByRole('switch',{name}).setChecked(on),price=async()=>Number(await page.locator('[name=limit]').getAttribute('placeholder'))
 if(await page.getByRole('switch').count()!==9||await page.locator('[name=inquiry],[name=compute],[name=science]').count())throw Error('Keksimistavan kytkimet')
 const dear=await price();await turn(/Laboratorio/,false)
 await see('Ehdotusta ei kokeilla.');if(!(await price()<dear))throw Error('Arvio ei huomioi laboratoriota')
 const feeds=[/Verkkohaku/,/Tiedejulkaisut/,/arXiv-esijulkaisut/,/Kliiniset kokeet/,/Lääkkeiden valmisteselosteet/,/Ravintolisät/,/Takaisinvetojen tarkistus/]
 for(const n of feeds)await turn(n,false)
 await see('Uutuutta ei tarkisteta.');await page.screenshot({path:path.join(home,'invent-own.png'),fullPage:true})
 // The choices are this mode's own, and they are kept.
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 if(!await page.getByRole('switch',{name:/Verkkohaku/}).isChecked()||!await page.getByRole('switch',{name:/Laboratorio/}).isChecked())throw Error('Valinta vuoti toiseen tilaan')
 await page.reload();await page.getByRole('radio',{name:/Keksi uutta/}).check();await see('Uutuutta ei tarkisteta.')
 for(const n of [...feeds,/Laboratorio/])await turn(n,true)
 await turn(/Havainnekuvat/,false)
 const start=async goal=>{
 await page.locator('[name=goal]').fill(goal);await page.locator('[name=limit]').fill('1')
 if(!await page.locator('[name=consent]').isChecked())await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita keksiminen'}).click()
 }
 await see('vertaa 5 ideaa ja kokeilee enintään 2 versiota, noin 40 lähdettä')
 await page.screenshot({path:path.join(home,'invent-start.png'),fullPage:true})
 await start('Keksi parempi tapa jakaa kävijät kassoille. Tee siitä myös PDF.')
 await page.getByText('VERKKO · Valmis').first().waitFor({timeout:80000})
 await see('Ratkaistava ongelma:');await see('Onko idea uusi?');await see('Lyhentääkö kahden jonon vilkaisu pisintä jonoa?')
 const code='kun kävijä saapuu:\n    a ← satunnainen kassa\n    b ← satunnainen kassa\n    jos L[a] ≤ L[b]:\n        ohjaa kassalle a'
 if(!(await page.locator('.report pre.code').innerText()).startsWith(code))throw Error('Pseudokoodi ei ole raportissa sellaisenaan')
 await page.locator('pre.code').scrollIntoViewIfNeeded();await page.screenshot({path:path.join(home,'invent-report.png'),fullPage:true})
 await page.getByRole('tab',{name:'Ehdotukset (3)'}).click()
 await see('Ratkaistava ongelma:');await see('Valinnan tekee näyttö eikä kävijä.');await see('lehti.example');await see('tuki ehdotusta');await see('Työt saapuvat tasaisesti.')
 for(const d of await page.locator('.trials details > summary').all())await d.click()
 await see('jäi varalle');await see('mallin muistista, ei tarkistettu')
 await page.screenshot({path:path.join(home,'invent-tab.png'),fullPage:true})
 await page.getByRole('tab',{name:'Kokeet (1)'}).click();await see('Kokeiltu ehdotus');await see('Tulos riippuu oletuksesta');await see('Työt saapuvat tasaisesti.')
 const lib=await page.evaluate(async()=>{const i=window.__TAURI_INTERNALS__.invoke,[id]=await i('run_list');return i('library_get',{id})})
 const [mean,base]=lib.trials[0].table.map(m=>Number(m.mean.replace(',','.').replace(/[^0-9.]/g,'')))
 if(!(mean<base/2)||lib.trials[0].repeats!==5||lib.early!==null)throw Error('Koetta ei ajettu: '+JSON.stringify(lib.trials[0].table))
 const at=path.join(folder,'Hexell Research'),[dir]=await readdir(at)
 let pdf
 for(let i=0;i<50&&!pdf;i++){try{pdf=await readFile(path.join(at,dir,'raportti.pdf'))}catch{await pause(200)}}
 const md=await readFile(path.join(at,dir,'raportti.md'),'utf8'),notes=await readFile(path.join(at,dir,'muistiinpanot.md'),'utf8')
 if(!md.replaceAll('\r\n','\n').includes('```\n'+code)||!pdf?.includes('/F3 8.6 Tf')||!md.startsWith('# Kahden jonon vilkaisu kassoille')||!notes.includes('## Ideat')||!notes.includes('Vuorolappu portilta'))throw Error('Ehdotus puuttuu tiedostoista')
 // Finishing before the proposal: Hexell tells what will be left out, and declining lets the work continue.
 const asked=[];let answer=false
 page.on('dialog',d=>{asked.push(d.message());return answer?d.accept():d.dismiss()})
 await press('+ Uusi tutkimus');await start('Keksi hitaasti uusi jonotapa')
 // The token meter is right below the costs (D58).
 await page.locator('.meter:has-text("Kulut") + .meter').filter({hasText:/Tokenit\s*[1-9][\s\S]*kirjoitettu [1-9]/}).waitFor()
 // The time advances during the run (D59).
 await page.locator('.meter').filter({hasText:/Aika\s*[1-9]\d* s\s*Aloitettu \d/}).waitFor()

 await page.waitForFunction(async()=>{const i=window.__TAURI_INTERNALS__.invoke,all=await i('run_list');for(const id of all){const r=await i('run_snapshot',{id});if(r.objective.startsWith('Keksi hitaasti'))return (await i('library_get',{id})).notes.length>0}return false},null,{timeout:30000})
 await press('Viimeistele');await page.waitForTimeout(500)
 if(asked.length!==1||!asked[0].startsWith('Ehdotus ei ole vielä valmis.'))throw Error('Varoitus puuttuu: '+asked)
 await see('VERKKO · Tutkii')
 answer=true;await press('Viimeistele')
 await page.getByText('VERKKO · Osittain valmis').first().waitFor({timeout:40000})
 await see('Yhtään ehdotusta ei syntynyt.');await see('Kehittäminen jäi kesken, koska tutkimus viimeisteltiin ennen sen loppua.')
 if(await page.getByText('Ehdotuksen kirjoitti kielimalli').count())throw Error('Puuttuvaa ehdotusta kuvataan kirjoitetuksi')
 await page.screenshot({path:path.join(home,'invent-early.png'),fullPage:true})
 return
 }
 if(mode==='context'){
 // Two long sources: an overview is made, and the writer gets missing information from a page already read.
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 await page.locator('[name=goal]').fill('Kokoa kävijät jaksoittain')
 await page.locator('[name=pictures]').uncheck()
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await page.getByText('VERKKO · Valmis').first().waitFor({timeout:60000})
 await see('Kävijät laskettiin portin laskurilla vuonna 2024.');await see('Kirjoittaja pyysi tarkennuksia 1 lähteestä. Ne luettiin uudelleen, ja niistä saatiin 1 uusi muistiinpano.')
 await page.getByRole('tab',{name:'Muistiinpanot'}).click()
 await page.getByText('Kirjoittajan tarkennukset').click();await see('Miten kävijät laskettiin?');await see('1 uusi muistiinpano')
 await page.getByText('Paljonko kävijöitä oli eri jaksoilla?').click()
 await see('Tilannekuva');await see('Ensimmäisellä jaksolla kävijöitä oli 1 010.');await see('Vuodet antavat eri kuvan kävijöiden määrästä.')
 await page.screenshot({path:path.join(home,'context.png'),fullPage:true})
 const lib=await page.evaluate(async()=>{const i=window.__TAURI_INTERNALS__.invoke,[id]=await i('run_list');return i('library_get',{id})})
 // A made-up number is replaced with the note's own text, and a page is not counted as two sources.
 if(JSON.stringify(lib.overviews).includes('999 999')||lib.overviews[0].known.length!==2)throw Error('Tilannekuvassa on keksitty luku')
 if(lib.pages.filter(p=>p.status==='read').length!==new Set(lib.pages.map(p=>p.url)).size)throw Error('Uudelleen luettu sivu laskettiin kahdesti')
 return
 }
 if(mode==='free'){
 // A free model for pictures with a saved key: the backend provider fills in by itself, the terms are shown before the start and the requests cause no cost.
 await page.locator('[name=consent]').check();await press('Asetukset')
 await page.getByLabel('Mallipalvelu').selectOption('openrouter')
 await page.getByLabel('Malli',{exact:true}).fill('tekija/malli:free')
 await see('Käytetään kuville tallennettua avainta');await see('ja tänään jäljellä on 47 / 50')
 await page.waitForFunction(()=>[...document.querySelectorAll('input')].some(v=>v.value==='tarjoaja'))
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 await see('https://openrouter.ai/api/v1/chat/completions')
 // A test without a network does not get the model catalogue, so the limits are given by hand. The price is zero.
 for(const [k,v] of [['Konteksti (tokenia)','1048576'],['Pisin vastaus (tokenia)','131072'],['Syötteen hinta (USD / miljoona tokenia)','0'],['Vastauksen hinta (USD / miljoona tokenia)','0']])await page.getByLabel(k).fill(v)
 await see('maksuton')
 await page.screenshot({path:path.join(home,'free-settings.png'),fullPage:true})
 await press('+ Uusi tutkimus')
 await see('voi tallentaa lähetetyt tekstit ja käyttää niitä koulutukseen. Älä käytä sitä')
 const terms=page.locator('label:has([name=consent])')
 if(!(await terms.innerText()).includes('OpenRouter')||!(await terms.innerText()).includes('Ilmaisen mallin tarjoaja voi tallentaa'))throw Error('Lupateksti ei kerro ilmaismallin ehtoja')
 if(await page.locator('[name=consent]').isChecked())throw Error('Vanha lupa kelpasi uudelle palvelulle')
 await page.locator('[name=goal]').fill('Kävijät ilmaismallilla')
 await page.locator('[name=pictures]').uncheck()
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.screenshot({path:path.join(home,'free-start.png'),fullPage:true})
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await page.getByText('VERKKO · Valmis').first().waitFor({timeout:60000})
 await page.screenshot({path:path.join(home,'free-report.png'),fullPage:true})
 return
 }
 if(mode==='pitka'){
 // A long question is shortened in the title and the library, and it can be opened in full (D57).
 const goal='Kävijät pitkällä kysymyksellä. '+'Selvitä myös, miten kävijät laskettiin ja mitä luvuista voi päätellä. '.repeat(14)+'LOPPU.'
 const ask=async v=>{await page.locator('[name=goal]').fill(v);await page.locator('[name=limit]').fill('1');await page.locator('[name=consent]').check();await page.getByRole('button',{name:'Aloita tutkimus'}).click();await see('VERKKO · Valmis')}
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 await ask(goal)
 const high=s=>page.locator(s).first().evaluate(e=>e.getBoundingClientRect().height),short=await high('h1'),row=await high('.run-row')
 if(short>80||row>80)throw Error('Pitkä kysymys vie tilaa: '+short+' / '+row)
 await page.screenshot({path:path.join(home,'pitka.png')})
 // The tokens are shown beside the costs also in a finished study (D58).
 if(!/USD · [1-9][\d\s]* tokenia/.test(await page.locator('.report > p.nums').innerText()))throw Error('Tokenit puuttuvat raportista')
 await press('Näytä koko kysymys')
 if(!(await page.locator('h1').innerText()).endsWith('LOPPU.')||await high('h1')<short*2)throw Error('Kysymys ei aukea kokonaan')
 await page.screenshot({path:path.join(home,'pitka-auki.png')})
 await press('Näytä vähemmän')
 if(Math.abs(await high('h1')-short)>1)throw Error('Kysymys ei sulkeudu')
 // A short question is shown in full without a button.
 await press('+ Uusi tutkimus');await ask('Kävijät lyhyesti')
 if(await page.getByRole('button',{name:'Näytä koko kysymys'}).count())throw Error('Turha painike lyhyessä kysymyksessä')
 return
 }
 if(mode==='kirjasto'){
 // A study can be permanently deleted from the library after a confirmation, but not in the middle of the work (D54).
 const asked=[]
 await press('Asetukset')
 await page.locator('summary').filter({hasText:'Muut toiminnot ja testaus'}).click()
 await press('Aloita demo')
 const row=page.locator('.run-row').first(),del=row.locator('.run-delete')
 await row.waitFor()
 const phase=()=>row.getAttribute('data-phase')
 if(await phase()==='running'){
  if(!await del.isDisabled())throw Error('Käynnissä olevan tutkimuksen voi poistaa')
  await press('Lopeta heti')
 }
 await page.waitForFunction(()=>['completed','partial','stopped'].includes(document.querySelector('.run-row')?.dataset.phase))
 if(await del.isDisabled())throw Error('Päättynyttä tutkimusta ei voi poistaa')
 page.once('dialog',d=>{asked.push(d.message());d.dismiss()})
 await del.click()
 await page.waitForTimeout(500)
 const kept=await page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('run_list'))
 if(kept.length!==1||await page.locator('.run-row').count()!==1)throw Error('Peruttu vahvistus poisti tutkimuksen')
 if(!asked[0]?.includes('Poistetaanko tutkimus pysyvästi?')||!asked[0].includes('eikä niitä voi palauttaa'))throw Error('Vahvistus: '+asked[0])
 await page.screenshot({path:path.join(home,'library-before-delete.png'),fullPage:true})
 page.once('dialog',d=>d.accept())
 await del.click()
 await see('Ei vielä tutkimuksia')
 const left=await page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('run_list'))
 if(left.length)throw Error('Tutkimus jäi tietokantaan: '+left)
 await page.screenshot({path:path.join(home,'library-after-delete.png'),fullPage:true})
 return
 }
 if(mode==='models'){
 // The OpenRouter list can show only free models (D53). The choice is remembered, and the filter does not change the chosen model.
 await press('Asetukset')
 await page.getByLabel('Mallipalvelu').selectOption('openrouter')
 const pick=page.getByRole('combobox',{name:/^Malli(\s|$)/}),only=page.locator('[name=free-only]'),role=page.getByRole('combobox',{name:/^Kirjoittaja(\s|$)/})
 const names=async list=>JSON.stringify(await list.locator('option').allInnerTexts())
 const expect=async(list,want)=>{const got=await names(list);if(got!==JSON.stringify(want))throw Error('Vaihtoehdot: '+got)}
 await see('Näytä vain ilmaiset mallit (2 / 5)')
 if(await only.isChecked())throw Error('Suodatin oli valmiiksi päällä')
 await expect(pick,['Valitse malli','kolmas/kallis','tekija/malli:free','tekija/iso','toinen/nopea:free','toinen/pieni'])
 await only.check()
 await expect(pick,['Valitse malli','tekija/malli:free','toinen/nopea:free'])
 await pick.selectOption('toinen/nopea:free')
 await page.waitForFunction(()=>[...document.querySelectorAll('input')].some(v=>v.value==='tarjoaja'))
 await see('maksuton');await see('ja tänään jäljellä on 47 / 50')
 await page.locator('summary').filter({hasText:'Lisäasetukset'}).click()
 await expect(role,['Sama kuin yllä','tekija/malli:free','toinen/nopea:free'])
 // A paid choice stays selected and visible when the filter is switched back on.
 await only.uncheck()
 await expect(pick,['kolmas/kallis','tekija/malli:free','tekija/iso','toinen/nopea:free','toinen/pieni'])
 await pick.selectOption('kolmas/kallis')
 await see('syöte 3,00 USD ja vastaus 12,00 USD')
 await only.check()
 await expect(pick,['kolmas/kallis','tekija/malli:free','toinen/nopea:free'])
 if(await pick.inputValue()!=='kolmas/kallis')throw Error('Suodatin vaihtoi valitun mallin')
 await page.screenshot({path:path.join(home,'models-free-only.png'),fullPage:true})
 await page.reload();await see('Versio 0.1.0');await press('Asetukset')
 await see('Näytä vain ilmaiset mallit (2 / 5)')
 if(!await only.isChecked()||await pick.inputValue()!=='kolmas/kallis')throw Error('Suodatin tai malli ei säilynyt')
 // The filter concerns only OpenRouter.
 await page.getByLabel('Mallipalvelu').selectOption('deepseek')
 await see('Rajat ja hinnat tulevat mallista automaattisesti')
 if(await only.count())throw Error('Suodatin näkyy DeepSeekillä')
 return
 }
 if(mode==='own'){
 // All sources off: the answer is made of the model's own claims, and nothing is sent to the network.
 await mkdir(folder)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),folder)
 await page.reload()
 await page.getByRole('radio',{name:/Mukautettu/}).check()
 for(const n of [/Verkkohaku/,/Tiedejulkaisut/,/arXiv-esijulkaisut/,/Kliiniset kokeet/,/Lääkkeiden valmisteselosteet/,/Ravintolisät/,/Takaisinvetojen tarkistus/,/Havainnekuvat/])await page.getByRole('switch',{name:n}).setChecked(false)
 await see('Tutkimus ilman lähteitä.');await see('enintään 3 kierrosta')
 const probe=page.getByRole('switch',{name:/Oletusten koettelu/})
 if(await probe.isEnabled()||!await probe.isChecked())throw Error('Tarkistaja ei ole pois kytkettävissä')
 const terms=await page.locator('label:has([name=consent])').innerText()
 if(!/^\s*Kysymyksen saa lähettää palvelulle DeepSeek\.\s*$/.test(terms))throw Error('Lupateksti: '+terms)
 await page.locator('[name=goal]').fill('Päättele, montako kättelyä kymmenen ihmisen ryhmässä syntyy. Tee siitä myös PDF.')
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.screenshot({path:path.join(home,'own-start.png'),fullPage:true})
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await page.getByText('ILMAN LÄHTEITÄ · Valmis').first().waitFor({timeout:40000})
 await see('Tämä raportti on tehty ilman lähteitä.');await see('Laskelma 1. Antaako parien luetteleminen saman tuloksen kuin kaava?');await see('Tulos: Kättelyjä: 45.')
 await see('Hylätyt väitteet');await see('Miksi hylättiin:');await see('Neljällä ihmisellä kättelyjä on 6 ja kahdeksalla 28, ei 12.')
 await see('Päättelyn väitteet');await see('Teemojen päätelmät')
 const body=await page.locator('article.report').innerText()
 for(const v of ['https://','Lähdeluettelo','Hakuja','hexel:'])if(body.includes(v))throw Error('Raportissa on '+v)
 if(await page.getByRole('tab',{name:'Lähteet'}).count())throw Error('Lähteet-välilehti ilman lähteitä')
 await page.screenshot({path:path.join(home,'own.png'),fullPage:true})
 // A reference leads to the claim on which it is based.
 await page.locator('.cite').first().click();await page.locator('#lahde-1').waitFor()
 await page.getByRole('tab',{name:'Muistiinpanot'}).click()
 for(const d of await page.locator('details.theme > summary').all())await d.click()
 await see('Kumottiin');await see('nojaa väitteeseen 2');await see('ryhmän koko: 10 (oletus)')
 await page.screenshot({path:path.join(home,'own-notes.png'),fullPage:true})
 const lib=await page.evaluate(async()=>{const i=window.__TAURI_INTERNALS__.invoke,[id]=await i('run_list');return i('library_get',{id})})
 if(lib.queries.length||lib.pages.length||lib.notes.length||lib.thoughts.length!==6)throw Error('Kirjasto: '+JSON.stringify([lib.queries,lib.pages,lib.thoughts.length]))
 const base=path.join(folder,'Hexell Research'),[dir]=await readdir(base)
 let pdf
 for(let i=0;i<50&&!pdf;i++){try{pdf=await readFile(path.join(base,dir,'raportti.pdf'))}catch{await pause(200)}}
 if(!pdf)throw Error('raportti.pdf puuttuu')
 const md=await readFile(path.join(base,dir,'raportti.md'),'utf8'),notes=await readFile(path.join(base,dir,'muistiinpanot.md'),'utf8')
 if(!md.includes('**Tämä raportti on tehty ilman lähteitä.')||md.includes('https://')||!notes.includes('Tarkistajan arvio'))throw Error('Tiedostot eivät kerro lähteettömyydestä')
 await page.getByRole('tab',{name:'Raportti'}).click();await press('Tallenna Word');await see('Tallennettu: ')
 return
 }
 if(mode==='inquiry'){
 // Hexell chooses a claim, looks for counter-evidence to it and tells in the report that it did not hold.
 await page.locator('[name=goal]').fill('Koettele kävijämäärä')
 await page.locator('[name=pictures]').uncheck()
 await page.locator('[name=limit]').fill('1')
 await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await see('VERKKO · Valmis')
 await see('Hexell poimi aineistosta väitteen, jonka varassa vastaus lepää, ja etsi sille vastanäyttöä 1 haulla.')
 await see('Arvio: vastanäyttö on vahvempaa kuin tuki.')
 if(await page.getByText('Väite kumoutuisi, jos').count())throw Error('Kumotulle väitteelle ei kuulu kumoamisehtoa')
 await page.getByText('Arvio: vastanäyttö').scrollIntoViewIfNeeded()
 await page.screenshot({path:path.join(home,'inquiry.png')})
 await page.getByRole('tab',{name:'Muistiinpanot'}).click()
 await page.getByText('Koetellut oletukset').click()
 await see('Laskuri oli rikki tammikuun');await see('tukee 0, vastaan 1 muistiinpano')
 await page.screenshot({path:path.join(home,'inquiry-notes.png')})
 return
 }
 if(mode==='kesken'){
 // A report that ended before the summary is written to the end from the saved material (D61).
 await mkdir(folder)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),folder);await page.reload()
 const asked=[];let answer=false
 page.on('dialog',d=>{asked.push(d.message());return answer?d.accept():d.dismiss()})
 const more=page.getByRole('button',{name:'Kirjoita raportti loppuun'})
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 await page.locator('[name=goal]').fill('Kävijät 2025, tee myös PDF');await page.locator('[name=limit]').fill('1');await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 await see('VERKKO · Tauolla')
 if(await more.count())throw Error('Painike näkyy, vaikka tutkimusta voi jatkaa')
 await page.getByLabel('Viimeistelyaika').selectOption('0');await press('Viimeistele')
 await see('VERKKO · Osittain valmis');await see('Raportti jäi kesken.')
 const state=()=>page.evaluate(async()=>{const i=window.__TAURI_INTERNALS__.invoke,[id]=await i('run_list'),r=await i('run_snapshot',{id}),l=await i('library_get',{id});return {id,phase:r.phase,epoch:r.epoch,unwritten:l.unwritten,pages:l.pages.length,queries:l.queries.length,notes:l.notes.length}})
 if(await page.getByText('Raportti ilmestyy tähän').count())throw Error('Päättynyt tutkimus lupaa lisää lukuja')
 const before=await state()
 for(const [name,theme] of [['light','light'],['dark','dark']]){await page.evaluate(v=>document.documentElement.setAttribute('data-theme',v),theme);await page.waitForTimeout(500);await page.screenshot({path:path.join(home,'kesken-'+name+'.png')})}
 await page.evaluate(()=>document.documentElement.setAttribute('data-theme','light'))
 // A cancelled confirmation does nothing.
 await more.click();await page.waitForTimeout(500)
 if(!asked.at(-1).includes('Uutta tietoa ei haeta')||!asked.at(-1).includes('kuluraja pysyy voimassa')||(await state()).epoch!==before.epoch)throw Error('Vahvistus: '+asked.at(-1))
 // The connection is still down: the reason is shown and the button returns.
 answer=true;await more.click()
 await see('Raportin kirjoittaminen keskeytyi.');await more.waitFor()
 if((await state()).phase!=='partial')throw Error('Raportti jäi jumiin')
 await rm(cut);await more.click()
 await see('Vastaus lyhyesti');await see('Vuoden 2025 kävijämäärä oli');await more.waitFor({state:'detached'})
 await page.waitForFunction(()=>[...document.querySelectorAll('img.picture')].some(i=>i.naturalWidth>0))
 const after=await state()
 if(after.phase!=='partial'||after.unwritten||after.pages!==before.pages||after.queries!==before.queries||after.notes!==before.notes)throw Error('Aineisto muuttui: '+JSON.stringify([before,after]))
 const base=path.join(folder,'Hexell Research'),[dir]=await readdir(base)
 let ok=false
 for(let i=0;i<50&&!ok;i++){const md=await readFile(path.join(base,dir,'raportti.md'),'utf8').catch(()=>''),files=await readdir(path.join(base,dir));ok=md.includes('Yhteenveto ja päätelmät')&&md.includes('](kuvat/')&&files.includes('raportti.pdf')&&files.includes('kuvat');if(!ok)await pause(200)}
 if(!ok)throw Error('Työkansion raportti ei päivittynyt')
 await page.evaluate(()=>window.scrollTo(0,0));await page.screenshot({path:path.join(home,'kesken-valmis.png'),fullPage:true})
 // The same in English: no Finnish is left in the view.
 await writeFile(cut,'');await press('+ Uusi tutkimus');await press('In English')
 await page.locator('[name=goal]').fill('How many visitors were there in 2025?');await page.locator('[name=limit]').fill('1');await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Start the study'}).click();await see('WEB · Paused')
 await page.getByLabel('Time for finishing').selectOption('0');await press('Finish');await see('The report is unfinished.')
 await page.getByRole('button',{name:'Write the rest of the report'}).click();await see('Writing the report was interrupted.')
 const main=await page.locator('main').innerText()
 if(/[äö]/i.test(main))throw Error('Suomeksi jäi: '+main.split('\n').filter(v=>/[äö]/i.test(v)))
 return
 }
 if(mode==='english'){
 // The whole application in English. The test material has no ä or ö, so every one of them would be a text left in Finnish.
 const place=path.join(home,'Files'),errors=[]
 page.on('pageerror',e=>errors.push(String(e)))
 const clean=async where=>{
 const left=await page.evaluate(()=>{const all=[document.body.innerText];for(const e of document.querySelectorAll('*'))for(const a of ['aria-label','placeholder','title','alt'])if(e.hasAttribute(a))all.push(e.getAttribute(a));return all.join('\n').split('\n').filter(l=>/[äö]/i.test(l))})
 if(left.length)throw Error(where+': suomeksi jäi '+JSON.stringify(left))
 }
 const language=()=>page.evaluate(()=>document.documentElement.lang)
 // A new user gets the language of Windows, one who has used the application before gets Finnish.
 await page.evaluate(()=>localStorage.clear());await page.reload();await page.getByRole('heading',{level:1}).waitFor()
 if(await language()!==await page.evaluate(()=>navigator.language.toLowerCase().startsWith('fi')?'fi':'en'))throw Error('Uuden käyttäjän kieli')
 await page.evaluate(()=>{localStorage.clear();localStorage.setItem('hexel-theme','light')});await page.reload();await see('Mitä haluat selvittää?')
 await mkdir(place)
 await page.evaluate(p=>window.__TAURI_INTERNALS__.invoke('workspace_set',{path:p}),place)
 // A question that has been written is kept when the language changes.
 await page.locator('[name=goal]').fill('How many visitors were there in 2025? Make a PDF too.')
 await press('In English');await see('What would you like to find out?')
 if(await language()!=='en'||!(await page.locator('[name=goal]').inputValue()).startsWith('How many')||await page.getByLabel('Language of the report').inputValue()!=='en')throw Error('Kielen vaihto')
 for(const name of [/Summarise or rewrite/,/Analyse sources/,/Invent something new/,/Custom/,/Deep research/]){await page.getByRole('radio',{name}).check();await page.locator('details > summary').filter({hasText:'More options'}).click();await clean('Aloitus '+name);await page.locator('details > summary').filter({hasText:'More options'}).click()}
 await page.screenshot({path:path.join(home,'english-start.png'),fullPage:true})
 await press('Settings');await page.getByRole('heading',{name:'Settings'}).waitFor()
 for(const d of await page.locator('details > summary').all())await d.click()
 await see('Preprint versions are not peer reviewed; use the DOI links.');await clean('Asetukset')
 await page.screenshot({path:path.join(home,'english-settings.png'),fullPage:true})
 await press('+ New study')
 await page.locator('[name=limit]').fill('1');await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Start the study'}).click()
 await page.getByText('WEB · Completed').first().waitFor({timeout:40000})
 for(const v of ['Research report','Summary and conclusions','In 2025 there were 39,000 visitors.','Calculation 1. How many visitors can be expected in 2026?','Visitors in 2026: 40,170','Picture 1. How visitors are counted.','paragraph 2'])await see(v)
 await page.waitForFunction(()=>[...document.querySelectorAll('img.picture')].some(i=>i.naturalWidth===320))
 await page.locator('.cite').first().click();await page.locator('#lahde-1').waitFor()
 for(const d of await page.locator('article.report details > summary').all())await d.click()
 await clean('Raportti');await page.screenshot({path:path.join(home,'english-report.png'),fullPage:true})
 for(const [tab,text] of [['Notes','Information collected from the sources by theme'],['Sources','stats.example'],[/^Events/,'Next page']]){
 await page.getByRole('tab',{name:tab}).click();await see(text)
 for(const d of await page.locator('main details > summary').all())await d.click()
 await clean('Välilehti '+tab);await page.screenshot({path:path.join(home,'english-'+text.slice(0,3)+'.png'),fullPage:true})
 }
 // The files and their names are in the language of the report.
 const base=path.join(place,'Hexell Research'),[dir]=await readdir(base),at=path.join(base,dir)
 let pdf
 for(let i=0;i<50&&!pdf;i++){try{pdf=await readFile(path.join(at,'report.pdf'))}catch{await pause(200)}}
 const md=await readFile(path.join(at,'report.md'),'utf8'),notes=await readFile(path.join(at,'notes.md'),'utf8')
 if(!pdf?.includes('/Lang (en-US')||!md.includes('](pictures/')||!md.includes('## Sources')||/[äö]/i.test(md+notes))throw Error('Tiedostoissa on suomea tai jokin puuttuu')
 await page.getByRole('tab',{name:'Report'}).click();await press('Save as Word');await see('Saved: ')
 const files=await readdir(at,{recursive:true});log.push(files.join(', '))
 if(!files.some(f=>/^report-v\d+\.docx$/.test(f))||files.some(f=>/raportti|muistiinpanot|kuva/.test(f)))throw Error('Tiedostojen nimet: '+files)
 // A Finnish study in an English application: the report in Finnish, the application in English.
 await press('+ New study')
 await page.getByLabel('Language of the report').selectOption('fi')
 await page.locator('[name=goal]').fill('Kävijät');await page.locator('[name=limit]').fill('1');await page.locator('[name=consent]').check()
 await page.getByRole('button',{name:'Start the study'}).click()
 await page.getByText('WEB · Completed').first().waitFor({timeout:40000});await see('Yhteenveto ja päätelmät');await see('Research report')
 // Changing back: the application in Finnish, the English study stays in English.
 await press('Suomeksi');await see('Mitä haluat selvittää?')
 if(await page.getByLabel('Raportin kieli').inputValue()!=='fi')throw Error('Raportin kieli ei seuraa sovelluksen kieltä')
 await page.getByRole('button',{name:/^How many visitors/}).click();await see('VERKKO · Valmis');await see('Tutkimusraportti');await see('Summary and conclusions')
 // The demo is made in the language of the application.
 await press('In English');await press('Settings');await page.locator('summary').filter({hasText:'Other features and testing'}).click()
 await page.getByRole('button',{name:'Start the demo'}).click();await see('DEMO · Researching');await see('The demo material contains')
 if(errors.length)throw Error(errors.join('\n'))
 return
 }
 if(mode==='custom'){
 // The user chooses the sources themselves. Nothing is sent to a service that has been switched off.
 const pick=async()=>page.getByRole('radio',{name:/Mukautettu/}).check()
 const turn=(name,on)=>page.getByRole('switch',{name}).setChecked(on)
 const names=[/Verkkohaku/,/Tiedejulkaisut/,/arXiv-esijulkaisut/,/Kliiniset kokeet/,/Lääkkeiden valmisteselosteet/,/Ravintolisät/,/Takaisinvetojen tarkistus/]
 const terms=page.locator('label:has([name=consent])')
 const allowed=async(yes,no)=>{const t=await terms.innerText();for(const v of yes)if(!t.includes(v))throw Error('Lupateksti: '+v+' puuttuu: '+t);for(const v of no)if(t.includes(v))throw Error('Lupateksti: '+v+' on turha: '+t)}
 await pick()
 if(await page.getByRole('switch').count()!==11)throw Error('Kytkimien määrä')
 for(const n of names)if(!await page.getByRole('switch',{name:n}).isChecked())throw Error('Oletus ei ole päällä: '+n)
 if(await page.locator('[name=science],[name=only]').count())throw Error('Sama valinta kahdesti')
 // The image model comes into the consent text only when the state of the keys has been read. That is waited for, then the whole text is checked once.
 await terms.filter({hasText:'meta/muse-image-2'}).waitFor()
 await allowed(['Brave-hakuun sekä tietokantoihin OpenAlex, Europe PMC, DataCite (arXiv), ClinicalTrials.gov, openFDA ja NIH DSLD.','Crossrefistä','meta/muse-image-2'],[])
 await page.screenshot({path:path.join(home,'custom-on.png'),fullPage:true})
 const start=page.getByRole('button',{name:'Aloita tutkimus'})
 await page.locator('[name=goal]').fill('Kävijät custom')
 // The testing of assumptions is locked on when the last source goes, so it is switched off first.
 await turn(/Oletusten koettelu/,false)
 for(const n of names)await turn(n,false)
 await turn(/Havainnekuvat/,false);await turn(/Laskenta/,false)
 // Everything off: the study is made with the model's own reasoning, and loading the page does not change the choice.
 await see('Tutkimus ilman lähteitä.')
 if(!await start.isEnabled())throw Error('Tutkimus ilman lähteitä ei käynnisty')
 await page.reload()
 await see('Tutkimus ilman lähteitä.')
 // A switch that did not exist when the choice was saved is on only if the user was then searching somewhere.
 const saved=async v=>{await page.evaluate(v=>localStorage.setItem('hexel.sources',v),v);await page.reload();await page.getByRole('radio',{name:/Mukautettu/}).check();return page.getByRole('switch',{name:/arXiv-esijulkaisut/}).isChecked()}
 const kept=await page.evaluate(()=>localStorage.getItem('hexel.sources'))
 if(!await saved('web,papers')||await saved('web,papers,-arxiv')||await saved('retractions')||await saved(kept))throw Error('Uuden kytkimen oletus')
 log.push('Kytkimet säilyvät')
 await page.locator('[name=goal]').fill('Kävijät custom')
 await press('Lisää omia sivuja');await page.locator('[name=links]').fill('https://stats.example/report')
 await see('Hexell lukee vain antamasi sivut eikä etsi lisää.')
 await allowed(['sivujen tekstit'],['hakusanat','Crossref','OpenRouter'])
 await turn(/Kliiniset kokeet/,true)
 await see('Ilman verkkohakua Hexell ei löydä')
 await allowed(['hakusanat tietokantaan ClinicalTrials.gov.'],['Brave','OpenAlex','DataCite','openFDA','Crossref'])
 const consent=page.locator('[name=consent]')
 await consent.check()
 // A new recipient is asked about again, one that drops out is not.
 await turn(/Ravintolisät/,true)
 if(await consent.isChecked())throw Error('Uusi vastaanottaja ilman lupaa')
 await allowed(['ClinicalTrials.gov, openFDA ja NIH DSLD.'],['Brave'])
 await turn(/Ravintolisät/,false)
 if(!await consent.isChecked())throw Error('Lupa katosi')
 await page.locator('[name=limit]').fill('1')
 await page.screenshot({path:path.join(home,'custom.png'),fullPage:true})
 await start.click()
 // A search in the costs is a paid Brave search: none were made, one database search was.
 await see('VERKKO · Valmis');await see('Hakuja 0');await see('1 haku (joista 1 terveystietokantoihin)')
 await see('Tutkimuksesta rajattiin pois: verkkohaku, tiedejulkaisut, arXiv-esijulkaisut, lääkkeiden valmisteselosteet, ravintolisät ja takaisinvetojen tarkistus.')
 await page.getByRole('tab',{name:'Lähteet'}).click();await page.getByText('Tehdyt haut (1)').click()
 await see('Käytössä: kliiniset kokeet.');await see('visitor statistics')
 if(await page.locator('img.picture').count())throw Error('Kuva ilman valintaa')
 // The choice concerns only the Custom mode.
 await press('+ Uusi tutkimus')
 await page.getByRole('radio',{name:/Syvätutkimus/}).check()
 if(!await page.locator('[name=science]').isChecked()||await consent.isChecked())throw Error('Valinta vuoti toiseen tilaan')
 await allowed(['Brave-hakuun sekä tietokantoihin OpenAlex'],[])
 // Changing the search service is a new recipient, so the permission is asked for again.
 await consent.check()
 await press('Asetukset');await page.getByLabel('Hakupalvelu').selectOption('tavily');await press('+ Uusi tutkimus')
 await allowed(['Tavily-hakuun sekä tietokantoihin OpenAlex'],['Brave'])
 if(await consent.isChecked())throw Error('Braven lupa siirtyi Tavilylle')
 return
 }
 if(mode==='pages'){
 // Summarising and rewriting from the given pages, without a search.
 page.on('dialog',d=>d.accept())
 const start=async(rewrite)=>{
 await page.getByRole('radio',{name:/Tiivistä tai kirjoita uudelleen/}).check()
 if(rewrite)await page.getByRole('radio',{name:/Uusi versio/}).check()
 await page.locator('[name=links]').fill('höpö')
 if(await page.getByRole('button',{name:'Aloita kirjoitus'}).isEnabled())throw Error('Aloitus ilman osoitetta')
 await page.locator('[name=links]').fill('http://stats.example/report#a\nhttps://stats.example/report'+(rewrite?'\nhttps://stats.example/puuttuu':''))
 if(await page.locator('[name=depth]').count())throw Error('Laajuutta kysytään turhaan')
 await page.locator('[name=consent]').check()
 await page.screenshot({path:path.join(home,rewrite?'pages2.png':'pages.png'),fullPage:true})
 await page.getByRole('button',{name:'Aloita kirjoitus'}).click()
 }
 await start(false)
 await see('VERKKO · Valmis');await see('Lyhyesti');await see('Kävijöitä oli 39 000 vuonna 2025.');await see('Hakuja 0')
 await page.getByText('Sivuja kirjoitettu').waitFor()
 await page.screenshot({path:path.join(home,'digest.png'),fullPage:true})
 await press('+ Uusi tutkimus');await start(true)
 // A page that does not open is shown to the user.
 await see('VERKKO · Osittain valmis');await see('Antamasi sivut, joita ei voitu lukea');await see('https://stats.example/puuttuu')
 await page.getByRole('tab',{name:'Lähteet'}).click();await page.getByText('Lukematta jääneet sivut (1)').click();await see('Sivusto ei palauttanut sivua.');await page.screenshot({path:path.join(home,'unread.png'),fullPage:true})
 await press('+ Uusi tutkimus')
 await page.getByRole('radio',{name:/Analysoi lähteet/}).check()
 await page.locator('[name=goal]').fill('Kävijöiden vertailu')
 await page.locator('[name=links]').fill('https://stats.example/report')
 await page.locator('[name=only]').check()
 await page.locator('[name=consent]').check()
 await page.screenshot({path:path.join(home,'analysis.png'),fullPage:true})
 await page.getByRole('button',{name:'Aloita analyysi'}).click()
 await see('VERKKO · Valmis');await see('Yhteenveto ja päätelmät');await see('Hakuja 0')
 return
 }
 await page.locator('[name=goal]').fill('Kävijät '+mode+(mode==='folder'?'. Tee siitä PDF-tiedosto.':''))
 if(await page.locator('[name=context],[name=token],[name=search]').count())throw Error('Mallin rajoja kysytään käyttäjältä')
 await page.locator('[name=limit]').fill('1')
 await page.screenshot({path:path.join(home,'home-'+mode+'.png'),fullPage:true})
 await page.getByText('ClinicalTrials.gov, openFDA ja NIH DSLD. Luettujen julkaisujen tunnisteet saa tarkistaa Crossrefistä.').waitFor()
 if(mode!=='normal')await page.getByText('Kuvien piirto-ohjeet saa lähettää OpenRouterin kautta kuvamallille meta/muse-image-2.').waitFor()
 await page.locator('[name=consent]').check()
 page.on('dialog',d=>d.accept())
 await page.getByRole('button',{name:'Aloita tutkimus'}).click()
 if(mode==='normal'){await see('DeepSeek- ja Brave-avaimet tarvitaan');return}
 await see(mode==='broken'?'VERKKO · Tauolla':'VERKKO · Valmis')
 await see('Vuonna 2025 kävijöitä oli 39 000.')
 await see('kappale 2')
 await see('Hakuja 1')
 if(mode==='broken'){
 // A break in the writing does not lose the collected information.
 await page.getByRole('tab',{name:'Muistiinpanot'}).click();await see('Lähteistä kerätty tieto teemoittain')
 await page.getByRole('tab',{name:'Raportti'}).click()
 await see('Väliraportti');await see('Työ keskeytyi');return}
 await see('Tutkimusraportti')
 await see('Kuva 1. Kävijälaskennan vaiheet.')
 const drawn=n=>page.waitForFunction(n=>{const all=[...document.querySelectorAll('img.picture')];return all.length===n&&all.every(i=>i.naturalWidth===320)},n)
 await drawn(1)
 if(mode==='folder'){
 // The report must end up on disk in the user's working folder without extra steps.
 const base=path.join(folder,'Hexell Research')
 let file
 for(let i=0;i<50&&!file;i++){
 try{const [dir]=await readdir(base);const f=path.join(base,dir,'raportti.md');if((await readFile(f,'utf8')).includes('Tutkimusraportti'))file=f;else await pause(200)}catch{file=undefined;await pause(200)}
 }
 if(!file)throw Error('raportti.md puuttuu työkansiosta')
 const body=await readFile(file,'utf8')
 if(!body.includes('39 000'))throw Error('raportti.md ei sisällä tulosta')
 if(!body.includes('## Yhteenveto ja päätelmät')||!body.includes('## Lähdeluettelo')||!/^1\. <https:.*· viranomainen · \*\*julkaisua on korjattu 2026-01-02\*\*$/m.test(body))throw Error('raportti.md: yhteenveto puuttuu')
 await see('Yhteenveto ja päätelmät')
 if(!body.includes('## 1. Kävijämäärä vuonna 2025'))throw Error('raportti.md: luku puuttuu')
 const notes=await readFile(path.join(path.dirname(file),'muistiinpanot.md'),'utf8')
 if(!notes.includes('39 000')||!notes.includes('https://stats.example/report'))throw Error('muistiinpanot.md ei sisällä lähdetietoa')
 log.push('Työkansio: '+path.relative(folder,file))
 // A PDF asked for in the question is made by itself, Word from a button.
 if(!body.startsWith('# Kävijät 2025: vuosikertomuksen luku'))throw Error('raportti.md: lyhyt otsikko puuttuu')
 let pdf
 for(let i=0;i<50&&!pdf;i++){try{pdf=await readFile(path.join(path.dirname(file),'raportti.pdf'))}catch{await pause(200)}}
 if(!pdf?.subarray(0,8).equals(Buffer.from('%PDF-1.4'))||!pdf.includes('39 000'))throw Error('raportti.pdf puuttuu työkansiosta')
 if((await readdir(path.dirname(file))).includes('raportti.docx'))throw Error('Pyytämätön raportti.docx')
 await press('Tallenna Word')
 await see('Tallennettu: '+path.join(path.dirname(file),'raportti-v'))
 if(!(await readdir(path.dirname(file))).some(f=>/^raportti-v\d+\.docx$/.test(f)))throw Error('Word-tiedosto puuttuu')
 await page.screenshot({path:path.join(home,'export.png')})
 log.push('PDF pyynnöstä ja Word painikkeesta')
 // The picture is as a file beside the report and embedded in the PDF and Word.
 const jpg=await readFile(path.join(path.dirname(file),'kuvat','kuva-1.jpg'))
 if(!body.includes('](kuvat/kuva-1.jpg)')||jpg.length<1000||!pdf.includes(jpg))throw Error('Kuva puuttuu tiedostoista')
 // A picture requested for a finished report also updates the working folder.
 await page.locator('summary').filter({hasText:'Lisää toimintoja'}).click();await press('Lisää kuvia')
 await page.locator('[name=wish]').fill('Laskennan vaiheet')
 await page.getByRole('button',{name:/^Tee kuvat/}).click()
 await see('1 kuva lisätty raporttiin.');await drawn(2)
 await page.locator('img.picture').first().scrollIntoViewIfNeeded()
 await page.screenshot({path:path.join(home,'pictures.png')})
 if(!(await readFile(file,'utf8')).includes('](kuvat/kuva-2.jpg)'))throw Error('Lisätty kuva puuttuu raportti.md:stä')
 await page.locator('summary').filter({hasText:'Kuvat (2)'}).click()
 await page.getByRole('button',{name:'Poista',exact:true}).first().click()
 await see('Kuva poistettu.');await drawn(1)
 if((await readFile(file,'utf8')).includes('](kuvat/kuva-1.jpg)'))throw Error('Poistettu kuva jäi raportti.md:hen')
 log.push('Kuvat raportissa, tiedostoissa ja jälkikäteen lisättynä')
 await page.locator('summary').filter({hasText:'Lisää toimintoja'}).click();await press('Vie Markdown')
 await see(path.join(path.dirname(file),'raportti-v'))
 log.push('Vienti työkansioon')
 return
 }
 await page.locator('.prose table').filter({hasText:'39 000'}).waitFor()
 await page.getByRole('tab',{name:'Lähteet'}).click();await see('stats.example');await see('viranomainen');await page.getByText('Tehdyt haut').click();await see('tiedetietokannat');await see('kliiniset kokeet');await see('julkaisua on korjattu 2026-01-02');await page.getByRole('tab',{name:'Raportti'}).click()
 await page.locator('.source summary').first().click()
 await press('Lue lähdekohta verkosta')
 await page.locator('blockquote').filter({hasText:'39 000'}).waitFor()
 await page.screenshot({path:path.join(home,'research.png')})
 await page.locator('summary').filter({hasText:'Lisää toimintoja'}).click();await press('Vie Markdown')
 await see('.md')
 await page.locator('summary').filter({hasText:'aiemmat versiot'}).click()
 await page.getByLabel('Versio',{exact:true}).selectOption('2')
 await page.locator('.pending').filter({hasText:'Avoin'}).first().waitFor()
 await see('Muuttuneet osiot')
})
console.log(JSON.stringify(log))
