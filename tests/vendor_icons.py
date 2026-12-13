"""Refresh the bundled brand assets from pinned upstream distributions."""
from pathlib import Path
import concurrent.futures, json, tarfile, subprocess, re
base=Path('assets/brands')
base.mkdir(exist_ok=True,parents=True)
dev='32fe1d3b3f36ad11f90ab94f7db59738139c2bf6'
si='16.40.0'
devicons='almalinux amazonwebservices android apache apple archlinux artixlinux cachyos centos debian docker elasticsearch fedora gentoo git gitea github gitlab grafana kalilinux kdeneon kubernetes linux linuxmint mariadb mongodb mysql nginx nixos nodejs opensuse oracle portainer postgresql prometheus proxmox python raspberrypi redhat redis rockylinux talos ubuntu unix windows11 windows8 wireguard yunohost'.split()
simple='alpinelinux asahilinux bsd deepin elementary endeavouros freebsd garudalinux macos manjaro mxlinux netbsd nobaralinux openbsd openwrt parrotsecurity popos qubesos slackware solus steamdeck suse synology tails tailscale truenas unraid voidlinux zorin caddy traefikproxy rabbitmq apachekafka vaultwarden nextcloud minio jellyfin haproxy'.split()
def download(url,dest):
    subprocess.run(['curl.exe','--retry','2','-fsSL',url,'-o',str(dest)],check=True)
def fetch(name):
    url=f'https://raw.githubusercontent.com/devicons/devicon/{dev}/icons/{name}/{name}-original.svg'
    dest=base/(name+'.svg')
    download(url,dest)
    svg=dest.read_text(encoding='utf8')
    assert '<svg' in svg and '<script' not in svg and 'href="http' not in svg
    if name in ['apple','github']:
        svg=re.sub(r'fill="#(?:000000|000|181616|181717)"','fill="#f7f7f7"',svg)
        svg=svg.replace('<svg ','<svg style="fill:#f7f7f7" ',1)
        dest.write_text(svg,encoding='utf8')
    return (name,{'source':url,'pack':'Devicon','license':'MIT'})
download(f'https://raw.githubusercontent.com/devicons/devicon/{dev}/LICENSE',base/'Devicon-LICENSE')
with concurrent.futures.ThreadPoolExecutor(8) as pool:
    meta=dict(pool.map(fetch,devicons))
download(f'https://registry.npmjs.org/simple-icons/-/simple-icons-{si}.tgz','target/si.tgz')
with tarfile.open('target/si.tgz') as t:
    data=json.load(t.extractfile('package/data/simple-icons.json'))
    for filename in ['LICENSE.md','DISCLAIMER.md']:
        (base/('SimpleIcons-'+filename)).write_bytes(t.extractfile('package/'+filename).read())
    for item in data:
        slug=item['slug']
        if slug not in simple:continue
        color=item['hex']
        if max(bytes.fromhex(color))<125:color='ECECEC'
        svg=t.extractfile(f'package/icons/{slug}.svg').read().decode()
        (base/(slug+'.svg')).write_text(svg.replace('<svg ',f'<svg fill="#{color}" ',1),encoding='utf8')
        meta[slug]={**item,'pack':'Simple Icons '+si}
(base/'sources.json').write_text(json.dumps(meta,indent=2,ensure_ascii=False),encoding='utf8')
print(len(meta),'assets')
