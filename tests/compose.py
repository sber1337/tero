"""Exercise the local Tero image with disposable Compose projects on loopback."""
import base64
import hashlib
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[1]


def exercise(image, organization):
    profile = "organization" if organization else "team"
    name = f"tero-qa-{profile}-{secrets.token_hex(6)}"
    env = dict(os.environ)
    env.update({k: secrets.token_hex(32) for k in
                ("TERO_BOOTSTRAP", "DB_PASSWORD", "QUEUE_PASSWORD", "ARCHIVE_PASSWORD")})
    env["TERO_MASTER"] = base64.urlsafe_b64encode(secrets.token_bytes(32)).decode().rstrip("=")
    env["TERO_QA_IMAGE"] = image
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        override = folder / "test.yml"
        override.write_text('services:\n  tero:\n    image: ${TERO_QA_IMAGE}\n    ports: !override ["127.0.0.1::8940"]\n')
        empty = folder / ".env"
        empty.touch()
        base = ["docker", "compose", "--env-file", str(empty), "-p", name, "-f", "deploy/compose.yml"]
        if organization:
            base += ["-f", "deploy/organization.yml"]
        base += ["-f", str(override)]

        def compose(*args):
            return subprocess.check_output(base + list(args), cwd=ROOT, env=env, text=True, timeout=220).strip()

        try:
            compose("up", "--detach", "--no-build", "--wait", "--wait-timeout", "160")
            addr = compose("port", "tero", "8940")
            assert addr.startswith("127.0.0.1:")
            url = "http://" + addr
            def wait_for_api():
                for _ in range(30):
                    try:
                        with urllib.request.urlopen(url + "/api/v1/health", timeout=1) as reply:
                            assert reply.read() == b"ok"
                        return
                    except OSError:
                        time.sleep(.5)
                raise RuntimeError(profile + " failed readiness")

            def post(route, data, token=""):
                request = urllib.request.Request(url + "/api/v1/" + route,
                    data=json.dumps(data).encode(), headers={"Content-Type": "application/json",
                    "Authorization": "Bearer " + token, "X-Tero-Device": "compose-fixture"})
                with urllib.request.urlopen(request, timeout=5) as reply:
                    return json.load(reply)

            wait_for_api()
            with urllib.request.urlopen(url + "/", timeout=4) as page:
                assert b'Tero' in page.read()
            with urllib.request.urlopen(url + "/api/v1/setup", timeout=4) as reply:
                assert json.load(reply)["required"]
            services = compose("ps", "--services", "--status", "running").split()
            assert sorted(services) == (["archive", "db", "queue", "tero"] if organization else ["db","tero"])
            owner = secrets.token_urlsafe(32)
            digest = base64.urlsafe_b64encode(hashlib.sha256(owner.encode()).digest()).decode().rstrip("=")
            assert post("setup", {"key": env["TERO_BOOTSTRAP"], "owner_hash": digest})["created"]
            token = post("login", {"key": owner})["token"]
            post("settings", {"name": "commands", "value": {"fixture": "echo OK"}}, token)
            compose("restart", "--timeout", "4", "tero")
            # Docker Desktop can allocate a new ephemeral port on restart.
            address = compose("port", "tero", "8940")
            assert address.startswith("127.0.0.1:")
            url = "http://" + address
            wait_for_api()
            with urllib.request.urlopen(url + "/api/v1/setup", timeout=4) as reply:
                assert not json.load(reply)["required"]
            token = post("login", {"key": owner})["token"]
            assert post("catalog", {}, token)["commands"] == {"fixture": "echo OK"}
            print(profile, "site, services, owner setup, restart and persistence OK", flush=True)
            # Keep the dump in memory and restore it into an unattached database.
            pg = base + ["exec", "-T", "db"]
            archive = subprocess.check_output(pg + ["pg_dump", "-U", "tero", "-Fc", "tero"],
                                              cwd=ROOT, env=env, timeout=30)
            compose("exec", "-T", "db", "createdb", "-U", "tero", "verify_restore")
            subprocess.run(pg + ["pg_restore", "-U", "tero", "--exit-on-error", "-d", "verify_restore"],
                           cwd=ROOT, env=env, input=archive, timeout=30, check=True)
            counts = compose("exec", "-T", "db", "psql", "-U", "tero", "-d", "verify_restore",
                             "-Atc", "SELECT (SELECT count(*) FROM access_keys WHERE id='owner'),"
                             "(SELECT count(*) FROM settings WHERE id='commands')")
            assert counts == "1|1"
            print(profile, "PostgreSQL dump and isolated restore OK", flush=True)
        finally:
            compose("down", "--volumes", "--timeout", "8")


if __name__ == "__main__":
    for org in (False, True):
        exercise(sys.argv[1] if len(sys.argv)>1 else "tero-nextqa:local", org)
