# mbSCADA v1.25.0 — аудит горячих путей и эргономика UI

## RU

Релиз по итогам полного аудита кодовой базы v1.24: оптимизированы горячие пути
движка, симулятора и UI; интерфейс приведён к практикам промышленных
Modbus/SCADA-инструментов (ISA-101/HPHMI, ISA-18.2, WCAG 2.2, W3C APG grid,
Carbon/Fluent data-table guidelines).

### Горячие пути (Rust)

- **Hex-вывод без аллокации на байт.** `push_raw`/`hex_of` собирают строку
  через LUT-таблицу в буфер с заранее известной ёмкостью (`hex_bytes`) вместо
  `format!("{b:02X} ")` на каждый байт; то же в `mb-sim`.
- **Монотонные номера записей (`seq`)** у `RawFrame`, `CommEntry` и
  `SimLogEntry` (глобальные `AtomicU64`). Сырой монитор читает **только новое**:
  `Engine::raw_since(after)`, `Engine::log_errors_since(after)`; в
  `apps/mbscada/src-tauri/src/lib.rs` `MonHist` хранит курсоры `raw_cur`,
  `log_cur`, `sim_cur` и не пересобирает/дедуплицирует кольцо строковыми
  ключами/HashSet на каждом тике (раньше был полный `snapshot()` + `HashSet<String>`).
- **`conn_loop`**: конфигурация соединения и список опросов читаются один раз на
  цикл (раньше — глубокий клон `Poll`-ов каждые 3–15 мс); строки считаются
  **вне** `inner-lock` (замок держат только запись результата); `rules` хранится
  как `Arc<Vec<Rule>>`; гистерезис аварий — локально потоку соединения;
  ошибка опроса проставляется на месте без клонирования всех строк;
  пауза цикла — до ближайшего срока опроса (не дольше 50 мс), а не постоянные
  3/15 мс.
- **TCP**: `set_nodelay(true)` на RTU/ASCII-over-TCP транспортах и в
  slave-симуляторе; `serve_conn` симулятора переведён на блокирующий сокет с
  read-timeout 100 мс вместо nonblocking + `sleep(20ms)` — ушла лишняя задержка
  до 20 мс на запрос.

### Горячие пути UI (main.js)

- `refresh()` — single-flight (`REFRESHING`), каждый шаг в своём `try`;
  CSV-архив больше не в пути рендера (запись идёт асинхронно и не задерживает тик).
- `updateGridTick()`: при скрытой вкладке таблиц DOM/SVG не трогается
  (копятся только спарклайны); SVG тренда пишется только при изменении;
  имя строки обновляется в `span.nm`, а не `textContent` всей ячейки — полоска
  именованных бит больше не сносится каждые 300 мс; `sparklineSvgOnly`
  кэшируется.
- Панель аварий: сигнатура пересборки без живых `display/msg/quality`; значения
  существующих карточек обновляются точечно (`updateAlarmValues`) — узел, фокус
  и прокрутка переживают тик; карточки собраны в `AL.dom`.
- `liveMap()` кэшируется на снапшот; селекты-фильтры журнала/slave/monitor
  перестраиваются только по сигнатуре (`fillSelectOptions`) — открытый список
  больше не закрывается каждым тиком.
- `buildGrid`: плавающие таблицы мастера, осиротевшие в `#floatLayer` после
  перестройки, удаляются; `slaveTick` — защёлка `SLV.busy`, автогенерация
  слейва шлёт запись только когда вкладка видна; из `openWidgetModal` убран
  утекающий document-слушатель `Escape` (закрытие — централизованно в `kbEsc`).
- Клавиатура: навигация и выделение включают плавающие таблицы и slave-таблицы
  (`KB_ROW_SEL`/`KB_CARD_SEL`), `Ctrl+5` — вкладка «Сканер», `reportModal`
  закрывается по `Esc`, у иконочных кнопок есть `type="button"` и `aria-label`.

### Эргономика и дизайн-токены

- Тёмная тема: `--field-bg` — сплошной `#16191d`, `--line-strong` `#64707c`
  (рамки контролов ≥3:1 к панели, WCAG 1.4.11), `--focus` `#7fd4ff`,
  `--line`/`--row-line` разведены.
- Мигание аварийной строки: не прозрачностью всей строки (текст уходил ниже
  контраста), а фоновой подсветкой-пульсом + пульсом ячейки «Авария»; ячейка
  красится цветом уровня (`alv-hihi/lolo` — красный, `alv-hi/lo` — янтарный),
  согласованно с панелью аварий и бейджем.
- Цвет = важность, направление = текст/бейдж (ISA-18.2): `lolo` в красной
  группе (`--crit-fill`), `lo` — в янтарной (`--warn`); подпись `lolo` —
  «КРИТ»/«CRIT» (не совпадает с «НИЗ»).
- Квитированные аварии — без `opacity: 0.5` (контраст ниже AA): приглушённые
  цвета + потускневшая точка.
- Таблица: колонка «Значение» — по правому краю, `nowrap`, зебра строк.
- Вкладки — `<button role="tab" aria-selected>` внутри `role="tablist"`
  (W3C APG), глобальное кольцо `:focus-visible` (2px `--focus`), уважение
  `prefers-reduced-motion`, заголовок карточки с `ellipsis`, компактнее
  сайдбары и сетка карточек на 1366×768 (медиа-запрос ≤1440px).
- Тема Luna XP: затемнён светлый конец градиента топбара (белый текст ≥4.5:1),
  `--faint` `#6b6959`, `--warn` `#8f5a00`/`--warn-fg` `#ffffff`,
  `--info` `#005a9e`, `--focus` `#1f4f9c`.

### Локализация

- Добавлены/починены ключи: `rm-clear`, `trend-csv`, `trend-csv-title`,
  `act-edit`, `act-delete`, `act-add`, `w-on`, `w-off`; исправлены id с
  подчёркиванием (`sl-ro`, `sl-polls-center`); `kb-h-tabs` упоминает «Сканер»
  и `Ctrl+1…5`; подписи диапазонов тренда — по текущему языку.
- Новый тест `ui/i18n-usage.test.cjs`: все литеральные ключи `t()`/`tfmt()`/`data-i`
  из `main.js`/`index.html` есть в `ru.ftl`, id — в каноническом виде через дефис.

### Тесты

`node --test` — **32/32** (добавлен `i18n-usage.test.cjs`); `cargo test --workspace`
— см. CI; браузерный мок v1.24: 5 вкладок-кнопок с `aria-selected`, 4 карточки
аварий, бит-полоска переживает тик (3 чипа), опция фильтра — тот же узел через
тик, `liveMap()` кэширован, карточка аварии сохраняет фокус при смене значения,
плавающая таблица без сирот после перестройки, `Ctrl+5`, стрелки включают
плавающие строки, значение вправо/nowrap, `animation-name: rowPulse`, правила
`:focus-visible` и `prefers-reduced-motion` на месте.

## EN

Release from a full audit of the v1.24 codebase: hot paths of the engine, slave
simulator and UI optimised; the interface brought to industrial Modbus/SCADA
ergonomics (ISA-101/HPHMI, ISA-18.2, WCAG 2.2, W3C APG grid, Carbon/Fluent
data-table guidelines).

### Hot paths (Rust)

- **Allocation-free hex output**: `push_raw`/`hex_of` build the string with a
  LUT into a pre-sized buffer (`hex_bytes`) instead of `format!("{b:02X} ")` per
  byte; same in `mb-sim`.
- **Monotonic record ids (`seq`)** on `RawFrame`, `CommEntry`, `SimLogEntry`
  (global `AtomicU64`s). The raw monitor reads only new data:
  `Engine::raw_since(after)`, `Engine::log_errors_since(after)`; the app's
  `MonHist` keeps `raw_cur`/`log_cur`/`sim_cur` cursors instead of a full
  `snapshot()` + `HashSet<String>` dedup every tick.
- **`conn_loop`**: connection and poll config are read once per loop (a deep
  `Poll` clone every 3–15 ms before); rows are computed **outside** the inner
  lock; `rules` is an `Arc<Vec<Rule>>`; alarm hysteresis is per-connection
  thread; poll errors are set in place without cloning rows; the loop sleeps
  until the next due poll (capped at 50 ms) instead of 3/15 ms busy ticks.
- **TCP**: `set_nodelay(true)` on RTU/ASCII-over-TCP transports and the slave
  simulator; the simulator's `serve_conn` now uses a blocking socket with a
  100 ms read timeout instead of nonblocking + `sleep(20ms)` (removes up to
  20 ms of per-request latency).

### UI hot paths (main.js)

- `refresh()` is single-flight (`REFRESHING`), every step has its own `try`;
  CSV archive is off the render path (async, never delays the tick).
- `updateGridTick()` skips DOM/SVG while the tables tab is hidden (sparkline
  history still accumulates); spark SVG is rewritten only on change; the row
  name updates inside `span.nm` instead of the whole cell `textContent` — the
  named-bit strip is no longer wiped every 300 ms; `sparklineSvgOnly` cached.
- Alarm panel: rebuild signature excludes live `display/msg/quality`; values of
  existing cards are patched in place (`updateAlarmValues`) — node, focus and
  scroll survive the tick; cards are tracked in `AL.dom`.
- `liveMap()` cached per snapshot; journal/slave/monitor filter selects rebuild
  only on signature change (`fillSelectOptions`) — an open dropdown is no
  longer closed by every tick.
- `buildGrid` removes master floating tables orphaned in `#floatLayer`;
  `slaveTick` has an `SLV.busy` latch and auto-generation writes only while the
  slave tab is visible; a leaking `Escape` document listener was removed from
  `openWidgetModal` (all closing is centralised in `kbEsc`).
- Keyboard: navigation/selection include floating and slave tables
  (`KB_ROW_SEL`/`KB_CARD_SEL`), `Ctrl+5` opens the Scanner tab, `reportModal`
  closes on `Esc`, icon-only buttons get `type="button"` and `aria-label`.

### Ergonomics & design tokens

- Dark theme: solid `--field-bg` `#16191d`, `--line-strong` `#64707c` (control
  borders ≥3:1, WCAG 1.4.11), `--focus` `#7fd4ff`, `--line`/`--row-line` split.
- Alarm row blink is a background pulse + alarm-cell pulse instead of whole-row
  opacity (text dropped below AA); the alarm cell is coloured by level
  (`alv-hihi/lolo` red, `alv-hi/lo` amber) in agreement with the alarm panel.
- Colour = severity, direction = text/badge (ISA-18.2): `lolo` joins the red
  group (`--crit-fill`), `lo` the amber one (`--warn`); `lolo` label reads
  «КРИТ»/«CRIT» (no longer the same as «НИЗ»).
- Acknowledged alarms no longer use `opacity: 0.5` (fails AA): muted colours and
  a dimmed dot instead.
- Table: Value column right-aligned and `nowrap`, row zebra.
- Tabs are `<button role="tab" aria-selected>` in `role="tablist"` (W3C APG);
  global `:focus-visible` ring (2px `--focus`), `prefers-reduced-motion`
  respected, card title with `ellipsis`, tighter sidebars/grid at 1366×768
  (media query ≤1440 px).
- Luna XP theme: darker light end of the topbar gradient (white text ≥4.5:1),
  `--faint` `#6b6959`, `--warn` `#8f5a00`/`--warn-fg` `#ffffff`, `--info`
  `#005a9e`, `--focus` `#1f4f9c`.

### Localisation

- Added/fixed keys: `rm-clear`, `trend-csv`, `trend-csv-title`, `act-edit`,
  `act-delete`, `act-add`, `w-on`, `w-off`; underscore ids fixed (`sl-ro`,
  `sl-polls-center`); `kb-h-tabs` mentions Scanner and `Ctrl+1…5`; trend range
  labels follow the current language.
- New test `ui/i18n-usage.test.cjs`: every literal `t()`/`tfmt()`/`data-i` key in
  `main.js`/`index.html` exists in `ru.ftl` and ids use canonical dashes.

### Tests

`node --test` — **32/32** (added `i18n-usage.test.cjs`); `cargo test --workspace`
— see CI; browser mock of v1.24: five button tabs with `aria-selected`, 4 alarm
cards, bit strip survives the tick (3 chips), filter option is the same node
after a tick, `liveMap()` cached, alarm card keeps focus while its value
changes, floated table has no orphans after a rebuild, `Ctrl+5`, arrows include
floated rows, value right-aligned/nowrap, `animation-name: rowPulse`,
`:focus-visible` and `prefers-reduced-motion` rules present.
