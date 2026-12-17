import { state, t, bar, tab, btn, icon, esc, bind } from './shared'
import tiles from '../../config/tiles.lua?raw'

const themes = {
  'Tero Black': ['#010101', '#e9e9ee'],
  'Tokyo Night': ['#1a1b26', '#c0caf5'],
  Nord: ['#2e3440', '#d8dee9'],
  Catppuccin: ['#1e1e2e', '#cdd6f4'],
  Mint: ['#010101', '#ade2c1'],
  Amber: ['#010101', '#f2d19a'],
}
const profile = { share: 58, theme: 'Tokyo Night', gap: 8 }
const shell = {
  theme: 'Tero Black',
  size: 15,
  panes: 2,
  rows: matchMedia('(max-width:760px)').matches,
  share: 50,
  gap: 5,
}
const dirs = {
  '~': 'apps/   logs/   deploy.sh',
  '~/apps': 'index.ts   README.md   Dockerfile',
  '~/logs': 'nginx.log   app.log',
}
function answer(command, line, h) {
  const [cmd, arg] = command.split(/\s+/)
  switch (cmd) {
    case 'help':
      return 'ls   cd   pwd   whoami   hostname   date   echo   uname   docker ps   uptime   df -h   clear'
    case 'whoami':
      return h.user
    case 'hostname':
      return h.name
    case 'date':
      return new Date().toUTCString()
    case 'echo':
      return command.slice(5)
    case 'ls':
      return dirs[line.path]
    case 'cd': {
      const path =
        !arg || arg === '..' || arg === '~' ? '~' : (line.path + '/' + arg).replace(/\/$/, '')
      if (!Object.hasOwn(dirs, path)) return 'No such directory'
      line.path = path
      return ''
    }
    case 'pwd':
      return line.path.replace('~', '/home/' + h.user)
    case 'uname':
      return 'Linux ' + h.name + ' 6.8.0 x86_64'
    case 'docker':
      if (arg === 'ps')
        return 'NAME       IMAGE       STATUS\nproxy      nginx       Up 4 days\nstore      redis       Up 2 days'
      break
    case 'df':
      return 'Volume   Size   Used   Free\n/        120G    38G    82G'
    case 'uptime':
      return 'up 12 days, 4:32,  1 user\nload average: 0.18, 0.12, 0.09'
  }
  return t('Type help for demo commands', 'Введите help для списка команд')
}
export function setupTerminal(root) {
  const history = new Map()
  let current = 0
  function prompt(path) {
    return `<span class="user">${state.host.user}@${state.host.name}</span>:<span class="pwd">${path}</span>$`
  }
  function line(n) {
    const key = state.host.id + '-' + n
    if (!history.has(key)) {
      const data = { path: '~', log: [], draft: '' }
      history.set(key, data)
      send(['uptime', 'docker ps', 'ls'][n], data)
    }
    return history.get(key)
  }
  function send(command, data) {
    data.draft = ''
    data.index = null
    if (command === 'clear') {
      data.log = []
      return
    }
    if (!command) return
    const path = data.path
    data.log.push({ command, path, reply: answer(command, data, state.host) })
    if (data.log.length > 60) data.log.shift()
  }
  function focus(n) {
    current = n
    root.querySelectorAll('.term').forEach((el, i) => el.classList.toggle('focused', i === n))
  }
  function render() {
    const h = state.host
    const { size, panes, rows, share, gap, theme } = shell
    const [bg, fg] = themes[theme]
    root.innerHTML =
      bar(
        tab(h.os, h.name, 'terminal', true) +
          `<div class="row options">${btn('split', 'split', t('Vertical split', 'Разделить по вертикали'), panes > 1 && !rows)}
      ${btn('rows', 'rows', t('Horizontal split', 'Разделить по горизонтали'), panes > 1 && rows)}
      <a class="tool" href="#sftp" title="SFTP">${icon('folder')}</a>
      <a class="tool" href="#lua" title="Lua">${icon('lua')}</a>
      </div>`,
      ) +
      `<div class="term-grid n${panes} ${rows ? 'stacked' : ''}" style="--gap:${gap}px;--share:${share}%;--bg:${bg};--fg:${fg};--size:${size}px">${Array.from(
        { length: panes },
        (_, i) => {
          const data = line(i)
          return `<div class="term ${current === i ? 'focused' : ''}">
          <div class="screen" data-n="${i}">${data.log.map(({ path, command, reply }) => `<div>${prompt(path)} ${esc(command)}</div>${reply ? `<pre>${esc(reply)}</pre>` : ''}`).join('')}
            <label>${prompt(data.path)} <input placeholder=" " maxlength="180" value="${esc(data.draft)}" autocomplete="off" autocapitalize="off" spellcheck="false" aria-label="${t('Command', 'Команда')} ${i + 1}"></label>
          </div>
          <div class="status row">${icon('state-ok')} ${h.name} · SSH <span class="space"></span>${panes > 1 ? btn('single', 'close', t('Close split', 'Закрыть разделение')) : ''}</div>
        </div>`
        },
      ).join('')}</div>
      <div class="row term-footer"><span class="space"></span>${icon('terminal')}<select aria-label="${t('Theme', 'Тема')}">${Object.keys(
        themes,
      )
        .map((s) => `<option ${theme === s ? 'selected' : ''}>${s}</option>`)
        .join('')}</select>
      <button class="tool" data-act="minus" aria-label="−">−</button><button data-act="reset">${size} px</button><button class="tool" data-act="plus" aria-label="+">+</button></div>`
    root.querySelector('select').onchange = (e) => {
      shell.theme = e.target.value
      render()
    }
    root.querySelectorAll('.screen').forEach((el, n) => {
      el.scrollTop = el.scrollHeight
      const input = el.querySelector('input')
      const data = line(n)
      input.onfocus = () => focus(n)
      el.onclick = () => {
        if (!getSelection().toString()) input.focus({ preventScroll: true })
      }
      input.oninput = () => {
        data.draft = input.value
      }
      input.onkeydown = (e) => {
        if (e.key === 'Enter') {
          e.preventDefault()
          send(input.value.trim(), data)
          render()
          root.querySelectorAll('input')[n].focus({ preventScroll: true })
        } else if (['ArrowUp', 'ArrowDown'].includes(e.key)) {
          e.preventDefault()
          data.index = Math.min(
            data.log.length,
            Math.max(0, (data.index ?? data.log.length) + (e.key === 'ArrowUp' ? -1 : 1)),
          )
          input.value = data.log[data.index]?.command || ''
        }
      }
    })
  }
  return bind(root, render, (act) => {
    if (act === 'single' || act === 'split' || act === 'rows') {
      shell.panes = act === 'single' ? 1 : 2
      shell.rows = act === 'rows'
      shell.share = 50
      current = 0
    } else
      shell.size =
        act === 'reset' ? 15 : Math.min(22, Math.max(10, shell.size + (act === 'plus' ? 1 : -1)))
    render()
  })
}

export function setupLua(root, terminal, go) {
  const source = () =>
    tiles
      .replace('0.58', (profile.share / 100).toFixed(2))
      .replace('Tokyo Night', profile.theme)
      .replace('gap = 8', 'gap = ' + profile.gap)
  function update() {
    root.querySelector('pre').textContent = source()
    const sample = root.querySelector('.layout')
    sample.style.setProperty('--share', profile.share + '%')
    sample.style.setProperty('--gap', profile.gap + 'px')
    const [bg, fg] = themes[profile.theme]
    sample.style.setProperty('--bg', bg)
    sample.style.setProperty('--fg', fg)
    root.querySelector('output').textContent = profile.share + '%'
    root.querySelector('.gap').textContent = profile.gap + ' px'
  }
  function render() {
    root.innerHTML =
      bar(tab('lua', 'Lua', 'lua', true)) +
      `<div class="lua-demo"><div class="row">${icon('lua')}<h3>${t('Lua profiles', 'Профили Lua')}</h3></div>
      <div class="editor"><div><code>tiles.lua</code><pre></pre></div>
      <div class="preview"><b>${t('Preview', 'Предпросмотр')}</b><div class="layout"><div>1</div><div>2</div><div>3</div></div>
      <select aria-label="${t('Theme', 'Тема')}">${Object.keys(themes)
        .map((s) => `<option ${profile.theme === s ? 'selected' : ''}>${s}</option>`)
        .join('')}</select>
      <label>${t('Split', 'Разделение')} <output></output><input type="range" min="25" max="75" value="${profile.share}"></label>
      <label>${t('Pane gap', 'Зазор')} <span class="gap"></span><input type="range" min="2" max="16" value="${profile.gap}"></label>
      </div></div>
      <div class="row lua-actions"><button data-act="apply" class="soft">${t('Build', 'Собрать')}</button><button class="white" data-act="export">${icon('download')} ${t('Save profile', 'Сохранить профиль')}</button></div></div>`
    root.querySelectorAll('input').forEach(
      (el, i) =>
        (el.oninput = () => {
          profile[i ? 'gap' : 'share'] = +el.value
          update()
        }),
    )
    root.querySelector('select').onchange = (e) => {
      profile.theme = e.target.value
      update()
    }
    update()
  }
  return bind(root, render, (act) => {
    if (act === 'apply') {
      Object.assign(shell, profile, { rows: false, panes: 3 })
      terminal()
      go('terminal')
    } else {
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([source()], { type: 'text/plain;charset=utf-8' }))
      a.download = 'tiles.lua'
      a.click()
      setTimeout(() => URL.revokeObjectURL(a.href), 2000)
    }
  })
}
