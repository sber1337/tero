import fs from 'node:fs';
const path = 'assets/flags/';
const labels = ['ru','en'].map(lang => new Intl.DisplayNames(lang, {type:'region'}));
const rows = fs.readdirSync(path).filter(f => f.endsWith('.svg')).map(f => {
 const key=f.slice(0,2).toUpperCase();
 return [key,...labels.map(d => d.of(key))].join('\t');
});
fs.writeFileSync(path+'names.tsv',rows.join('\n')+'\n');
