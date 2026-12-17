import { makeSpace } from './space'
import { setup } from './client'
import { $, ru, t, icon } from './shared'
import { ambience } from './audio'

const localize = setup()
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const canvas = $('canvas')
const sections = [...document.querySelectorAll('main>section')]
const intro = $('#intro')
const dialog = $('dialog')
const repository = $('#get .source').href
const menu = $('#jump')
let audio,
  sound = false

function updateButtons() {
  $('#soundLabel').textContent = sound ? t('Sound on', 'Звук вкл.') : t('Sound off', 'Звук выкл.')
  $('#sound').setAttribute('aria-pressed', String(sound))
  $('#expand').ariaLabel = document.fullscreenElement
    ? t('Exit fullscreen', 'Выйти из полноэкранного режима')
    : t('Fullscreen', 'На весь экран')
  $('#expand').title = $('#expand').ariaLabel
  $('#expand path').setAttribute(
    'd',
    document.fullscreenElement
      ? 'M3 9h6V3m6 0v6h6m0 6h-6v6m-6 0v-6H3'
      : 'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6',
  )
}
function translate() {
  const language = document.documentElement.lang
  document.title = t('Tero SYNC — Open-source SSH client for Windows', 'Tero SYNC — SSH-клиент с открытым кодом для Windows')
  document.querySelectorAll('[data-en]').forEach((n) => (n.textContent = n.dataset[language]))
  $('#lang').textContent = language.toUpperCase()
  $('#lang').ariaLabel = t('Русский', 'English')
  $('#features').ariaLabel = $('#features span').textContent
  $('.dismiss').ariaLabel = t('Close', 'Закрыть')
  updateButtons()
  localize()
}
$('#lang').onclick = () => {
  document.documentElement.lang = ru() ? 'en' : 'ru'
  translate()
}
$('#sound').onclick = () => {
  audio ??= ambience()
  sound = !sound
  audio.toggle(sound)
  updateButtons()
}
document.addEventListener('visibilitychange', () => audio?.toggle(sound && !document.hidden))
if (!document.fullscreenEnabled) $('#expand').hidden = true
$('#expand').onclick = () =>
  document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()
document.addEventListener('fullscreenchange', updateButtons)
function toggleMenu(show) {
  menu.hidden = !show
  $('#features').setAttribute('aria-expanded', String(show))
  if (show) {
    menu.querySelector('[aria-current]')?.removeAttribute('aria-current')
    const active = document.querySelector('.feature.active')
    const item = active && menu.querySelector(`a[href="#${active.id}"]`)
    if (item) {
      item.setAttribute('aria-current', 'location')
      menu.scrollTop = item.offsetTop - menu.clientHeight / 2
    } else menu.scrollTop = 0
  }
}
$('#features').onclick = () => toggleMenu(menu.hidden)
document.addEventListener('click', (e) => {
  if (!e.target.closest('#features')) toggleMenu(false)
})
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !menu.hidden) {
    toggleMenu(false)
    $('#features').focus()
  }
})
function modal(title, content) {
  $('#modal').innerHTML = `<h2 id="dialog-title">${title}</h2>${content}`
  dialog.setAttribute('aria-labelledby', 'dialog-title')
  dialog.showModal()
}
$('.dismiss').onclick = () => dialog.close()
dialog.onclick = (e) => {
  if (e.target === dialog) dialog.close()
}
$('.credits').onclick = () =>
  modal(
    t('License & credits', 'Лицензия и авторы'),
    `
  <p>Tero · <a href="./app/GPL-3.0.txt" target="_blank">GPL-3.0-only</a></p>
  <p>${t('Planet maps', 'Карты планет')} · <a href="https://www.solarsystemscope.com/textures/">Solar System Scope</a>,
  <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a>. ${t('Resized and shaded in WebGL.', 'Масштаб и освещение изменены в WebGL.')}</p>
  <p>${t('Milky Way', 'Млечный Путь')} · <a href="https://svs.gsfc.nasa.gov/4851/">NASA’s Scientific Visualization Studio</a> / Ernie Wright. ${t('Cropped and color graded.', 'Кадрирование и цветокоррекция.')}</p>
  <p><a href="./app/brands.txt">Devicon</a> · <a href="./app/flags.txt">flag-icons</a> · <a href="./app/simpleicons.txt">Simple Icons</a> · <a href="./app/papirus.txt">Papirus</a></p>`,
  )
document.querySelectorAll('.download').forEach(
  (button) =>
    (button.onclick = async () => {
      const packages = await fetch('./get/packages.json')
        .then((r) => r.json())
        .catch(() => [])
      modal(
        t('Download Tero', 'Скачать Tero'),
        packages.length
          ? `<p>Windows x64</p>` +
              packages
                .map(
                  ({ ext, name }) => `
    <a class="package" href="./get/${encodeURIComponent(name)}" download>${ext === 'msi' ? t('Installer', 'Установщик') : t('Portable version', 'Портативная версия')} · ${ext.toUpperCase()} ${icon('download')}</a>`,
                )
                .join('')
          : `<p>${t('Check GitHub for Windows releases or build Tero from source.', 'Проверьте выпуски для Windows на GitHub или соберите Tero из исходников.')}</p>
             <a class="package" href="${repository}/releases">${t('GitHub releases', 'Выпуски на GitHub')} ${icon('download')}</a>
             <a class="package" href="${repository}/blob/main/${ru() ? 'README.ru.md' : 'README.md'}">${t('Build instructions', 'Инструкция по сборке')} ${icon('arrow')}</a>`,
      )
    }),
)
translate()
let mx = 0,
  my = 0,
  px = 0,
  py = 0
addEventListener('pointermove', (e) => {
  mx = e.clientX / innerWidth - 0.5
  my = 0.5 - e.clientY / innerHeight
})
let render,
  prev = 0,
  z = scrollY / intro.offsetTop,
  lastDraw = 0,
  lastPosition = -1
function load() {
  makeSpace(canvas, () => {
    lastDraw = 0
  })
    .then((fn) => {
      render = fn
      lastDraw = 0
      $('#space').classList.toggle('fallback', !render)
    })
    .catch(() => $('#space').classList.add('fallback'))
}
load()
canvas.addEventListener('webglcontextlost', (e) => {
  e.preventDefault()
  render = null
  canvas.style.opacity = 0
})
canvas.addEventListener('webglcontextrestored', load)
function position(target) {
  sections.forEach((s, i) => {
    // Let the camera and foreground coast together, keeping the native scroll position.
    const d = i - z
    const reveal = Math.max(0, Math.min(1, 1.52 - Math.abs(d) * 2.34))
    s.style.setProperty('--reveal', reveal)
    if (i === 0) s.style.setProperty('--hint', Math.max(0, 1 - Math.abs(d) * 5))
    const offset = (target - z) * 100 - d * 22
    s.style.setProperty('--dy', (reduced.matches ? 0 : offset) + 'svh')
    s.style.setProperty('--scale', reduced.matches ? 1 : 1 - d * 0.16)
    s.style.setProperty('--angle', (reduced.matches ? 0 : d * 19) + 'deg')
    const visible = Math.abs(d) < 0.51
    s.classList.toggle('active', visible)
    s.inert = !visible
  })
}
function frame(now) {
  const dt = Math.min(0.09, (now - prev) / 1000)
  prev = now
  const target = Math.min(sections.length - 1, Math.max(0, scrollY / intro.offsetTop))
  const speed = (target - z) * 9
  const ease = reduced.matches ? 1 : 1 - Math.exp(-9 * dt)
  z = Math.abs(speed) < 0.008 ? target : z + (target - z) * ease
  px += (mx - px) * ease * 0.43
  py += (my - py) * ease * 0.43
  if (target !== lastPosition || Math.abs(speed) > 0) {
    position(target)
    document.body.classList.toggle('showcase', target > 1.45 && target < sections.length - 1.44)
  }
  const moving = Math.abs(speed) > 0.012
  if (render && (!lastDraw || moving || (!reduced.matches && now - lastDraw > 33))) {
    render(
      z,
      reduced.matches ? 0 : now / 1000,
      reduced.matches ? 0 : speed,
      reduced.matches ? [0, 0] : [px, py],
    )
    if (!lastDraw) canvas.style.opacity = 1
    lastDraw = now
    if (sound) audio.motion(reduced.matches ? 0 : speed)
  }
  lastPosition = target
  requestAnimationFrame(frame)
}
addEventListener('resize', () => {
  lastDraw = 0
  lastPosition = -1
})
reduced.onchange = () => {
  lastDraw = 0
  lastPosition = -1
}
requestAnimationFrame(frame)
