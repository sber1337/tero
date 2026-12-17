# Tero Server и клиент

SSH, SFTP и локальный каталог работают без регистрации. Разворачивайте Tero Server для синхронизации, командных подключений и мониторинга. Сначала проверьте настройки на временном сервере.

[English guide](#english-guide)

## Какой ключ нужен

| Что вы хотите сделать | Где и какой ключ использовать |
|---|---|
| Войти в веб-панель | В Tero откройте «Настройки → Vault», сверьте адрес и нажмите «Скопировать ключ владельца». Откройте веб-панель и вставьте ключ. Для отдельной учётной записи администратора используйте её ключ. |
| Открыть свой каталог на втором компьютере | В клиенте откройте Vault и введите адрес сервера и тот же My Key. Каждый новый My Key создаёт отдельное хранилище. |
| Восстановить доступ к личному каталогу | В клиенте в поле «My Key или ключ команды» вставьте резервный ключ. |
| Получить доступ к серверам команды | Введите в клиенте адрес и ключ с правами на серверы, который выдал администратор. |

Личный каталог зашифрован и доступен в клиенте. В веб-панели видны серверы, которые зарегистрировали для команды. Установка Vault на VPS сама по себе не добавляет эту VPS в список серверов команды.

## Установка из клиента

1. Подключитесь по SSH к Ubuntu или Debian и сверьте отпечаток. Нужен root или sudo без пароля. Docker Compose v2 должен быть установлен или доступен в apt.
2. Откройте «Vault → Установить на VPS» и выберите сервер из каталога. Укажите публичный IPv4 или домен с A-записью на этот VPS. Откройте TCP-порты 80 и 443. Оба порта и локальный порт 8940 должны быть свободны.
3. Проверьте адрес и нажмите «Установить». Tero загружает исходники в `/opt/tero-vault`, собирает сервер на VPS и запускает PostgreSQL, Vault, Nginx и Certbot. Публичный сертификат выдаёт Let's Encrypt. Для продления оставьте порт 80 доступным. Для проверки контейнеров выполните в `/opt/tero-vault/deploy` команду `docker compose -p tero-vault -f compose.yml -f vps.yml ps`.
4. Сохраните копию ключа владельца в «Настройки → Vault». Для синхронизации нажмите «Создать My Key» в Vault. Если кто-то уже установил сервер, сразу перейдите к этому шагу с ключом владельца или администратора.

## Установка вручную

Из корня репозитория на Linux запустите PostgreSQL и Tero Server. Понадобятся Docker Compose и OpenSSL.

```sh
cd deploy
sh init.sh
docker compose -f compose.yml up -d --build
curl -fsS http://127.0.0.1:8940/api/v1/health
```

Скрипт создаёт закрытый файл `.env` и отказывается перезаписывать его. Храните его отдельно от дампа базы. Без `TERO_MASTER` сервер утратит доступ к данным SSH, настройкам провайдеров и секретам TOTP.

Для профиля Organization используйте следующую команду запуска в той же папке.

```sh
docker compose -f compose.yml -f organization.yml up -d --build
```

| Параметр | Team | Organization |
|---|---|---|
| Очередь инцидентов | PostgreSQL | NATS JetStream |
| Архив | PostgreSQL, разделы по дням | ClickHouse |
| Хранение `TERO_DAYS` | 7 дней | 30 дней |
| Исполнители `TERO_WORKERS` | 1 | 4 |

Квота `TERO_LOG_MIB` по умолчанию составляет 1024 МиБ. Сборщик периодически очищает архив. Значение для PostgreSQL учитывает объём текста, для ClickHouse — размер разделов на диске. Число исполнителей можно менять от 1 до 32. Масштаб в 50 и несколько сотен серверов остаётся целью нагрузочных испытаний.

Порт 8940 доступен только на этом компьютере. Для других устройств настройте HTTPS с поддержкой WebSocket. В примере `deploy/Caddyfile` укажите имя сайта через `TERO_DOMAIN`. Подключайтесь к корню сайта. Ограничьте доступ к базе, очереди и архиву сетью сервера. Для PostgreSQL в отдельной сети задайте `sslmode=require` в `DATABASE_URL`. Для своего центра сертификации задайте `TERO_DB_CA` с путём к корневому сертификату PEM. Тогда Tero потребует TLS и проверит имя сервера. Без этих параметров пример Compose использует внутреннюю сеть без TLS.

В Kubernetes соберите образ из корня проекта и загрузите его в доступный кластеру реестр. В `deploy/kubernetes.yml` укажите образ. Создайте Secret `tero-server` с переменными `DATABASE_URL`, `TERO_MASTER`, `TERO_BOOTSTRAP`, `TERO_NATS`, `TERO_CLICKHOUSE`, `CLICKHOUSE_PASSWORD`. Базу, очередь, архив и входящий HTTPS настройте отдельно. Шлюз работает в одной реплике. Действующие терминалы хранятся в её памяти.

```sh
docker build -t tero-server:0.1.0 -f deploy/Dockerfile .
kubectl apply -f deploy/kubernetes.yml
```

В Windows распакуйте серверный ZIP. Задайте через окружение `DATABASE_URL` для отдельной базы PostgreSQL, `TERO_MASTER` из 32 случайных байтов в base64url без дополнения и независимый случайный `TERO_BOOTSTRAP` длиной от 32 символов. Запустите `tero-server.exe` из распакованной папки. Программа создаст таблицы и откроет `127.0.0.1:8940`. Путь к сайту можно изменить через `TERO_ADMIN`, адрес прослушивания — через `TERO_LISTEN`.

## Первый вход и резервная копия

Если вы установили Vault через Tero, владелец уже создан. Откройте «Настройки → Vault», проверьте адрес и начните с шага 2.

1. В клиенте Tero откройте «Настройки → Vault». Введите адрес сервера и одноразовый ключ установки из `TERO_BOOTSTRAP`. Нажмите «Создать владельца». При первом запуске настройте сервер и клиент одной версии.
2. Нажмите «Скопировать ключ владельца» и сохраните ключ владельца в надёжном месте. Tero хранит его на этом компьютере под защитой Windows отдельно от каталога. Синхронизация и экспорт каталога не включают этот ключ.
3. Нажмите «Открыть веб-панель». Вставьте ключ владельца и нажмите «Войти». Сеанс действует час. По желанию откройте в веб-панели «Настройки → Добавить второй фактор». После подключения TOTP для входа нужен свежий шестизначный код из приложения. Ранее включённая защита сохранится.
4. В разделе «Участники и ключи» создайте отдельный ключ для клиента. Укажите роль, срок и число устройств. Отзыв ключа прекращает доступ всех его устройств. Чтобы закрыть доступ одному устройству, выберите его в разделе «Устройства».

Для резервной копии Team запустите команду в каталоге `deploy` из оболочки Linux. Выберите новый путь для каждого снимка. Дамп содержит данные команды и журнал событий.

```sh
umask 077
docker compose -f compose.yml exec -T db pg_dump -U tero -Fc tero > "tero-$(date -u +%Y%m%dT%H%M%SZ).dump"
```

Проверяйте восстановление через `pg_restore` в отдельную пустую базу. Перед запуском восстановленного сервера изолируйте его от SSH, провайдера ИИ и Telegram, чтобы избежать повторной обработки событий. Для Organization сохраните архив ClickHouse отдельно.

## Личное хранилище

В клиенте откройте «Vault → Создать My Key». Укажите адрес сервера и название ключа. Tero предложит сохранённый ключ владельца для этого адреса. Если ключа нет, введите ключ администратора. При включённой 2FA добавьте код подтверждения. Скопируйте My Key и резервный ключ до закрытия страницы и храните их раздельно. Каждый позволяет получить и расшифровать записи до отзыва доступа. Резервный ключ восстанавливает тот же My Key. При потере обоих сервер не сможет расшифровать данные. На втором устройстве используйте тот же My Key. Новый ключ создаёт отдельное хранилище.

В разделе Vault клиента введите адрес сайта и ключ. Выберите «Подключить и добавить» для передачи свободных локальных записей или «Подключить без добавления», чтобы получить каталог хранилища. Повторите на другом устройстве. Сервер получает производный ключ доступа и зашифрованные записи. Клиент выводит отдельный ключ шифрования и применяет XChaCha20-Poly1305. Каждый объект имеет свою ревизию. При конфликте выберите локальную версию или версию Vault. При обрыве связи изменения остаются в локальном каталоге. Клиент повторяет синхронизацию и сверяет ревизии.

Включайте фоновую синхронизацию отдельно для каждого My Key. Клиент одновременно обновляет до четырёх подключений. Кнопка «Пауза» останавливает обмен для выбранного хранилища. Выбор и пауза сохраняются при перезапуске.

Новые локальные записи остаются на устройстве. Для передачи выберите «Добавить из этого каталога». В фоне клиент отправляет изменения только для записей, уже связанных с этим хранилищем. При совпадении имён и идентификаторов клиент добавляет локальный суффикс и сохраняет связи внутри хранилища. Маршруты через другой Vault не синхронизируются.

Синхронизируются профили, пароли, маршруты, папки, прокси и команды. Файлы ключей передаются только через «Добавить файл закрытого ключа». Выбирайте файл меньше 64 КиБ. На другом устройстве сохраните его под новым именем и укажите путь в профиле. Доверие к SSH-серверу подтверждают на каждом устройстве. Разрешения агентов, история терминала и настройки AI остаются на устройстве.

## Копия каталога

Владелец может скачать зашифрованную копию в настройках веб-панели. Для восстановления откройте файл на сервере с тем же мастер-ключом и проверьте дату и количество записей. Максимальный размер файла — 15 МиБ. Если каталог изменился после просмотра, откройте копию повторно.

При подтверждении заменяются серверы с совпадающими ID и сохранённый в копии набор команд. Остальные серверы сохраняются. Общие сеансы завершатся. Проверьте доступ к восстановленным папкам и включите мониторинг вручную. My Key получает только недостающие записи существующих хранилищ. Ключи доступа, роли, параметры агента и журналы в копию не входят. Для полного восстановления нужны резервные копии PostgreSQL, мастер-ключ и отдельная копия ClickHouse, если вы его используете.

## Команда и общий терминал

Счётчик «Серверы» в обзоре показывает серверы этого Vault. Локальные профили и зашифрованные записи My Key в него не входят. Для проверки выберите «Добавить сервер» и укажите отдельный тестовый сервер. После сохранения проверьте его имя в разделе «Серверы». В таблицу мониторинга попадут только серверы с включённым мониторингом.

В разделе «Серверы» введите ID, адрес, проверенный по независимому каналу отпечаток SHA256 и учётные данные SSH. Шлюз сверяет отпечаток при подключении. Для мониторинга личного сервера отдельно добавьте служебную учётную запись с минимальными правами.

В разделе «Участники и ключи» выберите «Сравнить роли». Owner выдаёт административные ключи. Для новых ключей администратора из веб-панели TOTP можно подключить после входа. Operator работает с SSH и общими сеансами. Viewer читает архив и наблюдает за приглашёнными сеансами. Для Custom выберите права по отдельности. Укажите папки или ID серверов. Звёздочка открывает все ресурсы. Для публикации личной вкладки укажите ресурс `personal`.

Откройте сервер в Vault либо выберите «Поделиться» в личной вкладке SSH. Выберите участника, срок в секундах и режим. Для ввода гостю нужны права `view` и `control`. «Передать ввод» оставляет одного оператора. «Общий ввод» позволяет вводить команды одновременно. Чтобы вернуть управление, переведите участника в режим просмотра или отключите его.

Размер задаёт владелец. Снимок экрана собирается с момента приглашения. Шлюз обрабатывает содержимое терминала в памяти, включая личные сеансы, и фиксирует в аудите участников и передачу управления. При отключении владельца общая сессия заканчивается. В клиенте можно держать до 16 общих сеансов одного Vault. Панель участников относится к выбранной вкладке. При обрыве связи у гостя есть до 30 секунд на повторный вход в пределах срока приглашения. Клиент делает до трёх попыток, получает новый снимок и отбрасывает накопленный ввод. Для управления нужно повторное разрешение владельца.

## AI и журналы

Перетащите границу между терминалом и чатом. Tero запомнит ширину. Двойной щелчок по границе вернёт автоматический размер. В узком окне чат открывается во вкладке. Нажмите на строку «Вывод», «Журналы» или «Метрики», чтобы раскрыть результат и скопировать его.

Если для задачи нужно уточнение, Tero AI может остановиться и задать вопрос. Нажмите на один из вариантов, чтобы сразу отправить его, или введите свой ответ. «Завершить» закроет вопрос без отправки ответа. При возврате в диалог вопрос остаётся открытым, а доступ к серверу нужно выдать заново. В режиме «Запрос» команду по-прежнему подтверждают отдельно.

Для задачи из нескольких шагов модель может показать план. Нажмите «План», чтобы свернуть или раскрыть список. Отметки ставит сама модель. Чтобы проверить результат, раскройте вывод команды. Для кнопок ответов и плана нужна модель с поддержкой инструментов. В текстовом режиме отвечайте на вопросы обычным сообщением.

Под своим сообщением нажмите на карандаш, измените текст и нажмите Enter. Esc или крестик вернёт ваш черновик. Круговая стрелка повторит запрос без правок. Оба действия создают новый чат с перепиской до выбранного сообщения. Исходный диалог остаётся в истории. Доступ к серверу нужно выдать заново. Вложения и веб-поиск автоматически не повторяются.

Внизу чата нажмите на название модели или значок провайдера. Введите часть названия в поиске и выберите модель. Для известных адресов Tero сразу показывает встроенный список. Если API вернул доступные модели, они заменят подсказки.

Для подключения откройте «Модель и ключ API». Выберите провайдера, проверьте адрес API и введите ключ. Название модели можно ввести вручную или выбрать по стрелке справа от поля. Нажмите «Сохранить». Ключ клиента хранится в локальном каталоге под защитой DPAPI. Серверный агент использует отдельные настройки веб-админки. Для локальных моделей разрешён HTTP на loopback. Укажите точное имя установленной модели. Если провайдер отклоняет вызов инструментов как неподдерживаемый, клиент повторяет запрос в режиме чата. Можно заранее выбрать «Только текст».

Наведите указатель на кнопку режима доступа внизу чата или нажмите её. Пока вы не выбрали другой режим, агент не управляет сервером. «Только чтение» открывает диагностику, «Спрашивать каждый раз» показывает действия перед запуском. Режим «Все права» требует отдельного подтверждения и разрешает команды от имени выбранного SSH-пользователя до отзыва или закрытия чата. Нажмите Esc, чтобы закрыть меню. Проверьте адрес получателя и содержимое перед отправкой выделения, истории или журнала. Маскирование распознаёт лишь часть секретов. При отзыве Tero прекращает обработку ответа. Команда, уже запущенная на сервере, может продолжить работу.

При запросе на подключение проверьте название сервера. Для нового сервера сверьте отпечаток ключа во вкладке SSH. После подключения Tero передаёт модели результат и продолжает задачу. Команды, метрики, журналы и результаты поиска можно раскрыть в чате. На один запрос доступно до 12 действий с сервером и поиском. В режиме «Запрос» после составления плана лимит увеличивается до 28. У вопросов и обновлений плана отдельный общий лимит в 12 шагов.

Если за 30 секунд команда по прямому SSH не вернула результат, Tero показывает «Результат неизвестен». Команда может ещё выполняться. В режиме «Спрашивать каждый раз» модель может предложить проверку. Перед подтверждением убедитесь, что команда только проверяет состояние. В режиме «Все права» агент останавливается.

Чтобы найти информацию в интернете, нажмите на глобус у поля сообщения, введите запрос и нажмите «Найти» в карточке подтверждения. В режимах с доступом к серверу модель также может предложить поиск. Даже в режиме «Все права» каждый запрос к DuckDuckGo нужно подтвердить отдельно. Если DuckDuckGo недоступен, клиент отдельно предложит поиск в Server Fault через Stack Exchange. Он отправит запрос после подтверждения. Проверьте текст перед отправкой. Не включайте в него адреса частных серверов и секреты. Tero передаст модели до пяти заголовков, ссылок и фрагментов страниц. Полные страницы клиент не загружает.

Если команда по прямому SSH завершилась с ненулевым кодом, Tero передаёт модели код выхода и до 2 000 последних символов вывода. Клиент маскирует распознанные секреты. Раскройте карточку команды, чтобы посмотреть ошибку.

Для правок через SFTP клиент показывает текущее и предлагаемое содержимое. Для нового файла проверьте путь и текст перед сохранением. Если по этому пути уже появился файл, Tero отменит создание. Отмена создания удаляет файл, если его содержимое не менялось. После сохранения модель получает результат и может предложить проверку. Отмена последней правки доступна в памяти при сохранённых правах и неизменном файле. Команды оболочки могут менять файлы без этой проверки. Для важных систем используйте режим «Спрашивать каждый раз» и отдельные резервные копии.

Откройте «Журналы» и выберите источник. Можно ввести `journal`, `kernel`, `unit:nginx.service`, `docker:app` или `file:/var/log/nginx/error.log`. Для journald, Docker и архива введите местное время в формате `16.12.2026 14:30` или `2026-12-16 14:30`. Можно указать время со смещением в формате RFC 3339 либо секунды Unix. Пустое поле снимает ограничение. Для обычного файла клиент показывает последние строки. В режиме Live он обновляет выборку каждые три секунды. Выберите строку для отправки в чат или экспорта. Без выделения экспортируется отфильтрованная выборка.

## Мониторинг и восстановление

Для каждого выбранного сервера задайте параметры в форме мониторинга. Пример включает сбор журнала и проверку службы.

```json
{
  "enabled": true,
  "threshold": 90,
  "services": ["nginx"],
  "containers": [],
  "logs": ["unit:nginx.service"],
  "pattern": "upstream timed out",
  "http": ""
}
```

После завершения проверки следующая планируется через 30 секунд. Для файлов на Linux с Python 3 сборщик хранит позицию, идентификатор файла и контрольную сумму перед позицией. После отключения сборщик ищет исходный файл среди 16 несжатых поколений от `.1` до `.16` и читает пропущенные строки по порядку. Для journald используется курсор. Для Docker и файлов без Python 3 сравниваются последние строки. При быстрой ротации, очистке journald и долгом отключении возможны пропуски. Архив использует время сбора.

Для внешнего мониторинга настройте ключ подписи. Отправляйте POST на `/api/v1/hook`. Поля JSON — уникальный `event`, время `at` в секундах Unix, ID сервера `host` и событие `kind`. В `X-Tero-Signature` передайте HMAC-SHA256 исходных байтов тела в шестнадцатеричном виде. Допуск по времени составляет пять минут. Повторный ID не создаёт второе событие.

В разделе «Восстановление» сохраните правила для точных ID серверов. Начальный пример есть в `deploy/permissions.yaml`. Для загрузки при установке задайте доступный процессу путь `TERO_POLICY_FILE`. Файл читается только при отсутствии политики в базе. Последующие изменения из редактора хранятся в PostgreSQL.

Агент диагностирует события при `diagnostics: true`. Для события `stopped nginx` агент может выбрать `restart` для остановленной службы systemd. Для подписанного события `reload nginx` доступен `reload` работающей службы. В разделе `containers` укажите имя контейнера и `allowed_actions: [start]`. Для события `container web-cache` исполнитель проверит состояние `exited`, запустит контейнер по полному ID и проверит результат до четырёх раз с интервалом в две секунды. При `stop_if_unhealthy: true` он остановит этот же контейнер только при явном статусе `unhealthy`. При неопределённом результате нужна ручная проверка. Исполнитель сверяет состояние службы, лимит попыток, права и версию правил. После выполнения он повторно проверяет состояние. Другие инциденты требуют ручной проверки. Для работы без подтверждения включите `auto_recovery` только после проверки сценария. Права SSH-пользователя ограничивают исполнение.

В разделе Telegram введите токен своего бота и отправьте показанную команду в личном чате в течение пяти минут. Обработчик работает внутри Tero Server и опрашивает Telegram Bot API. Адрес можно изменить через `TERO_TELEGRAM_API`. Для запроса решения укажите `on_failure: telegram` и `auto_recovery: false`. Подтверждение одноразовое, действует пять минут и не отменяет запреты. При недоступности модели или неизвестном результате проверьте раздел «Инциденты».

После привязки отправьте боту `/start` или `/help` в том же личном чате. Бот подтвердит подключение и покажет команды. По команде `/admin` он пришлёт кнопку входа в веб-панель. Ключ вводите только в веб-панели.

При установке на VPS из Tero клиент задаёт адрес панели автоматически. При ручной установке укажите в `deploy/.env` переменную `TERO_PUBLIC_URL` с адресом вида `https://vault.example.org` без пути, параметров и ключей. Примените изменения к контейнеру `tero`. Если адрес отсутствует или не подходит, бот подскажет, как открыть панель через настройки Tero.

## English guide

To install from the desktop app, verify the SSH fingerprint on an Ubuntu or Debian VPS. Use root or passwordless sudo and Docker Compose v2 installed or available in apt. Select **Vault → Install on a VPS**. Choose a saved server, enter its public IPv4 or a domain pointing to it, then review and confirm. Keep TCP ports 80 and 443 open for HTTPS and certificate renewal. Both ports and local port 8940 must be free. Tero builds the server under `/opt/tero-vault`. Check the containers from its `deploy` directory with `docker compose -p tero-vault -f compose.yml -f vps.yml ps`.

The desktop installer creates an owner. To sign in to the web panel, select **Settings → Vault → Copy owner key** and paste the key in the browser. My Key and the recovery key are for the desktop app. The web panel lists team servers only. Installing Vault on a VPS does not register that VPS as a team server. Back up the owner key under **Settings → Vault**. For personal sync, select **Vault → Create My Key** and use the saved owner key or an admin key. Enter a 2FA code if enabled. Copy My Key and the recovery key separately before leaving the page. Reuse My Key on your other devices. Each new key creates a separate personal vault.

The desktop catalog, SSH and SFTP work offline. For Team, run `sh init.sh` in `deploy` and start `docker compose -f compose.yml up -d --build`. Add `-f organization.yml` before `up` for JetStream and ClickHouse. The application listens on loopback port 8940. Publish the site through an HTTPS proxy with WebSocket support. Keep the database on a private network. For PostgreSQL TLS, specify `sslmode=require` in `DATABASE_URL`. Set `TERO_DB_CA` to a PEM root certificate file to require TLS with a private CA. The Compose example uses a private network without database TLS. Run a single gateway replica.

On Windows, extract the server archive and set `DATABASE_URL`, `TERO_MASTER` (32 random bytes, unpadded base64url) and an independent `TERO_BOOTSTRAP` (at least 32 characters). Start `tero-server.exe` from its directory. Check `/api/v1/health`. Keep the master key separate from database backups. Back up ClickHouse separately.

For a new vault, use matching versions of Tero Desktop and Server. Open Settings → Vault in the desktop app. Enter the server URL and the one-time setup key from `TERO_BOOTSTRAP`. Select Create owner, then Copy owner key. Keep a safe copy. Windows protects the key on this computer. Catalog export and sync exclude it.

Select Open web panel and sign in with the owner key. Sessions last one hour. To require a fresh six-digit code at sign-in, choose Settings → Add a second factor in the web panel. Existing TOTP requirements remain in effect.

Create a separate desktop key under Members and keys. For Personal, keep the recovery key separate. Either key grants access to the same encrypted records. Enter the site URL and key in Vault. Choose Connect and add or Connect without adding. Use Add from this catalog to include new profiles. Enable background sync per vault for existing records. Up to four connections update concurrently. Matching names and IDs get a local suffix. References stay within the same vault. Routes across vaults are excluded. Choose Pause to stop background updates. Resolve simultaneous edits by choosing a version. Private key files under 64 KiB require explicit selection and manual restoration.

Owners can download an encrypted catalog in Settings. Open the backup on a server with the same master key, preview the counts and confirm the restore. Files are limited to 15 MiB. Matching server IDs and the saved command set are replaced. All shared sessions close. Check restored folder permissions and re-enable monitoring manually. Only missing My Key records are restored for existing accounts. Keep separate database backups for full recovery, including access keys, roles, settings and archives.

The overview counts servers registered in this Vault. It excludes local profiles and encrypted My Key records. Select Add server and register a test server. Check its name in Servers after saving. Only servers with monitoring enabled appear in the monitoring table. Select Compare roles under Members and keys to see what each key allows.

For team access, add a server with a verified SSH fingerprint. Scope Operator, Viewer or Custom keys to host IDs or folders. Use the resource `personal` for a shared local terminal. Invite a member and choose View, Give control or Collaborative. Only the owner sets the terminal size. The gateway handles terminal contents in memory. Ending the owner connection closes the room. Open up to 16 sessions in one vault. A guest has up to 30 seconds to reconnect before invitation expiry. The client tries three times and discards queued input. Rejoining restores the screen in view mode until the owner grants control again.

Tero AI can pause to ask a question. Select an option to send it immediately, or type your own reply. End task dismisses the question without sending a reply. Returning to the conversation restores the question. Grant server access again if needed. In Ask mode you still approve commands separately.

The model can show a checklist for multi-step work. Select Plan to expand or collapse it. The model marks steps complete. Expand the command output to verify the result. Interactive choices and plans require tool support. In text-only mode, answer questions with a regular message.

Select the pencil below your message, edit the text and press Enter. Press Esc or select the close icon to restore your draft. Select the circular arrow to retry without editing. Both actions start a new chat with the conversation up to that message. The original remains in history. Grant server access again if needed. Attachments and web searches are not replayed.

Drag the divider between the terminal and chat to resize the panel. Tero remembers the width. Double-click the divider to restore automatic sizing. In narrow windows chat opens in a tab. Select an action to expand and copy its result.

Check the server name before allowing a connection. Verify the fingerprint in the SSH tab for a new server. Tero reports the connection or file save result to the model so it can continue the task. Each prompt allows up to 12 server actions and searches combined, or 28 with a plan in Ask mode. Questions and plan updates share a separate limit of 12 steps.

If a direct SSH command returns no result within 30 seconds, Tero shows “Result unknown”. The command may still be running. In Ask mode the model can propose a check. Make sure the command only checks the status before approving it. In Full Access mode the agent stops.

If a direct SSH command exits with a nonzero status, Tero sends the model the exit code and up to the last 2,000 characters of output. Tero masks recognized secrets. Expand the command to see the error.

To search the web, select the globe next to the message field, enter your query and select Search in the confirmation card. In server access modes the model can also suggest a search. Review each query before sending it to DuckDuckGo, even in Full Access. If DuckDuckGo is unavailable, you can separately approve a Server Fault search via Stack Exchange. Keep private hostnames and secrets out of the query. Tero sends up to five titles, URLs and snippets to the model. It does not fetch the linked pages.

Select the model name or provider icon at the bottom of the chat to search for a model. Tero shows suggestions for known endpoints immediately and replaces them with the list returned by the API when available. Open Model and API key to configure a provider or enter a model name manually.

Hover over the access button or click it to choose a server access mode. Press Esc to dismiss the menu. Review the recipient before attaching terminal or log contents. Automatic redaction can miss secrets. Ask every time prompts you before each action. Full access requires a separate confirmation and applies to the selected server until revoked or the chat closes. Commands already sent can continue running. SFTP edits have a preview and an in-memory undo for the last unchanged file. Check the path and contents before creating a file. If another file appears at that path before you save, Tero cancels creation. Undo removes the newly created file if its contents are unchanged. Shell commands have no automatic undo.

Open Logs to select a source or enter a path with the `file:` prefix. Live refreshes every three seconds. Journal, Docker and archive queries accept local dates such as `2026-12-16 14:30`, RFC 3339 timestamps and Unix seconds. Enable collection per server using the JSON above. The archive follows journal cursors and regular file offsets on Linux with Python 3, including up to 16 numbered uncompressed rotations. Docker and hosts without Python use overlapping tails. Rapid rotations may lose records.

Configure a separate server model, the versioned policy and your bot in the web admin. The server reads `TERO_POLICY_FILE` only when no policy is stored. Send the pairing command in a private chat within five minutes. Limit the service account to the required commands. Recovery checks stopped systemd services before restart and requires an active service for reload events. Allow start separately for each Docker container under containers. Recovery checks the exited state and container ID before start. With stop_if_unhealthy enabled, it stops that same container only after a confirmed unhealthy status. A one-time approval expires in five minutes. Review other events and uncertain outcomes in Incidents. The server keeps monitoring when all desktop clients are closed.

After pairing, send `/start` or `/help` in the same private chat to check the connection and see the available commands. Send `/admin` for a button that opens the web panel. Enter your key only in the web panel.

The desktop VPS installer sets the panel address automatically. For a manual installation, set `TERO_PUBLIC_URL` in `deploy/.env` to an HTTPS origin such as `https://vault.example.org` without a path, parameters or keys. Recreate the `tero` container to apply the change. If the address is missing or invalid, the bot explains how to open the panel from Tero settings.
