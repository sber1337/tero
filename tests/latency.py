"""Run with python tests/loopback.py python tests/latency.py after a release build."""
import os
import subprocess

assert "TERO_TEST_PORTS" in os.environ
result = subprocess.run(
    ["target/release/Tero.exe", "--demo", "--bench-loopback", "--bench-latency"],
    env=dict(os.environ, TERO_TEST_TABS="1"),
    timeout=20, capture_output=True, text=True, check=True
)
assert "40 echoes" in result.stderr, result.stderr
print(result.stderr.strip())
