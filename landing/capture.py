"""Capture the native Slint window on Windows using the disposable SSH test fixture."""
import asyncio
import itertools
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "target/release/Tero.exe"
OUT = ROOT / "landing/public/screens"
SCENES = {
    "terminal": "split-preview",
    "servers": "view-catalog-groups",
    "sftp": "file-view",
    "lua": "lua",
    "mcp": "mcp-live",
}


def run(args):
    return subprocess.check_output(args, cwd=ROOT, text=True, encoding="utf-8", timeout=90)


def recordings():
    # Only fixed local commands. Nothing received on the SSH channel is executed.
    prompt = "\033[1;32mtest@dev\033[0m \033[1;34m~/Tero\033[0m \033[36m❯\033[0m "

    def transcript(*commands):
        return "".join(prompt + title + "\n" + run(args).strip() + "\n\n"
                       for title, args in commands) + prompt

    return [
        transcript(
            ("git ls-tree -d --name-only HEAD:crates", ["git", "ls-tree", "-d", "--name-only", "HEAD:crates"]),
            ("git ls-files ui/screens", ["git", "ls-files", "ui/screens"]),
        ),
        transcript(
            ("cargo tree -p tero-terminal --depth 1", ["cargo", "tree", "--locked", "-p", "tero-terminal", "--depth", "1", "--format", "{lib}"]),
            ("cargo test -p tero-terminal --lib", ["cargo", "test", "--locked", "-p", "tero-terminal", "--lib", "--color", "always"]),
        ),
    ]


def capture():
    assert os.environ["TERO_TEST_PORTS"]
    OUT.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as temp:
        raw = Path(temp) / "screen.ppm"
        for name, action in SCENES.items():
            for language in ("en", "ru"):
                dest = OUT / f"{name}-{language}.webp"
                env = dict(os.environ, TERO_PREVIEW_SIZE="1120x700", SLINT_SCALE_FACTOR="1.5")
                subprocess.run([APP, "--demo", "--bench-loopback", "--"+language, "--snapshot", raw, action],
                               env=env, check=True, timeout=16, cwd=ROOT)
                with raw.open("rb") as stream:
                    assert stream.readline().strip() == b"P6"
                    assert stream.readline().strip() == b"1680 1050"
                subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", raw,
                                "-frames:v", "1", "-c:v", "libwebp", "-lossless", "1", dest],
                               check=True, timeout=15)
                raw.unlink()
                print(dest.name, flush=True)


def tours():
    # Keep one frame at the logical window size per scene. GIF delays set the reading time.
    media = ROOT / "docs/media"
    media.mkdir(parents=True, exist_ok=True)
    for lang in ("en", "ru"):
        inputs = []
        for scene in ("servers", "terminal", "sftp", "lua", "mcp"):
            inputs.extend(["-i", OUT / f"{scene}-{lang}.webp"])
        frames = (
            "[0:v][1:v][2:v][3:v][4:v]concat=n=5:v=1:a=0,"
            "scale=1120:700:flags=lanczos,settb=1/100,setpts=N*260,split[x][y];"
            "[x]palettegen[p];[y][p]paletteuse=dither=bayer:bayer_scale=4"
        )
        subprocess.run(["ffmpeg", "-v", "error", "-y", *inputs,
                        "-filter_complex", frames, "-fps_mode", "vfr", "-loop", "0",
                        "-final_delay", "260", media / f"tero-{lang}.gif"], check=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["--tours"]:
        tours()
    elif sys.argv[1:] == ["--capture"]:
        capture()
    else:
        sys.path.insert(0, str(ROOT / "tests"))
        import loopback

        output = itertools.cycle(recordings())
        fixture = loopback.run

        async def shell(proc):
            if not proc.command:
                await asyncio.sleep(.4)
                proc.stdout.write(next(output).replace("\n", "\r\n"))
                await proc.wait_closed()
            else:
                await fixture(proc)

        loopback.run = shell
        sys.argv[1:] = [sys.executable, str(Path(__file__).resolve()), "--capture"]
        sys.exit(asyncio.run(loopback.main()))
