#!/bin/sh
set -eu
cd "$(dirname "$0")"
umask 077
set -C
command -v openssl >/dev/null
master=$(openssl rand -base64 32 | tr '+/' '-_' | tr -d '=\r\n')
test "${#master}" -eq 43
{
  printf 'TERO_MASTER=%s\n' "$master"
  for key in TERO_BOOTSTRAP DB_PASSWORD ARCHIVE_PASSWORD QUEUE_PASSWORD; do
    value=$(openssl rand -hex 32 | tr -d '\r\n')
    test "${#value}" -eq 64
    printf '%s=%s\n' "$key" "$value"
  done
} > .env
printf '%s\n' 'Saved deploy/.env. Use TERO_BOOTSTRAP for first sign-in.'
