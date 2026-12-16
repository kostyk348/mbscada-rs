# mbSCADA v1.13.0

## RU

Релиз по отзыву `mbSCADA_x64_portable_развитие_функционала_v0_1.pdf` — все шесть пунктов.

### Новое

- **«Таблицы запросов Modbus-master»** — вкладка с таблицами переименована, чтобы не
  путать её с таблицами устройств в slave-симуляторе.
- **Порядок таблиц и два режима плавающего окна**: у каждого опроса в списке слева
  появились кнопки ▲▼ (и то же самое делает перетаскивание за шапку таблицы) — порядок
  в списке и на вкладке теперь один и тот же. Отстыкованная таблица переключается кнопкой
  ⧉: «поверх всего приложения» или «в пределах вкладки» (не выходит за её границы и
  скрывается вместе с ней).
- **Slave-симулятор: устройства на шине как таблицы**. Вместо строки «Slave ID 1,2,3» —
  таблица «Устройства на шине»: у каждого устройства свой `ID`, свой диапазон адресов
  `0..N−1`, **задержка ответа (мс)** и **error simulator** (норма / не отвечать /
  исключение 02). На одну линию RS-485 теперь можно повесить несколько устройств
  (раньше COM-линия обслуживала только одно).
- **Сырой монитор** — отдельная вкладка: всё, что летает по портам, — кадры мастера и
  slave-симулятора в одной ленте, с фильтрами по функции, устройству, начальному
  регистру и источнику. Мусор линии (байты до сброса по тишине) тоже виден hex-строкой.
  Галочка «поверх всего» оставляет вкладку плавающей поверх остальных.
- **Схема (SCADA): биты и ручной ввод**. Лампа и состояние реагируют на указанный бит
  регистра (поле «Бит (0–15)»), кнопка пишет именно бит (инверсия маски, не всё число).
  Новый виджет **«Поле ввода»**: ввёл число, нажал Enter — значение записалось в регистр,
  в placeholder — живое значение. Настройки виджета открываются и правой кнопкой мыши,
  у элементов появилась подсказка.
- **Сканер устройств на шине** — кнопка «Сканер…» в баре вкладок: выбираете соединение
  (COM / TCP / RTU-over-TCP), диапазон Slave ID, функцию, регистр, количество и таймаут;
  сканер перебирает ID и показывает ответивших с временем отклика и признаком exception;
  у каждого найденного — кнопка «+ опрос».

### Тесты

`node --test` 26/26; `cargo test -p mb-sim` 23/23 (+2 новых теста: error simulator и
задержка/молчание/исключение по TCP-банку); `cargo check -p mbscada` чисто; UI-прогон в
браузерном моке по всем пунктам (вкладки, фильтры монитора, таблица устройств,
`unitCfg` в `slave_start`, сканер → «+ опрос», лампа по биту, кнопка-бит, поле ввода,
ПКМ → настройки, порядок ▲▼, режимы floated/floated-tab).

### Ограничения

- Сканер проверяет устройства одним запросом чтения (FC 01/02/03/04); перебор 247 ID на
  медленной линии занимает `кол-во ID × таймаут`.
- Ручной ввод значения и кнопка-бит пишут сырое значение регистра (масштаб опроса не
  применяется).
- Устройства в slave-симуляторе читаются/пишутся в таблицах как и раньше; диапазон
  устройства ограничивает адреса (за границей — exception 02 / принудительный код).

---

# mbSCADA v1.13.0 (EN)

Release driven by the `mbSCADA_x64_portable_развитие_функционала_v0_1.pdf` feedback — all six items.

### Added

- **"Modbus-master request tables"** — the tables tab is renamed to be distinguishable
  from the slave simulator's device tables.
- **Table order and two floating modes**: ▲▼ buttons in the poll list (drag by the table
  header does the same) keep list and tab order in sync. A detached table toggles with ⧉
  between "over the whole app" and "within the tab" (clipped to the tab, hides with it).
- **Slave simulator devices as tables**: a "Devices on the bus" table replaces the
  "Slave ID 1,2,3" field — per-device ID, address range `0..N−1`, **response delay (ms)**
  and **error simulator** (normal / silent / exception 02). Several devices can now share
  one RS-485 line (COM used to serve a single unit).
- **Raw monitor** tab: master and slave-simulator frames in one feed with filters by
  function, unit, start register and source; line garbage (flushed on silence) is logged
  as hex. The "always on top" checkbox keeps the tab floating over the others.
- **Mimic (SCADA): bits and manual input**. Lamp/state widgets react to a chosen register
  bit ("Bit (0–15)"); buttons write a single bit (mask XOR, not the whole register). New
  **"Input field"** widget: type a number, Enter — written to the register; placeholder
  shows the live value. Widget settings open on right click too, and widgets carry tooltips.
- **Bus scanner** ("Сканер…" button in the tab bar): pick a connection (COM / TCP /
  RTU-over-TCP), Slave ID range, function, register, qty and timeout; the scanner probes
  every ID and lists the responders with response time and exception flag, each with a
  "+ poll" button.

### Tests

`node --test` 26/26; `cargo test -p mb-sim` 23/23 (+2 new tests: error simulator and
delay/silence/exception over the TCP bank); `cargo check -p mbscada` clean; browser-mock UI
run through every item.

### Limitations

- The scanner probes with a single read request (FC 01/02/03/04); a 247-ID sweep on a slow
  line takes `ID count × timeout`.
- Manual input and bit buttons write the raw register value (poll scaling is not applied).
- Device ranges limit addresses (beyond the range — exception 02 / forced code).
