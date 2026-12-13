import './gallery.css'
import { t } from './shared'

export function createGallery() {
  const dialog = document.createElement('dialog')
  dialog.className = 'gallery'
  dialog.setAttribute('aria-labelledby', 'screen-title')
  dialog.innerHTML = `<div class="gallery-bar">
    <strong id="screen-title" aria-live="polite"></strong>
    <button class="prev"><svg viewBox="0 0 24 24"><path d="m15 5-7 7 7 7"/></svg></button>
    <button class="forward"><svg viewBox="0 0 24 24"><path d="m9 5 7 7-7 7"/></svg></button>
    <button class="close-gallery" autofocus><svg viewBox="0 0 24 24"><path d="m5 5 14 14m0-14L5 19"/></svg></button>
  </div>
  <div class="viewport"><img width="1680" height="1050" draggable="false" alt="" role="button" tabindex="0"></div>`
  document.body.append(dialog)
  const viewport = dialog.querySelector('.viewport')
  const image = viewport.querySelector('img')
  const [prev, next, close] = dialog.querySelectorAll('button')
  let index = 0

  function label(button, text) {
    button.ariaLabel = text
    button.title = text
  }
  function scale(full, x = 0.5, y = 0.5) {
    dialog.classList.toggle('actual-size', full)
    image.setAttribute('aria-pressed', String(full))
    viewport.scrollLeft = full ? image.clientWidth * x - viewport.clientWidth / 2 : 0
    viewport.scrollTop = full ? image.clientHeight * y - viewport.clientHeight / 2 : 0
  }
  function show(i) {
    const captures = document.querySelectorAll('.capture img')
    index = (i + captures.length) % captures.length
    const source = captures[index]
    dialog.querySelector('strong').textContent = source.alt
    image.src = source.src
    image.alt = source.alt
    scale(false)
  }
  prev.onclick = () => show(index - 1)
  next.onclick = () => show(index + 1)
  close.onclick = () => dialog.close()
  image.onkeydown = (event) => {
    if (event.key !== 'Enter' && event.key !== ' ') return
    event.preventDefault()
    scale(!dialog.classList.contains('actual-size'))
  }
  image.onclick = (event) => {
    scale(
      !dialog.classList.contains('actual-size'),
      event.offsetX / image.width,
      event.offsetY / image.height,
    )
  }
  dialog.onclick = (event) => {
    if (event.target === dialog || event.target === viewport) dialog.close()
  }
  dialog.onkeydown = (event) => {
    if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return
    event.preventDefault()
    show(index + (event.key === 'ArrowLeft' ? -1 : 1))
  }
  return (i) => {
    label(prev, t('Previous screenshot', 'Предыдущий снимок'))
    label(next, t('Next screenshot', 'Следующий снимок'))
    label(close, t('Close', 'Закрыть'))
    show(i)
    dialog.showModal()
  }
}
