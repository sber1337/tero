"""Run against the disposable three-node kind cluster named teroqa.
Load tero-server:0.1.0 into kind first. No public ports or shared resources.
"""
import base64
import hashlib
import json
from pathlib import Path
import secrets
import subprocess
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
NS = "tero-test-" + secrets.token_hex(6)
KUBE = ["kubectl", "--context=kind-teroqa", "--namespace", NS]


def kubectl(*args, data=None):
    return subprocess.check_output(KUBE + list(args), input=data, text=True, timeout=180).strip()


def create(resource):
    kubectl("create", "-f", "-", data=json.dumps({"apiVersion": "v1", **resource}))


def node():
    kubectl("rollout", "status", "deployment/tero", "--timeout=120s")
    pods = json.loads(kubectl("get", "pods", "-l", "app=tero", "-o", "json"))["items"]
    assert len(pods) == 1
    return pods[0]["spec"]["nodeName"]


def check(owner, setup=None):
    proxy = subprocess.Popen(KUBE + ["port-forward", "--address=127.0.0.1", "service/tero", ":8940"],
                             stdout=subprocess.PIPE, text=True)
    try:
        line = proxy.stdout.readline()
        assert line.startswith("Forwarding from 127.0.0.1:"), line
        url = "http://" + line.split()[2] + "/api/v1/"

        def request(route, data=None, token=""):
            req = urllib.request.Request(url + route,
                data=json.dumps(data).encode() if data is not None else None,
                headers={"Content-Type": "application/json", "Authorization": "Bearer " + token,
                         "X-Tero-Device": "kind-fixture"})
            with urllib.request.urlopen(req, timeout=8) as response:
                return json.load(response)

        assert request("setup")["required"] == bool(setup)
        if setup:
            digest = base64.urlsafe_b64encode(hashlib.sha256(owner.encode()).digest()).decode().rstrip("=")
            assert request("setup", {"key": setup, "owner_hash": digest})["created"]
        token = request("login", {"key": owner})["token"]
        commands = {"fixture": "echo OK"}
        if setup:
            request("settings", {"name": "commands", "value": commands}, token)
        assert request("catalog", {}, token)["commands"] == commands
    finally:
        proxy.terminate()
        proxy.wait(timeout=10)


def run():
    nodes = json.loads(kubectl("get", "nodes", "-o", "json"))["items"]
    workers = {n["metadata"]["name"] for n in nodes
               if n["metadata"]["name"].startswith("teroqa-worker")}
    assert len(workers) == 2
    password = secrets.token_hex(32)
    setup, owner = secrets.token_urlsafe(32), secrets.token_urlsafe(32)
    create({"kind": "Secret", "metadata": {"name": "pg"},
            "stringData": {"POSTGRES_USER": "tero", "POSTGRES_PASSWORD": password}})
    create({"kind": "Secret", "metadata": {"name": "tero-server"}, "stringData": {
        "DATABASE_URL": f"postgres://tero:{password}@db:5432/tero",
        "TERO_BOOTSTRAP": setup, "TERO_MASTER": secrets.token_urlsafe(32)}})
    create({"kind": "Pod", "metadata": {"name": "db", "labels": {"app": "db"}},
            "spec": {"automountServiceAccountToken": False, "containers": [{
                "name": "postgres", "image": "postgres:17-bookworm",
                "envFrom": [{"secretRef": {"name": "pg"}}],
                "readinessProbe": {"periodSeconds": 2, "exec": {
                    "command": ["pg_isready", "-U", "tero", "-h", "127.0.0.1"]}}}]}})
    kubectl("expose", "pod", "db", "--port=5432")
    kubectl("wait", "--timeout=120s", "--for=condition=Ready", "pod/db")
    kubectl("apply", "-f", str(ROOT / "deploy/kubernetes.yml"))
    first = node()
    check(owner, setup)
    target, = workers - {first}
    patch = {"spec": {"template": {"spec": {"nodeSelector": {"kubernetes.io/hostname": target}}}}}
    started = time.monotonic()
    kubectl("patch", "deployment", "tero", "-p", json.dumps(patch))
    assert node() == target
    check(owner)
    print(f"{first} -> {target}, login and settings OK after {time.monotonic()-started:.1f}s")


if __name__ == "__main__":
    kubectl("create", "namespace", NS)
    try:
        run()
    finally:
        kubectl("delete", "namespace", NS, "--timeout=120s")
