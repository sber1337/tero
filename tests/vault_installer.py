"""Run with the embedded vault.tar.gz path. No Docker daemon or remote host required."""
import hashlib
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import tarfile

root = pathlib.Path(__file__).resolve().parents[1]
bundle = pathlib.Path(sys.argv[1]).resolve()
checksum = hashlib.sha256(bundle.read_bytes()).hexdigest()
with tarfile.open(bundle) as archive:
    paths = {m.name for m in archive}
    assert {"admin/src.tsx", "admin/telegram.tsx", "deploy/https.conf", "deploy/vps.yml", "deploy/init.sh",
            "crates/tero-deploy/src/project.rs", "crates/tero-server/src/schema.sql",
            "crates/tero-ai/providers.json", "crates/tero-logs/src/read_file.py",
            "crates/tero-ssh/src/download_zip.py"} <= paths
    assert not any(pathlib.PurePosixPath(p).name.startswith(".env") or
                   p.endswith((".key", ".pem", ".db")) for p in paths)
shell = shutil.which("sh") or r"C:\Program Files\Git\bin\sh.exe"
installer = (root / "deploy/install-vps.sh").read_text(encoding="utf-8")
installer = (installer.replace("root=/opt/tero-vault", 'root="$PWD/vault"')
             .replace("/run/tero-vault.lock", "./test.lock")
             .replace(". /etc/os-release", "ID=ubuntu")
             .replace("/proc/net/tcp /proc/net/tcp6", "./listeners"))
assert "/opt/" not in installer and "/run/" not in installer

fixture = r'''
flock() { return 0; }
systemctl() { exit 91; }
apt-get() { exit 92; }
docker() {
    case "$*" in
        "volume inspect "*) return 1 ;;
        "volume ls "*|"info"|"compose version") return 0 ;;
        "compose -p tero-vault "*)
            printf '%s\n' "$*" >> ../commands
            case "$*" in
                *certonly*)
                    test "$FAIL_CERT" = no || return 1
                    mkdir -p certs/live/vault; touch certs/live/vault/fullchain.pem ;;
                *"up -d --build"*) test "$FAIL_BUILD" = no || return 1 ;;
                *"exec -T db psql"*) if test -f ../owner; then cat ../owner; fi ;;
            esac ;;
        *) exit 93 ;;
    esac
}
curl() {
    case "$*" in
        */health) printf 'ok' ;;
        */setup)
            body=$(cat)
            expected=$(printf '{"key":"%s","owner_hash":"%s"}' "$TERO_BOOTSTRAP" "$owner_hash")
            test "$body" = "$expected" || exit 94
            echo setup >> ../commands
            printf '%s' "$owner_hash" > ../owner
            printf '{"created":true}' ;;
        *) exit 95 ;;
    esac
}
'''
for mode, address, option in [
    ("ip", "192.0.2.1", "--preferred-profile shortlived --ip-address"),
    ("domain", "vault.example.org", "-d"),
]:
    with tempfile.TemporaryDirectory() as tmp:
        folder = pathlib.Path(tmp)
        shutil.copyfile(bundle, folder / "bundle.tar.gz")
        (folder / "test.sh").write_text(fixture + installer, encoding="utf-8", newline="\n")

        def run(expected, owner="dummy", sha=checksum, fail_build="no", fail_cert="no", host=address):
            result = subprocess.run([shell, "test.sh", "bundle.tar.gz", sha,
                                     host, mode, owner, "testproof"],
                                    cwd=folder, timeout=30, capture_output=True,
                                    env=dict(os.environ, FAIL_BUILD=fail_build, FAIL_CERT=fail_cert))
            assert result.returncode == expected, (expected, result.returncode)

        ports = folder / "listeners"
        ports.write_text("0: 00000000:01BB unused 0A\n")
        run(22)
        ports.write_text("")
        run(23, sha="0" * 64)
        # A mistyped address must not reserve the VPS for a failed certificate.
        wrong = "192.0.2.2" if mode == "ip" else "wrong.example.org"
        run(26, owner="previous", fail_cert="yes", host=wrong)
        run(27, fail_build="yes")
        project = folder / "vault"
        assert not (project / "configured").exists()
        assert "https renew" not in (project / "commands").read_text()
        env = project / "deploy/.env"
        original = env.read_bytes()
        assert original.count(f"TERO_PUBLIC_URL=https://{address}\n".encode()) == 1
        run(21, owner="different")
        run(0)
        # Connection lost after the server committed the owner.
        (project / "configured").unlink()
        (project / "owner").write_text("another-owner")
        run(29)
        assert not (project / "configured").exists()
        (project / "owner").write_text("dummy")
        run(0)
        assert (project / "configured").exists()
        run(0)
        assert env.read_bytes() == original
        log = (project / "commands").read_text()
        assert log.count("certonly") == 1 and f"{option} {address}" in log
        assert log.count("\nsetup\n") == 1
        assert log.index("setup") < log.index("--force-recreate https renew")
        config = (project / "deploy/https.conf").read_text()
        assert config.count('return 200 "testproof";') == 1
        print(mode, "OK")
