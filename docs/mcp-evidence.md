# MCP-сервер улик Modbus (`mb-mcp`, v1.27.0)

Read-only слой для AI-агентов над живым движком mbSCADA: пакет улик
(`mbscada.evidence/v1`) + stdio MCP-сервер `mb-mcp` с пятью инструментами.
Сделан под сценарии triage коммуникационных сбоев (AssetOpsBench-стиль:
«Chiller 6 показывает старое значение — датчик, slave или шина?»).

**Гарантия:** сервер ничего не пишет в устройства и не ходит в сеть — только
читает JSON-файл улик (перечитывается на каждый вызов, так что приложение
может обновлять его на ходу).

## Как получить пакет улик

1. **Из приложения**: вкладка «Таблицы» → панель «Диагностика» → кнопка
   **«Экспорт улик (JSON)»**. Файл по умолчанию — `%TEMP%/mbscada-evidence.json`,
   путь показывается в строке сообщений.
   Tauri-команда: `evidence_export(path?: String) -> Result<String, String>`.
2. **Без GUI (воспроизводимый сценарий)**:

   ```bash
   cargo run -p mb-engine --example evidence_scenario -- \
       --out docs/examples/evidence-chiller-stale.json --ms 1600
   ```

   Сценарий `chiller-stale`: два сегмента (два шлюза).
   - `seg-a` / «Chiller segment A»: unit 5 — `ok`; unit 6 — `ok` + авария `hihi` (150 °C > 100);
     unit 7 — `silent` (не отвечает; powered-off slave / оборванная линия).
   - `seg-b` / «Chiller segment B»: unit 8 — `exception` (ответ exception 02, illegal data address:
     карта регистров мастера не совпадает с устройством).

   Готовый пример лежит в [`docs/examples/evidence-chiller-stale.json`](examples/evidence-chiller-stale.json).

## Схема пакета улик (`mbscada.evidence/v1`)

| Поле | Содержимое |
|---|---|
| `schema` | всегда `"mbscada.evidence/v1"` |
| `scenario` | необязательная метка сценария (`"chiller-stale"`), движок её не интерпретирует |
| `generated_at_ms` | момент снимка (unix ms), совпадает с `ts_ms` снапшота |
| `running` | движок запущен |
| `devices[]` | устройства = (соединение, slave/unit): `conn_id`, `conn_name`, `unit`, `state`, `quality`, `last_ok_ts` (`last_good_ts`), `age_ms`, `stale`, `polls[]`, `rows_total/good/bad/off`, `counters{ok,err,timeouts,errors,retries,reconnects,tx,rx,online,last_ms,avg_ms}`, `last_error`, `evidence[]` |
| `rows[]` | регистры: `conn_id`, `poll_id`, `poll_name`, `unit` (slave id), `func`, `addr`, `disp_addr`, `name`, `value`, `display`, `unit_label` (ед. изм.), `quality`, `alarm_level`, `alarms[]`, `ts_ms` (`last_good_ts`), `age_ms`, `stale` |
| `alarms[]` | активные аварии: `conn_id`, `poll_id`, `unit`, `addr`, `name`, `level` (`hihi`/`hi`/`lo`/`lolo`), `message`, `value`, `display`, `ts_ms` |
| `exchange[]` | лог обмена (сначала новые): `seq`, `ts_ms`, `time`, `conn` (имя соединения), `dir` (`TX`/`RX`/`ERR`/`SYS`), `unit`, `func`, `ok`, `exception`, `text` |
| `stats` | сырые счётчики: `connections[]` (`ConnStats`), `polls[]` (`PollStats` + `scan_ms`) |

### Классификация `state` (эвристика по протокольным уликам, не диагноз)

| `state` | Когда выставляется |
|---|---|
| `off` | устройство ни разу не опрашивалось успешно и нет ошибок (`ok=0, err=0, last_good_ts=0`) |
| `exception` | свежий отказ (новее последнего успеха) и в тексте ошибки/логе — ответ Modbus exception (`illegal data address/function/value`, `slave device`, `gateway`) |
| `silent` | свежий отказ с таймаутом/тишиной (`timeouts>0`, `timed out`, `io error`, либо `last_good_ts` старше окна `max(3000 мс, 4×scan_ms)`) |
| `degraded` | были ошибки/плохие строки, но последний обмен успешен (или отказ не классифицирован как exception/silent) |
| `ok` | `ok>0`, ошибок нет, данные свежие |
| `unknown` | прочее |

`quality` устройства: `good` | `bad` | `mixed` | `off` (сводка по строкам).
`evidence[]` — машиночитаемые теги: `last_good_age_ms=…`, `threshold_ms=…`,
`timeouts=…`, `poll_err=…`, `retries=…`, `reconnects=…`, `exception=…` /
`last_error=…` (только у проблемного устройства), `rows_bad=a/b`, `stale=true`.

Важно: `ConnStats.last_error` — общесоединенческая; устройство винит себя только
если у него есть собственный свежий отказ в логе или ошибка новее его последнего
успеха (иначе здоровый slave 5 на том же шнуре получил бы чужую ошибку).
Движок пишет в `CommEntry.conn` **имя** соединения, а группы устройств ключуются
по `conn_id` — матчим оба.

## Запуск `mb-mcp`

```bash
# готовый бинарь из релиза: mb-mcp-windows-x64.exe / mb-mcp-linux-x64 / mb-mcp-macos-arm64
# или из исходников:
cargo build --release -p mb-mcp
./target/release/mb-mcp --state docs/examples/evidence-chiller-stale.json
# либо:
MBSCADA_EVIDENCE=evidence.json mb-mcp
mb-mcp --print-tools     # дамп tools/list (JSON Schema аргументов)
```

Транспорт — stdio, JSON-RPC 2.0 построчно (MCP stdio). Методы: `initialize`,
`notifications/initialized`, `ping`, `tools/list`, `tools/call`.

Пример конфигурации MCP-клиента:

```json
{
  "mcpServers": {
    "mbscada-evidence": {
      "command": "C:/path/to/mb-mcp.exe",
      "args": ["--state", "C:/path/to/mbscada-evidence.json"]
    }
  }
}
```

## Инструменты

| Инструмент | Аргументы (все необязательные) | Что возвращает |
|---|---|---|
| `modbus_devices` | `conn` (id/имя, подстрока), `unit`, `state` | `{schema, scenario, generated_at_ms, count, items[]}` — устройства с `state`, `quality`, `last_good_ts`, `age_ms`, `stale`, `counters`, `evidence[]` |
| `modbus_snapshot` | `conn`, `unit`, `poll`, `alarms_only`, `bad_only` | `{count, items[]}` — строки регистров с `value`, `quality`, `alarm_level`, `last_good_ts`, `stale` |
| `modbus_alarms` | `conn`, `unit`, `level` | `{count, items[]}` — активные аварии (уровень, сообщение, значение, `ts_ms`) |
| `modbus_exchange_log` | `conn`, `unit`, `ok`, `exceptions_only`, `last` (1..500, по умолчанию 50) | `{count, items[], order:"newest first", last}` — записи обмена (новые первыми), `exception:true` у exception-ответов |
| `modbus_comm_stats` | `conn`, `unit` | `{devices[], connections[], polls[], count}` — счётчики и сводка |

Ошибки: неизвестный инструмент/битый аргумент/нет файла — `isError: true` с
текстом ошибки в `content[0].text` (MCP-ошибка инструмента, не падение сервера);
неизвестный JSON-RPC метод — `-32601`, невалидный JSON — `-32700`.

## Проверка

```bash
cargo test -p mb-engine --lib evidence::   # 9 тестов классификации и сборки пакета
cargo test -p mb-mcp                        # 7 тестов: tools/list, фильтры, ошибки, stdio-цикл
cargo run -p mb-engine --example evidence_scenario -- --out /tmp/ev.json --ms 1600
```

E2E: `mb-mcp --state docs/examples/evidence-chiller-stale.json` на этом файле
отдаёт `devices: 5 ok, 6 ok, 7 silent, 8 exception`, `alarms: 1 (hihi/OVERHEAT)`.
