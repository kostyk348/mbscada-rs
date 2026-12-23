# mbSCADA v1.28.0 — описания регистров из `.mbmap` и браузер карты

## RU

Расширение интеграции с `.mbmap` (mbmap-library v2): mbSCADA больше не теряет
описания регистров, частей и метаданные карты, а читает их прямо в интерфейсе —
из живой таблицы, окна записи, отчётов и отдельного браузера карты регистров.

### Парсер и модель (Rust)

- **Полные описания регистров**: `description`, `comment`, `firmware_min` /
  `firmware_max`, а также `parts[].description`, `type`, `length`, `bit`, `bits`
  и `enum` (именованная таблица или inline-объект) сохраняются в
  `Connection.mbmap.registers` (`MbmapRegisterDoc`).
- **Метаданные карты верхнего уровня**: `description`, `notes`,
  `vendor_website`, `revision`, `revised`, `firmware`, `source` — в `MbmapMeta`
  и в результате разбора `MbmapPolls`.
- **Все регистры, включая пропущенные**: для каждого элемента `registers[]`
  сохраняется документ; ставший опросом/строкой/подписью бита получает
  `imported=true`, пропущенный — `imported=false` и `skip_reason` (причина
  пропуска из парсера). Пропущенные видны в браузере карты с бейджем «пропущен».
- **BOM**: ведущий UTF-8 BOM перед `serde_json::from_str` срезается — файлы
  mbmap, сохранённые некоторыми редакторами с BOM, импортируются.
- **Адреса**: `raw_address` — адрес как в файле (число, десятичная или `0x`-строка),
  `address` — протокольный 0-based адрес после поправки `address_base`.
- **Обратная совместимость**: все новые поля `#[serde(default)]` (и
  `skip_serializing_if` для пустых), старые сохранённые проекты открываются без
  миграции; существующие опросы, подписи, enum'ы, sentinel'ы, пределы записи,
  эталоны и роли не изменились.

### UI/UX чтения описаний

- **Браузер карты регистров** (`#mapModal`): кнопка «Карта» у соединения с
  `.mbmap` (рядом с ✓/ID) и в шапке карточки опроса. Внутри:
  - шапка-паспорт карты: производитель/модель/модели, ревизия и дата правки,
    прошивка и диапазон, сайт, источник, идентификация (FC + число полей),
    описание и заметки;
  - поиск по имени, описанию, комментарию, группе, частям, значениям и адресу
    (регистронезависимо, `ё`→`е`), фильтры по группе, области и доступу (R/W/RW);
  - регистры сгруппированы (липкие заголовки групп), карточка показывает
    адрес (в файле → протокол), область/FC, тип, доступ, единицы, масштаб/смещение,
    пределы записи, роль, описание, комментарий, части с описаниями и enum'ами,
    список значений enum и бейдж «пропущен» с причиной;
  - счётчик «показано N из M» и «не импортировано: K», пустые состояния «в карте нет
    регистров» и «ничего не найдено», закрытие крестиком, кнопкой, Esc и кликом
    по фону; фокус на поиске при открытии; доступные подписи и `role=dialog`;
  - фон/цвета/рамки на CSS-переменных темы, `:focus-visible`, прокрутка списка.
- **Живые таблицы**: у строки с документом карты в подсказке (`.title`) —
  описание и комментарий регистра; в ячейке имени появляется маленькая
  фокусируемая кнопка `ⓘ`, открывающая карту на этом регистре. Клик/Enter/Space
  по `ⓘ` не запускают запись значения, переименование, тренд и контекстное меню
  (`stopPropagation`); навигация по строкам и записи работают как раньше.
- **Окно записи значения** (`openValueModal`): если для регистра есть документ
  карты, над полем показывается блок с доступом, единицами, пределами записи
  (если заданы) и описанием/комментарием; enum/sentinel/проверка пределов
  сохранены.
- **Отчёты «Проверить карту» / «Паспорт устройства»**: компактная шапка
  метаданных карты и, где удалось сопоставить строку отчёта с регистром карты,
  его описание/комментарий; общий вид отчёта без карты не изменился.
- **Локализация**: 67 новых ключей во всех четырёх локалях (`ru`, `en`, `es`,
  `pt`), идентификаторы через дефис, плейсхолдеры согласованы; тест
  `i18n-usage` проходит.
- **Новый модуль** `apps/mbscada/ui/mbmap.js` (dual browser/node, без DOM и
  Tauri): нормализация старых/новых карт, поиск документов по протокольному
  адресу (с учётом многорегистровых значений) и имени, сборка читаемого текста
  и подсказок, поиск/фильтры/группировка/сводка; 12 новых node-тестов
  (`mbmap.test.cjs`), включая старые проекты без новых полей.

### Тесты

- `cargo test -p mb-engine -p mb-mcp -p mb-sim`: **156 passed, 0 failed**
  (mb-engine lib 102 — из них 6 новых тестов `.mbmap`-описаний, `engine_it` 17,
  `loopback` 3, doctest 1; `mb-mcp` 7; `mb-sim` 26).
- `cargo test --workspace --exclude mbscada`: **225 passed, 0 failed** (все крейты workspace, включая `mb-opc`, `mb-mqtt`, `mb-wasm`).
- `cargo check -p mb-engine --no-default-features` (wasm-сборка) — чисто.
- `node --test apps/mbscada/ui/*.test.cjs`: **59 tests, 59 pass** (47 прежних +
  12 новых mbmap/static/i18n).
- `cargo check -p mbscada` (Tauri) — см. примечание ниже: выполнена после
  слияния веток перед тегом.

### Ограничения

- Описания приходят только из импортированной карты `.mbmap`: в проектах,
  импортированных до v1.28.0, полей `description`/`comment`/`registers` нет до
  повторного импорта карты (старые проекты при этом открываются и работают).
- В самом приложении нельзя редактировать описания/заметки карты — mbSCADA
  только читает `.mbmap` (источник правды остаётся файл карты).
- Сопоставление строки отчёта «Проверить карту» с документом карты —
  эвристика: точное имя, затем адрес, разобранный из поля `at`; при неоднозначности
  (общий word/bit-адрес) берётся первый импортированный документ.
- Описания сохраняются в файле проекта внутри `Connection.mbmap` (метрáж:
  одна запись на каждый элемент `registers[]`), это увеличивает размер
  `.json`-проекта для больших карт.

## EN

Extending the `.mbmap` (mbmap-library v2) integration: mbSCADA no longer drops
register descriptions, part descriptions or map metadata and exposes them in
the UI — live tables, the write dialog, the map check report and a dedicated
register-map browser.

### Parser and model (Rust)

- **Full register descriptions**: `description`, `comment`, `firmware_min` /
  `firmware_max`, plus `parts[].description`, `type`, `length`, `bit`, `bits`
  and `enum` (named table or inline object) are stored in
  `Connection.mbmap.registers` (`MbmapRegisterDoc`).
- **Top-level map metadata**: `description`, `notes`, `vendor_website`,
  `revision`, `revised`, `firmware`, `source` on `MbmapMeta` and `MbmapPolls`.
- **Every register, including skipped ones**: each `registers[]` element gets a
  doc; registers that became polls/rows/bit names carry `imported=true`, skipped
  ones carry `imported=false` and the parser's `skip_reason`. The map browser
  shows them with a “skipped” badge.
- **BOM**: a leading UTF-8 BOM is stripped before `serde_json::from_str`.
- **Addresses**: `raw_address` is the file address (number, decimal or `0x`
  string), `address` is the 0-based protocol address after `address_base`.
- **Backward compatible**: new fields are `#[serde(default)]` (empty/None
  skipped), old saved projects open without migration; existing polls, labels,
  enums, sentinels, write limits, references and roles are unchanged.

### UI/UX for reading descriptions

- **Register-map browser** (`#mapModal`): a “Map” button on every connection
  with `.mbmap` (next to ✓/ID) and in the poll card header. It shows a map
  passport header (vendor/model/models, revision/revised, firmware/range,
  website, source, identify FC + field count, description, notes), search over
  name/description/comment/group/parts/enums/address (case-insensitive, `ё`→`е`),
  group/area/access filters, sticky group headers, full register cards (file →
  protocol address, area/FC, type, access, unit, scale/offset, write limits,
  role, description, comment, parts with descriptions/enums, enum value list,
  skipped badge + reason), shown/total and not-imported counters, empty/no-result
  states, close by ×, button, Esc or backdrop; focus lands in search; dialog
  roles and accessible labels; theme-variable CSS with `:focus-visible`.
- **Live tables**: rows with a map doc get description/comment in their tooltip
  and a small focusable `ⓘ` button in the name cell that opens the map at that
  register. Click/Enter/Space on `ⓘ` does not trigger row write, rename, trend
  or the context menu (`stopPropagation`); keyboard navigation and writes work
  as before.
- **Write modal** (`openValueModal`): when a map doc matches, a block shows
  access, unit, write limits and description/comment above the input; enum /
  sentinel / limit validation is unchanged.
- **“Check map” / “Device passport” reports**: compact map metadata header and
  per-row description/comment where the row matches a map doc; generic report
  rendering without a map is unchanged.
- **Localization**: 67 new keys in all four locales (`ru`, `en`, `es`, `pt`),
  hyphenated ids, matching placeholders; the `i18n-usage` test passes.
- **New module** `apps/mbscada/ui/mbmap.js` (dual browser/node, no DOM/Tauri):
  old/new map normalization, lookup by protocol address (multi-register spans
  included) and name, readable text/tooltip builders, search/filters/grouping/
  summary; 12 new node tests (`mbmap.test.cjs`) incl. old projects without new
  fields.

### Tests

- `cargo test -p mb-engine -p mb-mcp -p mb-sim`: **156 passed, 0 failed**
  (mb-engine lib 102 — 6 new mbmap description tests, `engine_it` 17, `loopback`
  3, doctest 1; `mb-mcp` 7; `mb-sim` 26).
- `cargo test --workspace --exclude mbscada`: **225 passed, 0 failed** (all workspace crates, incl. `mb-opc`, `mb-mqtt`, `mb-wasm`).
- `cargo check -p mb-engine --no-default-features` (wasm build) — clean.
- `node --test apps/mbscada/ui/*.test.cjs`: **59 tests, 59 pass** (47 previous +
  12 new mbmap/static/i18n).
- `cargo check -p mbscada` (Tauri) — run after branch merge, before tagging.

### Limitations

- Descriptions exist only for connections imported from `.mbmap`: projects
  imported before v1.28.0 lack `description`/`comment`/`registers` until the map
  is re-imported (old projects still open and work).
- Map descriptions/notes cannot be edited inside the app — mbSCADA is a reader;
  the `.mbmap` file remains the source of truth.
- Matching report rows to map docs is heuristic (exact name, then address parsed
  from `at`); shared word/bit addresses resolve to the first imported doc.
- Descriptions are stored in the project file under `Connection.mbmap` (one
  record per `registers[]` element), growing the JSON project for large maps.
