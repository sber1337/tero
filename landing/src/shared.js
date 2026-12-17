export const $ = (s) => document.querySelector(s)
export const ru = () => document.documentElement.lang === 'ru'
export const t = (en, ruText) => (ru() ? ruText : en)
export const icon = (name, cls = '') =>
  `<img draggable="false" alt="" class="ic ${cls}" src="./app/${name}.svg">`
export const btn = (action, name, label, active = false) =>
  `<button data-act="${action}" class="tool ${active ? 'chosen' : ''}" title="${label}" aria-label="${label}">${icon(name)}</button>`
export const esc = (x) =>
  String(x)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
export const hosts = [
  ['orbit-web', 'ubuntu', 'de', 'deploy', '203.0.113.12', 24, 'Berlin'],
  ['atlas-db', 'debian', 'nl', 'admin', '192.0.2.18', 36, 'Amsterdam'],
  ['edge-proxy', 'fedora', 'us', 'ops', '198.51.100.7', 90, 'New York'],
  ['luna-api', 'archlinux', 'fr', 'dev', '192.0.2.42', 28, 'Paris'],
  ['build-01', 'ubuntu', 'fi', 'alex', '203.0.113.27', 19, 'Helsinki'],
  ['cache-dev', 'debian', 'gb', 'ops', '198.51.100.9', 42, 'London'],
].map(([name, os, flag, user, ip, ping, city], id) => ({
  name,
  os,
  flag,
  user,
  ip,
  ping,
  city,
  id,
  fav: id < 2,
}))
export const state = { host: hosts[0], mask: false }
export function bar(content) {
  return `<div class="topbar"><a href="#servers" title="${t('Servers', 'Серверы')}">${icon('grid')}</a>${content}<span class="space"></span>
    <div class="chrome" aria-hidden="true"><i></i><i></i><i></i></div></div>`
}
export const tab = (ico, name, link, on = false) =>
  `<a class="tab ${on ? 'chosen' : ''}" href="#${link}">${icon(ico)}<b>${name}</b></a>`
export function bind(root, render, action) {
  root.addEventListener('click', (e) => {
    const target = e.target.closest('[data-act]')
    if (target) action(...target.dataset.act.split(':'), e)
  })
  render()
  return render
}
