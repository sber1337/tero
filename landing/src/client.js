import './client.css'
import { setupFiles } from './files'
import { setupTerminal, setupLua } from './workspace'
import { $, t, icon, btn, esc, hosts, state, bar, tab, bind } from './shared'
import { createGallery } from './gallery'
import { setupSync } from './sync'

function setupServers(root, connect, go) {
  let group = 'all',
    dense = false,
    search = false,
    query = '',
    inspect = false
  const address = (h) => (state.mask ? '•••.•••.•••.•••' : h.ip)
  function selectHost(id) {
    state.host = hosts[id]
    root
      .querySelectorAll('.host')
      .forEach((el) => el.classList.toggle('selected', el.dataset.act === 'pick:' + id))
    overview()
    connect()
  }
  function overview() {
    const h = state.host
    const os = { ubuntu: 'Ubuntu', debian: 'Debian', fedora: 'Fedora', archlinux: 'Arch Linux' }[h.os]
    root.querySelector('.overview').innerHTML =
      `<div class="row"><strong>${t('Overview', 'Обзор')}</strong><span class="space"></span>
    ${btn('fav', 'star', t('Favorite', 'В избранное'), h.fav)}
    <div class="compact-only">${btn('hide', 'close', t('Close', 'Закрыть'))}</div></div>
    ${icon('planet', 'globe')}<h3>${h.name}</h3><code>${h.user}@${address(h)}</code>
    <div class="row connect"><a class="white" href="#terminal">${icon('terminal')}${t('Connect', 'Подключиться')}</a><a class="tool" href="#sftp" aria-label="SFTP">${icon('folder')}</a></div>
    <dl><dt>${t('System', 'Система')}</dt><dd>${icon(h.os)} ${os}</dd><dt>${t('Region', 'Регион')}</dt><dd>${icon(h.flag)} ${h.city}</dd>
    <dt>${t('Port', 'Порт')}</dt><dd>22</dd><dt>${t('Login', 'Вход')}</dt><dd>SSH</dd></dl>`
  }
  function cards() {
    const list = hosts.filter((h) => (group === 'all' || h.fav) && h.name.includes(query.toLowerCase()))
    root.querySelector('.count').textContent = list.length
    root.querySelector('.hosts').innerHTML =
      list
        .map(
          (h) => `<button data-act="pick:${h.id}" class="host ${state.host === h ? 'selected' : ''}">
    <strong>${icon(h.os)}${h.name}${h.fav ? icon('star', 'tiny') : ''}</strong>
    <code>${h.user}@${address(h)}</code><span>${icon(h.flag)}${h.city}<small>${h.ping} ${t('ms', 'мс')}</small></span></button>`,
        )
        .join('') || `<div class="nothing">${t('No matching servers', 'Серверов нет')}</div>`
  }
  function render() {
    root.innerHTML =
      bar(
        tab('grid', t('Servers', 'Серверы'), 'servers', true) +
          tab('terminal', state.host.name, 'terminal'),
      ) +
      `<div class="catalog ${inspect ? 'inspecting' : ''}"><aside>
    ${btn('search', 'search', t('Search', 'Поиск'), search)}${btn('all', 'grid', t('All servers', 'Все серверы'), group === 'all')}
    ${btn('star', 'star', t('Favorites', 'Избранное'), group === 'star')}
    <a class="tool" href="#ai" title="Tero AI">${icon('ai')}</a>
    <a class="tool" href="#logs" title="${t('Logs', 'Журналы')}">${icon('logs')}</a>
    <a class="tool" href="#vault" title="Vault">${icon('vault')}</a>
    <a class="tool" href="#sftp" title="SFTP">${icon('folder')}</a>
    <a class="tool" href="#lua" title="Lua">${icon('lua')}</a>
    <a class="tool" href="#mcp" title="MCP">${icon('branch')}</a></aside>
    <div class="catalog-list">
    <div class="row">
      ${search ? `<input type="search" aria-label="${t('Search', 'Поиск')}" placeholder="${t('Search', 'Поиск')}" value="${esc(query)}">` : `<h3>${group === 'all' ? t('All servers', 'Все серверы') : t('Favorites', 'Избранное')}</h3>`}<span class="count"></span>
      <span class="space"></span>${btn('mask', state.mask ? 'mask' : 'eye', t('Mask addresses', 'Скрывать адреса'), state.mask)}
      ${btn('density', dense ? 'grid' : 'list', t('Change view', 'Сменить вид'))}
    </div><div class="hosts ${dense ? 'dense' : ''}"></div></div>
    <div class="overview"></div></div>`
    cards()
    overview()
    const input = root.querySelector('input')
    if (input)
      input.oninput = () => {
        query = input.value
        cards()
      }
  }
  root.addEventListener('dblclick', (e) => {
    if (e.target.closest('.host')) go('terminal')
  })
  return bind(root, render, (act, id) => {
    if (act === 'pick') {
      inspect = true
      root.querySelector('.catalog').classList.add('inspecting')
      selectHost(id)
      root.querySelector('.topbar a:last-of-type b').textContent = state.host.name
      return
    }
    if (act === 'hide') inspect = false
    if (act === 'all' || act === 'star') {
      group = act
      query = ''
      search = false
    }
    if (act === 'fav') state.host.fav = !state.host.fav
    if (act === 'density') dense = !dense
    if (act === 'mask') state.mask = !state.mask
    if (act === 'search') {
      search = !search
      query = ''
    }
    render()
    if (search) root.querySelector('input').focus({ preventScroll: true })
  })
}

function setupMcp(root) {
  const requests = [
    ['Atlas', 'ssh.execute', 'systemctl --no-pager restart nginx.service'],
    ['Luna', 'services.logs', 'journalctl --no-pager -n 100 -u nginx'],
    ['Atlas', 'ssh.execute', 'docker ps'],
  ]
  let pending = true,
    entries = []
  function render() {
    const [agent, tool, command] = requests[entries.length % requests.length]
    const h = state.host
    root.innerHTML =
      bar(tab('branch', t('MCP agents', 'Агенты MCP'), 'mcp', true)) +
      `<div class="agent" ${pending ? 'inert' : ''}><div class="row">${icon('branch')}<h3>${t('MCP agents', 'Агенты MCP')}</h3><span class="space"></span>
      <button data-act="again" class="white">${t('New request', 'Новый запрос')}</button></div>
      <p>stdio ${t('enabled', 'включён')}</p>
      <div class="stats">${[
        [entries.length + Number(pending), t('Requests', 'Запросы')],
        [Number(pending), t('Pending', 'Ожидают')],
        [entries.filter((e) => !e.allowed).length, t('Denied', 'Отказы')],
      ]
        .map(([n, title]) => `<div>${title}<strong>${n}</strong></div>`)
        .join('')}</div>
      <strong>${t('Activity', 'Журнал')}</strong>
      ${entries.map((e) => `<div class="row log"><b>${e.agent}</b><span>${e.tool}</span><span>${e.host}</span><span class="space"></span><span class="${e.allowed ? 'ok' : 'no'}">${e.allowed ? t('Allowed', 'Разрешено') : t('Denied', 'Отказано')}</span></div>`).join('')}
    </div>${
      pending
        ? `<div class="shade"><div class="request" role="group">
      <h3>${t('Agent request', 'Запрос агента')}</h3>
      <div>${agent}  ·  ${tool}<br>${h.user}@${h.name}<p>${command}</p></div>
      <div class="row"><button class="soft" data-act="deny">${t('Deny', 'Отклонить')}</button>
      <button class="white" data-act="allow">${t('Allow once', 'Разрешить один раз')}</button></div>
    </div></div>`
        : ''
    }`
  }
  return bind(root, render, (act) => {
    if (act === 'again') pending = true
    else {
      const [agent, tool] = requests[entries.length % requests.length]
      entries.unshift({ agent, tool, allowed: act === 'allow', host: state.host.name })
      entries.length = Math.min(100, entries.length)
      pending = false
    }
    render()
  })
}

const features = [
  {
    id: 'vault',
    icon: 'vault',
    title: ['Vault', 'Vault'],
    focus: [0.42, 0.37],
    description: [
      'Host Vault on your VPS. Use My Key to sync encrypted server profiles, folders and commands across your devices.',
      'Установите Vault на своей VPS. Введите My Key на другом устройстве, чтобы получить зашифрованные профили серверов, папки и команды.',
    ],
    demo: [
      'Pick the servers you want to see on a second device and start a sync.',
      'Выберите серверы для второго устройства и запустите синхронизацию.',
    ],
  },
  {
    id: 'team',
    icon: 'share',
    title: ['Shared terminal', 'Общий терминал'],
    focus: [0.66, 0.62],
    description: [
      'Invite a teammate from Vault to watch your SSH session. Hand over control or type together in the same terminal.',
      'Пригласите коллегу из Vault наблюдать за SSH-сеансом. Передайте управление или вводите команды вместе.',
    ],
    demo: [
      'Switch access modes to see who can enter commands in the shared session.',
      'Меняйте режим доступа и смотрите, кто может вводить команды в общем сеансе.',
    ],
  },
  {
    id: 'ai',
    icon: 'ai',
    title: ['Tero AI', 'Tero AI'],
    focus: [0.8, 0.46],
    description: [
      'Connect your model and describe the task. Review the plan, answer questions and approve commands right beside the terminal.',
      'Подключите свою модель и опишите задачу. Рядом с терминалом можно проверить план, ответить на вопросы и подтвердить команды.',
    ],
    demo: [
      'Choose a backup schedule, then review the command before approving it.',
      'Выберите расписание резервного копирования и проверьте команду перед запуском.',
    ],
  },
  {
    id: 'logs',
    icon: 'logs',
    title: ['Logs', 'Журналы'],
    focus: [0.58, 0.57],
    description: [
      'Follow service logs as they arrive. Filter by severity and send a single entry to Tero AI for help.',
      'Следите за событиями служб в реальном времени. Отфильтруйте ошибки и отправьте нужную запись в Tero AI.',
    ],
    demo: [
      'Look for gateway events or filter by severity. Open a row to inspect the full entry.',
      'Найдите события gateway или отберите ошибки. Нажмите на строку, чтобы увидеть всю запись.',
    ],
  },
  {
    id: 'servers',
    icon: 'grid',
    title: ['Servers', 'Серверы'],
    description: [
      'Group servers by project and check the address and port before connecting.',
      'Распределите серверы по папкам и проверьте адрес и порт перед подключением.',
    ],
    demo: [
      'Select a server and choose Connect to open a terminal.',
      'Выберите сервер и нажмите «Подключиться», чтобы открыть терминал.',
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
    demo: [
      'Type help in either pane. Split the window or switch themes.',
      'Введите help в любой панели. Разделите окно или смените тему.',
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
    demo: [
      'Use the arrows to upload and download files between folders.',
      'Откройте папку и нажмите на стрелку у файла, чтобы передать его.',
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
    demo: [
      'Choose a theme and adjust the split. Save the profile for Tero.',
      'Выберите тему и размеры панелей. Сохраните профиль для Tero.',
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
    demo: [
      'Review each command and decide what the agent can run.',
      'Проверьте команду и решите, разрешить ли её запуск.',
    ],
  },
]

function setupFeature(feature, i, openGallery, go) {
  const { id, title, description, demo } = feature
  const section = document.createElement('section')
  section.id = id
  section.className = 'feature' + (i % 2 ? ' reverse' : '')
  section.innerHTML = `<div class="scene">
    <div class="copy">
      <h2></h2><p></p>
      <div class="actions">
        <button class="mode pill" aria-controls="${id}-preview"></button>
        <button class="magnify" aria-haspopup="dialog">
          <svg width="20" height="20" viewBox="0 0 24 24"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M7 10h6M10 7v6"/></svg>
        </button>
        <a class="next" href="#${features[i + 1]?.id ?? 'get'}">
          <svg width="20" height="20" viewBox="0 0 20 20"><path d="M10 3v14m-6-6 6 6 6-6"/></svg>
        </a>
      </div>
    </div>
    <div class="product" id="${id}-preview">
      <button class="capture" aria-haspopup="dialog">
        <img width="1680" height="1050" draggable="false" fetchpriority="low" alt="">
      </button>
      <div class="window" hidden></div><small hidden></small>
    </div>
  </div>`
  $('#get').before(section)
  const capture = section.querySelector('.capture')
  const magnify = section.querySelector('.magnify')
  const mode = section.querySelector('.mode')
  const client = section.querySelector('.window')
  const note = section.querySelector('small')
  capture.onclick = () => openGallery(i)
  magnify.onclick = () => openGallery(i, feature.focus ?? [0.32, 0.3])
  // Follow links inside the demo without leaving the interactive workspace.
  client.addEventListener('click', (event) => {
    const link = event.target.closest('a[href^="#"]')
    if (!link || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    go(link.hash.slice(1))
  })
  function showDemo(enabled) {
    capture.hidden = magnify.hidden = enabled
    client.hidden = note.hidden = !enabled
    mode.textContent = enabled ? t('Show screenshot', 'Показать снимок') : t('Try demo', 'Открыть демо')
    section.querySelector('p').textContent = t(...(enabled ? demo : description))
  }
  mode.onclick = () => showDemo(client.hidden)
  function localize() {
    const label = t(...title)
    section.querySelector('h2').textContent = label
    section.querySelector('.next').ariaLabel = t('Next', 'Далее')
    capture.ariaLabel = t(`View screenshot of ${label}`, `Открыть снимок «${label}»`)
    magnify.ariaLabel = t(`Enlarge screenshot of ${label}`, `Увеличить снимок «${label}»`)
    const image = capture.querySelector('img')
    image.alt = `Tero — ${label}`
    image.src = `./screens/${id}-${document.documentElement.lang}.webp`
    note.textContent = t('Interactive demo · Sample data', 'Интерактивное демо · Тестовые данные')
    showDemo(!client.hidden)
  }
  return { client, localize, showDemo }
}

export function setup() {
  const openGallery = createGallery()
  function go(id) {
    views[id].showDemo(true)
    location.hash = id
  }
  const views = Object.fromEntries(
    features.map((feature, i) => [feature.id, setupFeature(feature, i, openGallery, go)]),
  )
  const terminal = setupTerminal(views.terminal.client)
  const files = setupFiles(views.sftp.client)
  const mcp = setupMcp(views.mcp.client)
  const servers = setupServers(
    views.servers.client,
    () => {
      terminal()
      files()
      mcp()
    },
    go,
  )
  const lua = setupLua(views.lua.client, terminal, go)
  const sync = setupSync(views)
  return () => {
    $('#jump').innerHTML = features
      .map(({ id, icon: ic, title }) => {
        const group = id === 'vault' ? 'SYNC' : id === 'servers' ? t('Workspace', 'Рабочее место') : ''
        return `${group ? `<strong>${group}</strong>` : ''}<a href="#${id}">${icon(ic)}${t(...title)}</a>`
      })
      .join('')
    for (const view of Object.values(views)) view.localize()
    for (const draw of [servers, terminal, files, lua, mcp, ...sync]) draw()
  }
}
