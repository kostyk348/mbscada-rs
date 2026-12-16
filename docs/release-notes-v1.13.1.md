# mbSCADA v1.13.1

## RU

Точечные фиксы по отзыву после v1.13.0.

### Fixed

- **Сырой монитор: история и время записей.**
  - Записи мастера получали «плавающую» метку времени (подставлялось время снапшота),
    из-за чего время старых строк перелистывалось на каждом тике. Теперь у каждой
    записи журнала движка своё стабильное время (`CommEntry.ts_ms`, unix ms).
  - История теперь **накопительная**: при каждом тике UI свежие кадры мастера и
    slave-симулятора сливаются в кольцевой буфер приложения (до 4000 записей) с
    дедупликацией по времени/тексту — история не обрезается короткими журналами
    движка и симулятора и не пропадает при переключении вкладок.
  - Кнопка «очистить» чистит и историю в бэкенде (`mon_clear`), а не только DOM —
    записи больше не возвращаются следующим тиком.
- **Сканер устройств: вёрстка.** Модалка пересобрана: соединение — на всю ширину,
  затем ровная двухколоночная сетка «подпись сверху — поле снизу» (Функция/Регистр,
  Slave ID с/по, Кол-во/Таймаут), единая ширина контролов, список ответивших —
  строки с колонками «Slave ID · exception · время отклика · + опрос», кнопки
  «Сканировать»/«Отмена» внизу справа. Кнопка «Сканер…» в баре вкладок выровнена
  по высоте вкладок и прижата вправо.
- **README (RU/EN) и сайт проекта** дополнены разделом v1.13: устройства на шине и
  error simulator, сырой монитор, сканер шины, биты и поле ввода на схеме.

### Тесты

`node --test` 26/26; `cargo test -p mb-engine` 61+12+3; `cargo test -p mb-sim` 23/23;
`cargo check -p mbscada` чисто; UI-прогон в браузерном моке: время строк монитора
стабильно между тиками и после переключения вкладок, история переживает переключение,
«очистить» даёт пустую ленту, сканер — ровная сетка и строки ответивших.

---

# mbSCADA v1.13.1 (EN)

Targeted fixes from the post-v1.13.0 feedback.

### Fixed

- **Raw monitor: history and timestamps.**
  - Master entries carried a moving timestamp (the snapshot time), so old rows kept
    shifting on every tick. Each engine log entry now has its own stable time
    (`CommEntry.ts_ms`, unix ms).
  - History now **accumulates**: on every UI tick fresh master and slave-simulator
    frames are merged into an app-level ring buffer (up to 4000 records, deduplicated
    by time/text) — it is no longer truncated by the short engine/simulator logs and
    survives tab switches.
  - The "clear" button now clears the backend history too (`mon_clear`), so records
    do not reappear on the next tick.
- **Bus scanner: layout.** The modal is rebuilt: connection spans the full width, then
  a clean two-column grid "label above — field below" (Function/Register, Slave ID
  from/to, Qty/Timeout), consistent control widths, responders listed as rows
  "Slave ID · exception · response time · + poll", Scan/Cancel bottom-right. The
  "Сканер…" tab-bar button matches the tab height and sits flush right.
- **README (RU/EN) and the project site** gained the v1.13 section: devices on the bus
  and error simulator, raw monitor, bus scanner, bit-bound widgets and manual input.

### Tests

`node --test` 26/26; `cargo test -p mb-engine` 61+12+3; `cargo test -p mb-sim` 23/23;
`cargo check -p mbscada` clean; browser-mock UI run: monitor timestamps stay stable
across ticks and tab switches, history survives a tab switch, "clear" yields an empty
feed, scanner layout and responder rows are tidy.
