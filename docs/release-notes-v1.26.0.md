# mbSCADA v1.26.0 — демо-проект и обучение переписаны, «Устройства на шине» по эргономике

## RU

Релиз после отзыва «демо-проект из обучения сломан» и «добавление слейвов всё ещё не очень
органичное». Демо переписано на единую спецификацию, тур починен по аудиту, панель устройств
на шине переработана (массовое добавление, шаблоны, дублирование, валидация без молчаливых
потерь, кнопка «Применить»).

### Демо-проект и тур

- **Один источник правды — `ui/demo-spec.js` (`DemoSpec`)**: описание мастера, правил,
  вычисляемого тэга, схемы и slave-симулятора в одном месте. Адресация сходится: мастер читает
  holding 0×8, slave отвечает диапазоном 0×8 RW (check_area в mb-sim требует, чтобы запрос
  целиком лёг в один диапазон), генератор синуса пишет 0..6, SP уставка (7) остаётся свободной
  под слайдер.
- **Причина «сломанного демо»**: раньше мастер читал 0×24, а у slave был дефолтный диапазон 0×16 —
  каждый опрос получал exception 02, и слайдер писал в адрес 20 мимо RW-диапазона. Теперь
  согласованность проверяется тестом `ui/demo.test.cjs` (покрытие диапазоном, writable,
  все адреса правил/виджетов внутри опроса, контраст цветов правил ≥ 4.5:1 по WCAG AA).
- **`demoProject()` переписан**: порядок «остановить старое → заменить проект целиком →
  поднять slave → старт опроса → схема»; `cfg.slave`, `cfg.polls`, правила, схема и служебные
  поля (`dispMode`, `rowDisp`, `rowStyles`, `bitNames`, плавающие таблицы) заменяются целиком,
  без утечек прошлого проекта. Single-flight от двойного клика. Если slave не поднялся —
  честное сообщение об ошибке, без переключения на схему. Туром демо не управляет: шлёт
  событие `mbscada:demo-done`, тур сам переходит на финальный шаг один раз. Подтверждение
  замены учитывает и правила/схему.
- **Автогенерация slave на скрытой вкладке** (регрессия v1.25): `slaveGen()` снова вызывается
  при `SLV.running`, независимо от активной вкладки — в демо значения опять живые на схеме.
- **Тур починен**:
  - шаги сами раскрывают нужные `<details>` (`#detPoll`, форма правила) и прокручивают цель
    в видимую область (`tourEnsureVisible`);
  - условия `adv()` фиксируются на входе в шаг (`advBase`) — «Назад» не выбрасывает вперёд, а
    на готовом проекте тур не пролетает шаги сам; для уже выполненных шагов бейдж
    «✓ уже выполнено»;
  - подсветка работает и для кнопок верхней панели («Старт»), рамка-вырез затемняет всё
    **вне** цели (`box-shadow: 100vmax`), тур выше плавающих окон и меню (z-index 80–82);
  - `Esc` закрывает тур, стрелки ←/→ листают шаги, фокус переносится на карточку и
    возвращается на «Обучение»; ARIA `role=dialog`, `aria-live`;
  - авто-оверлей при первом запуске убран — вместо него пустой проект показывает
    стартовый экран «С чего начать» с кнопками **«🚀 Демо-проект»** и **«🎓 Пройти обучение»**.
- **CSS-мигание**: `rowPulse` — затемняющая `inset box-shadow` на ячейках (не перекрывает
  inline-фон правила), ключи `blinker` заменены на `blinkSoft`/`widgetPulse` (вернулся пульс
  виджетов, окна параметров и спарклайна), `prefers-reduced-motion` накрывает виджеты и
  переходы рамки тура.

### «Устройства на шине» (Slave-симулятор)

- **`+ Устройство` по шаблону**: «Здоровый / Молчащий / Exception 02 / Медленный 500 мс»,
  размер наследуется у последнего устройства; по галочке «создавать опрос 03 Holding 0×16»
  сразу появляется таблица-опрос; фокус — в ID новой строки.
- **Массовое добавление**: поле «Диапазон ID» (`1-8, 10`) + «Добавить диапазон» — отчёт
  «добавлено N · занятые ID пропущены: … · достигнут лимит 64».
- **Дублирование строки** (⧉): копия устройства с первым свободным (или +1) ID и копия его
  опросов.
- **Без молчаливых потерь**: дубль ID при правке — ошибка «ID N уже занят», поле
  возвращается к валидному значению (`aria-invalid`); `0` — валидный ID (broadcast);
  диапазоны size/delay проверяются без тихого clamp; старые проекты с дублями разводятся на
  свободные ID без потери строк. `Esc` в поле отменяет правку.
- **Переименование ID переносит опросы**, удаление устройства удаляет и его опросы
  (с inline-подтверждением «Удалить ID N и его опросы (k)?» — в самой строке, без браузерного
  confirm).
- **Колонка «Опросов»**: счётчик с кнопкой → открывает «Опросы слейва» с предвыбранным
  устройством; для устройства без опросов — «0 — вся область» с пояснением.
- **Запущенный slave**: правки не теряются молча — в полосе появляется
  «⚠ изменения не применены» и кнопка **«Применить»** (перезапуск slave с новым конфигом).
- **Форма опроса**: Slave ID — селект только из устройств на шине (без опросов-сирот), проверка
  «выходит за адресное пространство» и «пересекается с…», ошибки — в форме, форма не
  закрывается после сохранения (удобно добавлять несколько подряд).
- **Тесты**: `slave-utils.test.cjs` (+5 тестов: `parseUnitSpec`, `nextFreeUnitId`, шаблоны,
  валидация полей, перенос/удаление опросов), `tour.test.cjs` (цели шагов, порядок запуска
  демо, CSS-анимации и keyframes), `demo.test.cjs`; CI-джоба `ui` гоняет теперь все `*.test.cjs`.

### Тесты

`node --test` — **47/47**; `cargo check -p mbscada -p mb-opc` — чисто. Браузерный мок:
пустой проект → «Демо-проект» → вкладка «Схема», опрос 0×8 (8 строк), slave 0×8 RW,
генератор 0..7, 6 правил, ΔT, 7 виджетов, без тур-модалки; тур: шаги, `details` открыты,
вырез на кнопке «Старт», `Esc`; панель устройств: добавление/массовое/дубль/переименование с
переносом опросов/удаление с подтверждением/валидация/баннер «Применить»; форма опроса:
селект unit, ошибки границ и пересечения, форма остаётся открытой.

## EN

Release after the feedback «the demo project from the tour is broken» and «adding slaves is
still not ergonomic enough». The demo was rewritten around a single spec, the tour fixed per
the audit, and the bus devices panel reworked (bulk add, templates, duplicate, validation
without silent data loss, an Apply button).

### Demo project and tour

- **Single source of truth — `ui/demo-spec.js` (`DemoSpec`)**: master poll, rules, computed tag,
  mimic and slave simulator in one place. Addressing lines up: the master reads holding 0×8, the
  slave answers range 0×8 RW (mb-sim `check_area` requires the whole request inside one range),
  the sine generator writes 0..6, and the SP setpoint (7) stays free for the slider.
- **Root cause of the «broken demo»**: the master used to read 0×24 while the slave had a default
  0×16 range — every poll got exception 02 and the slider wrote to address 20 outside RW. Now
  consistency is enforced by `ui/demo.test.cjs` (range coverage, writable, all rule/widget
  addresses inside the poll, rule colour contrast ≥ 4.5:1 per WCAG AA).
- **`demoProject()` rewritten**: «stop old → replace the project entirely → start the slave →
  start polling → mimic»; `cfg.slave`, `cfg.polls`, rules, mimic and service fields (`dispMode`,
  `rowDisp`, `rowStyles`, `bitNames`, floats) are replaced wholesale, no leftovers from the
  previous project. Single-flight against double clicks. If the slave fails to start, an honest
  error is shown without switching to the mimic. The demo does not drive the tour: it fires
  `mbscada:demo-done` and the tour jumps to the final step once. The replace confirmation also
  accounts for rules/mimic.
- **Slave auto-generation on a hidden tab** (v1.25 regression): `slaveGen()` runs again whenever
  `SLV.running`, whatever tab is active — demo values are live on the mimic again.
- **Tour fixed**:
  - steps open the needed `<details>` (`#detPoll`, rule form) and scroll the target into view
    (`tourEnsureVisible`);
  - `adv()` conditions are snapshotted on step entry (`advBase`) — «Back» no longer jumps
    forward and a ready project no longer makes the tour fly through steps; already-done steps
    get an «✓ already done» badge;
  - the highlight works for topbar buttons («Start»), the cutout dims everything **outside** the
    target (`box-shadow: 100vmax`), and the tour sits above floats and menus (z-index 80–82);
  - `Esc` closes the tour, ←/→ navigate, focus goes to the card and returns to «Tour»; ARIA
    `role=dialog`, `aria-live`;
  - the auto overlay on first launch is gone — an empty project now shows a «Where to start»
    screen with **«🚀 Demo project»** and **«🎓 Take the tour»** buttons.
- **CSS blink**: `rowPulse` is a darkening `inset box-shadow` on cells (does not override inline
  rule backgrounds); `blinker` keys replaced with `blinkSoft`/`widgetPulse` (widget, watch window
  and sparkline pulses are back), `prefers-reduced-motion` covers widgets and tour-hole
  transitions.

### «Devices on the bus» (Slave simulator)

- **`+ Device` by template**: «Healthy / Silent / Exception 02 / Slow 500 ms»; the size is
  inherited from the last device; with the «create a poll 03 Holding 0×16» checkbox on, a poll
  table appears at once; focus lands in the new row's ID.
- **Bulk add**: «ID range» field (`1-8, 10`) + «Add range» — report «added N · busy IDs skipped:
  … · limit 64 reached».
- **Duplicate row** (⧉): a copy of the device with the first free (or +1) ID and copies of its
  polls.
- **No silent loss**: a duplicate ID on edit is an error «ID N is already in use» and the field
  reverts to the valid value (`aria-invalid`); `0` is a valid ID (broadcast); size/delay are
  validated without silent clamping; legacy projects with duplicate IDs are spread onto free IDs
  without losing rows. `Esc` in a field cancels the edit.
- **Renaming an ID moves its polls**; deleting a device removes its polls too (with an inline
  «Delete ID N and its polls (k)?» confirm in the row, no browser confirm).
- **«Polls» column**: count with a button → opens «Slave polls» with the device preselected; a
  device without polls shows «0 — full area» with an explanation.
- **Running slave**: edits are not lost silently — the bar shows «⚠ changes not applied» and an
  **«Apply»** button (restarts the slave with the new config).
- **Poll form**: Slave ID is a select of bus devices only (no orphan polls); bounds («beyond the
  device address space») and overlap («overlaps …») checks; errors are shown in the form and the
  form stays open after saving for quick multi-add.
- **Tests**: `slave-utils.test.cjs` (+5 tests), `tour.test.cjs` (step targets, demo start order,
  CSS animations/keyframes), `demo.test.cjs`; the CI `ui` job now runs all `*.test.cjs`.

### Tests

`node --test` — **47/47**; `cargo check -p mbscada -p mb-opc` — clean. Browser mock: empty project
→ «Demo project» → Mimic tab, poll 0×8 (8 rows), slave 0×8 RW, generator 0..7, 6 rules, ΔT,
7 widgets, no tour modal; tour: steps, `details` opened, cutout on the Start button, `Esc`;
devices panel: add/bulk/duplicate/rename with poll move/delete with confirm/validation/Apply
banner; poll form: unit select, bounds and overlap errors, the form stays open.
