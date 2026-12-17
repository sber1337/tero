# Tero website

**English** · [Русский](README.ru.md)

Install Node.js 24 and run the following commands in `landing`.

```powershell
npm ci
npm run dev
```

Open the local address printed by Vite. Run `npm run build` for a static site in `landing/dist` and `npm run preview` to serve that build locally.

## GitHub Pages

The [Landing workflow](../.github/workflows/pages.yml) builds and tests the site in Chromium. It skips deployment in private repositories. Making a repository public exposes the source and Git history.

Go to **Settings → Pages → Build and deployment → Source** and choose **GitHub Actions**. Open **Actions → Landing → Run workflow** and select `main`. After the `deploy` job succeeds, follow the link in the `github-pages` environment. The expected address for this repository is `https://sber1337.github.io/tero/`.

Subsequent pushes to `main` that touch `landing/`, `assets/`, the license or the workflow trigger another build and deployment. Only `landing/dist` is published. Pull requests run checks only.

## Contents

- `prepare.mjs` copies the menu icons and license files.
- For local Windows downloads, place `Tero-windows-x64.msi` and `Tero-windows-x64.zip` in the repository’s top-level `dist` directory before building. The build checks hashes if `SHA256SUMS` is present. Without packages, the download dialog links to GitHub releases and build instructions. The Pages workflow builds only the website.
- Each product section shows a screenshot of Tero. Select it to open the gallery, use the arrow keys to browse, click to zoom and press Esc to close.
- The site starts in English. Choose **EN** to switch to Russian. Browsers without WebGL 2 display a still image. With reduced motion enabled, scrolling updates the scene without inertia.

## Tests

Install Chromium with `npx playwright install chromium` or set `CHROME_BIN` to an installed executable. Run `npm test` to build the site and test desktop and mobile layouts under `/tero/`.

## Native screenshots and README tours

The site includes 18 screenshots in English and Russian. The SYNC preview covers Vault, shared terminals, Tero AI and logs. Select **Open demo** to try each feature with sample data in your browser. The demo runs locally without a connection to an SSH server or an AI provider.

To refresh the five original views in both languages on Windows, install FFmpeg with libwebp support and run the following commands at the repository root. The capture script keeps the bundled SYNC previews. To rebuild both README tours and the shared terminal animations, install Chromium as above and run the last two commands.

```powershell
cargo build --locked --release -p tero-app
python -m pip install --target target/testenv asyncssh==2.24.2
$env:PYTHONPATH = "target/testenv"
python landing/capture.py
npm --prefix landing run build
node docs/media/render.mjs
```

The capture script starts Tero with a temporary catalog and the local SSH fixture from `tests/loopback.py`. It captures a 1120 × 700 logical window at 150% scaling. The terminal shows crate names, screen files and test results for `tero-terminal`. The GIF generator uses the screenshots and the interactive terminal in the built site.

## Artwork

Planet and Moon maps come from [Solar System Scope](https://www.solarsystemscope.com/textures/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The Mars and Moon copies came via Wikimedia Commons and the other maps via [Orrery](https://github.com/RTF22/Orrery/blob/master/ASSETS.md). The site changes resolution, format and lighting.

The Milky Way panorama uses a cropped, exposure-adjusted and color-graded section of [Deep Star Maps 2020](https://svs.gsfc.nasa.gov/4851/) by NASA’s Scientific Visualization Studio and Ernie Wright. The `flight*.webp` files show the WebGL scene without controls.
