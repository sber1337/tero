#!/bin/sh
# Invoked through a pinned SSH connection after the desktop preview.
set -eu
install_vault() {
umask 077
archive=$1
checksum=$2
address=$3
mode=$4
owner_hash=$5
proof=$6
root=/opt/tero-vault
export DEBIAN_FRONTEND=noninteractive
. /etc/os-release
case "$ID" in ubuntu|debian) ;; *) exit 20;; esac
command -v flock >/dev/null || exit 20
exec 9>/run/tero-vault.lock
flock -n 9 || exit 21
# Only a retry from the same installation can use an existing directory.
identity="$address $owner_hash"
if [ -e "$root" ] || [ -L "$root" ]; then
    [ ! -L "$root" ] && [ -f "$root/identity" ] &&
        [ "$(cat "$root/identity")" = "$identity" ] || exit 21
    fresh=no
else
    fresh=yes
fi
if [ "$fresh" = yes ]; then
    # LISTEN on 80, 443 or the loopback API port.
    if awk '$4=="0A" && $2 ~ /:(0050|01BB|22EC)$/ {used=1} END{exit !used}' /proc/net/tcp /proc/net/tcp6; then exit 22; fi
fi
scratch=$(mktemp -d)
staging=
cleanup() {
    cd /
    rm -f "$scratch/bundle"
    rmdir "$scratch"
    # Only the private, uncommitted directory created by this invocation.
    case "$staging" in "$root".staging.??????????) rm -rf -- "$staging" ;; esac
}
trap cleanup EXIT
cp "$archive" "$scratch/bundle"
printf '%s  %s\n' "$checksum" "$scratch/bundle" | sha256sum -c - >/dev/null || exit 23
packages="curl openssl ca-certificates"
if ! command -v docker >/dev/null; then packages="$packages docker.io"; fi
if ! docker compose version >/dev/null 2>&1; then
    apt-get update -qq || exit 24
    if apt-cache show docker-compose-v2 >/dev/null 2>&1; then
        packages="$packages docker-compose-v2"
    elif apt-cache show docker-compose | grep -q '^Version: 2\.'; then
        packages="$packages docker-compose"
    else
        exit 24
    fi
elif ! command -v curl >/dev/null || ! command -v openssl >/dev/null; then
    apt-get update -qq || exit 24
else
    packages=""
fi
if [ -n "$packages" ]; then apt-get install -y --no-remove $packages || exit 24; fi
docker info >/dev/null 2>&1 || systemctl enable --now docker || exit 24
docker compose version >/dev/null || exit 24
if [ "$fresh" = yes ]; then
    existing=$(docker volume ls -q --filter label=com.docker.compose.project=tero-vault) || exit 24
    [ -z "$existing" ] && ! docker volume inspect tero-vault_database >/dev/null 2>&1 || exit 21
    # Commit the address only once its certificate has been issued. A typo or
    # blocked port must not require deleting a project to correct the address.
    staging=$(mktemp -d "$root.staging.XXXXXXXXXX") || exit 21
    printf '%s\n' "$identity" > "$staging/identity"
fi
cd "${staging:-$root}"
tar -xzf "$scratch/bundle" --no-same-owner || exit 23
cd deploy
[ -f .env ] || sh init.sh || exit 25
if ! grep -q '^TERO_PUBLIC_URL=' .env; then
    case "$address" in ''|*[!a-zA-Z0-9.-]*) exit 23;; esac
    printf 'TERO_PUBLIC_URL=https://%s\n' "$address" >> .env || exit 25
fi
compose() {
    docker compose -p tero-vault -f compose.yml -f vps.yml "$@"
}
if [ ! -f certs/live/vault/fullchain.pem ]; then
    if [ "$mode" = ip ]; then
        set -- --preferred-profile shortlived --ip-address "$address"
    else
        set -- -d "$address"
    fi
    compose run -T --rm --no-deps --service-ports --entrypoint certbot renew certonly \
        --standalone --non-interactive --agree-tos --register-unsafely-without-email \
        --cert-name vault "$@" || exit 26
fi
if [ "$fresh" = yes ]; then
    cd /
    mv -Tn -- "$staging" "$root" || exit 21
    [ ! -d "$staging" ] || exit 21
    staging=
    cd "$root/deploy"
fi
compose up -d --build db tero || exit 27
base=http://127.0.0.1:8940/api/v1
i=0
until curl -fsS --max-time 3 "$base/health" >/dev/null 2>&1; do
    i=$((i + 1))
    [ "$i" -lt 60 ] || exit 28
    sleep 2
done
# A disconnect can leave the owner committed but the local marker unwritten.
# Match the existing non-revoked owner before retrying or publishing the API.
stored=$(compose exec -T db psql -XAtq -v ON_ERROR_STOP=1 -U tero -d tero \
    -c "SELECT token FROM access_keys WHERE id='owner' AND NOT revoked") || exit 29
if [ -n "$stored" ]; then
    [ "$stored" = "$owner_hash" ] || exit 29
else
    [ ! -f ../configured ] || exit 29
    . ./.env
    printf '{"key":"%s","owner_hash":"%s"}' "$TERO_BOOTSTRAP" "$owner_hash" |
        curl -fsS --max-time 30 -H 'Content-Type: application/json' --data-binary @- "$base/setup" |
        grep -q '"created":true' || exit 29
fi
touch ../configured
# Check the public origin before offering to send it the owner credential.
sed -i "/^    listen 443 ssl;/a\\    location = /tero-instance { return 200 \"$proof\"; }" https.conf
compose up -d --no-deps --force-recreate https renew || exit 30
}
install_vault "$@" </dev/null
