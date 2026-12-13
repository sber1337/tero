# Функции Termius и других SSH-клиентов

[English](ssh-clients.md) · **Русский**

Публичные источники проверены **12 декабря 2026 года**.

Это каталог опубликованных возможностей Termius и сравнение с 18 другими клиентами и терминалами. Он нужен для исследования Tero. Проверены официальные страницы продукта, документация, тарифы и репозитории разработчиков. Приложения не устанавливались, соединения с серверами не выполнялись, расход памяти и скорость не измерялись. Указанная возможность означает, что её описывает источник. Это не результат испытания.

Список возможностей закрытых продуктов ограничен публичными сведениями. Функции зависят от сборки, магазина, ОС, подписки и серверной конфигурации. Каталог охватывает публично описанные пользовательские задачи, но не каждую настройку и сочетание клавиш. Отсутствие подтверждения отмечено отдельно и не считается отсутствием функции. Цены приведены как снимок страницы на дату проверки, без пересчёта валют и предположений о налогах.

## Как читать каталог

- **Desktop** — Windows, macOS и Linux, если строка не сужает платформу.
- **Mobile** — iOS/iPadOS и Android. Подробности iOS не переносятся автоматически на Android.
- **Starter / Pro / Team / Business / Enterprise** — названия тарифов Termius. Наличие функции и право на её облачную синхронизацию рассматриваются отдельно.
- **Не установлено** — открытый источник не позволяет уверенно определить тариф, платформу или поведение.
- Идентификаторы `T01`–`T96` — строки этого исследования для обсуждения требований, не названия функций в приложении.

## Платформы и тарифы Termius

Termius выпускается для Windows, macOS, Linux, iOS/iPadOS и Android. На Windows указаны Windows 10/11 и x64/x86. Нативная Windows Arm64-сборка не заявлена. [Платформы](https://termius.com/), [Windows](https://termius.com/free-ssh-client-for-windows).

| Тариф | Опубликованная цена | Основные отличия |
|---|---|---|
| Starter | Бесплатно, разрешено коммерческое использование | Локальное хранилище, SSH/SFTP, автодополнение, перенаправление портов |
| Pro | 10 USD/месяц при годовой оплате | Личное облачное хранилище, синхронизация устройств, журналы сеансов, автоматизация сниппетов |
| Team | 20 USD за место/месяц при годовой оплате | Одно общее хранилище, совместная работа, общие журналы, единая оплата |
| Business | 30 USD за место/месяц при годовой оплате | Несколько общих хранилищ, разграничение доступа. SAML SSO оплачивается дополнительно |
| Enterprise | Индивидуальная цена | SAML SSO, доступ к отчёту SOC 2 Type II, условия оплаты и сопровождения по договору |

Источник таблицы: [официальные тарифы Termius](https://termius.com/pricing). Месячная оплата без годового обязательства и региональные покупки через магазины здесь не оценивались.

С 21 сентября 2026 года в desktop 10.1.0 прокси, agent forwarding, цепочки серверов и Serial стали бесплатными. Старые сравнения, относящие их к Pro, устарели. [Changelog desktop](https://docs.termius.com/changelog/desktop).

Windows-страница также помечает Workspaces, broadcast, обычные сниппеты с multi-execution и Multiplayer как Free. Запуск сниппета при подключении и журналы — Pro. Поэтому формулировку «Snippets automation» в тарифах нельзя переносить на все операции со сниппетами. Эти отметки подтверждены для описанного Windows-продукта. Полное равенство мобильных тарифных возможностей не проверялось. [Функции Windows](https://termius.com/free-ssh-client-for-windows).

## Каталог Termius

### Подключения и маршруты

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T01 | SSH | Сохранённое подключение по адресу, порту и учётным данным. Вход по паролю или ключу | [Подключения](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server) |
| T02 | Несколько протоколов у сервера | SSH, SFTP, Mosh и Telnet описываются в одном профиле со своими настройками | [Модель данных](https://docs.termius.com/getting-started/what-is-termius) |
| T03 | Быстрое подключение | Строка вида `ssh user@host` в поиске. Сохранённый сервер открывается двойным щелчком | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T04 | Mosh | Переживает смену сети. Нужен настроенный Mosh на сервере, поддерживается 1.3.0+ | [Mosh](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#mosh-mobile-shell) |
| T05 | Telnet | Подключение к устройствам с Telnet | [Подключения](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server) |
| T06 | Serial | Соединение с устройством через последовательный порт. У Microsoft Store-сборки Windows ограничение | [Serial](https://docs.termius.com/help-center/troubleshooting/serial-connections-dont-work-on-microsoft-windows-store-builds) |
| T07 | Локальный терминал | Локальная оболочка рядом с удалёнными сеансами. Магазины Mac App Store/Snap ограничены | [Установка](https://docs.termius.com/getting-started/download-termius) |
| T08 | Host chaining | Маршрут через несколько промежуточных SSH-серверов. Задаётся также на группе | [Цепочки](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#connect-through-a-jump-host) |
| T09 | HTTP и SOCKS5 proxy | Прокси с адресом, портом и учётными данными. Есть инструкции desktop/mobile | [Прокси](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#connect-through-a-proxy) |
| T10 | Local forwarding | Доступ к сервису через локальный слушающий порт | [Туннели](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T11 | Remote forwarding | Публикация порта через удалённую сторону SSH-соединения | [Туннели](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T12 | Dynamic forwarding | Динамический SOCKS-туннель | [Туннели](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T13 | Правила туннелей | Мастер настройки, список активных правил, запуск и остановка сохранённого правила | [Управление туннелями](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T14 | Agent forwarding | Пересылка запросов встроенному SSH-агенту Termius | [Windows](https://termius.com/free-ssh-client-for-windows) |

### Каталог серверов и перенос настроек

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T15 | Hosts | Адрес, имя, метки, теги, протоколы и ссылка на учётные данные | [Модель данных](https://docs.termius.com/getting-started/what-is-termius) |
| T16 | Вложенные группы | Дерево окружений. Текущая группа показывает также серверы подгрупп | [Группы](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T17 | Наследование | Протоколы, учётные данные, цепочки, прокси, окружение, тема и startup snippets наследуются. Сервер может переопределить значение | [Группы](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T18 | Теги и поиск | Поиск серверов, организация поверх дерева групп | [Группы и теги](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T19 | Массовое перемещение | Выбрать несколько серверов и перенести в группу, в том числе перетаскиванием desktop | [Группы](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T20 | Переменные окружения | Значения на сервере/группе передаются при SSH-подключении. Сервер должен разрешить их через `AcceptEnv` | [Environment variables](https://docs.termius.com/terminal/environment-variables) |
| T21 | Импорт OpenSSH | Импорт настроек, known_hosts и ключей из `~/.ssh`. `ProxyCommand` игнорируется, `IdentityFile` требует сборку с сайта | [Импорт](https://docs.termius.com/getting-started/import-existing-hosts) |
| T22 | Импорт CSV | Адреса, протоколы, группы, теги и учётные данные по шаблону | [Импорт](https://docs.termius.com/getting-started/import-existing-hosts) |
| T23 | Импорт PuTTY | Подключения, туннели и ключи. Windows напрямую, другие ОС через экспорт `.reg` | [Импорт](https://docs.termius.com/getting-started/import-existing-hosts) |
| T24 | Импорт MobaXterm | Сеансы, папки и SSH-туннели | [Импорт](https://docs.termius.com/getting-started/import-existing-hosts) |
| T25 | Импорт SecureCRT | Серверы, группы и учётные данные из экспортированных настроек | [Импорт](https://docs.termius.com/getting-started/import-existing-hosts) |

### Ключи, учётные данные и доверие

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T26 | Keychain | Общие записи паролей, ключей и сертификатов для нескольких серверов | [Модель Keychain](https://docs.termius.com/getting-started/what-is-termius#termius-keychain) |
| T27 | Identities | Имя пользователя, пароль и ключ в одной повторно используемой записи | [Identities](https://docs.termius.com/keychain/identities) |
| T28 | Генерация ключей | Ed25519, ECDSA, RSA и ML-DSA | [Ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T29 | Импорт ключей и сертификатов | Сохранение имеющихся ключей и SSH-сертификатов в Keychain | [Ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T30 | Passphrase | Защита ключа паролем, опциональное запоминание | [Ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T31 | Установка открытого ключа | Экспорт в `authorized_keys` сервера и привязка ключа к профилю | [Ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T32 | FIDO2 | Нерезидентные аппаратные ключи, подтверждение присутствия и PIN. USB/NFC зависят от устройства | [FIDO2](https://docs.termius.com/keychain/ssh-keys-and-certificates#fido2-keys) |
| T33 | Windows Hello | Биометрический SSH-ключ в TPM, закрытая часть не синхронизируется | [Биометрические ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T34 | Apple Secure Enclave | Биометрические ключи на macOS/iOS/iPadOS с системным подтверждением | [Биометрические ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T35 | Android biometric keys | Генерация и использование привязанного к устройству ключа через биометрию | [Ключи](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T36 | Known Hosts | Сохранение открытого ключа сервера и его проверка при последующих соединениях | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T37 | Подсказка пароля | По распознанному запросу пароля предлагает сохранённую Identity | [Identities](https://docs.termius.com/keychain/identities) |
| T38 | Выборочная синхронизация секретов | Можно отключить синхронизацию ключей/identities личного хранилища. Остальные данные продолжают синхронизироваться | [Синхронизация ключей](https://docs.termius.com/keychain/sync-of-keys-and-passwords) |

Для T28–T35 тариф каждого действия на каждой ОС в статье Keychain отдельно не указан. Windows-страница относит Keychain, сертификаты, FIDO2/Hello и SSH ID к Free. [Условия Windows](https://termius.com/free-ssh-client-for-windows).

### SSH ID и криптография

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T39 | SSH ID | Для каждого устройства создаёт отдельные ключи. Требуется учётная запись Termius | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T40 | Публичный handle | Открытые ключи доступны по адресу sshid.io. Закрытые части остаются на устройстве | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T41 | Управление устройствами SSH ID | Выход из учётной записи на устройстве убирает его ключи из профиля. Это не доказательство удаления ранее скопированного `authorized_keys` на сервере | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T42 | Постквантовый KEX | Гибридный `mlkem768x25519-sha256` и варианты ML-KEM | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |
| T43 | ML-DSA | Ключи пользователя и сервера уровней 44/65/87. Нужна поддержка сервером | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |
| T44 | Совместимость PQC | Согласование с сервером, переход на общие классические алгоритмы. PQC можно отключить при несовместимости | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |

MultiKey исключён из актуального списка: разработчик объявил прекращение работы после 15 октября 2026 года и переход на SSH ID либо другой метод. [Changelog](https://docs.termius.com/changelog/desktop).

### Терминал, рабочие области и команды

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T45 | Вкладки | Локальные и удалённые сеансы в одном окне | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T46 | Workspaces | Несколько соединений в рабочей области. Только desktop | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T47 | Split view / Focus mode | Панели рядом либо один основной терминал и список остальных | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T48 | Шаблоны рабочих областей | Сохраняет соединения, имена вкладок и раскладку | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T49 | Каталог и текущая команда | При Autocomplete отслеживает и восстанавливает состояние каталога/команды шаблона. Без него не восстанавливает | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T50 | Broadcast input | Один ввод во все активные терминалы рабочей области | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T51 | Autocomplete | Подсказки из истории, сниппетов, путей и аргументов | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T52 | Shell integration | Определяет каталог, prompt, историю и активную команду. Локально bash/zsh, удалённо bash с OpenSSH 7.2+ | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T53 | Дополнительные SSH-каналы | Для подсказок читает пути/историю через `exec`. Ограниченный сервер может прервать соединение | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T54 | AI-генерация команды | Текстовое описание преобразуется в команду | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T55 | Библиотека сниппетов | Подписанные команды/скрипты, пакеты, вставка или выполнение из боковой панели | [Snippets](https://docs.termius.com/terminal/snippets) |
| T56 | Multi-execution | Запуск сниппета на нескольких серверах | [Snippets](https://docs.termius.com/terminal/snippets) |
| T57 | Startup snippets | Автозапуск при подключении, в том числе через настройки группы. Pro на Windows | [Snippets](https://docs.termius.com/terminal/snippets), [тариф Windows](https://termius.com/free-ssh-client-for-windows) |
| T58 | Сниппеты в подсказках | Поиск по имени или содержимому скрипта прямо во вводе | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T59 | AI-генерация сниппета | Создаёт содержимое скрипта по описанию в desktop-редакторе | [Snippets](https://docs.termius.com/terminal/snippets) |
| T60 | Терминальные типы | В changelog подтверждены варианты Linux и VT100 | [Changelog](https://docs.termius.com/changelog/desktop) |

Автодополнение не поддерживает PowerShell и CMD. Для SSH shell integration документирует дополнительные `exec`-каналы и рекомендует `MaxSessions` не меньше двух. Это дополнительная активность клиента на сервере, которую следует учитывать при сравнении с Tero. [Ограничения Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration#known-limitations--system-requirements).

### Файлы и SFTP

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T61 | Две панели | Desktop: локальная или удалённая файловая система с каждой стороны | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T62 | Передача | Между панелями, из проводника, через контекстное меню. Между выбранными серверами | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T63 | Навигация | Обновление каталога, скрытые файлы, ручной ввод пути на desktop | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T64 | Редактирование desktop | Скачивает временную копию, открывает внешний редактор, замечает изменения и предлагает загрузку | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T65 | Ассоциации редакторов | Запоминает выбранное приложение для типа файла | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T66 | Mobile SFTP | Несколько вкладок, загрузка файлов/папок, прогресс, ошибки и разрешение конфликтов | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T67 | Mobile-редактирование | iOS: скачать, изменить, загрузить. Android также запускает выбранный терминальный редактор | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T68 | Разная семантика Transfers | iOS: удаление убирает файл с устройства. Android: убирает запись из интерфейса | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T69 | Начальный SFTP-путь | Прямой настройки клиента пока нет. FAQ описывает серверный обход | [FAQ](https://docs.termius.com/help-center/faq/how-to-set-a-default-sftp-path) |

Публичная статья не даёт оснований приписывать Termius полноценную синхронизацию каталогов, контроль целостности возобновления, SFTP-монтирование как диска, сравнение файлов или передачу server-to-server без прохождения через клиент. Эти пункты требуют отдельной проверки. Две панели не доказывают ни одну из этих возможностей.

### Журналы и совместные сеансы

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T70 | Session logs | Автозапись SSH, Telnet, Serial и локального терминала. Mosh не записывается | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T71 | Последний журнал | По умолчанию один последний сеанс на сервер, новый заменяет предыдущий | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T72 | Bookmarks | Закрепление выбранных журналов для сохранения | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T73 | Просмотр журнала | Desktop-вкладка, фильтр хранилища, сортировка, добавление в рабочую область | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T74 | Запись mobile | iOS/Android записывают и синхронизируют. Просмотр доступен на desktop | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T75 | Общие журналы | Члены хранилища читают журналы. Редакторы управляют закладками/комментариями, viewers читают | [Team logs](https://docs.termius.com/team-collaboration/team-session-logs) |
| T76 | Настройка журналов хранилища | Включение/отключение на vault. Отключение навсегда удаляет существующие журналы | [Team logs](https://docs.termius.com/team-collaboration/team-session-logs) |
| T77 | Multiplayer | Приглашение в живой терминал. В каждый момент вводом управляет один участник | [Описание Multiplayer](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal) |
| T78 | Передача Multiplayer | Разработчик описывает WebRTC, шифрование между участниками и серверный signaling. Установка на SSH-сервер не нужна | [Описание Multiplayer](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal) |
| T79 | Журнал Multiplayer | Записывается у владельца, без отдельного журнала гостя и без достоверной атрибуции каждой команды участнику | [Журналы](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |

Журнал терминала не приравнивается здесь к полному аудиту действий администратора. Статья Team logs называет записи неизменяемыми, но отдельно разрешает их уничтожение отключением журналирования. Для требований к аудиту нужно проверять сроки хранения, экспорт, административные права и модель удаления. [Team logs](https://docs.termius.com/team-collaboration/team-session-logs).

### Хранилища, команда, учётная запись

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T80 | Vaults | Зашифрованные данные серверов, групп, ключей, сниппетов, правил туннелей и Known Hosts | [Модель vault](https://docs.termius.com/getting-started/what-is-termius#vaults) |
| T81 | Offline-копия | Локальная зашифрованная копия данных. SSH-соединения идут непосредственно к инфраструктуре | [Compliance](https://docs.termius.com/security/compliance) |
| T82 | Обмен хранилищами | Personal vault, общий Team vault и дополнительные командные vaults | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| T83 | Права хранилища | Can edit и Can view. Просмотр разрешает соединение и запуск сниппетов | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| T84 | Управление командой | Приглашение, удаление, выдача доступа, смена владельца, обязательная 2FA | [Team Management](https://docs.termius.com/team-collaboration/team-management) |
| T85 | SAML SSO | Внешний IdP, WorkOS, принудительный SSO. Пароль шифрования всё равно нужен | [SSO](https://docs.termius.com/administration/saml-sso) |
| T86 | 2FA учётной записи | TOTP/Authy для входа email+пароль. При Apple/Google/SAML отдельную 2FA Termius не запрашивает | [Account Management](https://docs.termius.com/administration/account-management#manage-two-factor-authentication-2fa) |
| T87 | Шифрование vaults | Разработчик описывает Argon2id, SRP6a, отдельные ключи хранилищ и шифрование перед синхронизацией | [Encryption overview](https://docs.termius.com/security/encryption-overview) |
| T88 | Локальный режим | FAQ разрешает работу без учётной записи после выхода. При новой установке предлагает вход/создание аккаунта | [FAQ об аккаунте](https://docs.termius.com/help-center/faq/why-am-i-required-to-create-an-account) |

Отключение синхронизации секретов действует для Personal vault и не выключает синхронизацию остальных данных при активной подписке. Выход очищает локальные данные, включая несинхронизированные ключи. Для общего сервера можно требовать личные учётные данные участника. [Синхронизация ключей](https://docs.termius.com/keychain/sync-of-keys-and-passwords).

Описание шифрования — заявление производителя, а не проведённый здесь криптографический аудит. Публичная статья указывает fallback хранения ключа в desktop `localStorage`, если системный Keychain недоступен. Потеря encryption password может означать потерю доступа к данным. [Encryption overview](https://docs.termius.com/security/encryption-overview).

### Интеграции и мобильная работа

| ID | Возможность | Действие и условия | Источник |
|---|---|---|---|
| T89 | AWS | Pro+: автоматически обновляемая группа EC2/Lightsail. Импорт адресов и тегов, API-ключи остаются локально | [AWS](https://docs.termius.com/integrations/aws) |
| T90 | DigitalOcean | Pro+: обновляемая группа Droplets. Read-only token хранится локально | [DigitalOcean](https://docs.termius.com/integrations/digitalocean) |
| T91 | Azure | Pro+: обновляемая группа VM. Импортируются VM с публичным IP, секреты интеграции не синхронизируются | [Azure](https://docs.termius.com/integrations/microsoft-azure) |
| T92 | Ansible / API Bridge | Официальная Ansible-роль импортирует, обновляет и удаляет hosts/groups через развёрнутый API Bridge | [Репозиторий роли](https://github.com/termius/ansible-role-api-bridge) |
| T93 | Mobile-ввод | Жесты курсора/выделения, панель клавиш, настройка кнопок громкости. Внешняя клавиатура и переназначения | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal) |
| T94 | Mobile AI и диктовка | AI/Paste-режимы, выделенный текст как контекст, история запросов, редактирование перед запуском. Виджет скрывается | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal#ai-widget-and-voice-typing) |
| T95 | Mobile-команды и оформление | Сниппеты, история, темы. Статья главным образом про iOS/iPadOS, совпадение Android проверяется отдельно | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal) |
| T96 | Вставка файлов в mobile-терминал | На описанном iOS-пути загружает изображение/файл через SFTP в `/tmp` с уникальным именем и вставляет путь во ввод | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal#paste-images--files) |

Тарифная таблица дополнительно перечисляет Vanta, approved domains, custom retention, SLA, административную консоль и варианты договорной оплаты. Подробные границы этих возможностей и их размещение по тарифам из текстового представления таблицы надёжно не определены. Они не включены в подтверждённый каталог поведения. [Тарифная матрица](https://termius.com/pricing).

В Ansible-импорте операция update перезаписывает изменения профиля, внесённые в Termius. Одна Ansible inventory-группа не равна модели вложенных групп Termius: роль предлагает выбирать группы или теги. Публичная роль подтверждает наличие интеграционного пути, но не гарантирует доступность сервиса Bridge для любого тарифа. [Ansible role](https://github.com/termius/ansible-role-api-bridge).

## Ограничения Termius и расхождения в источниках

| Область | Что установлено | Источник |
|---|---|---|
| Магазины macOS/Linux | Mac App Store/Snap не дают Local Terminal и локальное хранилище SFTP. Для них рекомендована сборка с сайта | [Download](https://docs.termius.com/getting-started/download-termius) |
| Microsoft Store | Serial не работает в этой сборке. Нужен установщик с сайта | [Serial troubleshooting](https://docs.termius.com/help-center/troubleshooting/serial-connections-dont-work-on-microsoft-windows-store-builds) |
| Язык интерфейса | FAQ говорит только об английском. Срока других локализаций нет | [Localization FAQ](https://docs.termius.com/help-center/faq/can-termius-be-localized-to-other-languages) |
| Фон iOS/iPadOS | ОС может останавливать работу спустя примерно 20–30 секунд. Туннели прерываются. tmux сохраняет серверную оболочку, но не клиентский туннель | [Background FAQ](https://docs.termius.com/help-center/faq/how-can-i-keep-termius-sessions-alive-in-the-background-on-ios-ipados) |
| Фон Android | Battery optimization может останавливать SSH и туннели | [Android troubleshooting](https://docs.termius.com/help-center/troubleshooting/port-forwarding-or-ssh-connections-stop-working-when-switching-apps-on-android) |
| Локальная работа без аккаунта | Разрешена FAQ, но путь первого запуска описывает вход. Беспрепятственный первый запуск без регистрации не испытан | [Account FAQ](https://docs.termius.com/help-center/faq/why-am-i-required-to-create-an-account) |
| Бесплатное хранилище | Есть Local vault. Общий вводный текст о синхронизируемом Personal vault нельзя читать как обещание бесплатной синхронизации | [Тарифы](https://termius.com/pricing), [синхронизация](https://docs.termius.com/keychain/sync-of-keys-and-passwords) |
| SAML | Документация говорит об add-on Business, тарифная страница включает SAML в Enterprise. Для Enterprise ориентиром служит коммерческая страница | [SSO](https://docs.termius.com/administration/saml-sso), [тарифы](https://termius.com/pricing) |
| Доступ Can view | Запрещает редактирование каталога, но разрешает команды на сервере. Это не read-only SSH-доступ | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| Multiplayer | Журнал принадлежит владельцу. Нельзя по нему уверенно установить автора каждого ввода | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| Учебные льготы | Есть программа GitHub Education. Нужна активация статуса и привязка аккаунта. Срок и точный состав льготы здесь не установлены | [Education FAQ](https://docs.termius.com/help-center/faq/how-can-i-get-termius-for-free-with-github-student-developer-pack) |

Не подтверждены в этом исследовании: собственный X11-сервер, RDP/VNC-клиент, самоуправляемое облако Termius, политика проверки host key на каждом переходе цепочки, условия восстановления удалённых vaults, полный экспорт со всеми секретами, квоты AI, провайдер и сроки хранения AI-контекста, доступность FIDO2 на каждой комбинации ОС/устройства, точные пределы участников Multiplayer. Публичные материалы не заменяют проверки этих требований в конкретной сборке. Windows-страница прямо указывает отсутствие X11 и RDP/VNC. [Windows](https://termius.com/free-ssh-client-for-windows).

## Платформы, лицензии и назначение других клиентов

В таблицах ниже **«не проверено»** означает недостаток подтверждения в открытых страницах, а не отрицательный результат. Бесплатность, открытость исходников и отсутствие аккаунта — разные свойства. Текст в строке относится к продукту и источнику целиком. Отдельные возможности могут требовать другой редакции или подключённого сервиса.

| Продукт | Платформы | Модель распространения и ограничения | Подтверждённое назначение / источник |
|---|---|---|---|
| MobaXterm | Windows | Home бесплатно: до 12 сеансов, 2 SSH-туннелей, 4 макросов. Pro 69 USD / 49 EUR за пользователя, бессрочное использование, обновления 12 месяцев | SSH, SFTP, X11, RDP/VNC и Unix-инструменты в одном приложении. [Возможности](https://mobaxterm.mobatek.net/features.html), [редакции](https://mobaxterm.mobatek.net/download.html) |
| Tabby | Windows, macOS, Linux. Также web-вариант | MIT. Плагины устанавливаются отдельно. Автор прямо предупреждает, что это не лёгкий по памяти терминал | Терминал, SSH/Telnet, Serial, разделение панелей, сохранение вкладок, контейнер секретов. [README](https://github.com/Eugeny/tabby) |
| SecureCRT | Windows, macOS, Linux. Отдельный iOS-продукт | Desktop 119 USD, пакет с SecureFX 129 USD. Бессрочная лицензия, год поддержки/обновлений | SSH, терминальная эмуляция, сеансы, сценарии и журналирование. [Функции](https://www.vandyke.com/products/securecrt/features.html), [цены](https://www.vandyke.com/pricing/index.html) |
| Royal TS / TSX | Windows / macOS. TSi iOS и TSD Android | Free: один открытый документ и два открытых соединения, сохранённых объектов без лимита. Платно от 65 EUR, подписка или perpetual | Каталог разных удалённых подключений, credentials, задачи, Secure Gateway. [Функции и редакции](https://www.royalapps.com/ts/win/features) |
| PuTTY | В первую очередь Windows. Unix-варианты имеют отличия | Бесплатно, MIT | SSH/Telnet/Serial и отдельные PSCP, PSFTP, Plink, Pageant, PuTTYgen. [Официальное руководство 0.85](https://the.earth.li/~sgtatham/putty/0.85/htmldoc/) |
| WindTerm | Windows, macOS, Linux | Бесплатно для коммерческой/некоммерческой работы. Проект частично открыт, опубликованный собственный код Apache-2.0 | SSH/SFTP/SCP, локальные оболочки, Telnet/Serial, tmux. [README](https://github.com/kingToolbox/WindTerm) |
| WezTerm | Windows, macOS, Linux, FreeBSD, NetBSD | Публичный исходный код. Точная лицензия сборок здесь не разбиралась | Терминал с GPU-рендерингом, встроенным SSH и мультиплексором. [Функции](https://wezterm.org/features.html), [проект](https://github.com/wezterm/wezterm) |
| Bitvise SSH Client | Windows | Бесплатно для любого использования, включая организации | Терминал, SFTP, туннели и CLI-инструменты. [Продукт](https://bitvise.com/ssh-client) |
| OpenSSH | Unix-подобные ОС. Windows 10 1809+/Server 2019+ как компонент по запросу | Свободный открытый набор инструментов, разрешено коммерческое использование | SSH, SCP/SFTP, agent, ключи и настройка через файлы. [Функции](https://www.openssh.org/features.html), [Windows-поставка](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh-overview) |
| WinSCP | Windows | Бесплатный открытый проект. Магазинные условия отдельно не проверялись | Файловый клиент SFTP/SCP/FTP/WebDAV/S3. Основная задача — передача файлов. [Введение](https://winscp.net/eng/docs/introduction) |
| Remmina | Linux | Бесплатный открытый copyleft-проект | Удалённые подключения через плагины SSH/RDP/VNC/SPICE/X2Go/HTTP. [Официальный сайт](https://remmina.org/) |
| Remote Desktop Manager | Windows, macOS, Linux, iOS/Android | Free для индивидуальной работы, включая коммерческую. Team и общие vaults отдельно. Равенство функций ОС не заявляется | Каталог соединений и секретов, локальное/собственное/облачное хранение. [Продукт](https://devolutions.net/remote-desktop-manager/), [подключения](https://devolutions.net/remote-desktop-manager/features/remote-connection-management/) |
| Xshell / Xftp | Windows | Xshell 119 USD, Plus с Xftp 139 USD. Perpetual и год maintenance. Free только личное/образовательное некоммерческое использование | SSH/Telnet/Serial/RDP, автоматизация, файловые операции. Xftp — отдельный продукт. [Продукт](https://www.netsarang.com/en/xshell/), [условия Free](https://www.netsarang.com/en/free-for-home-school/) |
| XPipe | Windows, macOS, Linux. X64/Arm64 | Community бесплатно. Homelab 5 USD/месяц или 40 USD/год. Professional 10 USD/месяц или 80 USD/год | Центр подключений, файловый браузер, запуск выбранного терминала. [Функции](https://xpipe.io/), [тарифы](https://xpipe.io/pricing), [платформы](https://xpipe.io/download) |
| iTerm2 | macOS. Отдельный Buddy для iPhone/iPad | Условия цены/лицензии в проверенной странице функций не установлены | Терминал с tmux/shell/SSH integration и Python API. Buddy управляет сеансами Mac, это другой сценарий относительно отдельного SSH-клиента телефона. [Функции](https://iterm2.com/features.html) |
| Windows Terminal | Windows | Поставляется отдельно от используемой SSH-реализации. Условия лицензии здесь не разбирались | Оболочка для консольных программ с вкладками, панелями и GPU-рендерингом. [Microsoft Learn](https://learn.microsoft.com/en-us/windows/terminal/) |
| Blink Shell | iOS/iPadOS | Сайт: пробный период 2 недели, затем 19,99 USD/год. Заявлен открытый исходный код | SSH/Mosh, локальные Unix-команды, SFTP/Files.app, клавиатуры и синхронизация. [Сайт](https://blink.sh/) |
| ConnectBot | Android | Открытый проект Apache-2.0. Есть разные APK-варианты | SSH-клиент. README разделяет main/alpha и обслуживаемую ветку. Возможности зависимости SFTP не приняты за доказательство готового GUI. [Репозиторий](https://github.com/connectbot/connectbot) |

## Матрица рабочих возможностей альтернатив

Это сравнение классов функций. «CLI» означает работу командой или отдельной утилитой. «плагин» — отдельно устанавливаемое расширение. Строки не означают, что все функции доступны бесплатно.

| Продукт | Сеансы и рабочее пространство | Файлы | Маршруты / удалённый GUI | Автоматизация / обмен | Источник |
|---|---|---|---|---|---|
| MobaXterm | Сохранённые сеансы, вкладки | Авто-SFTP-панель, внешний/встроенный редактор | SSH gateway, туннели, встроенный X server, RDP/VNC/XDMCP | Multi-execution, запись макросов, master password | [Features](https://mobaxterm.mobatek.net/features.html) |
| Tabby | Вкладки, вложенные панели, сохранение вкладок | Zmodem. SFTP web. SFTP-tab как плагин | Jump hosts, port/X11 forwarding, Pageant/OpenSSH agent | Login scripts. Запись вывода, быстрые команды и sync-config через плагины | [README](https://github.com/Eugeny/tabby) |
| SecureCRT | Менеджер сеансов, snapshots раскладки | SFTP-вкладка и drag-and-drop. SecureFX отдельно | Port/dynamic forwarding, разнообразные методы SSH-аутентификации | Python, recorder, файловые журналы и ротация. ActiveX только Windows | [Features](https://www.vandyke.com/products/securecrt/features.html) |
| Royal TS / TSX | Документы соединений, вкладки и панели | FTP/SFTP/SCP/S3 | Secure Gateway. RDP/VNC/Web, интеграции гипервизоров | Command/Key Sequence Tasks, Dynamic Folders. Общий документ и личные credentials | [Features](https://www.royalapps.com/ts/win/features) |
| PuTTY | Сохранённые настройки отдельных сеансов | PSCP и PSFTP отдельно, CLI | Прокси, X11/port forwarding, Serial | Plink для сценариев. Pageant/PuTTYgen. Журнал файла | [Manual](https://the.earth.li/~sgtatham/putty/0.85/htmldoc/) |
| WindTerm | Панели, сеансы, tmux integration | Встроенные SFTP/SCP и локальный менеджер | ProxyCommand/ProxyJump, SSH agent, X11, local/remote/dynamic forwarding | Auto-execution при входе. X/Y/Zmodem | [README](https://github.com/kingToolbox/WindTerm) |
| WezTerm | Панели/вкладки, локальный и удалённый mux | Графический SFTP в проверенных страницах не описан | Встроенный SSH. Subset ssh_config, ProxyCommand. Serial | Конфигурация Lua, CLI, record/replay. Для устойчивого remote mux нужен удалённый WezTerm | [Features](https://wezterm.org/features.html), [SSH](https://wezterm.org/ssh.html) |
| Bitvise | Терминал и профиль соединения | GUI SFTP, CLI, resume, drive mapping | SSH jump proxy, SOCKS/HTTP CONNECT, Unix socket forwarding, RDP forwarding | `sftpc`, `sexec`, `stnlc`, .NET/PowerShell | [SSH Client](https://bitvise.com/ssh-client) |
| OpenSSH | Профили текстовой конфигурации. Панели даёт терминал | SFTP CLI и серверный subsystem | Jump hosts. Local/remote/dynamic, X11/agent forwarding | CLI-инструменты и внешние сценарии. GUI-vault в источнике не описан | [Features](https://www.openssh.org/features.html), [ssh(1)](https://man.openbsd.org/ssh) |
| WinSCP | Сохранённые сайты, Commander/Explorer | Синхронизация каталогов, редактор, SFTP/SCP/WebDAV/S3 | Интеграция PuTTY/Pageant | CLI, batch и .NET assembly. Master password, portable config | [Introduction](https://winscp.net/eng/docs/introduction) |
| Remmina | Профили разных протоколов | Подробности SFTP в просмотренной странице не установлены | SSH/RDP/VNC/SPICE/X2Go/HTTP, плагины | Кiosk и мультимониторность. Совместный vault не проверен | [Сайт](https://remmina.org/) |
| Remote Desktop Manager | Единый каталог многих типов соединений | FTP/FTPS/SFTP | SSH/RDP/VNC, VPN и внешние инструменты | Общие credentials/access controls через Team vault. Для PAM/записи/аудита отдельная конфигурация | [Продукт](https://devolutions.net/remote-desktop-manager/), [Connection management](https://devolutions.net/remote-desktop-manager/features/remote-connection-management/) |
| Xshell | Session/Tab Manager, группы вкладок, auth profiles | SFTP/FTP, File Manager. Xftp отдельно | Jump proxy, port/dynamic/X11 forwarding, RDP | VB/JScript/Python, recorder, triggers, Quick Commands, Compose Pane, broadcast | [Полный список](https://www.netsarang.com/en/xshell-all-features/) |
| XPipe | Иерархический каталог, внешний терминал | Браузер файлов и редактирование локальными программами | SSH config/agents/jumps/tunnels. VNC и запуск RDP, контейнеры/VM | Скрипты, шаблоны, init scripts, sync через свой Git. Расширенные функции зависят от плана | [Сайт](https://xpipe.io/), [Pricing](https://xpipe.io/pricing) |
| iTerm2 | Split panes, профили, восстановление, native tmux | Передачи через `it2ssh` | SSH integration поверх SSH-соединения | Python API, triggers, Composer, global search, instant replay | [Features](https://iterm2.com/features.html) |
| Windows Terminal | Профили программ, вкладки, панели, перенос вкладок | Определяется запущенным CLI-клиентом | Определяется запущенным SSH-клиентом | Custom actions, горячие клавиши и параметры запуска раскладки | [Overview](https://learn.microsoft.com/en-us/windows/terminal/) |
| Blink Shell | Мобильный терминал, внешняя клавиатура | SCP/SFTP, Files.app | SSH/Mosh, local tunnels, ProxyCommand, ssh-agent | Unix CLI, синхронизация устройств, интеграции Code | [Сайт](https://blink.sh/) |
| ConnectBot | Android-терминал SSH | Пользовательский файловый менеджер не проверен | Пользовательская матрица туннелей здесь не проверена | Открытый код. Стабильные и alpha-возможности необходимо различать | [README](https://github.com/connectbot/connectbot) |

## Различия, которые меняют сценарий

1. **Терминал и менеджер подключений решают разные части задачи.** Windows Terminal даёт оболочку для программ, WezTerm дополнительно содержит SSH и mux. XPipe запускает выбранный терминал. Нельзя считать их отсутствие встроенного облачного каталога эквивалентом отсутствия SSH. [Windows Terminal](https://learn.microsoft.com/en-us/windows/terminal/), [WezTerm SSH](https://wezterm.org/ssh.html), [XPipe](https://xpipe.io/).
2. **X11 forwarding и встроенный X server отличаются.** MobaXterm включает сервер X.org. Tabby, WindTerm и OpenSSH заявляют forwarding. Это само по себе не даёт X server на Windows. [MobaXterm](https://mobaxterm.mobatek.net/features.html), [Tabby](https://github.com/Eugeny/tabby), [WindTerm](https://github.com/kingToolbox/WindTerm), [OpenSSH](https://www.openssh.org/features.html).
3. **Сохранённая раскладка не гарантирует живой процесс после разрыва.** Обычный встроенный SSH WezTerm теряет связанные вкладки при обрыве, а remote mux сохраняет состояние иначе. Termius описывает шаблон с восстановлением каталога/команды. Это нужно испытывать отдельно от reconnect. [WezTerm SSH](https://wezterm.org/ssh.html), [Termius Workspaces](https://docs.termius.com/terminal/workspaces).
4. **Broadcast, запуск скрипта на группе и совместный терминал — отдельные функции.** Они требуют разных тестов: получатели ввода, точный скрипт и код завершения, владелец права ввода. Termius документирует все три механизма. [Workspaces](https://docs.termius.com/terminal/workspaces), [Snippets](https://docs.termius.com/terminal/snippets), [Multiplayer](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal).
5. **SFTP-клиенты различаются глубиной файловых операций.** У WinSCP подтверждены синхронизация каталогов и .NET API. У Bitvise — drive mapping и resume. Наличие SFTP-панели у другого клиента не подтверждает эти действия. [WinSCP](https://winscp.net/eng/docs/introduction), [Bitvise](https://bitvise.com/ssh-client).
6. **Общий каталог не равен передаче секретов.** Royal TS позволяет делить документ подключений, оставляя личные credentials отдельно. Termius может требовать личные credentials для общего сервера. XPipe использует собственный Git remote для обмена данными. Нужен отдельный анализ того, какие поля покидают устройство. [Royal TS](https://www.royalapps.com/ts/win/features), [Termius sync](https://docs.termius.com/keychain/sync-of-keys-and-passwords), [XPipe](https://xpipe.io/).
7. **Бесплатная редакция не обязательно разрешена для работы.** Termius Starter и Bitvise разрешают коммерческое использование. Xshell/Xftp Free ограничены некоммерческим личным/учебным применением. У MobaXterm Home отдельно ограничены сеансы/туннели/макросы. [Termius](https://termius.com/pricing), [Bitvise](https://bitvise.com/ssh-client), [Xshell Free](https://www.netsarang.com/en/free-for-home-school/), [MobaXterm](https://mobaxterm.mobatek.net/download.html).

## Что осталось проверить практическим сравнением

Эти пункты — программа последующего испытания, не обнаруженные дефекты клиентов и не обещания Tero:

| Сценарий | Что фиксировать |
|---|---|
| Первый запуск без сети | Нужен ли аккаунт. Доступ к локальным профилям. Поведение при недоступности облака |
| Доверие в цепочке из двух переходов | Отпечаток каждого сервера, неизвестный/изменившийся ключ, отмена и повторная попытка |
| Аутентификация | Password, keyboard-interactive, encrypted key, certificate, agent, аппаратный ключ. Точный метод отказа |
| Сеансы | 20 профилей, пять активных терминалов, быстрый вывод, большие строки, ANSI/Unicode, прокрутка и поиск |
| Обрыв | Потеря Wi-Fi, смена сети, sleep, закрытие вкладки при подключении. Различать SSH, Mosh и remote mux |
| Файлы | Независимые пути панелей, отмена, конфликты, повтор после обрыва, большие/мелкие файлы, симлинки и кодировки имён |
| Изменение удалённого файла | Где лежит локальная копия, когда предлагается upload, конфликт параллельной правки, очистка временного файла |
| Автоматизация | Предпросмотр, выбор получателей, частичный отказ, отмена, отдельный exit status, startup без неожиданного запуска |
| Журналы | Что попадает в запись, маскирование чувствительного ввода, экспорт, срок хранения, удаление, авторство Multiplayer |
| Приватность | Sync выключен, выход/повторный вход, общий профиль с личным ключом, поведение AI, резервная копия |
| Доступность UI | 100–200% DPI, клавиатура, контраст, узкое окно, RU/EN, экранные читатели |
| Производительность | Release-сборка, ОС и версии. Суммарный private working set всех процессов, CPU при idle/потоке и задержка вывода |

Исследование не проверяет соответствие текущей реализации Tero этому списку. Оно не меняет приоритеты, код, тарифную модель или границы доступа проекта.

## Проверяемость и обновление

Использованы первичные источники. Сторонние рейтинги и пользовательские отзывы не служат доказательством функции. Основная навигация Termius: [официальный индекс документации](https://docs.termius.com/llms.txt), [desktop changelog](https://docs.termius.com/changelog/desktop). Для следующего обновления нужно повторно проверить тарифы, магазины и пометки Free, затем испытать спорные пункты в зафиксированных сборках.

Самые существенные пробелы: фактическое поведение GUI, версия каждой мобильной сборки, лимиты enterprise-функций, неизменность аудита и полная совместимость ssh_config. Заполнение этих пробелов требует отдельного теста или ответа производителя. Отсутствие сведений не заменено предположением.
