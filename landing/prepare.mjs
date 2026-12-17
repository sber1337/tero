import { copyFileSync, mkdirSync, existsSync, unlinkSync, writeFileSync, readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('.', import.meta.url)))
// Use the checked-out client's artwork and the local package artifacts.
mkdirSync('public/app', { recursive: true })
for (const [kind, list] of Object.entries({
  icons:
    'tero tero-app search star grid clock folder pulse settings branch server split rows plus close list lua eye mask arrow back up home drive download upload key terminal state-ok command reload file-document more side ai vault share logs',
  illustrations: 'planet scene-key scene-servers',
  brands: 'ubuntu debian fedora archlinux docker javascript python rust typescript markdown',
  flags: 'de us nl fr fi gb',
})) {
  for (const name of list.split(' ')) {
    const file = '../assets/' + kind + '/' + name + '.svg'
    copyFileSync(file, 'public/app/' + name + '.svg')
  }
}
for (const [src, name] of [
  ['LICENSE', 'GPL-3.0'],
  ['assets/flags/LICENSE', 'flags'],
  ['assets/brands/Devicon-LICENSE', 'brands'],
  ['assets/brands/SimpleIcons-LICENSE.md', 'simpleicons'],
  ['assets/brands/Papirus-LICENSE', 'papirus'],
]) {
  copyFileSync('../' + src, 'public/app/' + name + '.txt')
}
mkdirSync('public/get', { recursive: true })
const releases = []
for (const ext of ['msi', 'zip']) {
  const name = 'Tero-windows-x64.' + ext
  const path = '../dist/' + name
  if (!existsSync(path)) {
    const stale = 'public/get/' + name
    if (existsSync(stale)) unlinkSync(stale)
    continue
  }
  const data = readFileSync(path)
  const hash = createHash('sha256').update(data).digest('hex')
  if (
    existsSync('../dist/SHA256SUMS') &&
    !readFileSync('../dist/SHA256SUMS', 'utf8')
      .toLowerCase()
      .includes(hash + '  ' + name.toLowerCase())
  )
    throw Error('Package hash mismatch for ' + name)
  copyFileSync(path, 'public/get/' + name)
  releases.push({ name, ext, hash })
}
if (!releases.length) console.warn('Package Tero to enable Windows downloads.')
writeFileSync('public/get/packages.json', JSON.stringify(releases))
