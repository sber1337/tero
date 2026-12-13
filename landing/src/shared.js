export const $ = (s) => document.querySelector(s)
export const ru = () => document.documentElement.lang === 'ru'
export const t = (en, ruText) => (ru() ? ruText : en)
export const icon = (name) =>
  `<img draggable="false" alt="" class="ic" src="./app/${name}.svg">`
