# Lumina для Firefox и Chromium (Linux)

Скачай `lumina-v1.3.0-linux-x86_64.tar.gz` и `SHA256SUMS` из [GitHub Releases](https://github.com/Xronni/lumina/releases/tag/v1.3.0). Для Firefox также скачай [подписанный Mozilla файл XPI](https://github.com/Xronni/lumina/releases/download/v1.3.0/lumina-firefox-1.3.0.xpi). Проверь загруженные файлы командой `sha256sum --ignore-missing -c SHA256SUMS` и распакуй архив плеера.

Из распакованного архива или корня проекта: `./install.sh --browser` (Python 3). Если плеер уже обновлён, достаточно `python3 browser/install.py`. Это устанавливает локальный мост и копирует распакованные расширения в `~/.local/share/lumina/browser/`. Разрешение на загрузку самого расширения даётся отдельно в браузере.

- **Chrome, Chromium, Brave, Edge:** открой `chrome://extensions`, включи «Режим разработчика» → «Загрузить распакованное расширение» → выбери `~/.local/share/lumina/browser/chromium`. В Snap или Flatpak выбери папку `browser/chromium` прямо в проекте, если скрытый каталог недоступен.
- **Firefox 140+:** открой `about:addons` → ⚙ → «Установить дополнение из файла», выбери `lumina-firefox-1.3.0.xpi` и подтверди установку. Для разработки без подписи можно временно загрузить `browser/firefox/manifest.json` через `about:debugging#/runtime/this-firefox`.

Кнопка расширения открывает текущую страницу. ПКМ по странице, видео или ссылке → смотреть, добавить в очередь или отложить. Если доступен обычный HTML5-плеер на странице, команда просмотра передаёт позицию и ставит видео в браузере на паузу после подтверждения моста. Для чужих iframe, трансляций, ссылок на другие страницы и некоторых сайтов позиция может быть недоступна.

Расширение не получает постоянный доступ ко всем сайтам: `activeTab`, `scripting`, `contextMenus`, `nativeMessaging`. URL передаётся локальной программе только после действия пользователя. Если браузер изолирован и не видит Native Messaging, появится отдельная вкладка с кнопкой `lumina://` — подтверди запуск установленного приложения. При таком запуске пауза в браузере не автоматическая. Мост принимает только HTTP(S), без локальных путей и произвольных команд.

`python3 browser/install.py --remove` удаляет регистрацию моста и установленные файлы дополнения. После редактирования общих файлов выполнить `python3 browser/package.py` и перезагрузить дополнение; файл `chromium.pub` определяет постоянный ID.

## Подпись Firefox для GitHub (для разработчика)

Из корня исходников запусти `./scripts/sign-firefox.sh` (Python 3, Node.js 20+ и npm). Введи [JWT issuer и JWT secret Mozilla](https://addons.mozilla.org/developers/addon/api/key/) в терминале. Ввод скрыт. Не отправляй ключи в чат и не сохраняй в Git. Можно также передать их через переменные окружения `WEB_EXT_API_KEY` и `WEB_EXT_API_SECRET`.

Скрипт проверит пакет и отправит его в Mozilla в режиме **unlisted** — для самостоятельного распространения, без публикации в каталоге. При одобрении скачанный `.xpi` появится в `target/firefox/`. Если проверка затянулась, посмотри статус в [кабинете разработчика](https://addons.mozilla.org/developers/addons/) до повторной отправки. Загрузи подписанный `.xpi` в GitHub Releases без перепаковки. Для новой отправки увеличь версию расширения в `browser/package.py`, не меняя ID.

Без API-ключей: `./scripts/sign-firefox.sh --build-only` создаст **неподписанный** ZIP для ручной [отправки в Mozilla](https://addons.mozilla.org/developers/addon/submit/distribution). Выбери самостоятельное распространение («On your own»). Пользователям нужен полученный от Mozilla `.xpi`, а не ZIP. В Firefox его можно открыть через `about:addons` → шестерёнка → «Установить дополнение из файла». Мост устанавливается отдельно через `./install.sh --browser`.
