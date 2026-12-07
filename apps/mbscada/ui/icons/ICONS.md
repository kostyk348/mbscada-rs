# Иконки интерфейса

Источник: **[Tabler Icons](https://github.com/tabler/tabler-icons)**, outline,
версия **3.34.1**, лицензия **MIT** (см. `LICENSE-TABLER.txt`). Файлы —
исходники, скачанные из npm-пакета `@tabler/icons` без изменений.

Спрайт для приложения — производный артефакт: `scripts/gen_sprite.py`
оборачивает каждый файл в `<symbol>` и вставляет блок между маркерами
`ICONS:BEGIN / ICONS:END` в `apps/mbscada/ui/index.html` (инлайн, без
сетевых запросов — приложение работает оффлайн).

Обновление набора: скачать нужные `icons/outline/<name>.svg` сюда
(или заменить версию), дополнить `MAP` в `scripts/gen_sprite.py`,
запустить `python3 scripts/gen_sprite.py`.

| Файл | id в спрайте | Где используется |
| --- | --- | --- |
| player-play | `i-play` | Старт, «Запустить slave», демо-проект |
| player-stop | `i-stop` | Стоп, «Остановить», CSV-стоп |
| table | `i-table` | кнопка CSV |
| compass | `i-compass` | «Обучение» (тур) |
| eye | `i-eye` | «Параметры», окно Watch |
| refresh | `i-refresh` | «Порты», «Обновить» (COM) |
| plug-connected | `i-plug` | «Проверить связь» |
| folder-open | `i-folder` | «Открыть» |
| file-plus | `i-import` | «Импорт файлов…» |
| folder-plus | `i-import-folder` | «Импорт папки…» |
| device-floppy | `i-save` | «Сохранить» |
| plus | `i-plus` | «Добавить элемент», «добавить параметр» |
| pencil | `i-edit` | правка элементов списков |
| x | `i-x` | удаление элементов списков, закрытие окон |
| alert-triangle | `i-warn` | флаг аварии в таблице, ошибки вычисляемых тэгов |
| volume | `i-sound` | звук аварий включён |
| volume-off | `i-mute` | звук аварий выключен |
| rotate | `i-reset` | сброс min/max в окне параметров |
