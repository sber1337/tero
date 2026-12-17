# Tero для Windows x64

## Что изменилось

- В Tero AI можно изменить сообщение, повторить запрос и ответить на уточняющий вопрос. Чат показывает план и сворачивает вывод команд. Потяните границу между чатом и терминалом, чтобы изменить ширину панели.
- В разделе Vault можно подключить своё хранилище или подготовить установку на VPS. Для личной синхронизации используйте My Key. В веб-панели нужен ключ владельца или администратора. Личные записи остаются в приложении.
- Для общего терминала выберите участника Vault и режим ввода. Владелец может вернуть управление и завершить общий доступ.
- В журналах можно искать записи и следить за новыми событиями. Архив на сервере включается отдельно.
- Для восстановления служб настройте на Tero Server модель, разрешённые действия и уведомления Telegram. Для привязки отправьте одноразовую команду боту в личном чате. Ответ на уже закрытой карточке не запускает действие повторно.

## Перед обновлением

Сделайте зашифрованную резервную копию каталога. Завершите SSH-сеансы и закройте Tero перед установкой MSI. Для запуска без установки распакуйте ZIP в отдельную папку. Локальный каталог работает без учётной записи и без Vault.

Пакет Tero Server поставляется отдельно. Сохраните резервную копию PostgreSQL и ключ шифрования сервера до обновления. Интерфейс и порядок подключения описаны в [руководстве по платформе](PLATFORM.md).

# Tero for Windows x64

## Changes

- Edit or retry a prompt in Tero AI, answer follow-up questions and review the plan. Command output starts collapsed. Drag the divider to resize the chat.
- Connect a Vault or prepare a VPS installation from the Vault tab. Use My Key to sync personal records. Sign in to the web panel with an owner or administrator key. Personal records appear only in the app.
- Invite a Vault member to a shared terminal and choose who can type. The owner can take back control or stop sharing.
- Search logs and follow new events. Enable server-side archiving separately.
- To recover services, configure a model, approved actions and Telegram notifications on Tero Server. Send the one-time pairing command in a private chat with your bot. Reusing a closed approval cannot start another action.

## Before updating

Create an encrypted catalog backup. End SSH sessions and close Tero before running the MSI. To run without installing, extract the client ZIP into a separate folder. The local catalog works without a Vault or an account.

Tero Server ships separately. Back up PostgreSQL and retain the server encryption key before upgrading. See the [platform guide](PLATFORM.md) for connection instructions.
