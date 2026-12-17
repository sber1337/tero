import { state, t, bar, tab, btn, icon, bind } from './shared'
const icons = {
  ts: 'typescript',
  py: 'python',
  rs: 'rust',
  js: 'javascript',
  md: 'markdown',
  yaml: 'docker',
}
const listing = (entries) => ({ dirs: [entries], path: [], selected: new Set(), search: null })
export function setupFiles(root) {
  const local = listing({
    src: { 'index.ts': 1, 'app.js': 1 },
    'main.py': 1,
    'index.ts': 1,
    'README.md': 1,
    'lib.rs': 1,
  })
  const remotes = new Map()
  const pair = () => {
    if (!remotes.has(state.host.id))
      remotes.set(
        state.host.id,
        listing({ config: { 'nginx.conf': 1 }, 'compose.yaml': 1, 'app.js': 1, 'server.log': 1 }),
      )
    return [local, remotes.get(state.host.id)]
  }
  let message = '',
    timer
  const files = (side) => side.dirs.at(-1)
  const filtered = (side) =>
    Object.keys(files(side)).filter((name) =>
      name.toLowerCase().includes(side.search?.toLowerCase() || ''),
    )
  const pick = (side, name) =>
    side.selected.has(name) ? side.selected.delete(name) : side.selected.add(name)
  function render() {
    root.innerHTML =
      bar(
        tab(state.host.os, state.host.name, 'terminal') +
          tab('folder', 'SFTP · ' + state.host.name, 'sftp', true),
      ) +
      `<div class="files-title row"><a href="#terminal">${icon('back')}</a><strong>SFTP</strong><span class="space"></span><span role="status">${message}</span></div>
    <div class="files">${pair()
      .map((side, i) => {
        const label = i ? t('Download', 'Скачать') : t('Upload', 'Загрузить')
        const title = i ? t('Remote', 'На сервере') : t('Local', 'На компьютере')
        const list = filtered(side)
        return `<div class="file-side">
        <div class="row">${icon(i ? 'server' : 'drive')}<strong>${title}</strong><span class="space"></span>${btn('search:' + i, side.search === null ? 'search' : 'close', t('Find in folder', 'Поиск в папке'))}</div>
        ${side.search !== null ? `<input type="search" data-i="${i}" placeholder="${t('Search', 'Поиск')}" aria-label="${title}">` : `<button data-act="home:${i}" class="path">${i ? '/  ›  srv  ›  ' + state.host.name : 'C:  ›  Projects  ›  Tero'}${side.path.length ? '  ›  ' + side.path.join('  ›  ') : ''}</button>`}
        <div class="file-scroll">${side.path.length ? `<button data-act="back:${i}">${icon('up')} ..</button>` : ''}
          ${
            list
              .map((name) => {
                const folder = files(side)[name] !== 1
                return `<div class="entry row ${side.selected.has(name) ? 'chosen' : ''}">
              <input aria-label="${name}" type="checkbox" data-act="pick:${i}:${name}" ${side.selected.has(name) ? 'checked' : ''}>
              <button data-act="${folder ? 'folder' : 'pick'}:${i}:${name}" class="row">${icon(folder ? 'folder' : icons[name.split('.').pop()] || 'file-document')}<span>${name}</span></button>
              ${btn('copy:' + i + ':' + name, i ? 'download' : 'upload', label + ' ' + name)}
            </div>`
              })
              .join('') || t('No files', 'Файлов нет')
          }
        </div>
        <div class="file-footer row"><button data-act="all:${i}">${side.selected.size ? t('Clear', 'Сбросить') : t('Select all', 'Выбрать все')}</button>
        ${side.selected.size ? `<button class="white" data-act="batch:${i}">${label} ${side.selected.size}</button>` : ''}</div>
      </div>`
      })
      .join('')}</div>`
    root.querySelectorAll('input[type=search]').forEach((input) => {
      input.value = pair()[input.dataset.i].search
      input.oninput = () => {
        const side = pair()[input.dataset.i]
        side.search = input.value
        side.selected.clear()
        render()
        root.querySelector('input[data-i="' + input.dataset.i + '"]').focus({ preventScroll: true })
      }
    })
  }
  function reset(side) {
    side.selected.clear()
    side.search = null
  }
  return bind(root, render, (action, i, name) => {
    const side = pair()[i],
      other = pair()[1 - i]
    message = ''
    if (action === 'home') {
      side.path = []
      side.dirs.length = 1
      reset(side)
    }
    if (action === 'back') {
      side.dirs.pop()
      side.path.pop()
      reset(side)
    }
    if (action === 'folder') {
      side.dirs.push(files(side)[name])
      side.path.push(name)
      reset(side)
    }
    if (action === 'pick') pick(side, name)
    if (action === 'search') {
      side.search = side.search === null ? '' : null
      side.selected.clear()
    }
    if (action === 'all') side.selected = side.selected.size ? new Set() : new Set(filtered(side))
    if (action === 'copy' || action === 'batch') {
      const items = action === 'copy' ? [name] : [...side.selected]
      if (items.some((k) => Object.hasOwn(files(other), k)))
        message = t('Name already in use', 'Имя уже занято')
      else {
        if (
          JSON.stringify(files(other)).length + JSON.stringify(files(side)).length > 8192 ||
          other.path.length > 7
        ) {
          message = t('Demo limit reached', 'Достигнут лимит демо')
          render()
          return
        }
        for (const k of items) files(other)[k] = structuredClone(files(side)[k])
        reset(other)
        side.selected.clear()
        message = i === '0' ? t('Uploaded', 'Загружено') : t('Downloaded', 'Скачано')
      }
      clearTimeout(timer)
      timer = setTimeout(() => {
        message = ''
        root.querySelector('[role=status]').textContent = ''
      }, 2600)
    }
    render()
    if (action === 'search')
      root.querySelector('input[data-i="' + i + '"]')?.focus({ preventScroll: true })
  })
}
