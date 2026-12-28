import { session, home } from './session.mjs'
import fs from 'node:fs/promises'
import path from 'node:path'
import { execFileSync } from 'node:child_process'

const mode = process.argv[2]
if (!mode) throw new Error('usage: node ui-test.mjs <layouts|access|load|zoom>')

function parseRgb(str) {
  const m = str.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/)
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : [0, 0, 0]
}
function luminance([r, g, b]) {
  const f = (v) => {
    const s = v / 255
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4)
  }
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}
function contrast(fg, bg) {
  const l1 = luminance(fg)
  const l2 = luminance(bg)
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05)
}

async function checkOverflow(page) {
  return page.evaluate(() => {
    const doc = document.documentElement
    const aside = document.querySelector('aside')?.getBoundingClientRect()
    const main = document.querySelector('main')?.getBoundingClientRect()
    const h1 = document.querySelector('h1')?.getBoundingClientRect()
    return {
      clientWidth: doc.clientWidth,
      scrollWidth: doc.scrollWidth,
      noOverflow: doc.scrollWidth <= doc.clientWidth + 2,
      asideW: aside?.width ?? 0,
      mainX: main?.x ?? 0,
      h1Bottom: h1?.bottom ?? 0,
      overlap: aside && main && doc.clientWidth > 940 ? aside.right > main.left + 2 : false,
    }
  })
}

async function seedLongRun() {
  const dbPath = path.join(home, 'library.sqlite')
  const py = `
import json, sqlite3
db = sqlite3.connect(r"${dbPath}")
db.execute("PRAGMA journal_mode=WAL")
state = {"objective":"Pitkä historiatesti","goal_rev":1,"epoch":1,"rev":1,"phase":"running","questions":["root"],"facts":{},"archived":[],"deadline":None,"finish_by":None,"report":"Pitkä historiatesti","reason":"Käynnissä","observed_at":1}
db.execute("INSERT OR IGNORE INTO runs VALUES('long-run-0000-0000-0000-000000000001',1,1,1,1,?)", (json.dumps(state),))
db.execute("INSERT OR IGNORE INTO goals VALUES('long-run-0000-0000-0000-000000000001',1,'Pitkä historiatesti')")
for i in range(1, 261):
    s = dict(state, rev=i, reason=f"Tapahtuma {i}")
    db.execute("INSERT OR IGNORE INTO events(run_id,seq,rev,command_id,request,payload) VALUES('long-run-0000-0000-0000-000000000001',?,?,?, '{}', ?)", (i, i, f"ev-{i}", json.dumps(s)))
db.execute("UPDATE runs SET rev=260, seq=260, snapshot=? WHERE id='long-run-0000-0000-0000-000000000001'", (json.dumps(dict(state, rev=260, reason='Tapahtuma 260')),))
db.commit()
db.close()
`
  execFileSync('python', ['-c', py])
}

async function runLayouts() {
  const checks = {}
  await session('layouts', async ({ page, see }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await see('Kirjasto')
    checks.light1280 = await checkOverflow(page)
    await page.screenshot({ path: path.join(home, 'light-1280.png'), fullPage: true })

    await page.getByRole('button', { name: 'Tumma teema' }).click()
    await page.waitForTimeout(100)
    checks.dark1280 = await checkOverflow(page)
    await page.screenshot({ path: path.join(home, 'dark-1280.png'), fullPage: true })

    await page.getByRole('button', { name: 'Vaalea teema' }).click()
    await page.setViewportSize({ width: 1920, height: 1080 })
    await page.waitForTimeout(100)
    checks.light1920 = await checkOverflow(page)
    await page.screenshot({ path: path.join(home, 'light-1920.png'), fullPage: true })

    // 150% scale effective viewport (~853x480)
    await page.setViewportSize({ width: 853, height: 480 })
    await page.waitForTimeout(100)
    checks.scale150 = await checkOverflow(page)

    // 200% text size check at 1280x720
    await page.setViewportSize({ width: 1280, height: 720 })
    await page.evaluate(() => {
      document.body.style.fontSize = '32px'
    })
    await page.waitForTimeout(100)
    checks.text200 = await checkOverflow(page)
    await page.screenshot({ path: path.join(home, 'text-200.png'), fullPage: true })
  })

  const ok = Object.values(checks).every((c) => c.noOverflow && !c.overlap)
  await fs.writeFile(path.join(home, 'ui-layouts.json'), JSON.stringify({ ok, checks }, null, 2))
  console.log(JSON.stringify({ ok, mode: 'layouts', checks }))
  if (!ok) process.exit(1)
}

async function runAccess() {
  const details = {}
  await session('access', async ({ page, see }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await see('Kirjasto')

    // Light theme contrast
    const lightColors = await page.evaluate(() => {
      const b = getComputedStyle(document.body)
      const p = getComputedStyle(document.querySelector('button.primary'))
      return { bodyFg: b.color, bodyBg: b.backgroundColor, priFg: p.color, priBg: p.backgroundColor }
    })
    details.lightBodyContrast = Number(contrast(parseRgb(lightColors.bodyFg), parseRgb(lightColors.bodyBg)).toFixed(2))
    details.lightPrimaryContrast = Number(contrast(parseRgb(lightColors.priFg), parseRgb(lightColors.priBg)).toFixed(2))

    // Tab order and focus visibility
    await page.keyboard.press('Tab')
    const tab1 = await page.evaluate(() => document.activeElement?.tagName)
    await page.keyboard.press('Tab')
    const tab2 = await page.evaluate(() => document.activeElement?.tagName)
    const focusOutline = await page.evaluate(() => getComputedStyle(document.activeElement).outlineStyle)
    details.tabSequence = [tab1, tab2]
    details.focusOutline = focusOutline

    // Dark theme contrast
    await page.getByRole('button', { name: 'Tumma teema' }).click()
    await page.waitForTimeout(100)
    const darkColors = await page.evaluate(() => {
      const b = getComputedStyle(document.body)
      const p = getComputedStyle(document.querySelector('button.primary'))
      return { bodyFg: b.color, bodyBg: b.backgroundColor, priFg: p.color, priBg: p.backgroundColor }
    })
    details.darkBodyContrast = Number(contrast(parseRgb(darkColors.bodyFg), parseRgb(darkColors.bodyBg)).toFixed(2))
    details.darkPrimaryContrast = Number(contrast(parseRgb(darkColors.priFg), parseRgb(darkColors.priBg)).toFixed(2))
    await page.screenshot({ path: path.join(home, 'access-dark.png'), fullPage: true })

    // Reduced motion check
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.waitForTimeout(50)
    details.reducedMotionTransition = await page.evaluate(
      () => getComputedStyle(document.querySelector('button.primary')).transitionDuration,
    )
  })

  const ok =
    details.lightBodyContrast >= 4.5 &&
    details.lightPrimaryContrast >= 4.5 &&
    details.darkBodyContrast >= 4.5 &&
    details.darkPrimaryContrast >= 4.5 &&
    details.tabSequence.every((t) => t === 'BUTTON' || t === 'INPUT') &&
    details.focusOutline !== 'none' &&
    details.reducedMotionTransition === '0s'
  await fs.writeFile(path.join(home, 'ui-access.json'), JSON.stringify({ ok, ...details }, null, 2))
  console.log(JSON.stringify({ ok, mode: 'access', ...details }))
  if (!ok) process.exit(1)
}

async function runLoad() {
  // First create schema by booting once, then seed 260 events into library.sqlite
  await session('loadinit', async ({ see }) => {
    await see('Kirjasto')
  })
  await seedLongRun()

  const details = {}
  await session('load', async ({ page, see, press }) => {
    await page.setViewportSize({ width: 1280, height: 720 })
    await page.getByRole('button', { name: /Pitkä historiatesti/ }).click()
    await page.getByRole('tab', { name: /Tapahtumat \(2[6-9]\d\)/ }).waitFor()

    await page.getByRole('tab', { name: /Tapahtumat/ }).click()
    await see('Näytetään 1–25 / 2')
    details.page1Rows = await page.locator('.event-list li').count()
    await page.screenshot({ path: path.join(home, 'load-paged.png'), fullPage: true })

    await press('Seuraava sivu')
    await see('Näytetään 26–50 / 2')
    details.page2Rows = await page.locator('.event-list li').count()

    await press('Viimeisimmät')
    await see('260')

    // Controls remain responsive on long paginated run (recovered run starts paused per T05 invariant)
    await press('Jatka')
    await see('Tutkii')
    details.resumed = true
    await press('Tauko')
    await see('Tauolla')
    details.paused = true
    await press('Lopeta heti')
    await see('Pysäytetty')
    details.stopped = true
  })

  const ok =
    details.page1Rows === 25 &&
    details.page2Rows === 25 &&
    details.paused &&
    details.resumed &&
    details.stopped
  await fs.writeFile(path.join(home, 'ui-load.json'), JSON.stringify({ ok, ...details }, null, 2))
  console.log(JSON.stringify({ ok, mode: 'load', ...details }))
  if (!ok) process.exit(1)
}

async function runZoom() {
  const details = {}
  await session('zoom', async ({ page, see }) => {
    await see('Kirjasto')
    // No setViewportSize: the real zoom of the window is measured, not emulation.
    const measure = () => page.evaluate(() => ({ dpr: devicePixelRatio, width: innerWidth, saved: localStorage.getItem('hexel.zoom') }))
    const base = await measure()
    const reaches = async (factor) => {
      await page.waitForFunction((want) => Math.abs(devicePixelRatio - want) < 0.02, base.dpr * factor)
      const now = await measure()
      const overflow = await checkOverflow(page)
      if (Math.abs(now.width * factor - base.width) > 4 * factor) throw new Error('Zoom did not reflow: ' + JSON.stringify({ factor, base, now }))
      if (!overflow.noOverflow) throw new Error('Overflow at ' + factor + ': ' + JSON.stringify(overflow))
      return now
    }
    details.base = base
    await page.keyboard.press('Control++')
    details.plus = await reaches(1.1)
    await see('Koko 110 %')
    await page.keyboard.press('Control+NumpadAdd')
    details.numpad = await reaches(1.25)
    await page.screenshot({ path: path.join(home, 'zoom-125.png') })
    await page.keyboard.press('Control+-')
    await reaches(1.1)
    await page.keyboard.press('Control+0')
    await reaches(1)
    await page.keyboard.press('Control+-')
    details.minus = await reaches(0.9)

    // Ctrl + wheel zooms, the wheel alone does not. A plain plus is typed into the field.
    await page.mouse.move(400, 300)
    await page.mouse.wheel(0, -100)
    await page.locator('textarea').first().fill('')
    await page.locator('textarea').first().press('+')
    await page.waitForTimeout(300)
    await reaches(0.9)
    details.typed = await page.locator('textarea').first().inputValue()
    await page.keyboard.down('Control')
    await page.mouse.wheel(0, -100)
    await page.keyboard.up('Control')
    await reaches(1)

    // Upper and lower limit
    for (let i = 0; i < 15; i++) await page.keyboard.press('Control++')
    details.max = await reaches(3)
    await page.screenshot({ path: path.join(home, 'zoom-300.png') })
    for (let i = 0; i < 20; i++) await page.keyboard.press('Control+-')
    details.min = await reaches(0.5)

    // The saved size is restored at launch: the value differs from the current size of the window.
    await page.evaluate(() => localStorage.setItem('hexel.zoom', '1.5'))
    await page.reload()
    details.restored = await reaches(1.5)
    await page.screenshot({ path: path.join(home, 'zoom-150.png') })
  })
  const ok = details.typed === '+' && details.numpad.saved === '1.25' && details.min.saved === '0.5'
  await fs.writeFile(path.join(home, 'ui-zoom.json'), JSON.stringify({ ok, ...details }, null, 2))
  console.log(JSON.stringify({ ok, mode: 'zoom', ...details }))
  if (!ok) process.exit(1)
}

if (mode === 'layouts') await runLayouts()
else if (mode === 'access') await runAccess()
else if (mode === 'load') await runLoad()
else if (mode === 'zoom') await runZoom()
else throw new Error('unknown mode ' + mode)
