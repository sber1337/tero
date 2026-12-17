// From the repo root, build the landing site first, then run node docs/media/render.mjs.
// Requires ffmpeg and Playwright's Chromium, or a Chromium executable in CHROME_BIN.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const output = fileURLToPath(new URL('.', import.meta.url))
const landing = resolve(output, '../../landing')
const require = createRequire(join(landing, 'package.json'))
const { chromium } = require('playwright')
const { preview } = await import(pathToFileURL(require.resolve('vite')))
const site = await preview({ root: landing, preview: { host: '127.0.0.1', port: 0 } })
const url = site.resolvedUrls.local[0]

// Hold still frames using GIF delays instead of encoding duplicate frames.
async function record(page, filename, start, animate) {
  const dir = mkdtempSync(join(tmpdir(), 'tero-gif-'))
  const frames = []
  async function frame(ms) {
    const file = frames.length + '.png'
    await page.screenshot({ path: join(dir, file), animations: 'disabled' })
    frames.push(`file '${file}'\nduration ${ms / 1000}`)
  }
  await page.evaluate(() => {
    const cursor = document.createElement('div')
    cursor.id = 'pointer'
    cursor.style.cssText = 'position:fixed;z-index:100;pointer-events:none;top:0;left:0'
    cursor.innerHTML = `<svg width="24" height="28" viewBox="0 0 24 28">
      <path d="M2 2 L3 23 L9 17 L14 26 L18 24 L13 15 L22 14 Z"
        fill="white" stroke="black" stroke-width="1.5" stroke-linejoin="round"/>
    </svg>`
    document.body.append(cursor)
  })
  let [x, y] = start
  const point = (x, y, scale = 1) => page.evaluate(([x, y, scale]) => {
    document.querySelector('#pointer').style.transform =
      `translate(${x}px, ${y}px) scale(${scale})`
  }, [x, y, scale])
  async function move(toX, toY, action) {
    const steps = Math.ceil(Math.min(14, 5 + Math.hypot(x - toX, y - toY) / 45))
    for (let i = 1; i <= steps; i++) {
      const t = (1 - Math.cos(Math.PI * i / steps)) / 2
      await point(Math.round(x + (toX - x) * t), Math.round(y + (toY - y) * t))
      await frame(i === steps ? 160 : 40)
    }
    x = toX
    y = toY
    await point(x, y, 0.75)
    await frame(80)
    await action()
    await point(x, y)
  }
  try {
    await point(x, y)
    const finalDelay = await animate(frame, move)
    await frame(finalDelay)
    writeFileSync(join(dir, 'frames.txt'), frames.join('\n'))
    execFileSync('ffmpeg', ['-v', 'error', '-y', '-f', 'concat', '-i', 'frames.txt',
      '-filter_complex', 'split[a][b];[a]palettegen[p];[b][p]paletteuse=dither=none:diff_mode=rectangle',
      '-fps_mode', 'vfr', '-loop', '0', '-final_delay', String(finalDelay / 10),
      join(output, filename)], { cwd: dir })
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

async function tour(browser, lang) {
  const page = await browser.newPage({ viewport: { width: 1120, height: 700 } })
  await page.setContent('<body style="margin:0;background:#050505"><img width="1120" height="700"></body>')
  const scene = name => page.evaluate(async src => {
    const screen = document.querySelector('img')
    screen.src = src
    await screen.decode()
    if (screen.naturalWidth !== 1680 || screen.naturalHeight !== 1050) throw Error(src)
  }, new URL(`screens/${name}-${lang}.webp`, url).href)
  await scene('servers')
  await record(page, `tero-${lang}.gif`, [421, 229], async (frame, move) => {
    await frame(1800)
    await move(76, 338, () => scene('vault'))
    await frame(3000)
    await move(78, 301, () => scene('logs'))
    await frame(2600)
    await move(79, 263, () => scene('ai'))
    await frame(3400)
    await move(60, 25, () => scene('servers'))
    return 360
  })
  await page.close()
}

const demos = {
  team: {
    height: 420,
    steps: [['access:1', 1400], ['run:1', 850], ['access:2', 1650], ['run:0', 850]],
    check: /pwd.*hostname/s,
  },
  ai: {
    height: 440,
    steps: [['schedule:1', 2750], ['approve', 2350]],
    check: /Schedule verified|Расписание проверено/,
  },
}

async function demo(browser, lang, name, { height, steps, check }) {
  const page = await browser.newPage({ viewport: { width: 720, height }, reducedMotion: 'reduce' })
  await page.goto(url)
  if (lang === 'ru') await page.locator('#lang').click()
  await page.evaluate(async name => {
    const client = document.querySelector('#' + name + ' .window')
    client.hidden = false
    client.style.cssText = 'width:100vw;height:100vh;border-radius:0'
    const section = document.createElement('section')
    section.id = name
    section.style.cssText = 'display:block;pointer-events:auto;width:100vw;height:100vh;position:fixed;inset:0'
    section.append(client)
    document.body.replaceChildren(section)
    await document.fonts.ready
  }, name)
  await record(page, `${name}-${lang}.gif`, [66, 122], async (frame, move) => {
    for (const [action, delay] of steps) {
      const button = page.locator(`[data-act="${action}"]`)
      const { x, y, width, height: h } = await button.boundingBox()
      assert(await button.isEnabled())
      await frame(delay)
      assert(width > 80 && y >= 0 && y + h <= height)
      await move(x + width * 0.72, y + h * 0.7, () => button.click({ timeout: 2000 }))
    }
    assert.match(await page.locator('.window').textContent(), check)
    return 2400
  })
  await page.close()
}

let browser
try {
  browser = await chromium.launch({ executablePath: process.env.CHROME_BIN })
  for (const lang of ['en', 'ru']) {
    await tour(browser, lang)
    for (const [name, settings] of Object.entries(demos)) await demo(browser, lang, name, settings)
  }
} finally {
  await browser?.close()
  await site.close()
}
