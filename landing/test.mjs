import { chromium } from 'playwright'
import { preview } from 'vite'
import { readFileSync, existsSync, mkdtempSync, unlinkSync, rmdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { execFileSync } from 'node:child_process'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'

const server = await preview({ base: '/tero/', preview: { host: '127.0.0.1', port: 0 } })
const url = server.resolvedUrls.local[0]
const browser = await chromium.launch({
  executablePath: process.env.CHROME_BIN,
  args: ['--enable-unsafe-swiftshader'],
})
const errors = []
async function check(width, height, lang) {
  const page = await browser.newPage({ viewport: { width, height }, reducedMotion: 'reduce' })
  page.setDefaultTimeout(5000)
  page.on('pageerror', (err) => errors.push(err.message))
  page.on('console', (e) => {
    if (e.type() === 'error') errors.push(e.text())
  })
  page.on('response', (r) => {
    if (r.status() >= 400) errors.push(r.url())
  })
  const click = (selector) => page.locator(selector).first().click()
  const scene = async (id) => {
    await page.evaluate((id) => document.getElementById(id).scrollIntoView(), id)
    await page.waitForSelector('#' + id + '.active')
  }
  await page.goto(url)
  await page.waitForFunction(() => document.querySelector('canvas').width > 300)
  if (lang === 'ru') await click('#lang')
  assert.equal(await page.locator('html').getAttribute('lang'), lang)
  await click('#sound')
  assert.equal(await page.locator('#sound').getAttribute('aria-pressed'), 'true')
  await click('#sound')
  await click('.scroll')
  await page.waitForSelector('#intro.active')
  assert.equal(await page.locator('#intro h2').textContent(), 'Tero SYNC')
  assert.ok((await page.title()).startsWith('Tero SYNC — '))
  await click('#intro .outline')
  await page.waitForSelector('#vault.active')
  const screens = ['vault', 'team', 'ai', 'logs', 'servers', 'terminal', 'sftp', 'lua', 'mcp']
  for (const id of screens) {
    const capture = page.locator('#' + id + ' .capture img')
    await capture.evaluate((image) => image.decode())
    assert.equal(await capture.getAttribute('src'), './screens/' + id + '-' + lang + '.webp')
    assert.deepEqual(
      await capture.evaluate((img) => [img.naturalWidth, img.naturalHeight]),
      [1680, 1050],
    )
    assert.equal(await page.locator('#' + id + ' .window').isHidden(), true)
  }
  await click('#vault .capture')
  await page.waitForSelector('.gallery[open]')
  const enlarged = page.locator('.gallery img')
  await click('.gallery .zoom')
  assert.equal(await enlarged.evaluate((img) => img.width), 1680)
  await click('.gallery .zoom')
  assert.ok(await enlarged.evaluate((img) => img.width <= innerWidth && img.height <= innerHeight))
  for (const id of [...screens.slice(1), 'vault']) {
    await page.keyboard.press('ArrowRight')
    assert.ok((await enlarged.getAttribute('src')).endsWith('/' + id + '-' + lang + '.webp'))
  }
  await click('.gallery .prev')
  assert.ok((await enlarged.getAttribute('src')).endsWith('/mcp-' + lang + '.webp'))
  await page.keyboard.press('Escape')
  await page.waitForSelector('.gallery', { state: 'hidden' })
  if (width === 390) {
    await click('#vault .magnify')
    await page.waitForSelector('.gallery.actual-size[open]')
    assert.ok(await page.locator('.gallery .viewport').evaluate((view) => view.scrollLeft > 0))
    await click('.gallery .close-gallery')
  }
  await click('#vault .mode')
  await click('[data-act="include:2"]')
  await click('[data-act="sync"]')
  assert.equal(await page.locator('.devices > div:last-child > div').count(), 3)
  await scene('team')
  await click('#team .mode')
  assert.ok(await page.locator('[data-act="run:1"]').isDisabled())
  await click('[data-act="access:1"]')
  assert.ok(await page.locator('[data-act="run:0"]').isDisabled())
  await click('[data-act="run:1"]')
  await click('[data-act="access:2"]')
  await click('[data-act="run:0"]')
  assert.match(await page.locator('.shared-pane').textContent(), /pwd.*hostname/s)
  await scene('ai')
  if (width === 390) {
    await click('#ai .magnify')
    await page.waitForSelector('.gallery.actual-size[open]')
    assert.ok(await page.locator('.gallery .viewport').evaluate((view) => view.scrollLeft > 900))
    await click('.gallery .close-gallery')
  }
  await click('#ai .mode')
  await click('[data-act="schedule:1"]')
  assert.match(await page.locator('.sync-chat code').textContent(), /Sun/)
  await click('[data-act="approve"]')
  assert.equal(await page.locator('[data-act="approve"]').count(), 0)
  await click('[data-act="reset"]')
  await click('#features')
  await click('#jump a[href="#logs"]')
  await page.waitForSelector('#logs.active')
  await click('#logs .mode')
  await page.locator('.journal-search input').fill('gateway')
  assert.equal(await page.locator('.journal details').count(), 4)
  await page.locator('.journal-search select').selectOption('ERROR')
  assert.equal(await page.locator('.journal details').count(), 1)
  await click('.journal summary')
  assert.match(await page.locator('.journal details[open] div').textContent(), /upstream unavailable/)
  await scene('servers')
  await click('#servers .mode')
  await click('[data-act="mask"]')
  assert.match(await page.locator('.host code').first().textContent(), /••/)
  await click('#servers .mode')
  assert.ok(await page.locator('#servers .capture').isVisible())
  await click('#servers .mode')
  assert.match(await page.locator('.host code').first().textContent(), /••/)
  await click('[data-act="mask"]')
  await click('[data-act="pick:1"]')
  await click('.overview .white')
  await page.waitForSelector('#terminal.active')
  const cmd = page.locator('.screen input').first()
  await cmd.fill('hostname')
  await cmd.press('Enter')
  assert.equal(await page.locator('.screen').first().locator('pre').last().textContent(), 'atlas-db')
  await click('[data-act="rows"]')
  await click('[data-act="single"]')
  assert.equal(await page.locator('.term').count(), 1)
  await click('[data-act="split"]')
  assert.equal(await page.locator('.term').count(), 2)
  await click('#terminal .window a[href="#sftp"]')
  await page.waitForSelector('#sftp.active')
  await click('[data-act="copy:0:main.py"]')
  await page.waitForSelector('[data-act="copy:1:main.py"]')
  await click('[data-act="folder:0:src"]')
  await click('[data-act="copy:1:server.log"]')
  await page.waitForSelector('[data-act="copy:0:server.log"]')
  await click('[data-act="back:0"]')
  await click('#features')
  await click('#jump a[href="#lua"]')
  await page.waitForSelector('#lua.active')
  await click('#lua .mode')
  await page.locator('#lua select').selectOption({ label: 'Nord' })
  await page.locator('#lua input').first().press('ArrowRight')
  const downloading = page.waitForEvent('download')
  await click('[data-act="export"]')
  const file = await downloading
  const dir = mkdtempSync(join(tmpdir(), 'tero-test-'))
  const path = join(dir, 'tiles.lua')
  await file.saveAs(path)
  const code = readFileSync(path, 'utf8')
  assert.match(code, /theme = "Nord"/)
  assert.match(code, /share = 0.59/)
  const exe = resolve('../target/release/Tero.exe')
  if (process.platform === 'win32' && existsSync(exe))
    execFileSync(exe, ['--check-profile', path], { windowsHide: true })
  unlinkSync(path)
  rmdirSync(dir)
  await click('[data-act="apply"]')
  await page.waitForSelector('#terminal.active')
  assert.equal(await page.locator('.term').count(), 3)
  await scene('mcp')
  await click('#mcp .mode')
  await click('[data-act="deny"]')
  await click('[data-act="again"]')
  await click('[data-act="allow"]')
  assert.equal(await page.locator('.log').count(), 2)
  await scene('get')
  await click('.credits')
  await page.keyboard.press('Escape')
  await click('#get .download')
  await page.waitForSelector('dialog[open]')
  const packages = await page.request.get(url + 'get/packages.json').then((r) => r.json())
  const repository = 'https://github.com/sber1337/tero'
  assert.equal(await page.locator('#get .source').getAttribute('href'), repository)
  if (!packages.length) {
    const links = await page.locator('#modal .package').evaluateAll(nodes => nodes.map(n => n.href))
    assert.deepEqual(links, [
      repository + '/releases',
      repository + '/blob/main/' + (lang === 'ru' ? 'README.ru.md' : 'README.md'),
    ])
  }
  for (const file of packages) {
    const res = await page.request.get(url + 'get/' + file.name)
    assert.equal(
      createHash('sha256')
        .update(await res.body())
        .digest('hex'),
      file.hash,
    )
  }
  await page.keyboard.press('Escape')
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
  await page.close()
  console.log(
    `${width}×${height} ${lang} passed · ${packages.length} downloads${existsSync(exe) ? ' · Lua checked by Tero' : ''}`,
  )
}
try {
  await check(1440, 900, 'en')
  await check(390, 844, 'ru')
  const fallback = await browser.newPage({ viewport: { width: 360, height: 720 } })
  await fallback.addInitScript(() => {
    HTMLCanvasElement.prototype.getContext = () => null
  })
  await fallback.goto(url)
  await fallback.waitForSelector('#space.fallback', { timeout: 5000 })
  assert.ok(await fallback.locator('#space img').evaluate((img) => img.naturalWidth > 0))
  await fallback.locator('.scroll').click()
  await fallback.waitForSelector('#intro.active', { timeout: 5000 })
  await fallback.close()
  console.log('Poster and navigation without WebGL passed')
  assert.deepEqual(errors, [])
} finally {
  await browser.close()
  server.httpServer.close()
}
