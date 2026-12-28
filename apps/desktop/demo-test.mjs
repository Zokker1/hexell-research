import {session,home,log} from './session.mjs'
import path from 'node:path'
import {setTimeout as wait} from 'node:timers/promises'
await session(1,async({page,see,press})=>{
 await press('Asetukset');await page.locator('summary').filter({hasText:'Muut toiminnot'}).click()
 await page.getByRole('button',{name:'Aloita demo'}).click();await see('DEMO · Tutkii');await see('Demoaineisto sisältää')
 await press('Tauko');await see('DEMO · Tauolla')
 await page.screenshot({path:path.join(home,'demo.png')})
})
await session(2,async({page,see,press})=>{
 await page.getByRole('button',{name:/Kävijämäärän tarkistus/}).click();await see('DEMO · Tauolla');await see('Demoaineisto sisältää')
 await press('Jatka');await see('DEMO · Tutkii')
 const field=page.getByRole('textbox');await field.focus();await page.keyboard.type('Testirajaus');await page.keyboard.press('Enter')
 await page.getByRole('heading',{name:'Testirajaus'}).waitFor()
 await press('Viimeistele');await see('DEMO · Viimeistelee')
 await press('Lopeta heti');await see('DEMO · Pysäytetty')
})
console.log(JSON.stringify(log))
