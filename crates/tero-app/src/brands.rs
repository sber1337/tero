use slint::Image;
include!(concat!(env!("OUT_DIR"), "/brands.rs"));

fn compact(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}
pub(super) const SYSTEMS: &[(&str, &str, &str)] = &[
    ("altlinux alt", "alt-linux", "ALT Linux"),
    ("aix", "aix", "AIX"),
    ("antix", "antix", "antiX"),
    ("archbang", "archbang", "ArchBang"),
    ("archlabs", "archlabs", "ArchLabs"),
    ("archman", "archman", "Archman"),
    ("arcolinux", "arcolinux", "ArcoLinux"),
    ("backbox", "backbox", "BackBox"),
    ("blackarch", "blackarch", "BlackArch"),
    ("bodhilinux bodhi", "bodhi-linux", "Bodhi Linux"),
    ("bunsenlabs", "bunsenlabs", "BunsenLabs"),
    (
        "calculatelinux calculate",
        "calculate-linux",
        "Calculate Linux",
    ),
    ("crux", "crux", "CRUX"),
    ("devuan", "devuan", "Devuan"),
    ("dragonflybsd dragonfly", "dragonflybsd", "DragonFly BSD"),
    ("ghostbsd", "ghostbsd", "GhostBSD"),
    ("hyperbola", "hyperbola", "Hyperbola"),
    ("kaos", "kaos", "KaOS"),
    ("knoppix", "knoppix", "Knoppix"),
    ("linuxlite lite", "linux-lite", "Linux Lite"),
    ("lubuntu", "lubuntu", "Lubuntu"),
    ("lxle", "lxle", "LXLE"),
    ("midnightbsd", "midnightbsd", "MidnightBSD"),
    ("netrunner", "netrunner", "Netrunner"),
    (
        "openmandriva openmandrivalx",
        "openmandriva",
        "OpenMandriva",
    ),
    ("pclinuxos", "pclinuxos", "PCLinuxOS"),
    ("peppermint", "peppermint", "Peppermint OS"),
    ("pisilinux", "pisilinux", "Pisi Linux"),
    ("puppylinux puppy", "puppy-linux", "Puppy Linux"),
    ("pureos", "pureos", "PureOS"),
    ("rosa", "rosa", "ROSA Linux"),
    ("simply simplylinux", "simply", "Simply Linux"),
    ("smartos", "smartos", "SmartOS"),
    ("trueos", "trueos", "TrueOS"),
    ("tuxedoos tuxedo", "tuxedo-os", "TUXEDO OS"),
    ("ubuntubudgie", "ubuntu-budgie", "Ubuntu Budgie"),
    ("ubuntumate", "ubuntu-mate", "Ubuntu MATE"),
    ("ubuntustudio", "ubuntu-studio", "Ubuntu Studio"),
    ("vanillaos vanilla", "vanilla-os", "Vanilla OS"),
    ("voyager", "voyager", "Voyager"),
    ("kubuntu", "ubuntu", "Kubuntu"),
    ("xubuntu", "ubuntu", "Xubuntu"),
    ("ubuntu", "ubuntu", "Ubuntu"),
    ("debian", "debian", "Debian"),
    ("windowsserver winserver", "windows11", "Windows Server"),
    ("windows10 windows8 win10", "windows8", "Windows 10"),
    ("windows win32 win11", "windows11", "Windows 11"),
    ("osx macos darwin apple", "apple", "macOS"),
    ("archlinux arch", "archlinux", "Arch Linux"),
    ("centos", "centos", "CentOS"),
    ("alpine", "alpinelinux", "Alpine"),
    ("redhat rhel", "redhat", "Red Hat"),
    ("rocky", "rockylinux", "Rocky Linux"),
    ("alma", "almalinux", "AlmaLinux"),
    ("oraclelinux ol", "oracle", "Oracle Linux"),
    ("amazonlinux amzn", "amazonwebservices", "Amazon Linux"),
    ("linuxmint mint", "linuxmint", "Linux Mint"),
    ("kalilinux kali", "kalilinux", "Kali Linux"),
    ("fedora", "fedora", "Fedora"),
    ("opensuse", "opensuse", "openSUSE"),
    ("suse sles sled", "suse", "SUSE"),
    ("raspbian raspberrypi", "raspbian", "Raspberry Pi OS"),
    ("freebsd", "freebsd", "FreeBSD"),
    ("openbsd", "openbsd", "OpenBSD"),
    ("netbsd", "netbsd", "NetBSD"),
    ("nixos", "nixos", "NixOS"),
    ("openwrt", "openwrt", "OpenWrt"),
    ("proxmox pve", "proxmox", "Proxmox"),
    ("pop", "popos", "Pop!_OS"),
    ("manjaro", "manjaro", "Manjaro"),
    ("void", "voidlinux", "Void Linux"),
    ("deepin", "deepin", "Deepin"),
    ("truenas", "truenas", "TrueNAS"),
    ("synology dsm", "synology", "Synology DSM"),
    ("steamos", "steamos", "SteamOS"),
    ("elementary", "elementary", "elementary OS"),
    ("parrot", "parrotsecurity", "Parrot OS"),
    ("zorin", "zorin", "Zorin OS"),
    ("gentoo", "gentoo", "Gentoo"),
    ("endeavour", "endeavouros", "EndeavourOS"),
    ("cachy", "cachyos", "CachyOS"),
    ("asahi", "asahilinux", "Asahi Linux"),
    ("garuda", "garudalinux", "Garuda Linux"),
    ("artix", "artixlinux", "Artix Linux"),
    ("neon kdeneon", "kdeneon", "KDE neon"),
    ("mxlinux", "mxlinux", "MX Linux"),
    ("nobara", "nobaralinux", "Nobara"),
    ("qubes", "qubesos", "Qubes OS"),
    ("talos", "talos", "Talos Linux"),
    ("slackware", "slackware", "Slackware"),
    ("unraid", "unraid", "Unraid"),
    ("solus", "solus", "Solus"),
    ("android", "android", "Android"),
    ("tails", "tails", "Tails"),
    ("yunohost", "yunohost", "YunoHost"),
    ("cloudlinux", "linux", "CloudLinux"),
    ("astralinux astra", "linux", "Astra Linux"),
    ("redos", "linux", "РЕД ОС"),
    ("linux", "linux", "Linux"),
    ("unix", "unix", "Unix"),
    ("bsd", "bsd", "BSD"),
];
pub(super) fn os(s: &str) -> (&'static str, &'static str) {
    let k = compact(s);
    if let Some((_, key, title)) = SYSTEMS
        .iter()
        .find(|(_, _, label)| label.eq_ignore_ascii_case(s.trim()))
    {
        return (key, title);
    }
    for &(aliases, name, title) in SYSTEMS {
        if aliases.split_whitespace().any(|a| k.starts_with(a)) {
            return (name, title);
        }
    }
    ("server", "")
}
pub(super) fn country(input: &str, ru: bool) -> (&str, &'static str, &'static [u8]) {
    let key = input.trim().to_lowercase();
    let search = match key.as_str() {
        "usa" | "сша" | "united states of america" => "us",
        "рф" | "rus" | "российская федерация" => "ru",
        "uk" | "англия" | "британия" => "gb",
        "uae" => "ae",
        "голландия" => "nl",
        "prc" => "cn",
        "deu" => "de",
        "fra" => "fr",
        _ => &key,
    };
    if !search.is_empty()
        && let Some(&(c, r, e, data)) = FLAGS.iter().find(|(code, r, e, _)| {
            code.to_lowercase() == search
                || r.to_lowercase() == search
                || e.to_lowercase() == search
        })
    {
        return (
            if ru && c == "US" {
                "США"
            } else if ru {
                r
            } else {
                e
            },
            c,
            data,
        );
    }
    (input, "", &[])
}
pub(super) fn command(cmd: &str) -> Option<&'static str> {
    let program = cmd.split_whitespace().next()?.rsplit('/').next()?;
    let key = match program {
        "python3" | "pip3" | "pip" => "python",
        "node" | "npm" | "npx" => "nodejs",
        "pwsh" => "powershell",
        "docker-compose" => "docker",
        "kubectl" => "kubernetes",
        "tsc" => "typescript",
        "python" | "nodejs" | "go" | "java" | "git" | "php" | "ruby" | "lua" | "bun"
        | "terraform" | "nginx" | "docker" | "powershell" | "zig" | "swift" | "bash" => program,
        _ => return None,
    };
    BRANDS.iter().find(|p| p.0 == key).map(|p| p.0)
}
pub(super) fn service(s: &str) -> &'static str {
    let k = compact(s);
    for (a, key) in [
        ("postgres", "postgresql"),
        ("mongod", "mongodb"),
        ("httpd", "apache"),
        ("kube", "kubernetes"),
        ("traefik", "traefikproxy"),
        ("kafka", "apachekafka"),
        ("wgquick", "wireguard"),
        ("docker", "docker"),
    ] {
        if k.contains(a) {
            return key;
        }
    }
    BRANDS
        .iter()
        .filter(|(n, _)| n.len() > 3 && k.contains(n))
        .max_by_key(|(n, _)| n.len())
        .map_or("", |p| p.0)
}
pub(super) fn load(name: &str) -> Image {
    BRANDS
        .iter()
        .find(|p| p.0 == name)
        .and_then(|p| Image::load_from_svg_data(p.1).ok())
        .unwrap_or_default()
}
#[test]
fn all_svg_parse() {
    for (name, _) in BRANDS {
        assert!(load(name).size().width > 0, "{name}")
    }
    for &(code, ru, en, data) in FLAGS {
        assert!(Image::load_from_svg_data(data).is_ok(), "{code}");
        assert_eq!(country(ru, true).1, code, "{ru}");
        assert_eq!(country(en, false).1, code, "{en}");
    }
    for label in [
        "Arch Linux",
        "Ubuntu 24.04 LTS",
        "RHEL",
        "Windows Server 2025",
        "macOS",
        "Alpine",
        "Rocky Linux",
        "openSUSE Tumbleweed",
        "amzn",
        "Fedora",
    ] {
        assert_ne!(os(label).0, "server")
    }
    assert_eq!(service("unit postgresql@16.service"), "postgresql")
}
