# Contributing to Tero

**English** · [Русский](CONTRIBUTING.ru.md)

Use a disposable catalog and local test servers. Remove server names, addresses, tokens, private keys and terminal output from screenshots and logs before sharing them.

For a bug report, include the Windows version, Tero revision, language, display scale, steps to reproduce and what you expected to see. For UI changes, check both languages at 100%, 125%, 150% and 200%.

## Build and test

Use Windows x64, stable Rust 2024 edition, MSVC Build Tools and Windows SDK. Packaging uses .NET SDK and a project-local WiX tool. The Rust build reads icons from the checkout. No asset downloader runs at application startup.

```powershell
cargo build --locked --release --workspace
cargo fmt --all --check
cargo clippy --locked --release --workspace --all-targets -- -D warnings
cargo test --locked --release --workspace
python -m pip install --target target/testenv asyncssh==2.24.2
$env:PYTHONPATH = "target/testenv"
python tests/loopback.py python tests/first_login.py
python tests/loopback.py python tests/first_login.py --changed-key
python tests/loopback.py cargo test --locked --release --workspace -- --ignored --test-threads=1
python tests/loopback.py python tests/latency.py
python tests/mcp.py
$env:TERO_TEST_VOLUME = "yes"
python tests/loopback.py pwsh -File tests/memory.ps1
./packaging/package.ps1
```

The loopback fixture runs two temporary SSH endpoints and a local proxy. The latency check times 40 echoed inputs from the UI callback until the Slint model contains the reply. It excludes frame presentation and external network latency. The memory check measures the median private working set of the GUI with 20 catalog entries, then five local SSH sessions. The stdio bridge runs when started by an MCP client. The optional HTTP listener runs inside Tero. Use `--demo --en` to open an empty temporary catalog in English. Changes are discarded on exit.

## License and artwork

Tero code is GPL-3.0-only. See LICENSE. The portable and MSI distributions include NOTICE.txt. The source checkout records individual logo sources in [sources.json](assets/brands/sources.json). Logos identify systems and services. Trademarks belong to their respective owners.

- [Devicon](https://github.com/devicons/devicon), MIT
- [Simple Icons](https://github.com/simple-icons/simple-icons), see the [disclaimer](https://github.com/simple-icons/simple-icons/blob/develop/DISCLAIMER.md)
- [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme), GPLv3
- [flag-icons](https://github.com/lipis/flag-icons), MIT
- [Tabler](https://github.com/tabler/tabler-icons), MIT, key icon
