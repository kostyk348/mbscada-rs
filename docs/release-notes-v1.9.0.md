## mbSCADA v1.9.0 — «супер-релиз» по отзыву пользователя

Релиз вырос из конкретного отзыва: не хватало полноценного **Modbus slave**, **сырого
монитора с фильтрами**, и хотелось **OPC UA и MQTT в базовой программе**, а не отдельными
модулями. Всё это вошло в 1.9.0.

### Modbus slave (симулятор) — как в платном «Modbus Slave»
- **несколько устройств** на одном сервере: список Slave ID (`1,2,3`, до 64), каждое со своей независимой картой данных;
- **диапазоны адресов**: размер областей coils/discrete/holding/input (адрес за границей → exception 02);
- неизвестный Slave ID **молчит** — как реальная шина (мастер видит таймаут, а не чужие данные);
- на COM-линии список отклоняется с понятным сообщением: физическая линия обслуживает одно устройство.

### Сырой монитор
- фильтры по **коду функции** и **Slave ID** (списки строятся из того, что реально есть в логе);
- в лог пишутся и запросы (`FC3 addr 0 qty 4 → unit 1`), а не только ответы;
- теги `FCn` / `Un` в каждой строке.

### MQTT — встроен в базовую программу
- свой клиент MQTT 3.1.1, **ноль зависимостей** (CONNECT/CONNACK, PUBLISH QoS 0, PINGREQ, DISCONNECT);
- публикация **только при изменении**: тихий процесс не забивает брокер;
- топик `<префикс>/<опрос>/<адрес>`, значение — скалированное;
- обрыв брокера **не блокирует опрос**: значения теряются, опрос идёт;
- панель «Публикация MQTT»: брокер, порт, префикс, живой статус.

### OPC UA — теперь без OpenSSL
- сервер переписан на `async-opcua` 0.19: **криптография на чистом Rust**, сборка как у всего остального (раньше требовался полноценный perl/openssl-dev);
- каждый тег — переменная адресного пространства, значение читается **в момент `Read`** из движка: второй копии нет, OPC и таблица не расходятся.

### Надёжность и данные
- **аварии**: гистерезис (мёртвая зона) и выдержка — дребезг больше не флапает; `hihi/lolo` срабатывают без задержки;
- **переподключение**: экспоненциальный backoff 200 мс → 5 с с джиттером + один быстрый повтор чтения до разрыва;
- **архив трендов**: кольцевой буфер + append-only файл, ротация, CSV-выгрузка, прореживание с сохранением крайних точек.

### Интерфейс
- единая дизайн-система: одна шкала радиусов, один набор фонов вместо шести близких, `tabular-nums` в таблицах и журнале, фиксированная ширина колонок времени, `:focus-visible`.

### Честные ограничения
- OPC UA пока **только чтение**: write-back, quality-статусы и computed-теги из v1.6.0 нужно реализовать заново на новом API;
- MQTT без TLS и QoS 1/2 (для публикации показаний достаточно QoS 0);
- Serial-режим симулятора остаётся с одним устройством.

---

## English

### What changed
- **Modbus slave**: several devices (up to 64 slave IDs) with independent data maps, configurable area sizes (addresses outside the range answer exception 02), unknown units stay silent like a real bus;
- **Raw monitor**: filter by function code and slave ID, requests logged too, `FCn`/`Un` tags per line;
- **MQTT built in**: dependency-free MQTT 3.1.1 publisher, publishes on change only, broker outages never block polling;
- **OPC UA without OpenSSL**: rewritten on `async-opcua` 0.19 (pure-Rust crypto), values served straight from the engine on `Read`;
- **Alarms**: hysteresis and dwell time, `hihi/lolo` fire immediately;
- **Reconnects**: exponential backoff with jitter plus one fast re-read;
- **Trend archive**: ring buffer + append-only file, rotation, CSV export with decimation;
- **UI**: one radius scale, one surface palette, tabular numerals, fixed-width log columns, focus outlines.

### Known limits
OPC UA is read-only for now (write-back/quality return as follow-ups); MQTT has no TLS/QoS 1-2; the serial simulator serves a single device.
