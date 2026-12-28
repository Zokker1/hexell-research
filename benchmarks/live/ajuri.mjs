// Mittauspenkin C-varsi: yksi oikea Hexell-ajo erillisessä testiprofiilissa sovelluksen omalla käyttöliittymällä.
// Avainta ei lueta eikä tulosteta: sovellus hakee sen itse avainvarastosta.
// Käyttö: HEXEL_TEST_HOME=<tyhjä kansio> node ajuri.mjs <kysymys> <palvelu> <malli> <exe> [aja]
// Ilman viimeistä argumenttia `aja` lomake täytetään ja tarkistetaan, mutta tutkimusta ei käynnistetä.
import {createRequire} from 'node:module'
import {spawn} from 'node:child_process'
import {readFile, writeFile, mkdir, rm, access} from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {setTimeout as wait} from 'node:timers/promises'
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..')
const {chromium} = createRequire(path.join(root, 'apps/desktop/package.json'))('playwright-core')
const [goal, provider, model, exe, go] = process.argv.slice(2)
if (!goal || !provider || !model || !exe) throw Error('Käyttö: node ajuri.mjs <kysymys> <palvelu> <malli> <exe> [aja]')
const home = process.env.HEXEL_TEST_HOME
if (!home) throw Error('HEXEL_TEST_HOME puuttuu: ajo tarvitsee oman testiprofiilin')
const dir = path.join(home, 'wv'), folder = path.join(home, 'kansio')
await mkdir(dir, {recursive: true}); await mkdir(folder, {recursive: true})
// Edellisen käynnistyksen porttitiedosto ei saa johtaa väärään osoitteeseen.
for (const s of ['EBWebView', '']) await rm(path.join(dir, s, 'DevToolsActivePort'), {force: true})
const env = {...process.env, WEBVIEW2_USER_DATA_FOLDER: dir, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0 --disable-background-networking'}
delete env.HEXEL_OFFLINE
const child = spawn(exe, [], {env, stdio: 'ignore'})
const t0 = Date.now(), say = m => console.log(`[${((Date.now() - t0) / 1000).toFixed(0)} s] ${m}`)
const meta = {palvelu: provider, malli: model, alku: new Date().toISOString()}
let port, browser
try {
  for (let i = 0; i < 150 && !port; i++) { await wait(200); for (const s of ['EBWebView', '']) try { port = parseInt(await readFile(path.join(dir, s, 'DevToolsActivePort'), 'utf8')); break } catch {} }
  if (!port) throw Error('Sovellus ei avannut WebView-yhteyttä')
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + port)
  const ctx = browser.contexts()[0], page = ctx.pages()[0] ?? await ctx.waitForEvent('page'); page.setDefaultTimeout(15000)
  const call = (n, a = {}) => page.evaluate(([n, a]) => window.__TAURI_INTERNALS__.invoke(n, a), [n, a])
  await page.locator('.sidebar-foot').waitFor()
  // Julkaisukooste ohittaa HEXEL_TEST_HOME:n ja käyttäisi käyttäjän omaa profiilia. Tietokannan pitää olla testiprofiilissa
  // ennen ensimmäistäkään kutsua.
  if (!(await access(path.join(home, 'library.sqlite')).then(() => true, () => false)))
    throw Error('Sovellus ei käytä testiprofiilia: käytä kehityskoostetta target/debug/hexel-research.exe')
  let [id] = await call('run_list')
  if (id) throw Error('Testiprofiili ei ole tyhjä: jokainen ajo tarvitsee oman profiilin')
  await page.evaluate(() => localStorage.setItem('hexel.lang', 'fi')); await call('workspace_set', {path: folder}); await page.reload(); await page.locator('.sidebar-foot').waitFor(); await wait(1500)
  // Malli valitaan samoista asetuksista kuin käyttäjä valitsisi.
  await page.getByRole('button', {name: 'Asetukset', exact: true}).click()
  if (provider !== 'deepseek') await page.getByLabel('Mallipalvelu').selectOption(provider)
  await page.locator(`option[value="${model}"]`).first().waitFor({state: 'attached', timeout: 20000})
  await page.locator('select').filter({has: page.locator(`option[value="${model}"]`)}).first().selectOption(model)
  if (provider === 'openrouter') {
    // Taustapalvelu täyttyy itse, kun mallilla on yksi tarjoaja. Useampi tarjoaja vaatisi valinnan, jota ajuri ei arvaa.
    await page.waitForFunction(() => { const f = [...document.querySelectorAll('label')].find(l => l.textContent.startsWith('Taustapalvelu'))?.querySelector('input,select'); return f && f.value.trim() }, null, {timeout: 20000})
      .catch(() => { throw Error('Taustapalvelu ei täyttynyt: mallilla on useampi tarjoaja tai luettelo ei vastannut') })
  }
  await wait(1500)
  const vara = Number(process.env.HEXELL_VARA || 0)
  if (vara) await page.locator('article.settings').getByText(/jäljellä on/).first().waitFor({timeout: 20000}).catch(() => {})
  const settings = (await page.locator('article.settings').first().innerText()).split('\n').filter(l => /avain|Rajat|Ilmai|tallent|pyynt|konteksti/i.test(l)).join(' | ')
  say('ASETUKSET: ' + settings); meta.asetukset = settings
  // Penkki: ilmaismallin päiväkiintiön pitää riittää koko ajoon. Muuten tutkimusta ei aloiteta, koska kesken loppuva kiintiö
  // pysäyttäisi ajon ja pilaisi mittauksen. Jos sovellus ei saa kiintiötä näkyviin, ajo aloitetaan ja jäljellä oleva määrä jää tyhjäksi.
  const left = settings.match(/jäljellä on ([\d\s\u00a0]+)\//)
  meta.jaljella = left ? Number(left[1].replace(/\D/g, '')) : null
  if (vara && meta.jaljella !== null && meta.jaljella < vara) { meta.kiintio = true; throw Error(`Päiväkiintiö ei riitä: jäljellä ${meta.jaljella}, ajo tarvitsee noin ${vara}`) }
  await page.getByRole('button', {name: '+ Uusi tutkimus'}).click()
  await page.getByRole('radio', {name: /Mukautettu/}).check()
  await page.getByRole('radio', {name: /^Tiivis /}).check()
  // Asetelma C (benchmarks/live/kysymykset.json): maksullinen verkkohaku ja kuvat pois, ilmaiset tietokannat päällä.
  for (const n of [/Verkkohaku/, /Havainnekuvat/]) { const w = page.getByRole('switch', {name: n}); if (await w.isEnabled()) await w.setChecked(false) }
  await page.locator('[name=goal]').fill(goal); await page.locator('[name=limit]').fill('0.8'); await page.locator('[name=pdf]').check()
  await page.locator('[name=consent]').check()
  const consent = (await page.locator('label:has([name=consent])').innerText()).trim()
  say('LUPA: ' + consent); meta.lupa = consent
  const expect = {deepseek: /palvelulle DeepSeek/, openrouter: /palvelulle OpenRouter/}[provider]
  if (!expect || !expect.test(consent) || /Brave|kuvamallille/.test(consent)) throw Error('Vastaanottajat eivät täsmää asetelmaan C')
  meta.arvio = await page.locator('li').filter({hasText:/Arvioitu kulu/}).first().innerText(); say('RAJA: ' + meta.arvio)
  if (go !== 'aja') { say('Vain tarkistus, ei käynnistetty'); meta.vaihe = 'tarkistettu'; throw null }
  await page.getByRole('button', {name: 'Aloita tutkimus'}).click(); await wait(2000); [id] = await call('run_list')
  if (!id) throw Error('Ei käynnistynyt: ' + await page.locator('[role=alert]').allInnerTexts())
  say(id); meta.ajo = id
  let seen = 0, end
  while (!end) {
    for (const [n, r] of await call('run_events', {id, after: seen})) { seen = n; say(`${n} ${r.phase} · ${r.reason}`); end = ['completed', 'partial', 'stopped', 'paused'].includes(r.phase) ? r.phase : undefined; meta.syy = r.reason }
    if (!end) await wait(3000)
  }
  await wait(4000)
  const lib = await call('library_get', {id}), rep = await call('report_get', {id, seq: seen, older: null})
  Object.assign(meta, {vaihe: end, kulut: rep.cost, loppu: new Date().toISOString()})
  say(`LOPPU ${end} · kulut ${JSON.stringify(rep.cost)}`)
  await writeFile(path.join(home, 'kirjasto.json'), JSON.stringify(lib, null, 1)); await writeFile(path.join(home, 'raportti.md'), rep.markdown)
} catch (e) { if (e) { console.error(e); meta.virhe = String(e?.message ?? e) } }
finally {
  meta.kesto_s = Math.round((Date.now() - t0) / 1000)
  await writeFile(path.join(home, 'ajuri.json'), JSON.stringify(meta, null, 1))
  if (browser) await browser.close(); child.kill(); await wait(1500)
  if (meta.virhe) process.exitCode = 1
}
