# mbSCADA v1.11.0

## RU

Всё из отзыва тестировщика v1.10.0.

### Added

- **Тренд по архиву (модалка)** — двойной клик по строке таблицы или клик по спарклайну открывают историю значения из дискового архива: диапазоны 5 мин / 1 час / смена, авто-прореживание до 600 точек, статистика min/max/avg/текущ., экспорт в CSV.
- **Монитор сырых кадров slave-симулятора** — во вкладке slave появилась панель «Монитор обмена»: каждый кадр запроса (`RX`) и ответа (`TX`) с кодом функции и Slave ID (`FC3 U1`), exception-ответы («exc 02») и молчание неизвестного unit'а видны явно; фильтры по функции и устройству. Раньше журнал обмена писал только master-сторону.
- **Таблицы на каждый Slave ID** — slave-симулятор теперь выглядит как вкладка «Таблицы»: одна карточка-таблица на каждое устройство банка (Slave 1, Slave 2, …), правка значения пишет в своё устройство. На физической COM-линии — одна таблица.
- **Подписи и цвета строк прямо в таблице** — двойной клик по имени строки переименовывает её (сохраняется в проект и попадает в .mbp при экспорте); ПКМ по имени открывает меню «имя + цвет строки» с палитрой и своим цветом. Динамические правила раскраски по-прежнему сильнее статики.
- **Перемещаемые таблицы** — порядок таблиц меняется перетаскиванием за шапку (сохраняется в проекте); кнопка в шапке отстёгивает таблицу в плавающее окно поверх интерфейса (позиция сохраняется по рабочей станции, как у окна параметров).

### Fixed

- **Slave-симулятор с единственным COM-портом не запускался**: порт визуально выбирался, но не запоминался (программный автоселект не порождал событие change) — «Запустить» требовал выбрать порт. Теперь селект — источник истины.

### Тесты

26 UI node-тестов, 21 тест mb-sim (+2 новых на монитор), 163 суммарно; UI проверен в браузере с моком Tauri.

---

# mbSCADA v1.11.0 (EN)

Everything from the v1.10.0 tester's feedback.

### Added

- **Trend from the archive (modal)** — double-click a table row or click its sparkline to open the value's history from the on-disk archive: 5 min / 1 h / 8 h shift ranges, auto-decimation to 600 points, min/max/avg/last stats, CSV export.
- **Raw frame monitor for the slave simulator** — the slave tab now has an «Raw exchange monitor» panel: every request (`RX`) and response (`TX`) frame with function code and Slave ID (`FC3 U1`), exception replies («exc 02») and silence for unknown unit IDs are visible; filters by function and unit. Previously the comm log covered the master side only.
- **One table per Slave ID** — the slave simulator now looks like the «Tables» tab: one card-table per bank device (Slave 1, Slave 2, …); editing a value writes to that device. A physical COM line serves one table.
- **Row labels and colours right in the table** — double-click a row name to rename it (stored in the project, exported into .mbp); right-click opens a «label + colour» menu with a palette and custom colour. Dynamic colour rules still take precedence over static styling.
- **Movable tables** — reorder tables by dragging their header (persisted in the project); a header button detaches a table into a floating window over the UI (position remembered per workstation, like the watch window).

### Fixed

- **Slave simulator with a single COM port wouldn't start**: the port looked selected but was never stored (programmatic auto-select does not fire change) — «Start» kept asking to pick a port. The select is now the source of truth.

### Tests

26 UI node tests, 21 mb-sim tests (+2 new for the monitor), 163 total; UI verified in a browser with a Tauri mock.
