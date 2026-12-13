set -eu
. /etc/os-release
case "$ID" in
 ubuntu|debian)
  apt-get update
  if [ "$1" = git ]; then apt-get install -y git
  else
   apt-get install -y docker.io
   if apt-cache show docker-compose-v2 >/dev/null 2>&1; then apt-get install -y docker-compose-v2; else apt-get install -y docker-compose; fi
  fi ;;
 fedora|rocky|almalinux)
  if [ "$1" = git ]; then dnf install -y git
  else
   dnf install -y dnf-plugins-core
   case "$ID" in fedora) family=fedora ;; *) family=centos ;; esac
   if ! test -f /etc/yum.repos.d/docker-ce.repo; then
    curl -fsSL "https://download.docker.com/linux/$family/docker-ce.repo" -o /etc/yum.repos.d/docker-ce.repo
   fi
   dnf install -y docker-ce docker-ce-cli containerd.io docker-compose-plugin
  fi ;;
 arch) if [ "$1" = git ]; then pacman -S --needed --noconfirm git; else pacman -S --needed --noconfirm docker docker-compose; fi ;;
 *) echo "Unsupported system $ID" >&2; exit 1 ;;
esac
if [ "$1" = docker ]; then systemctl enable --now docker; docker compose version || docker-compose version; else git --version; fi
