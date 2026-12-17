import './sync.css'
import { bar, bind, esc, hosts, icon, t, tab } from './shared'

// These examples run in memory. The demo has no connection to a vault, a shell or an AI provider.
function screen(root, name, title, content) {
  root.innerHTML = bar(tab(name, title, root.closest('section').id, true)) +
    `<div class="sync-demo">${content}</div>`
}

function setupVault(root) {
  const local = hosts.slice(0, 3)
  const selected = new Set([0, 1])
  let synced = []
  function render() {
    const host = ({ name, os }) => `${icon(os)}${name}`
    screen(root, 'vault', 'Vault', `
      <h3>${t('Personal vault', 'Личное хранилище')}</h3>
      <code>vault.example.com · My Key</code>
      <div class="devices">
        <div><strong>${t('This device', 'Это устройство')}</strong>
          ${local.map((h) => `<button data-act="include:${h.id}" aria-pressed="${selected.has(h.id)}">
            ${host(h)}<span class="space"></span>${icon('state-ok')}</button>`).join('')}
        </div>
        <div aria-live="polite"><strong>${t('Second device', 'Второе устройство')}</strong>
          ${synced.length ? synced.map((h) => `<div>${host(h)}</div>`).join('')
              : `<p>${t('Synced servers will appear here.', 'Здесь появятся серверы после синхронизации.')}</p>`}
        </div>
      </div>
      <button class="white" data-act="sync">${icon('reload')}${t('Sync', 'Синхронизировать')}</button>
    `)
  }
  return bind(root, render, (act, id) => {
    if (act === 'include') {
      if (selected.has(+id)) selected.delete(+id)
      else selected.add(+id)
      root.querySelector(`[data-act="include:${id}"]`).setAttribute('aria-pressed', selected.has(+id))
    } else {
      synced = local.filter((h) => selected.has(h.id))
      render()
      root.querySelector('[data-act="sync"]').focus({ preventScroll: true })
      const demo = root.querySelector('.sync-demo')
      demo.scrollTop = demo.scrollHeight
    }
  })
}

function setupTeam(root) {
  let mode = 0
  const lines = []
  function render() {
    const modes = [t('View', 'Просмотр'), t('Hand over', 'Передать'), t('Together', 'Вместе')]
    const people = [t('You', 'Вы'), t('Teammate', 'Коллега')]
    const controls = [[0], [1], [0, 1]][mode]
    screen(root, 'share', t('Shared terminal', 'Общий терминал'), `
      <div class="mode-strip" role="group" aria-label="${t('Control', 'Управление')}">
        ${modes.map((label, i) => `<button data-act="access:${i}" aria-pressed="${mode === i}">${label}</button>`).join('')}
      </div>
      <div class="shared-pane" role="log">
        <code>SSH · orbit-web</code>
        ${lines.map((who) => `<p><b>${people[who]}</b> $ ${who ? 'pwd' : 'hostname'}<br>${who ? '/srv/www' : 'orbit-web'}</p>`).join('')}
        <p><b>${controls.map((i) => people[i]).join(' + ')}</b> $ ▌</p>
      </div>
      <div class="operators">
        ${people.map((label, i) => `<button data-act="run:${i}" class="soft" ${controls.includes(i) ? '' : 'disabled'}>
          ${label} · ${i ? 'pwd' : 'hostname'}</button>`).join('')}
      </div>
    `)
    const pane = root.querySelector('.shared-pane')
    pane.scrollTop = pane.scrollHeight
  }
  return bind(root, render, (act, id) => {
    if (act === 'access') mode = +id
    else {
      if (lines.length === 6) lines.shift()
      lines.push(+id)
    }
    render()
    root.querySelector(`[data-act="${act}:${id}"]`).focus({ preventScroll: true })
  })
}

function setupAgent(root) {
  let schedule = null
  let checked = false
  function render() {
    const options = [t('Every night at 02:00', 'Каждую ночь в 02:00'), t('Every Sunday at 02:00', 'По воскресеньям в 02:00')]
    const question = schedule === null
    const calendar = schedule === 0 ? '*-*-* 02:00:00' : 'Sun *-*-* 02:00:00'
    screen(root, 'ai', 'Tero AI', `
      <div class="sync-chat">
        <p>${t('Set up backups.', 'Настрой резервное копирование.')}</p>
        <strong>${icon('ai')} Tero AI</strong>
        <div>${t('There is 20 GB available for backups.', 'Для резервных копий доступно 20 ГБ.')}</div>
        ${question ? `
          <strong>${t('How often should I run the backup?', 'Как часто создавать копии?')}</strong>
          ${options.map((label, i) => `<button data-act="schedule:${i}" class="soft">${label}<span class="space"></span>${icon('arrow')}</button>`).join('')}
        ` : `
          <p>${options[schedule]}</p>
          <strong>${checked ? t('Schedule verified', 'Расписание проверено') : t('Check this schedule?', 'Проверить расписание?')}</strong>
          <code>systemd-analyze calendar '${calendar}'</code>
          <div class="operators">
            ${checked ? '' : `<button data-act="approve" class="white">${t('Allow once', 'Разрешить один раз')}</button>`}
            <button data-act="reset" class="soft">${t('Choose again', 'Выбрать заново')}</button>
          </div>`}
      </div>
    `)
  }
  return bind(root, render, (act, id) => {
    if (act === 'schedule') schedule = +id
    if (act === 'reset') schedule = null
    checked = act === 'approve'
    render()
    const chat = root.querySelector('.sync-demo')
    chat.scrollTop = chat.scrollHeight
    chat.querySelector('button').focus({ preventScroll: true })
  })
}

function setupLogs(root) {
  const rows = [
    ['INFO', '09:40:00', 'systemd[1]', 'Started Daily backup.'],
    ['INFO', '09:40:02', 'backup[4212]', 'Snapshot created, 2.4 GB'],
    ['INFO', '09:40:03', 'sshd[3198]', 'Accepted publickey for deploy from 192.0.2.18'],
    ['INFO', '09:40:05', 'nginx[812]', 'GET /health 200 4ms'],
    ['INFO', '09:40:07', 'redis[932]', 'Background saving started'],
    ['WARN', '09:40:09', 'gateway[516]', 'upstream timeout, retrying'],
    ['ERROR', '09:40:10', 'gateway[516]', 'upstream unavailable'],
    ['INFO', '09:40:12', 'systemd[1]', 'Restarted gateway.service.'],
    ['INFO', '09:40:13', 'gateway[641]', 'Listening on 127.0.0.1:8080'],
    ['INFO', '09:40:14', 'nginx[812]', 'GET /health 200 3ms'],
  ]
  let query = '', severity = ''
  function results() {
    const list = rows
      .filter(([level, ...fields]) => (!severity || severity === level) &&
        [level, ...fields].join(' ').toLowerCase().includes(query.trim().toLowerCase()))
    root.querySelector('.journal').innerHTML = list.map(([level, time, source, text]) => `
      <details>
        <summary><b class="${level}">${level}</b><time>${time}</time><span>${source}: ${text}</span></summary>
        <div>${time} ${source}: ${text}</div>
      </details>`).join('') || `<p>${t('No matching entries', 'Нет подходящих записей')}</p>`
  }
  function render() {
    const hint = t('Search entries', 'Поиск по записям')
    screen(root, 'logs', t('Logs', 'Журналы'), `
      <div class="row journal-search">
        <input type="search" aria-label="${hint}" placeholder="${hint}" value="${esc(query)}">
        <select aria-label="${t('Severity', 'Уровень')}">
          <option value="">${t('All', 'Все')}</option>
          <option>INFO</option><option>WARN</option><option>ERROR</option>
        </select>
      </div>
      <div class="journal"></div>
    `)
    const levels = root.querySelector('select')
    levels.value = severity
    levels.onchange = () => {
      severity = levels.value
      results()
    }
    root.querySelector('input').oninput = (e) => {
      query = e.target.value
      results()
    }
    results()
  }
  return render
}

export function setupSync(views) {
  return [setupVault(views.vault.client), setupTeam(views.team.client),
    setupAgent(views.ai.client), setupLogs(views.logs.client)]
}
