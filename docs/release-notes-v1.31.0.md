# mbSCADA v1.31.0 — значения enum из карты прямо в правилах

## RU

Идея: если регистр имеет таблицу значений из `.mbmap` (или `enums` опроса),
не набирать raw-числа руками, а выбирать подпись из карты — и сразу получать
ветки правил на все значения.

### Что добавлено

- **Селекты enum в форме правила.** Для регистров с enum-таблицей (`poll.enums`
  + `Connection.mbmap.registers[].enum_labels`) появляются «Подпись значения»
  (`rEnum`) и «Подпись границы „до“» (`rEnum2`, для диапазонов) с пунктом
  `— вручную —` и вариантами `Label (raw)`. Показываются для условий
  `=` (`eq`), `≠` (`ne`), «в диапазоне» (`in_range`), «вне диапазона»
  (`outside_range`); сравнения порядка `> ≥ < ≤`, биты и «всегда» остаются
  числовыми. Выбор пишет число в `rValue`/`rValue2`; ручной ввод обновляет
  селект (или возвращает «вручную»). При правке правила селекты предвыбираются
  по значению; при смене регистра/условия пересчитываются, числа сохраняются.
- **Панель «Значения карты».** Список значений со счётчиком; клик подставляет
  значение в поле «Значение», Shift-клик (в диапазоне) — в верхнюю границу.
- **Список правил читается по-человечески:** `= Работа (2)`,
  `≠ Стоп (0)`, `0..2 (Стоп..Работа)`, `вне 0..2 (Стоп..Работа)`;
  если значение не из enum — прежний числовой текст. Сигнатура перерисовки
  учитывает enum-подписи, поэтому переимпорт карты обновляет список.
- **Батч «ветки по всем значениям карты».** Создаёт по `eq`-ветке на каждое
  значение enum: имя/сообщение/текст = подпись, цвета/уровень/мигание берутся
  из формы; уже существующие `eq`-ветки на это значение пропускаются, лимит
  32 ветки на регистр соблюдается; в футере — добавлено / уже есть / не
  поместилось.
- **Корректный raw для движка.** Правила по-прежнему хранят числовые значения
  и сравниваются движком с физическим первым u16-регистром (`raw as i64`),
  поэтому ключ enum переводится в этот raw: `u16/hex/bin` — как есть,
  `i16` — знак по модулю 65536 (`-1 → 65535`), `u16_swapped/i16_swapped` —
  обратная перестановка байт. Формат проекта и Rust-схема не менялись.
- **Документация:** раздел правил в `docs/guide-app-ru.md` дополнен примером,
  README.md и README.ru.md — новой возможностью v1.31.0.

### Ограничения

- Только 16-битные форматы `u16 / i16 / hex / bin / u16_swapped /
  i16_swapped`; для 32/64-бит, float и ascii селекты скрыты.
- Используются только `enum_labels` базового регистра; enum'ы частей
  (`parts[].enum_labels`) не объединяются.
- Правила по-прежнему числовые raw — схема проекта не менялась; старые
  проекты и правила читаются без миграции.

### Проверки

- `node --test apps/mbscada/ui/*.test.cjs`: **100/100** (было 84; +16 тестов
  `enum-rules.test.cjs`: hex/dec-ключи, merge/dedupe `poll.enums` + doc,
  signed/swapped маппинг, `formatCond`, `batchPlan` с лимитом/пропусками/
  дублями, UMD-обёртка, статическая проводка index/main, локали, docs).
- Ручная проверка в браузере (локальный мок poll + mbmap): селекты,
  синхронизация ввода, диапазон, Shift-клик, swapped-регистр (`0x0100` →
  raw `1` → `= One (1)`), батч, повторный батч, лимит 32 (добавлено 1,
  не поместилось 3), предвыбор при правке правила.
- Rust-код не менялся с v1.29.0.

## EN

Idea: when a register has an enum table from `.mbmap` (or poll `enums`), don't
type raw numbers — pick the map label in the rule form and generate branches
for every value.

### Added

- **Enum selects in the rule form.** For registers with an enum table
  (`poll.enums` + `Connection.mbmap.registers[].enum_labels`) there are
  «Value label» (`rEnum`) and «Range end label» (`rEnum2`) selects with a
  `— manual —` option and `Label (raw)` entries. Shown for `=` (`eq`),
  `≠` (`ne`), in-range and out-of-range; ordering comparisons `> ≥ < ≤`, bits
  and «always» stay numeric. Picking writes the number into `rValue`/`rValue2`;
  typing a number syncs the select back (or returns to manual). Editing a rule
  preselects matching entries; changing the target register/condition
  recomputes options while keeping numbers.
- **«Map values» panel.** Lists enum values with a counter; click fills the
  value field, Shift-click fills the range upper bound.
- **Readable rule list:** `= Running (2)`, `≠ Off (0)`,
  `0..2 (Off..Running)`, `outside 0..2 (Off..Running)`; falls back to numeric
  text when the value is not in the enum. The render signature includes enum
  labels so re-importing the map refreshes the list.
- **Batch «branches for every map value».** Creates one `eq` branch per enum
  value (name/message/text = label; colours/severity/blink taken from the
  form); existing `eq` branches for the same value are skipped, the 32-branch
  cap is enforced; the footer reports created / already present / did not fit.
- **Correct raw for the engine.** Rules still store numeric values and the
  engine compares them against the physical first u16 register (`raw as i64`),
  so the enum key is mapped to that raw: `u16/hex/bin` as-is, `i16` modulo
  65536 (`-1 → 65535`), `u16_swapped/i16_swapped` byte-swapped back. Project
  format and Rust schema unchanged.
- **Docs:** the rules section in `docs/guide-app-ru.md` gained an example;
  README.md / README.ru.md describe v1.31.0.

### Limitations

- Only 16-bit formats `u16 / i16 / hex / bin / u16_swapped / i16_swapped`;
  32/64-bit, float and ascii hide the enum selects.
- Only base-register `enum_labels` are used; part enums
  (`parts[].enum_labels`) are not merged.
- Rules remain numeric raw values; saved projects need no migration.

### Verification

- `node --test apps/mbscada/ui/*.test.cjs`: **100/100** (was 84; +16 tests in
  `enum-rules.test.cjs`: hex/dec keys, `poll.enums` + doc merge/dedupe,
  signed/swapped mapping, `formatCond`, `batchPlan` with cap/skips/duplicates,
  UMD wrapper, static index/main wiring, locales, docs).
- Manual browser check (local poll + mbmap mock): selects, input sync, ranges,
  Shift-click, swapped register (`0x0100` → raw `1` → `= One (1)`), batch,
  repeated batch, 32-branch cap (1 created, 3 did not fit), preselection when
  editing a rule.
- Rust code unchanged since v1.29.0.
