import { chromium } from 'playwright'
import { preview } from 'vite'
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
  const heading = await page.locator('#intro h2').boundingBox()
  assert.ok(heading.x >= 0 && heading.x + heading.width <= width)
  const removed = '.brand img, #get .scene > img, .mode, .window, [data-act], .magnify, .zoom'
  assert.equal(await page.locator(removed).count(), 0)
  assert.equal(await page.locator('.capture').count(), 5)
  await click('#intro .outline')
  await page.waitForSelector('#servers.active')
  const screens = ['servers', 'terminal', 'sftp', 'lua', 'mcp']
  for (const id of screens) {
    const capture = page.locator('#' + id + ' .capture img')
    await capture.evaluate((image) => image.decode())
    assert.equal(await capture.getAttribute('src'), './screens/' + id + '-' + lang + '.webp')
    assert.deepEqual(
      await capture.evaluate((img) => [img.naturalWidth, img.naturalHeight]),
      [1680, 1050],
    )
  }
  await click('#servers .capture')
  await page.waitForSelector('.gallery[open]')
  const enlarged = page.locator('.gallery img')
  await enlarged.click()
  assert.equal(await enlarged.evaluate((img) => img.width), 1680)
  assert.ok(await page.locator('.gallery .viewport').evaluate((view) => view.scrollLeft > 0))
  await enlarged.click()
  assert.ok(await enlarged.evaluate((img) => img.width <= innerWidth && img.height <= innerHeight))
  for (const id of [...screens.slice(1), 'servers']) {
    await page.keyboard.press('ArrowRight')
    assert.ok((await enlarged.getAttribute('src')).endsWith('/' + id + '-' + lang + '.webp'))
  }
  await click('.gallery .prev')
  assert.ok((await enlarged.getAttribute('src')).endsWith('/mcp-' + lang + '.webp'))
  await page.keyboard.press('Escape')
  await page.waitForSelector('.gallery', { state: 'hidden' })
  if (await page.locator('#servers .next').isVisible()) {
    await click('#servers .next')
    await page.waitForSelector('#terminal.active')
  }
  for (const id of screens.slice(1)) {
    await click('#features')
    await click('#jump a[href="#' + id + '"]')
    await page.waitForSelector('#' + id + '.active')
    await click('#' + id + ' .capture')
    assert.ok((await enlarged.getAttribute('src')).endsWith('/' + id + '-' + lang + '.webp'))
    await click('.gallery .close-gallery')
  }
  await scene('get')
  await click('.credits')
  await page.keyboard.press('Escape')
  await click('#get .download')
  await page.waitForSelector('dialog[open]')
  const packages = await page.request.get(url + 'get/packages.json').then((r) => r.json())
  assert.equal(await page.locator('#get .source').getAttribute('href'), 'https://github.com/sber1337/tero')
  if (!packages.length) {
    const links = await page.locator('#modal .package').evaluateAll(nodes => nodes.map(n => n.href))
    assert.deepEqual(links, [
      'https://github.com/sber1337/tero/releases',
      'https://github.com/sber1337/tero/blob/main/' + (lang === 'ru' ? 'README.ru.md' : 'README.md'),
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
    `${width}×${height} ${lang} passed · ${packages.length} downloads`,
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
