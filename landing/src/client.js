import './client.css'
import { $, t, icon } from './shared'
import { createGallery } from './gallery'

const features = [
  {
    id: 'servers',
    icon: 'grid',
    title: ['Servers', 'Серверы'],
    description: [
      'Group servers by project and check the address and port before connecting.',
      'Распределите серверы по папкам и проверьте адрес и порт перед подключением.',
    ],
  },
  {
    id: 'terminal',
    icon: 'terminal',
    title: ['Split terminals', 'Терминалы'],
    description: [
      'Run a command in one pane and follow the logs in another.',
      'Запускайте команды в одной панели и следите за журналом в другой.',
    ],
  },
  {
    id: 'sftp',
    icon: 'folder',
    title: ['SFTP', 'SFTP'],
    description: [
      'Open local and remote folders side by side to transfer files in either direction.',
      'Откройте две папки рядом и передавайте файлы между компьютером и сервером.',
    ],
  },
  {
    id: 'lua',
    icon: 'lua',
    title: ['Lua profiles', 'Профили Lua'],
    description: [
      'Save your terminal theme and pane layout in one Lua file.',
      'Сохраните тему терминала и расположение панелей в одном файле Lua.',
    ],
  },
  {
    id: 'mcp',
    icon: 'branch',
    title: ['MCP agents', 'Агенты MCP'],
    description: [
      'Set access for each agent and review its requests in the activity log.',
      'Настройте доступ для каждого агента и следите за запросами в журнале.',
    ],
  },
]

function setupFeature(feature, i, openGallery) {
  const { id, title, description } = feature
  const section = document.createElement('section')
  section.id = id
  section.className = 'feature' + (i % 2 ? ' reverse' : '')
  section.innerHTML = `<div class="scene">
    <div class="copy">
      <h2></h2><p></p>
      <a class="next" href="#${features[i + 1]?.id ?? 'get'}">
        <svg width="20" height="20" viewBox="0 0 20 20"><path d="M10 3v14m-6-6 6 6 6-6"/></svg>
      </a>
    </div>
    <div class="product">
      <button class="capture" aria-haspopup="dialog">
        <img width="1680" height="1050" draggable="false" fetchpriority="low" alt="">
      </button>
    </div>
  </div>`
  $('#get').before(section)
  const capture = section.querySelector('.capture')
  capture.onclick = () => openGallery(i)
  return () => {
    const label = t(...title)
    section.querySelector('h2').textContent = label
    section.querySelector('.next').ariaLabel = t('Next', 'Далее')
    capture.ariaLabel = t(`View screenshot of ${label}`, `Открыть снимок «${label}»`)
    const image = capture.querySelector('img')
    image.alt = `Tero — ${label}`
    image.src = `./screens/${id}-${document.documentElement.lang}.webp`
    section.querySelector('p').textContent = t(...description)
  }
}

export function setup() {
  const openGallery = createGallery()
  const views = features.map((feature, i) => setupFeature(feature, i, openGallery))
  return () => {
    $('#jump').innerHTML = features
      .map(({ id, icon: ic, title }) => `<a href="#${id}">${icon(ic)}${t(...title)}</a>`)
      .join('')
    for (const localize of views) localize()
  }
}
