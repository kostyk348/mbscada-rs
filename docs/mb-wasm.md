# mb-wasm: движок mbSCADA в браузере (wasm32)

`crates/mb-wasm` — биндинги `mb-engine` для `wasm32-unknown-unknown`: тот же Rust-код,
что и в настольном приложении, собранный в WebAssembly. Транспортов в браузере нет —
обмен ведёт JS (WebSocket с бинарными MBAP-кадрами), wasm отвечает за разбор файлов,
кодек регистров, импорт mbmap и вычисление выражений.

## Что умеет wasm-модуль

| Функция | Что делает |
|---|---|
| `version()` | версия движка (workspace) |
| `decode_regs(regs, fmt)` | сырые слова → значения по формату, все порядки байт/слов v1.15 |
| `display_value(raw, value, fmt, mult, div, offset)` | строка значения с масштабом — как в таблице приложения |
| `import_mbmap(text, conn_id, first_poll_id)` | карта mbmap v2 → polls + bit_names + предупреждения + параметры соединения |
| `import_mbp(bytes, path, name)` | таблица Modbus Poll → poll |
| `import_mbw(bytes, path)` | workspace → host/port + список таблиц |
| `build_read_request(txn, unit, func, addr, qty)` | готовый MBAP-кадр чтения (FC1–4) |
| `parse_response_frame(bytes)` | ответ → transaction/unit/func/registers/bits; исключение устройства — ошибкой |
| `eval_expr(src, vars)` | вычисляемые теги: та же грамматика expr, что в движке |

API — JSON-строки и плоские типы: glue собирается в no-modules-варианте, страницы
обходятся без сборщиков и Node-стека.

## Совместимость со старыми системами

- **Windows XP** — работает в **Firefox 52 ESR**: wasm появился именно в FF52 (MVP).
  Chrome 49 на XP wasm не умеет (появился в Chrome 57) — страница честно показывает
  сообщение вместо белого экрана.
- **Win7/8.1, Linux, macOS** — любой современный браузер.
- glue держится ES6-совместимым: пин/выбор wasm-bindgen проверяется скриптом сборки
  (в glue не должно быть `?.`, `??`, `import.meta`). История: рантайм 0.2.88 ловил trap
  на много-байтовых строках (° в юнитах) с новым rustc — воспроизведено тестом
  `mbmap_import_with_multibyte_unit` и починено переходом на 0.2.130.
- Инструкции wasm — базовый MVP (без simd/bulk-memory): `wasm-pack build` по умолчанию.

## Сборка

```bash
# таргет: rustup target add wasm32-unknown-unknown
npm install -g wasm-pack
wasm-pack build crates/mb-wasm --target no-modules --release --out-dir pkg
python3 scripts/build_wasm_demo.py --out mbSCADA-wasm-demo.html   # самодостаточная страница
```

`scripts/build_wasm_demo.py` вшивает glue и base64-wasm в `apps/mb-wasm-demo/index.html`
— на выходе один HTML-файл (~390 КБ), который открывается двойным кликом, без сервера.

## Работа с реальным устройством (WebSocket-MBAP)

Браузер не открывает TCP, поэтому нужен мост WS↔TCP к устройству или шлюзу:

- страница отправляет **бинарные WS-кадры — готовые MBAP-пакеты** (wasm собирает их);
- мост пересылает их в TCP `host:502` и возвращает ответные байты как binary-кадры;
- подходят любые релеи этого профиля (например, `websocat` в режиме tcp↔ws — проверьте
  флаги своей версии) или небольшой бинарь на базе `mb-proto`.

Серийные RTU-устройства подключаются через шлюз с RTU-over-TCP (как у настольного
приложения — вид соединения «RTU/TCP»).

## Ограничения против настольной версии

- нет серийных портов и прямого TCP (мост обязателен);
- правила/тренды/архив — часть UI приложения, в wasm идут только модели и вычисления;
- мультибайтовые строки идут через glue — тест на ° защищает передачу.
