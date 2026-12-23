# mbSCADA v1.28.1 — исправлен импорт карты `.mbmap` (описания и «Карта» теперь появляются)

## RU

Bugfix к v1.28.0. Причина: `import_paths` возвращал карту в `res.connections[].mbmap`
(с `registers[*].description`, `comment`, `parts`, метаданными), но `doImport` в
`apps/mbscada/ui/main.js` **не переносил `res.connections` в проект** — опросы
привязывались к соединению пользователя, а само соединение оставалось без `mbmap`.
В результате после импорта `.mbmap.json` не было ни кнопки «Карта», ни описаний.

### Что исправлено

- **`MbmapUi.bindImported(cfg, res)`** (`apps/mbscada/ui/mbmap.js`): карта из
  импортированного соединения привязывается к соединению проекта:
  - совпадение `host:port` → берётся оно; иначе первое существующее (как и для
    привязки опросов);
  - если соединений в проекте нет — импортированное соединение с картой
    добавляется в проект;
  - реимпорт карты той же модели в старый проект (где `registers` не было)
    обновляет её `mbmap` и приносит описания;
  - карта другой модели не затирает существующую — создаётся отдельное соединение.
- **`doImport`** вызывает `MbmapUi.bindImported(cfg, res)` до привязки опросов;
  описания/метаданные сохраняются в проекте и сразу видны: кнопка **«Карта»** у
  соединения и в шапке опроса, браузер регистров, тултипы строк и `ⓘ`, окно записи,
  отчёты «Проверить карту» / «Паспорт устройства».
- **Тесты**: +2 node-теста (`bindImported`: привязка к host:port, создание
  соединения в пустом проекте, реимпорт старой карты, другая модель; статическая
  проверка вызова в `doImport`) → `node --test apps/mbscada/ui/*.test.cjs`:
  **61 tests, 61 pass**. E2E в браузерном моке: `doImport` с реальным ответом
  `import_paths` → `cfg.connections[0].mbmap.registers[0].description == "RMS voltage"`,
  кнопка «Карта» появляется, в модалке видно описание.
- Остальное без изменений (движок/парсер v1.28.0, 225 Rust-тестов workspace).

### Ограничения

- Если карта была импортирована до v1.28.0 и уже лежит в сохранённом проекте без
  `registers`, её нужно импортировать заново — реимпорт той же модели обновит
  карту на месте (см. `bindImported`), описания появятся.
- В приложении по-прежнему нет редактирования описаний/заметок карты — только
  чтение из `.mbmap`.

## EN

Bugfix for v1.28.0. `import_paths` returned the map in `res.connections[].mbmap`
(with `registers[*].description`, `comment`, `parts`, metadata), but `doImport`
in `apps/mbscada/ui/main.js` never copied `res.connections` into the project — polls
were bound to the user's connection while the connection itself kept no `mbmap`.
So after importing `.mbmap.json` neither the Map button nor descriptions appeared.

### Fixed

- **`MbmapUi.bindImported(cfg, res)`** (`apps/mbscada/ui/mbmap.js`) attaches the
  imported connection's map to a project connection: exact `host:port` match first,
  else the first existing connection (same rule as poll binding); if the project has
  no connections, the imported connection with its map is added; re-importing the
  same model into an old project (without `registers`) refreshes the map and brings
  descriptions; a map of a different model never overwrites an existing one — it gets
  its own connection.
- **`doImport`** calls `MbmapUi.bindImported(cfg, res)` before poll binding; map and
  descriptions are saved in the project and visible immediately: the **Map** button
  on the connection and poll card header, the register-map browser, row tooltips and
  `ⓘ`, the write dialog, “Check map” / “Device passport” reports.
- **Tests**: +2 node tests (`bindImported`: host:port attach, empty-project
  connection creation, old-map re-import, different model; static call-site check) →
  **61 tests, 61 pass**. Browser-mock E2E: `doImport` with a real `import_paths`
  response yields `cfg.connections[0].mbmap.registers[0].description == "RMS voltage"`,
  the Map button appears and the modal shows the description.
- Engine/parser unchanged from v1.28.0 (225 workspace Rust tests).

### Limitations

- Maps imported before v1.28.0 and stored in a saved project without `registers`
  must be re-imported; re-importing the same model updates the map in place and
  brings descriptions.
- Map descriptions/notes remain read-only inside the app (source of truth is the
  `.mbmap` file).
