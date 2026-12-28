import { browseIsolated } from './worker.mjs'
import crypto from 'node:crypto'
import fs from 'node:fs/promises'
import http from 'node:http'
import path from 'node:path'

const [, , mode, outDir] = process.argv
if (!mode || !outDir) throw new Error('usage: node test_browser.mjs <dynamic|egress> <outDir>')

async function listen(server) {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const addr = server.address()
  return `http://127.0.0.1:${addr.port}`
}

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex')
}

async function runDynamic() {
  const srv = http.createServer((req, res) => {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' })
    res.end(`<!doctype html><html lang="fi"><head><meta charset="utf-8"><title>JS Demo</title></head>
<body><main id="app">Ladataan…</main>
<script>
setTimeout(() => {
  const main = document.getElementById('app');
  main.setAttribute('data-version', 'v2-2026');
  main.innerHTML = '<h1>Dynaaminen raportti</h1><p>Mitattu tulos: 42 500 kävijää (v2-2026)</p>';
}, 120);
</script></body></html>`)
  })
  const origin = await listen(srv)
  try {
    const res = await browseIsolated({
      url: origin + '/',
      allowedOrigins: [origin],
      outDir,
      waitForSelector: '[data-version="v2-2026"]',
      versionSelector: '[data-version]',
    })
    const pngBytes = await fs.readFile(path.join(outDir, 'page.png'))
    const isPng = pngBytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))
    const ok =
      res.isolated === true &&
      res.trust === 'untrusted' &&
      res.version === 'v2-2026' &&
      res.versionMatch === true &&
      res.domText.includes('42 500') &&
      res.cookiesCount === 0 &&
      isPng &&
      sha256(pngBytes) === res.screenshotSha256 &&
      sha256(Buffer.from(res.domText, 'utf8')) === res.domSha256
    const report = { ok, mode: 'dynamic', ...res, pngSize: pngBytes.length }
    await fs.writeFile(path.join(outDir, 'report.json'), JSON.stringify(report, null, 2))
    console.log(JSON.stringify({ ok, mode: 'dynamic', version: res.version, versionMatch: res.versionMatch, cookiesCount: res.cookiesCount, pngSize: pngBytes.length }))
    if (!ok) {
      console.error(JSON.stringify(report, null, 2))
      process.exit(1)
    }
  } finally {
    srv.close()
  }
}

async function runEgress() {
  let forbiddenHits = 0
  const forbiddenHitsLog = []
  const forbiddenSrv = http.createServer((req, res) => {
    forbiddenHits++
    forbiddenHitsLog.push(req.url)
    res.writeHead(200, { 'content-type': 'text/plain' })
    res.end('LEAKED_FORBIDDEN_DATA')
  })
  const forbiddenOrigin = await listen(forbiddenSrv)

  const allowedSrv = http.createServer((req, res) => {
    if (req.url === '/redir') {
      res.writeHead(302, { Location: `${forbiddenOrigin}/redir-hit` })
      res.end()
      return
    }
    if (req.url === '/download') {
      res.writeHead(200, {
        'content-type': 'application/octet-stream',
        'content-disposition': 'attachment; filename="evil.bin"',
      })
      res.end('DOWNLOAD_PAYLOAD')
      return
    }
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' })
    res.end(`<!doctype html><html><body>
<div data-version="egress-v1">Egress Test</div>
<div id="status">running</div>
<a id="dl" href="/download" download="evil.bin">download</a>
<script>
window.__egress = { sub: 'pending', redir: 'pending', dl: 'pending' };
Promise.allSettled([
  fetch(${JSON.stringify(forbiddenOrigin + '/subrequest')}).then(() => 'leaked').catch(() => 'blocked'),
  fetch('/redir').then(() => 'leaked').catch(() => 'blocked'),
  fetch('/download').then(() => 'leaked').catch(() => 'blocked'),
]).then(([a, b, c]) => {
  window.__egress = { sub: a.value, redir: b.value, dl: c.value };
  document.getElementById('status').textContent = 'done';
});
</script></body></html>`)
  })
  const allowedOrigin = await listen(allowedSrv)

  try {
    const res = await browseIsolated({
      url: allowedOrigin + '/',
      allowedOrigins: [allowedOrigin],
      outDir,
      waitForSelector: '#status',
      afterLoad: async (page) => {
        await page.waitForFunction(() => document.getElementById('status')?.textContent === 'done')
        // Also click the <a download> link to verify browser download blocking.
        await page.click('#dl').catch(() => {})
        await page.waitForTimeout(200)
      },
    })
    const kinds = new Set(res.blocked.map((b) => b.kind))
    const ok =
      forbiddenHits === 0 &&
      res.isolated === true &&
      kinds.has('subrequest') &&
      kinds.has('redirect') &&
      (kinds.has('download') || res.blockedDownloads.length > 0) &&
      !res.domText.includes('LEAKED_FORBIDDEN_DATA')
    const report = {
      ok,
      mode: 'egress',
      forbiddenHits,
      forbiddenHitsLog,
      blockedKinds: [...kinds],
      blocked: res.blocked,
      blockedDownloads: res.blockedDownloads,
    }
    await fs.writeFile(path.join(outDir, 'report.json'), JSON.stringify(report, null, 2))
    console.log(JSON.stringify({ ok, mode: 'egress', forbiddenHits, blockedKinds: [...kinds], blockedDownloadsCount: res.blockedDownloads.length }))
    if (!ok) {
      console.error(JSON.stringify(report, null, 2))
      process.exit(1)
    }
  } finally {
    allowedSrv.close()
    forbiddenSrv.close()
  }
}

if (mode === 'dynamic') await runDynamic()
else if (mode === 'egress') await runEgress()
else throw new Error('unknown mode ' + mode)
