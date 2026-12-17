"""Run via tests/loopback.py. Dependencies: Pillow, built Tero.exe."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile
from PIL import Image, ImageDraw

assert os.environ.get("TERO_TEST_PORTS") and os.environ.get("TERO_TEST_KEY")
root = Path(__file__).resolve().parents[1]
exe = Path(sys.argv[1]).resolve()
high_dpi = os.environ.get("TERO_HIGH_DPI") == "1"
out = root / "logs" / ("matrix-high" if high_dpi else "matrix")
source = (root / "crates/tero-app/src/views.rs").read_text(encoding="utf-8").split("];", 1)[0]
views = re.findall(r'"(view-[a-z0-9-]+)"', source)
screens = """
    plugins plugin-edit lua lua-invalid style style-bottom appearance settings mcp-view select monitor
    data events commands keys agents prompt tiles-preview palette new
    group edit quick mcp-settings mcp-add tabs tab-key tab-back mcp-live
    mcp-confirm split-preview profile-preview file-view os country menu overview services lua-live
    desk desk-new desk-live desk-preview gfx-rdp gfx-vnc gfx-x11 gfx-live-rdp gfx-live-vnc gfx-live-x11 gfx-tile
""".split()
scenes = sys.argv[2:] or views + screens
assert scenes and all(re.fullmatch(r"[a-z0-9-]+", s) for s in scenes)
profiles = (
    {"ru": ("1440x800", "1.5"), "en": ("640x480", "2")}
    if high_dpi else {"ru": ("640x480", "1"), "en": ("1060x680", "1.25")}
)

def check_navigation(frame, name, scale):
    if name == "view-quick-actions":
        # The pointer finishes on the first row. Both localized buttons must fit below it.
        for left, right in [(12, 118), (132, 224)]:
            button = frame.crop(tuple(round(x * scale) for x in (left, 98, right, 119)))
            if button.getextrema()[0][0] < 12 or button.getextrema()[0][1] < 120:
                raise ValueError("Missing quick action after terminal selection")
    if name == "view-hub-output-agent":
        # Two successful commands with an assistant message between them.
        # Only the transcript contains cyan prompts and violet author icons here.
        commands, assistant = set(), set()
        pixels = frame.load()
        for y in range(round(112 * scale), frame.height - round(145 * scale)):
            for x in range(round(65 * scale), frame.width):
                r, g, b = pixels[x, y][:3]
                if g - r > 20 and b - g > 12:
                    commands.add(y)
                elif r - g > 9 and b - r > 20:
                    assistant.add(y)
        if not commands or not any(min(commands) < y < max(commands) for y in assistant):
            raise ValueError("Missing chat header between the two SSH commands")
        if any(abs(a - c) < 10 * scale for a in assistant for c in commands):
            raise ValueError("Assistant header overlaps an SSH command")
    if name.startswith("view-crimson"):
        # Check all three layers independently of locale and glyph rasterization.
        bar = frame.getpixel((round(5 * scale), round(10 * scale)))[:3]
        if bar != (21, 12, 16):
            raise ValueError(f"{name}: tab strip did not take the plugin color: {bar}")
        if name in {"view-crimson-terminal", "view-crimson-wallpaper"}:
            def sample(x, y):
                return frame.getpixel((round(frame.width * x), round(frame.height * y)))[:3]
            # The gradient runs diagonally at 125 degrees, the test image in horizontal bands.
            if name == "view-crimson-terminal":
                top, bottom = sample(.15, .36), sample(.85, .75)
            else:
                top, bottom = sample(.5, .32), sample(.5, .75)
            if top[0] <= bottom[0] + 8 or top[0] <= top[1] + 15:
                raise ValueError(f"{name}: wallpaper missing: {top}, {bottom}")
    if name == "view-folder-fit":
        # Compare the first two frame widths independently of the scrollbar width.
        width = frame.width / scale
        rail = 60 if width < 940 else min(265, max(210, width * 0.163))
        left = round((rail + (14 if width - rail < 660 else 22)) * scale)

        def frame_width(top):
            # The border is continuous from the header down past the top of the cards.
            rows = [round((top + dy) * scale) for dy in (18, 38, 57, 78)]
            for x in range(left + round(210 * scale), frame.width):
                if all(frame.getpixel((x, y))[0] > 35 for y in rows):
                    return (x - left) / scale
            raise ValueError(f"No folder edge at y={top}")

        single, pair = frame_width(130), frame_width(288)
        if abs(pair - (2 * single - 10)) > 3:
            raise ValueError(f"Folder widths do not follow the cards: {single}, {pair}")
    # Session surfaces span the window. Tool tabs retain the catalog sidebar.
    full_width = name in {"view-tabs-drafts", "file-view", "view-file-search", "view-grid-eight",
                          "view-files-empty", "view-files-busy"} or name.startswith("view-phase-")
    if full_width or name in {"lua", "lua-invalid", "lua-live", "appearance", "settings",
                              "agents", "mcp-live", "plugins", "view-log-filter"} or name.startswith("view-mcp-"):
        width = frame.width / scale
        rail = 60 if width < 940 else min(265, max(210, width * 0.163))
        x = round(rail * scale)
        samples = [round(y * scale) for y in range(70, int(frame.height / scale) - 8, 11)]
        divider = any(all(24 <= frame.getpixel((x + dx, y))[0] <= 35 for y in samples)
                      for dx in range(-3, 2))
        if divider == full_width:
            raise ValueError(f"{name}: unexpected sidebar visibility, divider={divider}")
    if name in {"style", "style-bottom", "view-style-layout", "view-style-profile"}:
        # Both vertical edges of the 576 dp dialog must flank the window center.
        for direction in (-1, 1):
            x = round(frame.width / 2 + direction * 288 * scale)
            for y in (frame.height // 2, frame.height // 2 + round(38 * scale)):
                if not any(39 <= frame.getpixel((x + dx, y))[0] <= 45 for dx in range(-3, 3)):
                    raise ValueError(f"{name}: terminal controls are off center")


def capture(job):
    language, name = job
    size, dpi = profiles[language]
    folder = out / language
    folder.mkdir(exist_ok=True, parents=True)
    env = dict(os.environ, TERO_PREVIEW_SIZE=size, SLINT_SCALE_FACTOR=dpi)
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        file = Path(temp) / "view.ppm"
        try:
            subprocess.run([exe, "--demo", "--bench-loopback", "--" + language, "--snapshot",
                            str(file), name], timeout=22, env=env, capture_output=True, check=True)
            with Image.open(file) as frame:
                if frame.getextrema() == ((0, 0), (0, 0), (0, 0)):
                    raise ValueError("Empty frame")
                check_navigation(frame, name, float(dpi))
                if name == "gfx-tile":
                    # Blue test pattern from the disposable VNC endpoint, beside the PTY.
                    px = frame.convert("RGB")
                    red, green, blue = px.getpixel((frame.width * 3 // 4, frame.height // 2))
                    if not (blue > 155 and blue > green > red):
                        raise ValueError("VNC framebuffer was not visible")
                frame.save(folder / (name + ".png"), compress_level=1)
        except Exception as error:
            print(language, name, str(error), flush=True)
            return False
    return True

with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(capture, [(lang, name) for name in scenes for lang in profiles]))
print(sum(results), "of", len(results), "screenshots")
for lang in profiles:
    for start in range(0, len(scenes), 9):
        page = Image.new("RGB", (1320, 1092), (36, 36, 36))
        draw = ImageDraw.Draw(page)
        for i, name in enumerate(scenes[start:start+9]):
            x, y = (i % 3)*440, (i//3)*364
            draw.text((x+4, y+5), name)
            item = out / lang / (name + ".png")
            if results[(start + i)*len(profiles) + list(profiles).index(lang)] and item.exists():
                with Image.open(item) as thumb:
                    thumb.thumbnail((435, 335))
                    page.paste(thumb, (x, y+23))
        page.save(out / f"{lang}-{start//9}.png")
sys.exit(int(not all(results)))
