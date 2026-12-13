# Участие в разработке Tero

[English](CONTRIBUTING.md) · **Русский**

Используйте временный каталог и локальные тестовые серверы. Перед публикацией снимков и журналов удалите имена и адреса серверов, токены, закрытые ключи и вывод терминала.

В сообщении об ошибке укажите версию Windows, коммит Tero, язык, масштаб экрана, шаги для воспроизведения и ожидаемый результат. После изменений интерфейса проверьте обе локали при масштабе 100, 125, 150 и 200%.

## Сборка и тесты

В Windows x64 установите стабильную версию Rust с поддержкой редакции 2024, MSVC Build Tools и Windows SDK. Для упаковки нужен .NET SDK. Сценарий установит WiX в папку проекта. Значки входят в репозиторий и встраиваются при сборке.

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

Сценарий запускает два временных SSH-сервера и прокси на этом компьютере. Тест задержки отправляет 40 строк и измеряет время от ввода до появления ответа в модели Slint. Отрисовка кадра и задержка внешней сети в замер не входят.

Тест памяти измеряет медиану закрытой части рабочего набора процесса с окном Tero для каталога из 20 серверов и для пяти открытых локальных сеансов. Мост stdio запускается отдельно по запросу MCP-клиента. HTTP-сервер работает внутри Tero. Команда `.\target\release\Tero.exe --demo --ru` открывает временный каталог на русском. Изменения в нём не сохраняются после выхода.

## Лицензия и графика

Код Tero распространяется под [GPL-3.0-only](LICENSE). В ZIP и MSI входит `NOTICE.txt`. Источники логотипов перечислены в [sources.json](assets/brands/sources.json). Логотипы обозначают системы и сервисы. Права на товарные знаки принадлежат их владельцам.

- [Devicon](https://github.com/devicons/devicon), MIT
- [Simple Icons](https://github.com/simple-icons/simple-icons), см. [условия использования](https://github.com/simple-icons/simple-icons/blob/develop/DISCLAIMER.md)
- [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme), GPLv3
- [flag-icons](https://github.com/lipis/flag-icons), MIT
- [Tabler](https://github.com/tabler/tabler-icons), MIT, значок ключа
