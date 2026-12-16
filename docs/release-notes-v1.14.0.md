# mbSCADA v1.14.0

## RU

### Новое

- **Полноценное управление с клавиатуры.**
  - `Ctrl+1…4` — переключение вкладок (Таблицы, Схема, Slave, Монитор).
  - `F5` — старт / стоп опроса; `Ctrl+S` — сохранить проект; `Ctrl+O` — открыть;
    `Ctrl+K` — квитировать все аварии; `F1` или `?` — справка по клавишам
    (кнопка «?» в баре вкладок).
  - Вкладка «Таблицы запросов Modbus-master»: `↑ ↓ PgUp PgDn Home End` — выбор
    строки (рамка фокуса, автопрокрутка), `← →` — соседняя таблица, `Enter` —
    окно записи значения для выбранной строки, `Esc` — закрыть любое окно/меню.
    Выделение строки сохраняется при перестройке таблиц.
  - Карточки аварий в правой панели доступны по `Tab`: `Enter` — переход к
    строке, `Space` — квитировать.
- **Все одновременные аварии в панели.** Если у одного регистра сработало сразу
  несколько порогов (например, значение выше `hihi` — активны и `hihi`, и `hi`),
  панель аварий справа показывает каждую аварию отдельной карточкой со своим
  временем и квитированием. Движок отдаёт все сработавшие пороги строки в новом
  поле `RowView.alarms` (с гистерезисом по подтверждённому уровню), а
  `alarm_level`/`alarm_msg` по-прежнему самые важные — ими мигает и подсвечивается
  только строка таблицы. Звук — один сигнал на тик, даже если порогов несколько.

### Тесты

`node --test` 26/26; `cargo test -p mb-engine` 62+12+3 (+1 тест `active_levels_reports_all_violated_thresholds`);
`cargo check -p mbscada -p mb-opc` чисто; UI-прогон в браузерном моке: панель
показывает 4 карточки при 3 строках с авариями (hihi+hi одной строкой), в таблице
строка 0 показывает только «Перегрев HIHI» и мигает, строка `lo` не мигает;
стрелки/Home/End/←→/Enter/Esc, Ctrl+1…4, F1, Ctrl+K, F5, Ctrl+S/O, Space/Enter на
карточках аварий — всё работает.

### Ограничения

- Навигация стрелками работает во вкладке «Таблицы»; на схеме и в мониторе —
  обычный `Tab` по элементам.
- Горячие клавиши не перехватываются, пока фокус в поле ввода (кроме Esc и
  Ctrl-шорткатов).

---

# mbSCADA v1.14.0 (EN)

### Added

- **Full keyboard control.**
  - `Ctrl+1…4` — switch tabs (Tables, Mimic, Slave, Monitor).
  - `F5` — start / stop polling; `Ctrl+S` — save project; `Ctrl+O` — open;
    `Ctrl+K` — acknowledge all alarms; `F1` or `?` — shortcut help (also the "?"
    button in the tab bar).
  - Tables tab: `↑ ↓ PgUp PgDn Home End` select a row (focus ring, auto-scroll),
    `← →` jump to the neighbouring table, `Enter` opens the write modal for the
    selected row, `Esc` closes any window/menu. Selection survives table rebuilds.
  - Alarm cards in the right panel are reachable with `Tab`: `Enter` — jump to the
    row, `Space` — acknowledge.
- **All simultaneous alarms in the panel.** When several thresholds of one
  register fire at once (e.g. the value is above `hihi` — both `hihi` and `hi`
  are active), the alarm panel lists each as its own card with its own timestamp
  and acknowledge button. The engine exposes every fired threshold per row in the
  new `RowView.alarms` field (with hysteresis against the confirmed level), while
  `alarm_level`/`alarm_msg` stay the most important ones — only the table row
  blinks and is highlighted by them. One beep per tick even with several hits.

### Tests

`node --test` 26/26; `cargo test -p mb-engine` 62+12+3 (+1 test);
`cargo check -p mbscada -p mb-opc` clean; browser-mock UI run: the panel shows 4
cards for 3 alarmed rows (hihi+hi on one row), the table row shows only
"HIGH-HIGH" and blinks while the `lo` row does not blink; arrows/Home/End/←→/
Enter/Esc, Ctrl+1…4, F1, Ctrl+K, F5, Ctrl+S/O, Space/Enter on alarm cards work.

### Limitations

- Arrow navigation covers the Tables tab; Mimic and Monitor use regular `Tab`
  through their elements.
- Hotkeys do not fire while focus is in an input (except Esc and Ctrl shortcuts).
