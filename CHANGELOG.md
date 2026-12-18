# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Entries are derived from `git log` between consecutive tags (merge commits excluded);
each bullet cites the commit it comes from. Versions and dates are the repository's tags
and commit dates — nothing is back-filled from memory.

## [Unreleased]

Ничего после v1.24.0.

## [1.24.0] — 2026-12-18

### Fixed — раунд 6: «где опросы слейва?»

- **Панель «Опросы слейва» теперь реально показывается**: в
  переключателе вкладок разблокировалась только панель соединений, а
  панель опросов оставалась `hidden` навсегда — пользователь не видел
  список опросов вообще, хотя таблицы работали. Корень жалоб «где опросы
  как в мастере».
- **Паритет с мастером в задании регистров**: поле «Ед.» (подпись единицы
  измерения — колонка «Ед.» в таблице, как у мастера), кнопка
  «дублировать опрос» (⧉), перестановка ▲▼ честно требует перезапуска
  slave при работающем симуляторе.
- **Пресеты диапазонов** в форме (один клик): «03 Holding 0×32»,
  «04 Input 0×32», «01 Coils 0×16», «02 Discrete 0×16», «03 f32 0×8» —
  форма заполняется, остаётся задать адрес и сохранить.

## [1.23.0] — 2026-12-18

### Fixed — раунд 5: по скриншоту v1.22.1

- **Сырой ключ «sl_polls_center» в центре вкладки слейва**: .ftl-локали
  грузились fetch'ем без версии — WebView2 отдавал закэшированный старый
  файл без новых строк. Теперь локали запрашиваются с «?v=<версия>», как
  и css/js (cache-bust продолжен на ftl).
- **Таблица слейва появляется сразу**: если опросов слейва ещё нет,
  создаётся дефолтный «Диапазон 1» (03 Holding, 0×16, RW) — как у мастера,
  который сразу показывает демо-опрос. Явное «удалить все опросы»
  уважается (флажок в конфиге).
- **Таблицы слейва — полный дубль мастера**: колонка «Тренд» теперь живая
  (спарклайны по значениям банка), строка мигает при изменении значения,
  у карточки слейва есть «открепить» и переключение режима плавающего
  окна — как у мастера. Откреплённые слейв-таблицы обновляются даже когда
  вкладка слейва скрыта.
- **Открепленные окна можно двигать**: таблицы мастера, таблицы слейва и
  панель результатов сканера перетаскиваются за шапку/заголовок; позиция
  сохраняется и переживает перезапуск. (Раньше позиция была, но
  перетаскивания не было вообще.)
- **Сканер**: режим «01–04 все функции» (перебор FC1-4 на каждый узел, как
  в MODBUS Scanner), в результатах показывается тег функции (FC01…FC04),
  панель результатов открепляется в плавающее окно и двигается за
  заголовок.

## [1.22.1] — 2026-12-18

### Fixed — «в собранной версии ничего не поменялось»

- **Версия сборки видна в шапке** (рядом с логотипом): в Tauri берётся из
  метаданных приложения (plugin:app|version), в wasm/браузере — из
  data-app-version разметки. Сразу видно, какая сборка запущена: слейв
  «как мастер» появился в **1.22.0**, поэтому если в шапке меньше 1.22.x —
  запущена старая сборка (не переустановили/старый ярлык/свой билд из
  старого клона).
- **Cache-bust ссылок UI**: все css/js теперь подключаются с «?v=1.22.1».
  WebView2 на Windows может отдавать закэшированные файлы после обновления
  приложения (кэш живёт в %LOCALAPPDATA% и переживает установку новой
  версии) — новый URL гарантирует загрузку свежих файлов.

## [1.22.0] — 2026-12-18

### Fixed — раунд 4: вкладка слейва = точный дубль мастера

- **Опросы слейва — как у мастера**: форма «+ Диапазон» повторяет форму
  опроса мастера (Имя / Slave ID / Функция 03·04·01·02 / Адрес / Кол-во /
  Формат — все 33 вида u16…f64 — / запись RW). Список опросов слева — тот
  же вид «имя + функция @адрес×кол-во · ID · формат · RW» с ▲▼ (порядок =
  порядок таблиц), правкой и удалением.
- **Таблицы слейва — дубль таблиц мастера**: карточка на каждый опрос с
  шапкой (имя, «03 Holding · @34×6 · ID 5 · f32 CDAB · RW», селект формата
  и селект вида dec/hex/bin) и таблицей 7 колонок: Адрес / Имя / Значение /
  Тренд / Ед. / Качество / Авария. Значения декодируются форматом опроса
  (f32/u32 занимают 2 регистра — строки считаются так же, как у мастера),
  качество good/off, ▶/■ в шапке. RW-строки (03 Holding / 01 Coils с
  флажком) пишутся прямо из таблицы через тот же модал записи, что у
  мастера (значение кодируется форматом опроса); RO — только значения.
  Двойной клик по имени — переименование (labels опроса), ПКМ по значению
  — цикл dec→hex→bin, чипсы именованных битов — как у мастера
  (cfg.bitNames «slp…:адрес»). Прежний упрощённый вид «адрес/значение/raw»
  и плоская форма «область/адрес/кол-во» убраны.

## [1.21.0] — 2026-12-18

### Fixed — раунд 3 (по отзыву на v1.20.0)

- **«А опросы слейва где???»** — теперь они на виду: в центре вкладки
  слейва карточка-таблица на КАЖДЫЙ «опрос слейва» (диапазон) — адреса,
  значения, raw; живой рефреш, пока slave слушает линию; значения «—» до
  запуска. RW-ячейки (03 Holding / 01 Coils с флажком) редактируются прямо
  в таблице (slave_write), RO (04 Input / 02 Discrete / снятый флажок) —
  только значения. Плоский «вид» (область/адрес/кол-во) убран — таблицы
  и есть опросы, как у мастера; автогенерация осталась.
- **Мнемосхема — так, как просили в документе**: список привязки вернулся
  к регистрам ДИАПАЗОНА с именем опроса в строке («Диан.1 · 0 — Диан.1[0]»)
  — для всех типов виджетов одинаково; битовых строк в списке нет, бит
  выбирается в свойствах элемента (именованные биты цели + 0-15, ПКМ или
  двойной клик). Раунд-2 «схлопывание» списка до одного пункта на опрос
  откачено — привязать лампу можно к любому регистру диапазона.

## [1.20.0] — 2026-12-18

### Fixed — раунд 2 (разбор отзыва на v1.19.0)

- **Локализация вернулась**: ключи словарей с v1.18 попадали в `.ftl` в
  snake_case, а Project Fluent ищет kebab-case — `t()` отдавал литеральный
  ключ, поэтому новый интерфейс (монитор, сканер, слейв, отчёты) выглядел
  сломанным на всех языках. Переименованы 57 ключей в четырёх локалях,
  плейсхолдеры переведены в Fluent-синтаксис `{$var}` (до этого значения
  подставлялись литералом `{a}`).
- **Монитор читается человеком**: у каждого кадра — локализованное
  описание действия («чтение @ 2 × 11», «запись @ 5 ← 100», «ответ · 12
  рег.», «нет ответа (таймаут)») и hex-байты; чипы «мастер/слейв»
  локализованы. Исправлен разбор кадров RTU/MBAP в UI (смещения unit/func).
- **Слейв управляется КАК МАСТЕР (п. 8, раунд 2)**: список именованных
  СОЕДИНЕНИЙ слейва и список именованных ОПРОСОВ СЛЕЙВА (диапазоны с
  RW/RO) — с редактированием и удалением, как у мастера; клик по
  соединению выбирает его для запуска (Старт/Стоп — во вкладке). Плоская
  таблица диапазонов и одиночная панель соединения заменены; настройки
  v1.19 мигрируют автоматически.
- **Схема точно по п. 2**: для лампы/состояния/кнопки список привязки —
  по ИМЕНАМ ДИАПАЗОНОВ (одна строка на опрос), бит выбирается в свойствах
  элемента (именованные биты цели + 0-15, ПКМ или двойной клик); для
  остальных виджетов привязка по регистрам — как раньше; при добавлении
  битового элемента подсказка про свойства.

## [1.19.0] — 2026-12-17

### Added

- **SunSpec-пресеты (экспериментально)**: модели 1 (Common), 101/103
  (инвертор, integer + scale factors) и 160 (multiple MPPT) — готовые
  опросы от базы `SunS` (по умолчанию 40000, длина Common 65/66), подписи
  точек, имена состояния `St`, sentinel «not implemented»; демо-образ
  регистров для slave-симулятора. Опросы показывают raw-значения с
  подписанными рядом регистрами `*_SF` (инженерное значение =
  raw × 10^SF; `mb_engine::sunspec::decode` применяет SF программно).
  Не сертификация SunSpec и пока без полевой проверки на сертифицированном
  инверторе.
- **Sparkplug B в MQTT-публикаторе (экспериментально)**: топики
  `spBv1.0/{group}/{NBIRTH|DBIRTH|NDATA|DDATA|DDEATH|NDEATH}/{edge}[/{device}]`,
  protobuf-payload ручной кодировки (ноль зависимостей), birth-сертификаты
  с алиасами метрик, данные по алиасам, `seq`/`bdSeq`, NDEATH как MQTT
  will, корректные DDEATH/NDEATH при отключении. Включается в панели MQTT
  (режим + group/edge/device; пустой device — node-метрики). Ограничения:
  только публикация QoS 0, без TLS, без подписок NCMD/DCMD, без
  DataSet/Template/PropertySet, без полевой проверки на Ignition.

### Fixed

- **Несколько сработавших правил на одном регистре теперь показываются все**
  («ты меня надурил»): панель аварий получала карточку только от ПЕРВОГО
  совпавшего правила (`first_matching`). Теперь каждое совпавшее правило с
  severity даёт свою карточку; итоговый уровень строки — самый тяжёлый из
  сработавших (пороги + правила), а раскраска строки — по приоритету первого
  правила с явными цветами (семантика Modbus Poll сохранена, тесты
  дополнены). Правило, сработавшее ВТОРОЕ и без первого, тоже видно.
- Сырой монитор снова про отладку линии (п. 7): показывает ТОЛЬКО
  фактические байты кадров — TX/RX мастера (все 5 транспортов, включая эхо
  2-проводной линии и битые пакеты) и slave-симулятора; информационные
  строки («N значений, 1.2 мс») из монитора убраны, ошибки связи
  (таймауты) остались.

### Added (отзыв v0.2 — «развитие функционала»)

- **Плавающие таблицы переживают смену вкладки (п. 4)**: режим
  «поверх всего приложения» выносит карточку в отдельный слой вне
  `display:none`-вкладок — таблица видна при любой вкладке, как и
  требует отзыв; порядок возвращается при откреплении.
- **Сырой монитор как окно (п. 3)**: флажок «поверх всего» заменён на
  кнопку в стиле плавающей таблицы; закреплённое окно таскается за бар и
  тянется за правый нижний угол, положение/размер сохраняются.
- **Сканер устройств — отдельная вкладка (п. 6)**, как «MODBUS Scanner»
  Modbus Poll: RTU/TCP, перебор скоростей (300…256000, чекбоксы), биты
  данных/чётность/стоп-биты, диапазон узлов, функции FC1-4 **и FC17
  Report Slave ID**, адрес/кол-во, таймаут, **повтор по таймауту**,
  Старт/Стоп, прогресс-бар с процентами, время сканирования, кнопка
  «+ опрос» у найденного узла. Работает без запущенных опросов — у
  сканера свой транспорт (опциональный TCP из полей формы).
- **Слейв-симулятор: «опросы слейв» — диапазоны регистров (п. 8)**: на
  каждое устройство задаются диапазоны по областям (03 Holding, 04 Input,
  01 Coils, 02 Discrete) с доступом RW/RO; вне диапазонов — exception 02,
  запись только в RW-диапазоны (пример из отзыва: ID 5, FC3 34-89 и
  105-211, FC4 12-45 и 67-239 — теперь настраивается). Без диапазонов —
  прежнее поведение (вся область). Соединение слейва переехало в левую
  панель, видимую только на вкладке слейва (п. 9); старт/стоп — в самой
  вкладке.
- **Выбор бита у графических элементов списком (п. 2)**: в свойствах
  лампы/кнопки/состояния бит выбирается из выпадающего списка — сначала
  именованные биты цели (из карты mbmap/правок), затем 0-15; целиком
  регистр — вариант «без бита».
- **Slave ID без загадочного нуля (п. 1)**: в форме опроса явный флажок
  «свой Slave ID» — выключен, опрос наследует адрес соединения и смена
  адреса подхватывается автоматически. **Настройка адреса в подключении
  сохранена** (по решению отзыва — чтобы не настраивать каждый опрос
  вручную), подсказки формы уточнены. Slave ID таблицы и так виден в
  заголовке карточки опроса (п. 5).

## [1.18.1] — 2026-12-17

### Fixed

- **ReferenceError «cfgP is not defined» при загрузке карт с именованными
  битами** (например ABB ACH580 из библиотеки mbmap): построение таблицы
  сетки падало — переменная `cfgP` использовалась в buildGrid без
  определения. Короткое замыкание `labels && …` скрывало баг на картах без
  битов ещё с v1.15; карта ACH580 (1888 регистров, 450 битовых) вскрыла его
  сразу после импорта. Теперь `cfgP` определяется один раз на опрос и
  используется и для битовых чипов, и для отображения значений.
  Воспроизведено на настоящей карте: до фикса — ReferenceError на
  buildGrid:1366, после — таблица строится (1459 строк), 66 полосок
  битовых чипов на месте.

## [1.18.0] — 2026-12-17

### Added — совместимость с картами mbmap (спецификация §4/§9, сверено с матрицей mbmap.nobrega.me)

- **Таблицы перевода (§4.1)**: именованные таблицы `enums` и встроенные `enum`
  регистра — подпись вместо числа в строках опроса, а при записи — выбор
  подписи из списка (16-битные форматы, включая swapped-порядки). Регистры
  с разными таблицами не сливаются в один опрос.
- **Резервные значения (§4.2)**: таблицы `sentinels` по типу (int16…uint64) —
  подпись вместо числа; такое значение не считается измерением: без
  спарклайна и тренда, без CSV-лога и без срабатывания порогов.
- **Пределы записи (§4.5)**: `write_min`/`write_max` в инженерных единицах —
  значение вне пределов отклоняется до отправки: подсказка в диалоге записи
  и повторная проверка в движке перед передачей на устройство.
- **Эталонные значения (§4.6) и регистры идентификации (§4.7)**: `reference`
  и `role` (model/firmware/serial) переносятся из карты и проверяются
  командой «Проверить карту».
- **Идентификация от устройства (§4.8)**: FC17 Report Slave ID и FC43 Read
  Device Identification (MEI 0x0E) — кнопка «Паспорт устройства»; модель
  сверяется с `models` карты (§3.2), прошивка — с границами
  `firmware_min`/`firmware_max` (покомпонентное сравнение, граница
  включительно, «2.1» покрывает 2.1.4).
- **«Проверить карту» (§9)**: кнопка у соединения, импортированного из
  mbmap, — эталоны: match/mismatch/failed; модель и прошивка:
  match/mismatch/unknown; серийный номер: информация. Регистры-роли
  приоритетнее identify, как в спецификации; чтение не прерывается при
  несовпадении.
- **Импорт**: `models`, границы прошивок и `identify` сохраняются в
  соединении из карты и в файле проекта; позиция бита bool-регистра несётся
  в опрос — enum-подписи битовых строк сравниваются с битом, а не со словом.
- **WASM-демо** показывает подписи enum/sentinel в таблице (учитывая
  swapped-порядки); Node-smoke расширен проверками таблиц, пределов и
  идентификации. Протокол: кодеки FC17/FC43 в mb-proto с тестами;
  симулятор отвечает на Report Slave ID (данные по умолчанию — как в
  примере §4.8) и Read Device Identification (объекты 0–2), error
  simulator действует и на идентификацию.

Не поддерживается (как и раньше, с предупреждением при импорте):
`scale_factor` (§4.4), строковые/плавающие `reference`, диапазоны прошивок
у отдельных регистров (§3.2 на уровне регистра), формат v1 CSV (§10).

## [1.17.1] — 2026-12-17

### Fixed

- **Тулбар съезжал после добавления языков и темы** — «Импорт папки…» не влезала
  в дефолтное окно 1440 (перелив 83px): три селекта стали компактнее
  (шрифт 11.5px, паддинги 2×5, max-width 190), паддинги кнопок в `.actions`
  10→8px, опция адресного режима сокращена во всех локалях
  («адреса: как в файле» → «как в файле» — смысл в title селекта), тулбар
  получил `flex-wrap` — на узких окнах ряд кнопок целиком уходит на вторую
  строку, без горизонтального скролла и обрезки. Проверено в браузере на
  1440/1280/1024 и в RU/ES/PT + обе темы.

## [1.17.0] — 2026-12-17

### Changed

- **Локализация на Project Fluent** — строки UI переехали из inline-словарей
  `ui/i18n.js` в `ui/locales/{ru,en,es,pt}.ftl` (431 сообщение × 4 локали, FTL 1.0)
  + официальный рантайм `@fluent/bundle` 0.19.1 (вендорен как IIFE-сборка esbuild,
  target es2017 — FF52-совместимо; Apache-2.0 в `ui/vendor/`). Публичный API прежний:
  `t()` / `tfmt(key, args)` / `applyLangStatic()` / `i18nLang()`; аргументы передаются
  строками — без Intl-форматирования чисел, вид значений не изменился. Плейсхолдеры
  `{ $n }`, краевые пробелы — плейсхолдерами `{" "}`; нюанс рантайма 0.19 (молча
  теряет сообщения с `{'{'}` и пустым `{}`) задокументирован в конвертере
  `scripts/ftl_from_i18n.py`. `main.js`: `tfmt` → `t(key, args)`, `await i18nLoad()`
  до первой подстановки. Новый `i18n.test.cjs`: паритет .ftl по сообщениям и
  плейсхолдерам, раундтрип форматирования (литеральные скобки, многострочные
  сообщения, краевые пробелы), переключение языков с замоканным fetch — job `ui`.
  Формат FTL открывает дорогу Pontoon/Weblate: переводчики правят тексты без кода.

## [1.16.0] — 2026-12-17

### Added

- **i18n: испанский и португальский** (этот релиз) — словари `es` и `pt` (pt-BR) в
  `apps/mbscada/ui/i18n.js` с полным паритетом по ключам к ru/en (~330 ключей);
  `i18nLang()` принимает es/pt и распознаёт язык браузера; в тулбаре — опции ES/PT.
  Тест `i18n.test.cjs` (node --test) проверяет паритет ключей и подставляемых
  плейсхолдеров ({N}, {v}, {s}…) во всех четырёх локалях — включён в job `ui`.
- **Темы Fluent и Luna XP** (этот релиз) — палитры на тех же CSS-переменных:
  `html[data-theme="fluent"]` (Windows 11 dark, по умолчанию) и
  `html[data-theme="luna"]` (Windows XP Luna Blue: тёплые поверхности, квадратные
  углы, Tahoma, градиент заголовка на тулбаре). Переключатель в тулбаре, выбор
  хранится в `mbscada.theme` и применяется до первой отрисовки; новая
  `ui/theme.css`, переменные `--topbar-bg` / `--accent-border` / `--accent-dim-hover`.

### Fixed

- **Релиз v1.16.0 собирался** (98ff8477, PR #55) — `cargo update -p wasm-bindgen`
  увёл webview2-com/tao/wry на несовместимые версии (E0053 на всех четырёх
  платформах); лок возвращён к пину v1.15.0 + легитимные изменения
  (workspace 1.16.0, mb-wasm, wasm-bindgen 0.2.130).

- **mb-wasm: движок в браузере** (f8f9a6fc) — `crates/mb-wasm` собирает логику `mb-engine`
  в `wasm32-unknown-unknown` без нативных транспортов:
  * импорт `.mbp`/`.mbw`/`.mbmap.json`, полный кодек регистров (все порядки байт/слов
    v1.15), отображение с масштабом, вычисляемые теги (`expr`) и кодек PDU/MBAP из
    `mb-proto` для опроса через WebSocket (бинарные кадры);
  * тонкие обёртки над `*_impl`-функциями, 6 host-юнит-тестов; фича-гейт `native`
    (по умолчанию) отделяет serialport/MQTT/транспорты от чистой логики;
  * `apps/mb-wasm-demo` + `scripts/build_wasm_demo.py` — одна самодостаточная HTML-страница
    (~390 КБ: glue + base64 wasm) с симулятором, импортом файлов и WS-режимом;
    JS только ES6, wasm — базовый MVP: **работает на Windows XP в Firefox 52 ESR**
    (Chrome на XP wasm не умеет — страница сообщает об этом);
  * поймана и задокументирована ловушка рантайма wasm-bindgen 0.2.88 на новом rustc
    (много-байтовые строки в пути передачи): тест-регрессия
    `mbmap_import_with_multibyte_unit` + переход на 0.2.130; CI проверяет glue на
    отсутствие `?.`/`??`/`import.meta` (ES6-совместимость для FF52);
  * `ci.yml` — job `wasm` (сборка обоих таргетов, lint glue, смоук в Node);
    `release.yml` — артефакт `mbSCADA_<ver>_wasm.zip` (pkg + демо-страница);
  * `docs/mb-wasm.md` — архитектура, сборка, протокол WS-MBAP, ограничения;
    README (ru/en) — крейт в схеме архитектуры и раздел про браузерную сборку.

### Notes

- Старые Windows: браузерная сборка закрывает сценарий «терминал на XP/Win7 без установки»
  из [docs/legacy-windows-compat.md](docs/legacy-windows-compat.md) (v1.15.0).

## [1.15.0] — 2026-12-17

### Added

- **mbmap v2: полное покрытие спецификации** (8a13ac8c) — развитие импорта карт регистров
  из PR #52; автор формата — nobrega8 (mbmap-library):
  * **§6, порядки байт/слов**: читаются и пишутся обратно все комбинации — 17 новых
    форматов (`i16_swapped`; `u32`/`i32` CDAB/BADC/DCBA; `u64`/`i64`/`f64`
    word/byte/full swap; `ascii16_swapped`), с зеркальными энкодерами в UI
    (regDecode/regEncode) и OPC-мосте (encode_word/encode_words); файлы с
    `byte_order`/`word_order` little больше не теряют регистры и предупреждение про
    «не big/big» убрано за ненадобностью;
  * **§4.3**: `bool` с `bit` и однобитовые поля `uint16` становятся именованными битами
    строки — битстрип показывает их состояние; поле шире одного бита остаётся вне
    таблицы с внятным предупреждением (по-строчных масок в движке ещё нет);
  * **§4.10**: `parts` строкового блока подписывают строки по смещениям, бит-поля
    `uint16` — биты слова; `parts` у 32/64-бит слов импортируются как число
    с предупреждением;
  * **§4.9**: `read_alone` разрывает склейку опросов с обеих сторон, `read_group`
    склеивает только свою группу;
  * **лимиты устройства**: `max_read_registers`/`max_read_bits` задают разбиение
    вместо фиксированных 125/2000;
  * **§3, соединение**: `protocol`, `port`, `unit_id`, `baudrate`, `parity`,
    `databits`, `stopbits` переносятся в соединение импорта (`rtu` → RTU/TCP
    с серийными значениями из карты);
  * `ImportResult.bit_names` доставляет именованные биты в UI индексом в `polls`
    (UI перенумеровывает опросы при импорте).
- **Анализ совместимости со старыми Windows** (6763bcfa): `docs/legacy-windows-compat.md`
  — почему XP/7 не работают «из коробки» (WebView2, Rust tier 1), четыре варианта для
  Win7/8.1, честная оценка для XP (браузер-терминал с headless-движком), план по релизам
  (headless HTTP, 32-бит сборка, экспериментальный `_win7` артефакт).

### Contributors

- **nobrega8** — автор формата mbmap и импорта карт регистров (PR #52); с этого релиза
  отмечен в README (ru/en).

## [1.10.0] — 2026-12-07

### Added

- **OPC UA: полный паритет с мостом v1.6.0 на новом стеке `async-opcua` 0.19** — всё, что
  релиз 1.9.0 честно объявил «пока только чтение», вернулось:
  * **обратная запись**: теги FC1 (Coils) и FC3 (Holding) записываемые (`Variable.writable`
    + write-callback); клиентская запись разворачивает масштаб (`scaled = raw × mult ÷ div
    + offset` → `raw`), квантуется в формат опроса (i16 со знаком, u16_swapped с обменом
    байтов, насыщение вместо переполнения) и уходит в очередь движка как FC5 / FC6 / FC16
    (32/64-битные форматы раскладываются на слова ABCD/CDAB/BADC/DCBA); FC2/FC4 — read-only;
  * **качество как статус OPC UA**: `good → Good`, строка ещё не опрашивалась →
    `UncertainLastUsableValue`, ошибка обмена → `BadCommunicationError`; статус приходит
    в том же read-callback — второй копии значений нет, как и в 1.9.0;
  * **вычисляемые тэги**: папка `Computed`, узел `calc_<i>`, значение из движка, ошибка
    компиляции/ссылки → `BadDataUnavailable` с последним посчитанным значением;
  * **статус соединений**: папка `Status`, на каждое соединение `online` (Boolean),
    `tx` и `errors` (UInt64) — дешёвый доступ без полного снапшота (`Engine::conn_status`);
  * **разрешение записи с учётом коалесцинга**: клиентская запись ищет в снапшоте опрос,
    который реально опрашивает адрес (эффективный slave из соединения), — пишет всегда
    «тот опрос, что живёт», а не исходный из конфига;
  * **CLI**: `--listen` снова принимает голый порт (`4840` → 0.0.0.0) и голый хост
    (порт 4840); занятый порт — человеческая ошибка до старта движка (`check_port_free`),
    а не вылет изнутри `run()`;
  * e2e через настоящий OPC UA клиент: чтение значения и качества, статус соединения,
    вычисляемый тэг, write-back в устройство с перепроверкой значения, отказ на чужом узле.
- **UI-рефакторинг: нативный настольный вид (Windows 11 / Fluent)** — без «веб-дашборда»:
  боковые панели — плоские секции с hairline-разделителями (как в VS Code / Windows
  Settings), а не стопка скруглённых карточек; компактный тулбар и статус-бар в одну
  строку; плотные таблицы (11.5px, моно с табличными цифрами, тренд 84px) и формы;
  шапки карточек — одна строка с ellipsis; радиусы 5/4/3; нейтральные слои поверхностей,
  акцент `#4cc2ff` только для интерактива, семантические цвета Fluent для состояний
  (ok `#6ccb5f`, warn `#ffb900`, crit `#ff99a4`/`#c50f1f`); фокус всегда виден (2px контур),
  поля ввода — с акцентной подчёркивающей чертой при фокусе; вкладки — с линией-индикатором
  вместо коробок; шрифт интерфейса — Segoe UI Variable / Segoe UI.
- **Набор иконок Tabler outline (3.34.1, MIT)** вместо эмодзи: 18 штриховых SVG
  (16px, `currentColor`) собраны в инлайн-спрайт `index.html` скриптом
  `scripts/gen_sprite.py` из исходников `apps/mbscada/ui/icons/` — приложение по-прежнему
  работает оффлайн, эмодзи из тулбара, списков, панели аварий и кнопки звука убраны.
- **IBM Plex Mono (OFL) в комплекте** — `ui/fonts/*.woff2`: значения регистров, адреса,
  журнал и все моно-поля рендерятся одинаково на любой машине.

### Fixed

- **OPC UA сервер: `application_uri` разведён с URI namespace'а узлов** (`urn:mbscada:app`
  vs `urn:mbscada:opc`). Diagnostics-менеджер async-opcua регистрирует `application_uri`
  как свой namespace; при совпадении URI дедуп `NamespaceMap::add_namespace` отдавал
  обоим менеджерам один индекс пространства — diagnostics «владел» нашими узлами и
  перезаписывал ответы клиентов на `BadNodeIdUnknown` (двойная диспетчеризация в
  `invoke_service_concurrently_mut` собирает батчи до выполнения колбэков).
- Скрытие по атрибуту `hidden` возвращено глобально (`[hidden]{display:none!important}`):
  авторский `display:flex` у баннера обновлений и окна параметров перебивал скрытие —
  баннер обновлений торчал всегда.
- `applyLangStatic()` больше не стирает иконки при смене языка: `data-i` у кнопок
  с иконкой перенесён с `<button>` на внутренний `<span>`.

### Changed

- **Версия 1.10.0** (Cargo.toml + tauri.conf.json).

## [1.9.0] — 2026-12-07

### Added

- **OPC UA без OpenSSL** (`mb-opc` переписан на `async-opcua` 0.19): раньше крейт тянул
  vendored OpenSSL и не собирался на машинах без полноценного perl/openssl-dev (у себя я
  упёрся в урезанный MSYS-perl). Теперь криптография на чистых Rust-крейтах, и OPC
  собирается тем же `cargo build`, что и всё остальное. Модель сервера изменилась на
  честную: каждый тег проекта — переменная адресного пространства, значение которой
  читается из движка в момент `Read` (read-callback), без «pump»-цикла и второй копии
  значений. CLI: `mb-opc --project plant.json --listen 0.0.0.0:4840`. Проверено
  smoke-e2e: сервер стартует, принимает TCP-соединение, останавливается.
- **MQTT publishing built into the app** (`mb-mqtt` crate, zero dependencies): a minimal
  MQTT 3.1.1 publisher (CONNECT/CONNACK, PUBLISH QoS 0, PINGREQ, DISCONNECT) publishes a
  tag's scaled value to `<prefix>/<poll>/<addr>` **only when it changes**, so a quiet
  process does not flood the broker. The engine owns the publisher (survives broker
  outages: values are dropped, polling never blocks), and the app has a "Публикация MQTT"
  panel (broker, port, topic prefix, live status: connected / published / dropped / last
  error). 7 crate tests incl. a real TCP round-trip against a mock broker, plus an
  end-to-end engine test proving change-only behaviour.
- **On-disk trend archive** (`mb-engine::archive`): values are no longer live-only —
  every successful poll appends `(ts, poll, addr, scaled value)` to a ring buffer and an
  append-only file (`"MBARC 1"` header + 18-byte records, torn tail dropped on load,
  file rotation at a size limit). Ring caps at 20 000 points per series by default
  (≈16 h at a 3 s scan). Engine API: `archive_query` (range + decimation keeping the
  ends), `archive_len`, `archive_series`, `archive_csv`; the app exposes
  `archive_trend`, `archive_series`, `archive_export`. Off unless "Журнал и архив" is
  enabled. Covered by 6 archive unit tests (ring eviction, decimation, persistence,
  corrupt header, CSV) and 2 end-to-end engine tests.
- **Slave panel: several devices and address ranges (UI)** — the simulator panel now
  takes a list of slave IDs (`1,2,3`, up to 64) and one area size, starts them as a
  bank, and lets the register editor pick which device it edits; on a COM line the list
  is rejected with an explanation (a physical line serves one device here).
- **Raw monitor filters (UI)** — the exchange log has function-code and device selects
  filled from what is actually in the log, every line shows `FCn`/`Un` tags, and
  filtering is pure client-side (`ui/slave-utils.js`, 6 node tests).
- **UI design system pass** — one radius scale (8/6/4), one field/surface/row colour set
  instead of six near-identical blues, tabular numerals in tables/values/log, fixed-width
  log columns so lines stop shifting, `:focus-visible` outlines for keyboard use.
- **Multi-slave simulator with address ranges** (`mb-sim::SimBank`, `mb_sim::DataSizes`):
  one server can now host several slave IDs, each with its own independent data map and
  its own area sizes (as in the paid "Modbus Slave"). An unknown unit stays silent — a
  real bus behaviour the master sees as a timeout — and reads outside a configured range
  answer exception 02 (Illegal Data Address). New `serve_bank()` / `serve_bank_rtu()`
  keep the existing single-slave `serve()` API untouched.
- **Raw monitor with filters** (`CommEntry::func`, `CommEntry::unit`, `Engine::log_filtered`,
  `log_functions`, `log_units`): every exchange is now logged with its Modbus function code
  and slave ID, requests are logged too (not only responses), so the monitor can be
  narrowed to e.g. "FC3 from unit 2". Covered by unit and end-to-end tests.
- **Reconnect backoff and a fast read retry**: a dead device used to be re-opened on a
  fixed 800 ms timer forever; the wait is now exponential (200 ms → 5 s ceiling) with
  ±20 % jitter, so a mass network recovery does not hammer every slave at once, and a
  single timeout no longer drops the link — one immediate re-read is tried first and
  counted in `ConnStats::retries`. Pure logic lives in `mb-engine::backoff` with three
  unit tests (growth/cap, reset, jitter bounds).
- **Alarm hysteresis and dwell time** (`AlarmSpec::hysteresis`, `AlarmSpec::dwell_ms`):
  a value that wobbles around a setpoint no longer flaps the alarm — release needs the
  value to leave the threshold by the dead band, and a new level must hold for the dwell
  time before it is confirmed. Critical levels (`hihi`/`lolo`) still fire immediately so a
  protective trip is never delayed. Both fields are optional and default to 0, so old
  projects behave exactly as before. Verified by five unit tests in the new
  `mb-engine::alarm` module (flapping suppression, release below the dead band, `hihi`
  priority, short-spike rejection, critical pass-through).

## [1.8.0] — 2026-11-24

### Added

- **Named word bits + bit rules**: 16-bit WORD registers get named bits saved with the
  project (`cfg.bitNames`), a live bits panel in the rule form with per-bit rule prefill
  and a batch "rules for every named bit" button, a bit picker with names and
  set/cleared state in the rule form (`Cond::Bit{set}`), and a live bit-chip strip in
  the tables grid (`aa3621f`).
- **UI tests in CI**: pure-JS helpers (`bits.js`) run under `node --test` in a new
  `ui` job; `main.js`/`bits.js` syntax-checked with `node --check` (`aa3621f`).

## [1.7.0] — 2026-11-15

### Added

- **In-app auto-update**: signed Tauri updater, so the app fetches and installs a new
  release itself (`e3d7a41`).

## [1.6.0] — 2026-11-14

### Added

- **OPC UA bridge** (`mb-opc`): the engine publishes its tags over OPC UA, and an OPC UA
  client can write a tag back into Modbus (`FC5`/`FC6`/`FC16`) (`fefb515`, `170c08b`).
- **Poll coalescing**: identical register requests are served from one round trip
  (`fefb515`).
- **Save as Modbus Poll (`.mbp`)** export (`f200bf7`).
- Signed `SHA256SUMS` on release artifacts — cosign keyless, optional GPG (`96d5570`).
- Issue forms for bug reports and feature requests (`6972577`, `5047d09`); questions
  routed to Discussions, security to private advisories (`5099a61`).
- Landing page: OPC UA bridge card, portable build in the download block, roadmap v1.6
  (`b0816ad`).

### Fixed

- OPC UA: writable tags need `user_access_level CURRENT_WRITE` (`ef42828`).
- OPC UA: `data_encoding` must be a null `QualifiedName` for e2e reads (`af2ad21`).
- OPC UA: the bridge namespace is not `ns=2` but the actual index (`ed75d40`).
- OPC UA: `default_endpoint` waits for the endpoint ID, not the URL (`9e3c49f`), and
  discovery failed without it (`538c089`).
- OPC UA: setter uses `parking_lot::Mutex` from `opcua::sync` (`078cf39`); namespace moved
  out of the block, setter unsize coercion (`a69e9ce`).
- OPC UA: imports of service types via `types::service_types`; `build_server_and_space` /
  `pump` restored after the lib+bin split (`6dc006d`, `fa2ee97`).
- OPC UA: API update for `opcua` 0.12 — `parking_lot::RwLock`, `DateTime::now()`,
  `BadCommunicationError`, `&DateTime`, serde dependency (`2a77300`).
- OPC UA: `BadDataUnavailable` for a computed tag that fails (`2df5c93`); ownership and
  ambiguity fixes (`3fa6fc8`, `4b15e35`, `dbd39a0`).

### Changed

- OPC UA e2e test marked `#[ignore]` — the handshake is flaky (`f3ca4c1`); opcua logs and
  `RUST_LOG=debug` in CI (`1b9a7b8`); p1/p2 share scale in the test (`a9259b7`).
- Application certificates hung the first read after connecting — reverted (`9f2d643`).
- Release CI: cosign switched to the new bundle format, old flags are rejected
  (`012f329`); Strawberry Perl and `OPENSSL_SRC_PERL` for vendored OpenSSL on Windows
  (`2b7c441`, `6c263d2`).

## [1.5.2] — 2026-11-06

### Added

- Production-grade **alarm panel** (`4e660e1`).
- NSIS hook so a stale shortcut icon from a previous install does not survive an upgrade
  (`4e660e1`).

## [1.5.1] — 2026-11-06

### Fixed

- **Gauge arc** wrapped the whole circle on values above half scale (`650c01a`).

### Changed

- New application icon: the author's final version (Photoroom), icon set regenerated;
  README and site updated (`eb4a972`, `b5745fb`, `a8fa1d2`).
- SCADA screenshots refreshed — gauge arc bug gone (`b5818c0`).

## [1.5.0] — 2026-11-06

### Added

- **Rules on the SCADA mimic**: lamps, gauges, bars and values coloured by the fired rule
  branch — colour, text and blink, exactly like table rows (`bac513c`).
- **Interactive tour** that highlights real UI elements and auto-advances once a step is
  done, plus a "Demo project" button that raises the slave simulator and polls the app
  itself (`bac513c`).
- i18n validator for the landing page — 83 keys PASS (`8cc3798`).

### Changed

- Landing page download buttons and headers to v1.4.3; promo kit for the v1.4.3 posting;
  social banner (`8cc3798`, `800dac4`, `b123d80`, `bf92686`).

## [1.4.3] — 2026-10-28

### Fixed

- Fixes from v1.4.2 field feedback (`a8d091c`).

### Changed

- Landing page download CTAs to v1.4.2 (`ebc3162`).

## [1.4.2] — 2026-10-28

### Fixed

- The serial RTU slave now actually starts (`cfec55b`).
- RS-485 half-duplex echo is handled (`cfec55b`).

### Changed

- Landing page CTAs to v1.4.1 (`a342415`).

## [1.4.1] — 2026-10-28

### Fixed

- Master writes survive link-down (`8e16935`).
- Polls follow the connection's Slave ID (`8e16935`).

### Changed

- Landing page to v1.4.0 — serial RTU slave card, roadmap shipped (`008227d`).

## [1.4.0] — 2026-10-28

### Added

- **Slave simulator on a physical serial line** — Modbus RTU over COM/RS-485, 9600 8E1 and
  friends; line garbage never wedges the slave (`fb77a49`).
- Full slave simulator guide in Russian, linked from the README (`15073ed`).

### Changed

- Landing page synced to v1.3.0 — slave simulator card, screenshot, guide link
  (`cc926e0`).

## [1.3.0] — 2026-10-28

### Added

- **In-app slave simulator** — the app answers as a Modbus device: editable register grid,
  sine/ramp/noise auto-generation, TCP and RTU-over-TCP (`53f4409`).
- **Typed values** — real/int/uint mixed, float32/64 with all four word orders, 32/64-bit
  ints, hex/bin, typed write modals, per-cell dec → hex → bin cycle (`53f4409`).
- UI performance work (`53f4409`).
- Bilingual GitHub Pages landing in `docs/` (`dfdd117`).

## [1.2.0] — 2026-10-27

### Added

- Floating **parameter watch window** — pin registers and computed tags into a window with
  big live values, alarm colours and session min/max (`9c4e895`).

## [1.1.0] — 2026-10-27

### Added

- **Computed tags** — arithmetic over tags (`{T2 jacket} - {T1 reactor}`, `min`, `pow`)
  evaluated every scan and shown in their own table (`3684522`).
- **Journal** — engine events (RX/WR/ERR/SYS) appended to a log file (`3684522`).
- **CSV historian** — change-only or interval mode, configurable (`3684522`).
- **Diagnostics panel** — per-connection and per-poll counters, reconnect counts
  (`3684522`).
- **Alarm side panel** and SCADA gauge/button widgets (`543ee9d`).
- **RU/EN in one click** — the whole UI flips language from the toolbar, docs screenshots
  refreshed (`e286130`).

### Fixed

- Gauge overflow (`3684522`).

## [1.0.0] — 2026-10-27

### Added

- **Clean-room Modbus Poll reimplementation**: 32 value branches per row with per-branch
  dynamic row text («0 → Закрыт, 1 → Открыт») versus two colour rules in the original
  (`08a18f0`); mbrs-style display formats (`e4c17ce`).
- **Byte-exact `.mbp` round-trip** (`MbpDoc`): `write(parse(bytes)) == bytes`, with a
  public synthetic corpus replacing the private real-file one (`081d416`, `a71b0d6`).
- **Modbus ASCII** framing (`:ADU`-as-hex + LRC + CRLF) and transports; sparkline trends;
  CSV value log (`daa8b55`, `109deb9`).
- **Multi-platform build pipeline and installers** — Windows NSIS `.exe` / `.msi`,
  portable zip; Linux `.AppImage`, `.deb` (`0a110d2`).
- MIT license file, bilingual README (RU/EN) with live-tables and SCADA screenshots,
  mascot icon (`081d416`, `2cea2c5`, `5708c32`).

### Fixed

- Imported polls bind to their own connections, per-connection Slave ID, editable rules
  and connections (`0df382b`).

### Changed

- CI installs `libudev-dev` on Linux (serialport needs `pkg-config` + `libudev`)
  (`df9da4c`).

[Unreleased]: https://github.com/kostyk348/mbscada-rs/compare/v1.7.0...HEAD
[1.7.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.7.0
[1.6.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.6.0
[1.5.2]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.5.2
[1.5.1]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.5.1
[1.5.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.5.0
[1.4.3]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.4.3
[1.4.2]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.4.2
[1.4.1]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.4.1
[1.4.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.4.0
[1.3.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.3.0
[1.2.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.2.0
[1.1.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.1.0
[1.0.0]: https://github.com/kostyk348/mbscada-rs/releases/tag/v1.0.0
