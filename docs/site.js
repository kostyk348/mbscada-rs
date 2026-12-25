/* mbSCADA site — i18n + small interactions */
"use strict";

var DICT = {
  en: {
    "doc.title": "mbSCADA — Modbus SCADA in pure Rust",

    "nav.features": "Features",
    "nav.screens": "Screenshots",
    "nav.arch": "Architecture",
    "nav.download": "Download",
    "nav.start": "Build",

    "hero.live": "All local — no cloud, no telemetry",
    "hero.title": "Modbus Poll, reimagined — in pure Rust.",
    "hero.sub": "A clean-room Modbus SCADA: poll TCP & RTU devices into live tables, import real Modbus Poll .mbp/.mbw files byte-exactly, style every row with a 32-branch rule tree, build operator mimics and emulate slave devices — in a single ~6 MB executable.",
    "hero.cta.dl": "⬇ Download v1.31.0",
    "hero.cta.gh": "★ View on GitHub",

    "stat1": "single executable",
    "stat2": "platforms per release",
    "stat3": "tests passing",
    "stat4": "cloud calls. Ever.",

    "sec.f.title": "Everything a poller forgot to be",
    "sec.f.lead": "mbSCADA starts where classic Modbus pollers stop: real alarm handling, an expression engine, a historian and a floating watch window — while staying a small, fast, local tool.",

    "f1.t": "Live polling",
    "f1.d": "Functions 01/02/03/04 and writes 05/06/0F/10 over Modbus TCP, RTU, ASCII and ASCII-over-TCP. Per-poll scaling, engineering units, word order (u16_swapped) and a live traffic log with per-response turnaround.",
    "f2.t": "Byte-exact .mbp import",
    "f2.d": "Import real Modbus Poll .mbp/.mbw files by folder — and the round-trip layer proves write(parse(bytes)) == bytes on real v10.5 files. Your configs survive, your colleagues keep their tooling.",
    "f3.t": "32-branch rule tree",
    "f3.d": "Every row gets a first-match rule tree — not two color settings. Per-branch row colors and dynamic row text: “0 → CLOSED, 1 → OPEN”, fault codes spelled out in words, right in the table.",
    "f4.t": "Alarm side panel",
    "f4.d": "hi / hi-hi / lo / lo-lo alarms surface as cards with timestamps: acknowledge one or all, browse history with durations, enable sound, click to jump to the exact table row. When several thresholds of one register fire at once (hi and hihi), the panel shows every one of them while the table row blinks only for the most important.",
    "f5.t": "SCADA mimic widgets",
    "f5.d": "Lay tags on a grid: a semicircular SVG gauge whose arc is painted by alarm levels, a toggle-write button that writes on/off values to the device, and min/max bars. Configure everything with a double-click.",
    "f6.t": "Parameter watch window <span class=\"tag\">v1.2</span>",
    "f6.d": "Pin the registers you actually watch — or computed tags — into a floating window: big live values painted by your alarm rules, quality, session min/max to catch spikes, custom captions, jump-to-row.",
    "f7.t": "Computed tags <span class=\"tag\">v1.1</span>",
    "f7.d": "Arithmetic on your tags evaluated every scan: {T2 jacket} − {T1 reactor}, min/max/pow/avg… A safe built-in expression DSL — no eval, no reflection, syntax errors caught in the editor.",
    "f8.t": "Journal, archive, diagnostics <span class=\"tag\">v1.1</span>",
    "f8.d": "Engine events (RX/WR/ERR/SYS) append to a log file; a CSV historian records values change-only or on a fixed interval and resumes on restart; diagnostics show ok/err, timeouts, reconnects and last-success age.",
    "f9.t": "RU / EN out of the box",
    "f9.d": "One click in the toolbar flips the entire UI between Russian and English. Documentation ships in both languages, and this site speaks both too.",
    "f10.t": "Slave simulator <span class=\"tag\">v1.3</span>",
    "f10.d": "A virtual Modbus device inside the app: TCP & RTU-over-TCP on any port, an editable register map you type values into, mixed data types (real / int / uint / hex) side by side, sine / saw / noise autogeneration, right-click dec → hex → bin per cell — and the map lives in the project file.",
    "f11.t": "Serial RTU slave <span class=\"tag\">v1.4</span>",
    "f11.d": "The same virtual device, but on a real wire: pick a COM / ttyUSB port behind a USB-RS485 adapter, set baud / parity / stop bits and let any hardware master poll it — MBAP, RTU-over-TCP and now physical RTU, with automatic resync when the line picks up garbage.",
    "f12.t": "OPC UA server <span class=\"tag\">v1.10</span>",
    "f12.d": "One `mb-opc` binary serves the same project JSON over opc.tcp: every tag as a variable with quality and timestamps, computed tags, connection status — and writable setpoints land on the device as Modbus FC 05/06/16. Rewritten on a pure-Rust OPC UA stack (no OpenSSL); ships as a standalone portable binary for Linux, Windows and macOS.",
    "f13.t": "MQTT publishing <span class=\"tag\">v1.9</span>",
    "f13.d": "Tags publish to any MQTT 3.1.1 broker only when they change — a quiet process never floods the broker. The engine owns the publisher, so broker outages drop values but never block polling; a live panel shows connected / published / dropped.",
    "f14.t": "On-disk trend archive <span class=\"tag\">v1.9</span>",
    "f14.d": "Every poll appends to a ring buffer (20 000 points per series) and an append-only file — decimated range queries and CSV export, so trends survive restarts. Off unless you enable the journal.",
    "f15.t": "Auto-update <span class=\"tag\">v1.7</span>",
    "f15.d": "A signed Tauri updater checks on start and installs a new release in one click; every artifact is minisign-signed and tampered ones are rejected. Nothing installs silently — you decide.",
    "f16.t": "Native desktop look <span class=\"tag\">v1.10</span>",
    "f16.d": "Windows 11 / Fluent styling: flat panels with hairline separators, dense tables with tabular numerals, Tabler icons instead of emoji, IBM Plex Mono bundled — looks the same on every machine, works fully offline.",
    "f17.t": "Devices on the bus + error simulator <span class=\"tag\">v1.13</span>",
    "f17.d": "The slave simulator serves several devices on one line (even one RS-485 bus), each with its own ID, address range, response delay and error mode — normal, silent or exception 02. The master sees a late answer, silence or an exception — exactly what you need to test timeouts and retries.",
    "f18.t": "Raw monitor &amp; bus scanner <span class=\"tag\">v1.13</span>",
    "f18.d": "A dedicated Raw monitor tab: master and slave-simulator traffic in one feed, filters by function, unit, start register and source, line garbage as hex, accumulating history and an always-on-top mode. Plus a bus scanner: probe a Slave ID range on any connection and add a poll for every responder. Keyboard control: Ctrl+1…5 tabs, F5 start/stop, Ctrl+S/O, Ctrl+K ack all, F1 help; tables navigate with arrows, PgUp/PgDn, Home/End and Enter to write — floating and slave tables included.",
    "f19.t": "Hot-path &amp; ergonomics audit <span class=\"tag\">v1.25</span>",
    "f20.t": "Demo project &amp; tour rewrite, bus-device ergonomics <span class=\"tag\">v1.26</span>",
    "f20.d": "The demo comes from one spec (master 0×8, slave range 0×8 RW, generator 0..6, SP 7 free for the slider) — the first poll no longer gets exception 02 and colours pass WCAG AA. The tour opens the needed sections, honours step conditions on entry, highlights topbar buttons, cuts out the target and closes on Esc; the first-launch overlay became a «Where to start» empty state with Demo and Tour buttons. Devices on the bus: templates, ID-range bulk add, duplicate with polls, renaming moves polls, inline delete confirm, duplicate IDs rejected instead of silently dropped, and a running slave shows «changes not applied» + Apply.",
    "f21.t": "Read-only evidence pack + MCP server for AI agents <span class=\"tag\">v1.27</span>",
    "f22.t": "mbmap register descriptions &amp; map browser <span class=\"tag\">v1.28</span>",
    "f22.d": "Importing a .mbmap now keeps register description/comment, per-part descriptions/types/enums, firmware ranges and top-level map metadata (description, notes, vendor_website, revision, revised, firmware, source) in Connection.mbmap.registers — skipped registers included with imported=false and the reason, and a UTF-8 BOM is accepted. A Map button on mapped connections and poll cards opens the register-map browser: map passport, search across name/description/comment/group/parts/enums/address, group/area/access filters, sticky groups, access/type/unit/scale/write-limit chips, parts with descriptions, enum values and skipped badges. Live rows show description/comment in the tooltip with a focusable ⓘ that opens the map at that register without triggering a write; the write dialog shows access/unit/limits and description; Check map / Device passport reports gain a metadata header and per-row descriptions. 59 node tests (12 new) and 156 Rust tests (6 new).",
    "f21.d": "The Diagnostics panel gained an «Export evidence (JSON)» button (`evidence_export`) that writes an `mbscada.evidence/v1` pack: device states (ok / degraded / silent / exception / off, last_good_ts, stale, ok/err/timeouts/reconnects counters), register rows with quality and alarm hits, the exchange log with an explicit exception flag, and raw connection/poll statistics. A separate stdio MCP server `mb-mcp` (pure Rust, read-only, no network) serves it to agents through five tools: modbus_devices, modbus_snapshot, modbus_alarms, modbus_exchange_log, modbus_comm_stats. Reproducible chiller-stale scenario: `cargo run -p mb-engine --example evidence_scenario -- --out ev.json`. Schema and client config: docs/mcp-evidence.md.",
    "f23.t": "Scalable interface: UI zoom, resizable panels, responsive layout <span class=\"tag\">v1.29</span>",
    "f23.d": "UI scale 80–200% from the toolbar select or Ctrl+= / Ctrl+− / Ctrl+0, applied as native WebView zoom and remembered on the machine. Side panels resize by dragging splitters (double-click/Home resets, arrow keys step), hide/show from toolbar buttons, and auto-collapse into overlay panels below 980 CSS px (including 150–200% zoom). Responsive card grid and modal caps keep tables usable; the toolbar stays one row, turning secondary actions into icon buttons with tooltips under 1400 px. 66 node tests.",
    "f19.d": "Engine, simulator and UI hot paths reworked: allocation-free hex frames, monotonic record ids and incremental monitor reads instead of snapshot+dedup every tick, rows computed outside the engine lock, Adaptive poll wake-up, TCP_NODELAY and blocking slave sockets. UI: single-flight refresh, incremental alarm panel (focus and scroll survive), no DOM work for hidden tabs, filter dropdowns no longer closed by a tick, all keyboard navigation covers floating/slave tables. Ergonomics per ISA-101/18.2 and WCAG 2.2: alarm colour by severity with direction labels, background-pulse blink instead of row opacity, right-aligned numeric column, focus-visible ring, reduced-motion, role=tab buttons, 3:1 control borders, AA fixes for the Luna XP theme.",

    "sec.s.title": "A 30-second look",
    "sec.s.lead": "Real screenshots from the demo project — tables, mimic and the watch window, exactly as they ship.",
    "s1.t": "Live tables",
    "s1.d": "colored alarm rows, per-row sparklines and the alarm side panel",
    "s2.t": "SCADA mimic",
    "s2.d": "gauge painted by alarm levels, toggle-write button, min/max bars",
    "s3.t": "Watch window",
    "s3.d": "pinned registers and computed tags with session min/max",
    "s4.t": "Slave simulator",
    "s4.d": "a virtual device with an editable register map — master and slave on one screen",

    "sec.a.title": "Six crates, no monolith",
    "sec.a.lead": "The workspace splits cleanly: protocol, file formats, engine and the test simulator — the Tauri app is a thin shell on top.",
    "a.proto": "Modbus frames: TCP (MBAP), RTU with CRC-16, ASCII / ASCII-over-TCP, protocol errors and timeouts.",
    "a.format": "Parsing and byte-exact generation of Modbus Poll .mbp/.mbw plus the internal project format.",
    "a.engine": "One thread per connection, scan scheduling, alarm rules, computed-tag evaluator, diagnostics, the CSV historian and the on-disk trend archive.",
    "a.sim": "Virtual Modbus slaves that hang, corrupt CRC and disconnect — 163 tests pass without a single physical device.",
    "a.app": "The application: Tauri 2 + vanilla JS — no frameworks, no bundler, instant start, ~6 MB binary.",
    "a.opc": "OPC UA server: headless, for the same project — opc.tcp, quality, coalesced polling, write-back; pure-Rust stack, no OpenSSL.",
    "a.mqtt": "A minimal MQTT 3.1.1 publisher: CONNECT / PUBLISH / PINGREQ, change-only, zero dependencies.",

    "sec.d.title": "Download v1.31.0",
    "sec.d.lead": "Prebuilt installers for every platform — no Rust toolchain needed. Built automatically by GitHub Actions from a v* tag: four runners, one commit, all platforms.",
    "dl.win.t": "Windows 10/11 x64",
    "dl.win.d": "NSIS installer .exe · .msi — or a portable zip that runs without installing (WebView2 is preinstalled on Win10/11).",
    "dl.linux.t": "Linux x86_64 & aarch64",
    "dl.linux.d": ".AppImage (runs anywhere, bundles its own WebKit) · .deb",
    "dl.mac.t": "macOS",
    "dl.mac.d": ".dmg — or a portable zip with the .app bundle, drag and run. Apple Silicon (Intel Macs: build from source).",
    "dl.note": "Every release is reproducible from a tag — check the Actions tab to watch a build live.",
    "dl.all": "⬇ All platforms on Releases",

    "sec.q.title": "Build from source",
    "sec.q.lead": "One command, standard toolchain — the workspace builds with stable Rust 1.85+.",
    "q.copy": "Copy",
    "q.note": "Or grab a prebuilt installer from Releases if you don’t want a toolchain — the app is self-contained.",
    "q.guide": "📖 Slave simulator guide (RU)",
    "q.guide2": "— a full walkthrough: run the slave, connect masters, type values from both sides.",

    "sec.r.title": "Roadmap",
    "sec.r.lead": "Shipped so far and what’s next — open an issue if something matters to you.",
    "r0": "v1.0–v1.25: live tables, rule tree, alarm panel (all simultaneous alarms, ISA-18.2 colours), mimics, computed tags, CSV + on-disk archive, watch window, slave simulator with typed values, serial RTU slave, multi-slave bank, OPC UA server with write-back, MQTT publishing (+ Sparkplug B, SunSpec presets), auto-update, native desktop UI, raw monitor, bus scanner, bit-bound mimic widgets, devices + error simulator, four UI languages and two themes (v1.16), mbmap register maps, keyboard control, and the v1.25 hot-path + ergonomics audit, the v1.26 demo/tour rewrite and bus-device ergonomics, the v1.27 evidence pack + read-only mb-mcp MCP server, and the v1.28 mbmap register descriptions + map browser, and the v1.29 UI scale + resizable panels + responsive layout, the v1.30 keyboard-control overhaul, and the v1.31 mbmap enum labels in rules + batch branches",
    "r1b": "Alarm history export with filters",
    "r2": "Trend plots for computed tags",
    "r3": "More mimic widgets and archive scheduling",
    "r4": "Your feature here — PRs welcome",

    "ft.tag": "mbSCADA — Modbus Poll, reimagined. MITPA-1.3.",
    "ft.repo": "Repository",
    "ft.rel": "Releases",
    "ft.iss": "Issues",
    "ft.made": "Made with Rust, Tauri 2 and one stubborn mascot."
  },

  ru: {
    "doc.title": "mbSCADA — Modbus SCADA на чистом Rust",

    "nav.features": "Возможности",
    "nav.screens": "Скриншоты",
    "nav.arch": "Архитектура",
    "nav.download": "Скачать",
    "nav.start": "Сборка",

    "hero.live": "Всё локально — без облака и телеметрии",
    "hero.title": "Modbus Poll, переосмысленный — на чистом Rust.",
    "hero.sub": "Clean-room SCADA для Modbus: опрос устройств по TCP и RTU в живые таблицы, byte-exact импорт настоящих файлов Modbus Poll (.mbp/.mbw), дерево правил на 32 ветки, операторская мимика и встроенный симулятор slave-устройств — в одном бинарнике ~6 МБ.",
    "hero.cta.dl": "⬇ Скачать v1.31.0",
    "hero.cta.gh": "★ Смотреть на GitHub",

    "stat1": "исполняемый файл",
    "stat2": "платформ в релизе",
    "stat3": "проходящих тестов",
    "stat4": "облачных вызовов. Никогда.",

    "sec.f.title": "Всё то, о чём забыл классический опросчик",
    "sec.f.lead": "mbSCADA начинается там, где обычные Modbus-опросчики заканчиваются: настоящие аварии с квитированием, движок выражений, историк значений и плавающее окно параметров — и при этом маленький, быстрый, локальный инструмент.",

    "f1.t": "Живой опрос",
    "f1.d": "Функции 01/02/03/04 и записи 05/06/0F/10 через Modbus TCP, RTU, ASCII и ASCII-over-TCP. Скейлинг и единицы по опросу, порядок слов (u16_swapped), живой журнал обмена с временем ответа.",
    "f2.t": "Byte-exact импорт .mbp",
    "f2.d": "Импорт настоящих файлов Modbus Poll (.mbp/.mbw) папкой — слой раундтрипа доказывает write(parse(bytes)) == bytes на реальных файлах v10.5. Конфигурации выживают, коллеги остаются при своём инструменте.",
    "f3.t": "Дерево правил на 32 ветки",
    "f3.d": "Каждая строка — ветвящееся дерево «первый совпавший», а не две цветовые настройки. Цвета и динамический текст строки: «0 → ЗАКРЫТ, 1 → ОТКРЫТ», расшифровка кодов ошибок прямо в таблице.",
    "f4.t": "Панель аварий",
    "f4.d": "Уровни hi / hi-hi / lo / lo-lo выносятся карточками со временем: квитирование по одной или всем, история с длительностями просадок, звук, клик — переход к точной строке таблицы. Если у одного регистра сработали сразу несколько порогов (hi и hihi), панель показывает каждую аварию отдельно, а строка таблицы мигает только по самой важной.",
    "f5.t": "SCADA-мимика",
    "f5.d": "Тэги на сетке: полукруглый SVG-гейдж, дуга которого красится аварийными уровнями, кнопка-тумблер с записью on/off в устройство, бары min/max. Всё настраивается двойным кликом.",
    "f6.t": "Окно параметров <span class=\"tag\">v1.2</span>",
    "f6.d": "Закрепите регистры, которые реально смотрите, — или вычисляемые тэги — в плавающем окне: крупные живые значения в цветах ваших правил, качество, min/max за сессию для ловли иголок, свои подписи, переход к строке.",
    "f7.t": "Вычисляемые тэги <span class=\"tag\">v1.1</span>",
    "f7.d": "Арифметика над тэгами на каждом скане: {T2 рубашка} − {T1 реактор}, min/max/pow/avg… Безопасный встроенный DSL — ни eval, ни рефлексии, ошибки синтаксиса ловятся в редакторе.",
    "f8.t": "Журнал, архив, диагностика <span class=\"tag\">v1.1</span>",
    "f8.d": "События движка (RX/WR/ERR/SYS) дописываются в лог-файл; CSV-историк пишет значения по изменениям или по периоду и возобновляется после перезапуска; диагностика — ok/err, таймауты, реконнекты, давность успеха.",
    "f9.t": "RU / EN из коробки",
    "f9.d": "Один клик в тулбаре переключает весь интерфейс между русским и английским. Документация на обоих языках — и этот сайт тоже говорит на обоих.",
    "f10.t": "Симулятор slave <span class=\"tag\">v1.3</span>",
    "f10.d": "Виртуальное Modbus-устройство внутри приложения: TCP и RTU-over-TCP на любом порту, редактируемая карта регистров с вводом значений, разнородные типы (real / int / uint / hex) вперемешку, автогенерация синус / пила / шум, ПКМ по ячейке — dec → hex → bin, а карта сохраняется в файле проекта.",
    "f11.t": "Serial RTU-слейв <span class=\"tag\">v1.4</span>",
    "f11.d": "Тот же виртуальный прибор, но на настоящем проводе: выберите COM / ttyUSB порт за USB-RS485 адаптером, задайте скорость / чётность / стоп-биты — и опрашивайте его любым «железным» мастером. MBAP, RTU-over-TCP и теперь физический RTU с автопросыпанием после мусора в линии.",
    "f12.t": "Сервер OPC UA <span class=\"tag\">v1.10</span>",
    "f12.d": "Один бинарь `mb-opc` раздаёт тот же project JSON по opc.tcp: каждый тег — переменная с качеством и штампами времени, вычисляемые теги, статус соединений — а уставки, записанные клиентом, уходят на устройство как Modbus FC 05/06/16. Переписан на чистом Rust без OpenSSL; portable-бинарь под Linux, Windows и macOS.",
    "f13.t": "Публикация MQTT <span class=\"tag\">v1.9</span>",
    "f13.d": "Тэги публикуются в любой MQTT 3.1.1 брокер только при изменении — тихий процесс не захламляет брокер. Издателем владеет движок, поэтому недоступность брокера теряет значения, но не блокирует опрос; панель показывает connected / published / dropped.",
    "f14.t": "Дисковый архив трендов <span class=\"tag\">v1.9</span>",
    "f14.d": "Каждый опрос дописывается в кольцевой буфер (20 000 точек на ряд) и append-only файл — запросы диапазона с прореживанием и экспорт в CSV, тренды переживают перезапуск. Выключен, пока не включён журнал.",
    "f15.t": "Автообновление <span class=\"tag\">v1.7</span>",
    "f15.d": "Подписанный Tauri updater проверяет релиз при старте и ставит его в один клик; каждый артефакт подписан minisign, подменённые отвергаются. Ничего не ставится молча — решаете вы.",
    "f16.t": "Нативный настольный вид <span class=\"tag\">v1.10</span>",
    "f16.d": "Стиль Windows 11 / Fluent: плоские панели с hairline-разделителями, плотные таблицы с табличными цифрами, иконки Tabler вместо эмодзи, IBM Plex Mono в комплекте — одинаково на любой машине, полностью оффлайн.",
    "f17.t": "Устройства на шине + error simulator <span class=\"tag\">v1.13</span>",
    "f17.d": "Slave-симулятор обслуживает несколько устройств на одной линии (хоть на шине RS-485): у каждого свой ID, диапазон, задержка ответа и режим ошибок — норма, молчание или exception 02. Мастер видит поздний ответ, тишину или исключение — то, что нужно для проверки таймаутов и ретраев.",
    "f18.t": "Сырой монитор и сканер шины <span class=\"tag\">v1.13</span>",
    "f18.d": "Отдельная вкладка «Сырой монитор»: трафик мастера и slave-симулятора в одной ленте, фильтры по функции, устройству, начальному регистру и источнику, мусор линии hex-строкой, накопительная история и режим «поверх всего». Плюс сканер шины: перебор диапазона Slave ID на любом соединении и опрос в один клик для каждого ответившего. Управление с клавиатуры: Ctrl+1…5, F5, Ctrl+S/O, Ctrl+K (квитировать все), F1 — справка; в таблицах — стрелки, PgUp/PgDn, Home/End, Enter — запись значения, включая плавающие и slave-таблицы.",
    "f19.t": "Аудит горячих путей и эргономики <span class=\"tag\">v1.25</span>",
    "f20.t": "Демо-проект и тур переписаны, эргономика устройств на шине <span class=\"tag\">v1.26</span>",
    "f20.d": "Демо собирается из единой спецификации (мастер 0×8, диапазон slave 0×8 RW, генератор 0..6, SP 7 свободна под слайдер) — первый опрос больше не получает exception 02, цвета правил проходят WCAG AA. Тур раскрывает нужные секции, держит условие шага на входе, подсвечивает кнопки верхней панели, вырезает цель из затемнения и закрывается по Esc; авто-оверлей заменён стартовым экраном «С чего начать» с кнопками «Демо-проект» и «Обучение». Устройства на шине: шаблоны, массовое добавление диапазоном ID, дублирование с опросами, переименование переносит опросы, inline-подтверждение удаления, дубль ID отклоняется вместо молчаливой потери строки, у запущенного slave — «изменения не применены» + «Применить».",
    "f21.t": "Пакет улик и MCP-сервер для AI-агентов (только чтение) <span class=\"tag\">v1.27</span>",
    "f22.t": "Описания регистров mbmap и браузер карты <span class=\"tag\">v1.28</span>",
    "f22.d": "Импорт .mbmap теперь сохраняет description/comment регистров, описания/типы/enum'ы частей, диапазоны прошивки и метаданные карты (description, notes, vendor_website, revision, revised, firmware, source) в Connection.mbmap.registers — включая пропущенные регистры с imported=false и причиной пропуска; UTF-8 BOM принимается. Кнопка «Карта» у соединения с картой и в шапке карточки опроса открывает браузер карты регистров: паспорт карты, поиск по имени/описанию/комментарию/группе/частям/enum'ам/адресу, фильтры группа/область/доступ, липкие группы, бейджи доступа/типа/ед./масштаба/пределов записи, части с описаниями, значения enum и бейдж «пропущен» с причиной. В живых таблицах подсказка строки показывает описание и комментарий, а фокусируемая кнопка ⓘ открывает карту на этом регистре, не запуская запись; окно записи показывает доступ/единицы/пределы/описание; отчёты «Проверить карту» и «Паспорт устройства» получают шапку метаданных и описания строк. 59 node-тестов (12 новых) и 156 Rust-тестов (6 новых).",
    "f21.d": "В панели «Диагностика» появилась кнопка «Экспорт улик (JSON)» (`evidence_export`) — она пишет пакет `mbscada.evidence/v1`: состояния устройств (ok / degraded / silent / exception / off, last_good_ts, stale, счётчики ok/err/timeouts/reconnects), строки регистров с quality и попаданиями аварий, лог обмена с явным флагом exception и сырую статистику соединений/опросов. Отдельный stdio MCP-сервер `mb-mcp` (чистый Rust, только чтение, без сети) отдаёт его агентам пятью инструментами: modbus_devices, modbus_snapshot, modbus_alarms, modbus_exchange_log, modbus_comm_stats. Воспроизводимый сценарий chiller-stale: `cargo run -p mb-engine --example evidence_scenario -- --out ev.json`. Схема и конфиг клиента — docs/mcp-evidence.md.",
    "f19.d": "Переработаны горячие пути движка, симулятора и UI: hex-кадры без аллокаций на байт, монотонные номера записей и инкрементальное чтение монитора вместо snapshot+дедуп на каждом тике, расчёт строк вне замка движка, пробуждение опроса к сроку, TCP_NODELAY и блокирующие сокеты slave. UI: single-flight refresh, инкрементальная панель аварий (фокус и прокрутка переживают тик), скрытая вкладка не трогает DOM, выпадающие фильтры не закрываются тиком, клавиатурная навигация охватывает плавающие и slave-таблицы. Эргономика по ISA-101/18.2 и WCAG 2.2: цвет аварии по важности с подписью направления, мигание фоном вместо прозрачности строки, числовая колонка вправо, кольцо focus-visible, reduced-motion, вкладки role=tab, рамки контролов 3:1, исправления AA для темы Luna XP.",

    "sec.s.title": "Полминуты взгляда",
    "sec.s.lead": "Настоящие скриншоты из демо-проекта — таблицы, мимика и окно параметров ровно в том виде, в каком поставляются.",
    "s1.t": "Живые таблицы",
    "s1.d": "цветные строки аварий, спарклайны по строкам и боковая панель аварий",
    "s2.t": "SCADA-мимика",
    "s2.d": "гейдж в цветах аварий, кнопка-тумблер, бары min/max",
    "s3.t": "Окно параметров",
    "s3.d": "закреплённые регистры и вычисляемые тэги с min/max за сессию",
    "s4.t": "Симулятор slave",
    "s4.d": "виртуальное устройство с редактируемой картой регистров — мастер и слейв на одном экране",

    "sec.a.title": "Шесть крейтов, никаких монолитов",
    "sec.a.lead": "Рабочая область делится чисто: протокол, форматы файлов, движок и тестовый симулятор — приложение Tauri лишь тонкая оболочка сверху.",
    "a.proto": "Кадры Modbus: TCP (MBAP), RTU с CRC-16, ASCII / ASCII-over-TCP, ошибки протокола и таймауты.",
    "a.format": "Разбор и byte-exact генерация файлов Modbus Poll .mbp/.mbw плюс внутренний формат проекта.",
    "a.engine": "Поток на соединение, планировщик сканов, правила аварий, вычислитель выражений, диагностика, CSV-историк и дисковый архив трендов.",
    "a.sim": "Виртуальные слейвы, которые зависают, портят CRC и отваливаются — 163 теста проходят без единого физического устройства.",
    "a.app": "Приложение: Tauri 2 + ванильный JS — без фреймворков и бандлеров, мгновенный старт, бинарник ~6 МБ.",
    "a.opc": "Сервер OPC UA: headless для того же проекта — opc.tcp, качество, коалесцированный опрос, обратная запись; чистый Rust без OpenSSL.",
    "a.mqtt": "Минимальный издатель MQTT 3.1.1: CONNECT / PUBLISH / PINGREQ, только изменения, ноль зависимостей.",

    "sec.d.title": "Скачать v1.31.0",
    "sec.d.lead": "Готовые установщики под все платформы — тулчейн не нужен. Каждый релиз собирается автоматически GitHub Actions из тега v*: четыре раннера, один коммит, все платформы.",
    "dl.win.t": "Windows 10/11 x64",
    "dl.win.d": "Установщик NSIS .exe · .msi — или portable zip, который запускается без установки (WebView2 уже в Win10/11).",
    "dl.linux.t": "Linux x86_64 и aarch64",
    "dl.linux.d": ".AppImage (запускается везде, несёт свой WebKit) · .deb",
    "dl.mac.t": "macOS",
    "dl.mac.d": ".dmg — или portable zip с .app: перетащил и запустил. Apple Silicon (Intel: сборка из исходников).",
    "dl.note": "Каждый релиз воспроизводим из тега — загляните во вкладку Actions, чтобы посмотреть сборку вживую.",
    "dl.all": "⬇ Все платформы на странице релизов",

    "sec.q.title": "Сборка из исходников",
    "sec.q.lead": "Одна команда, стандартный тулчейн — workspace собирается стабильным Rust 1.85+.",
    "q.copy": "Копировать",
    "q.note": "Либо возьмите готовый установщик из релизов — приложение полностью автономно.",
    "q.guide": "📖 Гайд по slave-симулятору",
    "q.guide2": "— полный разбор: запуск, подключение мастеров, ввод значений с обеих сторон.",

    "sec.r.title": "Планы",
    "sec.r.lead": "Что уже сделано и что дальше — если что-то из этого важно вам, откройте issue.",
    "r0": "v1.0–v1.25: живые таблицы, дерево правил, панель аварий (все одновременные аварии, цвета по ISA-18.2), мимика, вычисляемые тэги, CSV + дисковый архив, окно параметров, симулятор slave с типизированными значениями, serial RTU-слейв, банк slave, сервер OPC UA с обратной записью, публикация MQTT (+ Sparkplug B, пресеты SunSpec), автообновление, нативный настольный UI, сырой монитор, сканер шины, биты на схеме, устройства + error simulator, четыре языка и две темы (v1.16), карты регистров mbmap, управление с клавиатуры и аудит горячих путей + эргономики v1.25, переписанные демо/тур и эргономику устройств на шине (v1.26), пакет улик и read-only MCP-сервер mb-mcp (v1.27), описания регистров mbmap и браузер карты (v1.28), а также масштаб UI, регулируемые панели и адаптивную вёрстку (v1.29) переработанное управление с клавиатуры (v1.30) и выбор enum-подписей из карты в правилах с батч-ветками (v1.31)",
    "r1b": "Экспорт истории аварий с фильтрами",
    "r2": "Графики трендов по вычисляемым тэгам",
    "r3": "Больше виджетов мимики и расписания архивирования",
    "r4": "Ваша фича здесь — PR приветствуются",

    "ft.tag": "mbSCADA — Modbus Poll, переосмысленный. Лицензия MITPA-1.3.",
    "ft.repo": "Репозиторий",
    "ft.rel": "Релизы",
    "ft.iss": "Issues",
    "ft.made": "Сделано на Rust, Tauri 2 и одном упрямом маскоте."
  }
};

(function () {
  function apply(lang) {
    var d = DICT[lang] || DICT.en;
    document.title = d["doc.title"];
    document.documentElement.lang = lang;
    var nodes = document.querySelectorAll("[data-i18n]");
    for (var i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      var v = d[el.getAttribute("data-i18n")];
      if (v != null) el.innerHTML = v;
    }
    var btns = document.querySelectorAll(".lang button");
    for (var j = 0; j < btns.length; j++) {
      btns[j].classList.toggle("on", btns[j].getAttribute("data-lang") === lang);
    }
    try { localStorage.setItem("mb-site-lang", lang); } catch (e) {}
  }

  var saved = null;
  try { saved = localStorage.getItem("mb-site-lang"); } catch (e) {}
  var start = saved || ((navigator.language || "en").toLowerCase().indexOf("ru") === 0 ? "ru" : "en");
  apply(start);

  var btns = document.querySelectorAll(".lang button");
  for (var k = 0; k < btns.length; k++) {
    btns[k].addEventListener("click", function () { apply(this.getAttribute("data-lang")); });
  }

  var copy = document.getElementById("copy");
  if (copy) {
    copy.addEventListener("click", function () {
      var text = document.getElementById("code").innerText;
      var done = function () {
        var old = copy.textContent;
        copy.textContent = "✓";
        setTimeout(function () { copy.textContent = DICT[localStorage.getItem("mb-site-lang") || "en"]["q.copy"] || old; }, 1400);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, done);
      } else {
        var ta = document.createElement("textarea");
        ta.value = text;
        document.body.appendChild(ta);
        ta.select();
        try { document.execCommand("copy"); } catch (e) {}
        document.body.removeChild(ta);
        done();
      }
    });
  }
})();
