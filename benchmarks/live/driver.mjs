// Arm C of the benchmark bench: one real Hexell run in a separate test profile through the application's own user interface.
// The key is neither read nor printed: the application fetches it from the key store itself.
// Usage: HEXEL_TEST_HOME=<empty folder> node driver.mjs <question> <service> <model> <exe> [run]
// Without the last argument `run` the form is filled in and checked, but the study is not started.
import {createRequire} from 'node:module'
import {spawn} from 'node:child_process'
import {readFile, writeFile, mkdir, rm, access} from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {setTimeout as wait} from 'node:timers/promises'
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..')
const {chromium} = createRequire(path.join(root, 'apps/desktop/package.json'))('playwright-core')
const [goal, provider, model, exe, go] = process.argv.slice(2)
if (!goal || !provider || !model || !exe) throw Error('Usage: node driver.mjs <question> <service> <model> <exe> [run]')
const home = process.env.HEXEL_TEST_HOME
if (!home) throw Error('HEXEL_TEST_HOME is missing: the run needs a test profile of its own')
const dir = path.join(home, 'wv'), folder = path.join(home, 'kansio')
await mkdir(dir, {recursive: true}); await mkdir(folder, {recursive: true})
// The port file of the previous launch must not lead to a wrong address.
for (const s of ['EBWebView', '']) await rm(path.join(dir, s, 'DevToolsActivePort'), {force: true})
const env = {...process.env, WEBVIEW2_USER_DATA_FOLDER: dir, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0 --disable-background-networking'}
delete env.HEXEL_OFFLINE
const child = spawn(exe, [], {env, stdio: 'ignore'})
const t0 = Date.now(), say = m => console.log(`[${((Date.now() - t0) / 1000).toFixed(0)} s] ${m}`)
const meta = {palvelu: provider, malli: model, alku: new Date().toISOString()}
let port, browser
try {
  for (let i = 0; i < 150 && !port; i++) { await wait(200); for (const s of ['EBWebView', '']) try { port = parseInt(await readFile(path.join(dir, s, 'DevToolsActivePort'), 'utf8')); break } catch {} }
  if (!port) throw Error('The application did not open the WebView connection')
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + port)
  const ctx = browser.contexts()[0], page = ctx.pages()[0] ?? await ctx.waitForEvent('page'); page.setDefaultTimeout(15000)
  const call = (n, a = {}) => page.evaluate(([n, a]) => window.__TAURI_INTERNALS__.invoke(n, a), [n, a])
  await page.locator('.sidebar-foot').waitFor()
  // The release build ignores HEXEL_TEST_HOME and would use the user's own profile. The database must be in the test profile
  // before the very first call.
  if (!(await access(path.join(home, 'library.sqlite')).then(() => true, () => false)))
    throw Error('The application does not use the test profile: use the development build target/debug/hexel-research.exe')
  let [id] = await call('run_list')
  if (id) throw Error('The test profile is not empty: every run needs a profile of its own')
  await page.evaluate(() => localStorage.setItem('hexel.lang', 'fi')); await call('workspace_set', {path: folder}); await page.reload(); await page.locator('.sidebar-foot').waitFor(); await wait(1500)
  // The model is chosen from the same settings as the user would choose it.
  await page.getByRole('button', {name: 'Asetukset', exact: true}).click()
  if (provider !== 'deepseek') await page.getByLabel('Mallipalvelu').selectOption(provider)
  await page.locator(`option[value="${model}"]`).first().waitFor({state: 'attached', timeout: 20000})
  await page.locator('select').filter({has: page.locator(`option[value="${model}"]`)}).first().selectOption(model)
  if (provider === 'openrouter') {
    // The backend provider fills in by itself when the model has one provider. Several providers would require a choice that the driver does not guess.
    await page.waitForFunction(() => { const f = [...document.querySelectorAll('label')].find(l => l.textContent.startsWith('Taustapalvelu'))?.querySelector('input,select'); return f && f.value.trim() }, null, {timeout: 20000})
      .catch(() => { throw Error('The backend provider did not fill in: the model has several providers or the list did not respond') })
  }
  await wait(1500)
  const reserve = Number(process.env.HEXELL_RESERVE || 0)
  if (reserve) await page.locator('article.settings').getByText(/jäljellä on/).first().waitFor({timeout: 20000}).catch(() => {})
  const settings = (await page.locator('article.settings').first().innerText()).split('\n').filter(l => /avain|Rajat|Ilmai|tallent|pyynt|konteksti/i.test(l)).join(' | ')
  say('SETTINGS: ' + settings); meta.asetukset = settings
  // Bench: the free model's daily quota must be enough for the whole run. Otherwise the study is not started because a quota running out midway
  // would stop the run and spoil the measurement. If the application does not get the quota to show, the run is started and the remaining amount is left empty.
  const left = settings.match(/jäljellä on ([\d\s\u00a0]+)\//)
  meta.jaljella = left ? Number(left[1].replace(/\D/g, '')) : null
  if (reserve && meta.jaljella !== null && meta.jaljella < reserve) { meta.kiintio = true; throw Error(`The daily quota is not enough: ${meta.jaljella} left, the run needs about ${reserve}`) }
  await page.getByRole('button', {name: '+ Uusi tutkimus'}).click()
  await page.getByRole('radio', {name: /Mukautettu/}).check()
  await page.getByRole('radio', {name: /^Tiivis /}).check()
  // Setup C (benchmarks/live/questions.json): paid web search and pictures off, free databases on.
  for (const n of [/Verkkohaku/, /Havainnekuvat/]) { const w = page.getByRole('switch', {name: n}); if (await w.isEnabled()) await w.setChecked(false) }
  await page.locator('[name=goal]').fill(goal); await page.locator('[name=limit]').fill('0.8'); await page.locator('[name=pdf]').check()
  await page.locator('[name=consent]').check()
  const consent = (await page.locator('label:has([name=consent])').innerText()).trim()
  say('CONSENT: ' + consent); meta.lupa = consent
  const expect = {deepseek: /palvelulle DeepSeek/, openrouter: /palvelulle OpenRouter/}[provider]
  if (!expect || !expect.test(consent) || /Brave|kuvamallille/.test(consent)) throw Error('The recipients do not match setup C')
  meta.arvio = await page.locator('li').filter({hasText:/Arvioitu kulu/}).first().innerText(); say('LIMIT: ' + meta.arvio)
  if (go !== 'run') { say('Check only, not started'); meta.vaihe = 'tarkistettu'; throw null }
  await page.getByRole('button', {name: 'Aloita tutkimus'}).click(); await wait(2000); [id] = await call('run_list')
  if (!id) throw Error('Did not start: ' + await page.locator('[role=alert]').allInnerTexts())
  say(id); meta.ajo = id
  let seen = 0, end
  while (!end) {
    for (const [n, r] of await call('run_events', {id, after: seen})) { seen = n; say(`${n} ${r.phase} · ${r.reason}`); end = ['completed', 'partial', 'stopped', 'paused'].includes(r.phase) ? r.phase : undefined; meta.syy = r.reason }
    if (!end) await wait(3000)
  }
  await wait(4000)
  const lib = await call('library_get', {id}), rep = await call('report_get', {id, seq: seen, older: null})
  Object.assign(meta, {vaihe: end, kulut: rep.cost, loppu: new Date().toISOString()})
  say(`END ${end} · cost ${JSON.stringify(rep.cost)}`)
  await writeFile(path.join(home, 'kirjasto.json'), JSON.stringify(lib, null, 1)); await writeFile(path.join(home, 'raportti.md'), rep.markdown)
} catch (e) { if (e) { console.error(e); meta.virhe = String(e?.message ?? e) } }
finally {
  meta.kesto_s = Math.round((Date.now() - t0) / 1000)
  await writeFile(path.join(home, 'driver.json'), JSON.stringify(meta, null, 1))
  if (browser) await browser.close(); child.kill(); await wait(1500)
  if (meta.virhe) process.exitCode = 1
}
