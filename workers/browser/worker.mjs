import { chromium } from '../../apps/desktop/node_modules/playwright-core/index.mjs'
import crypto from 'node:crypto'
import fs from 'node:fs/promises'
import path from 'node:path'

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex')
}

function originAllowed(urlStr, allowedOrigins) {
  try {
    const u = new URL(urlStr)
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return false
    if (u.username || u.password) return false
    return allowedOrigins.has(u.origin)
  } catch {
    return false
  }
}

/**
 * Isolated disposable Playwright browser reader.
 * - Fresh temporary user data directory, no cookies, no extensions, no downloads.
 * - Intercepts ALL requests, subrequests, redirects (maxRedirects: 0), downloads, and WebSockets.
 * - Captures DOM extract and PNG screenshot bound to the same rendered version.
 */
export async function browseIsolated({
  url,
  allowedOrigins,
  outDir,
  waitForSelector = null,
  versionSelector = '[data-version]',
  afterLoad = null,
  timeoutMs = 15000,
}) {
  const allow = new Set(allowedOrigins)
  if (!originAllowed(url, allow)) {
    throw new Error('target origin denied by egress policy')
  }
  await fs.mkdir(outDir, { recursive: true })
  const blocked = []
  const blockedDownloads = []
  let browser
  let context

  const launchOpts = {
    headless: true,
    args: [
      '--disable-background-networking',
      '--disable-extensions',
      '--disable-sync',
      '--disable-default-apps',
      '--no-first-run',
      '--no-default-browser-check',
    ],
  }

  try {
    try {
      browser = await chromium.launch({ ...launchOpts, channel: 'msedge' })
    } catch {
      browser = await chromium.launch({ ...launchOpts, channel: 'chrome' })
    }
    context = await browser.newContext({
      acceptDownloads: false,
      ignoreHTTPSErrors: false,
      serviceWorkers: 'block',
    })

    if (typeof context.routeWebSocket === 'function') {
      await context.routeWebSocket('**/*', (ws) => {
        blocked.push({ kind: 'websocket', url: ws.url(), reason: 'ws_blocked' })
        ws.close()
      })
    }

    await context.route('**/*', async (route) => {
      const req = route.request()
      let currentUrl = req.url()
      const kind = req.resourceType() === 'document' ? 'document' : 'subrequest'

      if (!originAllowed(currentUrl, allow)) {
        blocked.push({ kind, url: currentUrl, reason: 'disallowed_origin' })
        await route.abort('blockedbyclient')
        return
      }

      // Follow redirects manually so every Location header is checked BEFORE connecting.
      for (let hop = 0; hop <= 5; hop++) {
        let resp
        try {
          resp = await route.fetch({ url: currentUrl, maxRedirects: 0 })
        } catch (err) {
          blocked.push({ kind, url: currentUrl, reason: 'fetch_error' })
          await route.abort('failed')
          return
        }
        const status = resp.status()
        const headers = resp.headers()
        const disp = (headers['content-disposition'] || '').toLowerCase()
        if (disp.includes('attachment')) {
          blockedDownloads.push(currentUrl)
          blocked.push({ kind: 'download', url: currentUrl, reason: 'attachment_blocked' })
          await route.abort('blockedbyclient')
          return
        }
        if (status >= 300 && status < 400 && headers['location']) {
          const nextUrl = new URL(headers['location'], currentUrl).toString()
          if (!originAllowed(nextUrl, allow)) {
            blocked.push({
              kind: 'redirect',
              from: currentUrl,
              url: nextUrl,
              reason: 'disallowed_redirect',
            })
            await route.abort('blockedbyclient')
            return
          }
          currentUrl = nextUrl
          continue
        }
        await route.fulfill({ response: resp })
        return
      }
      blocked.push({ kind: 'redirect', url: currentUrl, reason: 'redirect_limit' })
      await route.abort('blockedbyclient')
    })

    const page = context.pages()[0] ?? (await context.newPage())
    page.setDefaultTimeout(timeoutMs)
    page.on('download', (dl) => {
      blockedDownloads.push(dl.url())
      dl.cancel().catch(() => {})
    })

    await page.goto(url, { waitUntil: 'load' })
    if (waitForSelector) {
      await page.waitForSelector(waitForSelector)
    }
    if (afterLoad) {
      await afterLoad(page)
    }

    const readState = async () =>
      page.evaluate((sel) => {
        const el = document.querySelector(sel)
        const version = el ? el.getAttribute('data-version') || el.textContent?.trim() || null : null
        const text = (document.body?.innerText || '').trim()
        return { version, text, href: location.href }
      }, versionSelector)

    const before = await readState()
    const pngPath = path.join(outDir, 'page.png')
    const pngBuf = await page.screenshot({ path: pngPath, fullPage: true })
    const after = await readState()

    const domBuf = Buffer.from(before.text, 'utf8')
    const result = {
      isolated: true,
      trust: 'untrusted',
      url,
      finalUrl: before.href,
      version: before.version,
      versionAfter: after.version,
      versionMatch: before.version !== null && before.version === after.version && before.text === after.text,
      domText: before.text,
      domSha256: sha256(domBuf),
      screenshotPath: pngPath,
      screenshotSha256: sha256(pngBuf),
      cookiesCount: (await context.cookies()).length,
      blocked,
      blockedDownloads,
    }
    await fs.writeFile(path.join(outDir, 'extract.json'), JSON.stringify(result, null, 2))
    return result
  } finally {
    if (context) {
      await context.close().catch(() => {})
    }
    if (browser) {
      await browser.close().catch(() => {})
    }
  }
}
