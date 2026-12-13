from pathlib import Path
import subprocess, concurrent.futures, tarfile, json, re
pin="626182cfe885b7eb2dbb7bcae5cde6d8d1048f2f"
root=Path("assets/brands")
def get(url,path):
    subprocess.run(["curl.exe","-fsSL","--retry","2",url,"-o",str(path)],check=True)
pap="https://raw.githubusercontent.com/PapirusDevelopmentTeam/papirus-icon-theme/"+pin
get(pap+"/LICENSE",root/"Papirus-LICENSE")
def grab(name):
    url=pap+"/Papirus/48x48/apps/distributor-logo-"+name+".svg"
    target=root/(name+".svg")
    get(url,target)
    src=target.read_text(encoding="utf-8")
    for _ in range(3):
        if not re.fullmatch(r'[a-zA-Z0-9._-]+[.]svg', src.strip()):break
        url=pap+"/Papirus/48x48/apps/"+src.strip()
        get(url,target)
        src=target.read_text(encoding="utf-8")
    assert "<svg" in src and "<script" not in src and 'href="http' not in src, name
    return (name,{"source":url,"pack":"Papirus","license":"GPL-3.0"})
meta=json.loads((root/"sources.json").read_text(encoding="utf8"))
with concurrent.futures.ThreadPoolExecutor(8) as pool:
    meta.update(pool.map(grab,["ubuntu","alt-linux","aix","antix","archbang","archlabs","archman","arcolinux","backbox","blackarch","bodhi-linux","bunsenlabs","calculate-linux","crux","devuan","dragonflybsd","ghostbsd","hyperbola","kaos","knoppix","linux-lite","lubuntu","lxle","midnightbsd","netrunner","openmandriva","pclinuxos","peppermint","pisilinux","puppy-linux","pureos","rosa","simply","smartos","trueos","tuxedo-os","ubuntu-budgie","ubuntu-mate","ubuntu-studio","vanilla-os","voyager","steamos","raspbian"]))
(root/"sources.json").write_text(json.dumps(meta,indent=2,ensure_ascii=False),encoding="utf8")
tab="https://raw.githubusercontent.com/tabler/tabler-icons/v3.34.1"
get(tab+"/icons/outline/key.svg",Path("assets/icons/key.svg"))
get(tab+"/LICENSE",Path("assets/icons/Tabler-LICENSE"))
flags=Path('assets/flags')
flags.mkdir(exist_ok=True)
get("https://registry.npmjs.org/flag-icons/-/flag-icons-7.8.0.tgz","target/flags.tgz")
with tarfile.open("target/flags.tgz") as t:
    for name in t.getnames():
        if re.fullmatch("package/flags/4x3/[a-z]{2}[.]svg",name):
            raw=t.extractfile(name).read()
            assert b"<svg" in raw and b"<script" not in raw
            (flags/name.split("/")[-1]).write_bytes(raw)
        if name=="package/LICENSE":(flags/"LICENSE").write_bytes(t.extractfile(name).read())
subprocess.run(["node","tests/countries.mjs"],check=True)
