# mbSCADA v1.30.0 — удобное управление с клавиатуры для всего нового UI

## RU

Возвращено и расширено управление с клавиатуры с учётом функционала v1.28–v1.29:
браузер карты регистров с описаниями, масштаб UI, регулируемые/складываемые
панели, узкий адаптивный режим и стек модальных окон.

### Что изменено

- **Чистый модуль `ui/ui-keys.js`** (`window.UiKeys`, подключён до `main.js`):
  маппинг глобальных действий, навигация карты регистров, закольцовывание Tab,
  стек оверлеев с opener'ом, проверка возврата фокуса. 18 новых node-тестов.
- **Общие сочетания**: `Ctrl/⌘+1…5` — вкладки (Таблицы, Схема, Slave, Монитор,
  Сканер), `F5` — старт/стоп опроса, `Ctrl/⌘+S` / `Ctrl/⌘+O` —
  сохранить/открыть проект, `Ctrl/⌘+K` — квитировать все аварии,
  `Ctrl/⌘+=` / `−` / `0` — масштаб UI 80–200 %, **`Alt+L` / `Alt+R`** —
  показать/скрыть левую/правую панель, `F1` / `?` — справка.
- **Esc-стек и фокус**: `Esc` закрывает самый верхний оверлей (меню строки,
  карта регистров, справка, отчёт, окно записи, настройка элемента, тренд,
  общий modal, тур) и возвращает фокус элементу-открывателю; дублирующие
  Esc-слушатели убраны, локальный Esc в окне записи больше не закрывает карту
  под ним. Пока открыт любой оверлей, фоновые сочетания не срабатывают, а
  поля ввода сохраняют обычный ввод.
- **Браузер карты регистров**: фокус при открытии — в поиске (или на целевой
  карточке при открытии по `ⓘ`); `/` — фокус в поиск; `↑/↓/Home/End` — по
  видимым карточкам регистров; `Enter` — окно записи, если у регистра есть
  `W` и идёт живой опрос, иначе выбор/раскрытие карточки; `Space` (или клик по
  заголовку) — свернуть/развернуть описание; `Tab`/`Shift+Tab` закольцованы
  внутри `.map-box`; `Esc` возвращает фокус на кнопку «Карта»/`ⓘ`; окно записи
  рисуется поверх карты (`html.map-open #modal`). Живая озвучка в `#mapStatus`.
- **Панели и сплиттеры**: `Alt+L`/`Alt+R` переключают панели (в узком режиме
  фокус переезжает в открытую панель и возвращается на кнопку); сплиттеры:
  `←/→` — шаг 16 px, `Shift+←/→` — 64 px, `Home` — сброс к ширине по
  умолчанию, `End` — максимум; обновления `aria-valuenow/min/max/valuetext`,
  `aria-disabled=true`/`tabindex=-1` для скрытой панели и узкого режима;
  ширины сохраняются.
- **Таблицы и аварии**: исправлен off-by-one — первый `↓/Home/←/→` выбирает
  первую строку, `↑/PgUp/End` — последнюю; навигация охватывает мастер,
  плавающие и slave-таблицы; `Enter`/`Space` на карточках аварий и кнопках не
  перехватываются глобальным слоем.
- **Справка и доступность**: справка `F1`/`?` перегруппирована по контекстам
  (Общие / Таблицы и аварии / Карта регистров / Панели и масштаб), переведена
  на ru/en/es/pt; добавлены `aria-keyshortcuts`, `aria-controls`, подсказки;
  видимое кольцо `:focus-visible` у кнопок тулбара и панелей.
- **Документация**: клавиатурные разделы README.md и README.ru.md обновлены
  синхронно; версия/кэш-бастинг подняты до 1.30.0.

### Проверки и ограничения

- `node --test apps/mbscada/ui/*.test.cjs`: **84 tests, 84 pass, 0 fail**
  (было 66, добавлено 18). `ui-shell`, `mbmap`, `i18n`, `i18n-usage`, `trend`,
  `demo` — зелёные.
- Ручной браузерный мок (1440×900 и 900×800 narrow): проверены `F1/?`,
  возврат фокуса, масштаб `Ctrl/⌘`, `Ctrl+2/1`, `Ctrl+K`, `Alt+L/R`, сплиттеры
  (`→`, `Shift+←`, `End`, `Home`, `aria-valuenow`, localStorage), карта
  (поиск, стрелки, `/`, `Space`, `Enter`, запись поверх карты, Esc-стек, Tab
  wrap, возврат фокуса на «Карта»), таблицы (`↓`, `End`, `Enter`, Esc → фокус
  на выбранной строке), контекстное меню строки, narrow-панели, блокировка
  фоновых сочетаний при открытой карте.
- Не проверено headlessly: нативный WebView-зум `set_ui_zoom` и реальные
  системные раскладки/Alt-меню ОС, системные диалоги `Ctrl+S/O`, скринридерные
  анонсы (`aria-live`) и drag сплиттеров мышью. Rust-код не менялся с
  v1.29.0; полный набор Rust-тестов остаётся 225.

## EN

Keyboard control is restored and extended for everything added in v1.28–v1.29:
the register-map browser with descriptions, UI scale, resizable/collapsible
panels, the narrow responsive mode and the overlay stack.

### Changed

- **Pure `ui/ui-keys.js` module** (`window.UiKeys`, loaded before `main.js`):
  global action mapping, register-map navigation, Tab wrap, overlay stack with
  opener and focus-return checks. 18 new node tests.
- **Global shortcuts**: `Ctrl/⌘+1…5` tabs (Tables, Mimic, Slave, Monitor,
  Scanner), `F5` start/stop polling, `Ctrl/⌘+S` / `Ctrl/⌘+O` save/open,
  `Ctrl/⌘+K` acknowledge all alarms, `Ctrl/⌘+=` / `−` / `0` UI scale
  80–200 %, **`Alt+L` / `Alt+R`** show/hide the left/right panel, `F1` / `?`
  help.
- **Esc stack and focus**: `Esc` closes the topmost overlay (row menu, register
  map, help, report, write dialog, widget settings, trend, generic modal, tour)
  and returns focus to the element that opened it; duplicate Esc listeners were
  removed and the local Esc in the write dialog no longer closes the map
  underneath. While any overlay is open, background shortcuts do not fire and
  input fields keep normal typing.
- **Register-map browser**: focus lands in search (or on the target card when
  opened via `ⓘ`); `/` focuses search; `↑/↓/Home/End` walk visible register
  cards; `Enter` opens the write dialog when the register is writable (`W`) and
  has a live poll, otherwise selects/expands the card; `Space` (or clicking the
  header) folds/unfolds its description; `Tab`/`Shift+Tab` wrap inside
  `.map-box`; `Esc` returns focus to the «Map»/`ⓘ` button; the write dialog
  renders above the map (`html.map-open #modal`). Live announcement in
  `#mapStatus`.
- **Panels and splitters**: `Alt+L`/`Alt+R` toggle panels (in narrow mode focus
  moves into the opened panel and returns to the button); splitters: `←/→`
  step 16 px, `Shift+←/→` 64 px, `Home` reset to default, `End` maximum;
  `aria-valuenow/min/max/valuetext` updated; hidden panels and narrow mode set
  `aria-disabled=true`/`tabindex=-1`; widths persist.
- **Tables and alarms**: off-by-one fixed — the first `↓/Home/←/→` selects the
  first row, `↑/PgUp/End` the last; navigation covers master, floating and
  slave tables; `Enter`/`Space` on alarm cards and buttons are not swallowed by
  the global layer.
- **Help and accessibility**: `F1`/`?` help regrouped by context (Global /
  Tables & alarms / Register map / Panels & zoom), localized ru/en/es/pt;
  `aria-keyshortcuts`, `aria-controls`, tooltips added; visible
  `:focus-visible` ring on toolbar and panel buttons.
- **Docs**: keyboard sections of README.md and README.ru.md updated in sync;
  version/cache-busting bumped to 1.30.0.

### Verification and limitations

- `node --test apps/mbscada/ui/*.test.cjs`: **84 tests, 84 pass, 0 fail**
  (was 66, +18). `ui-shell`, `mbmap`, `i18n`, `i18n-usage`, `trend`, `demo`
  suites green.
- Manual browser mock (1440×900 and 900×800 narrow): checked `F1/?`, focus
  return, `Ctrl/⌘` scale, `Ctrl+2/1`, `Ctrl+K`, `Alt+L/R`, splitters (`→`,
  `Shift+←`, `End`, `Home`, `aria-valuenow`, localStorage), map (search,
  arrows, `/`, `Space`, `Enter`, write dialog above the map, Esc stack, Tab
  wrap, focus back to «Map»), tables (`↓`, `End`, `Enter`, Esc → focus on the
  selected row), row context menu, narrow panels, background shortcut blocking
  while the map is open.
- Not testable headlessly: native WebView zoom (`set_ui_zoom`) and real OS
  keyboard layouts/Alt menus, native `Ctrl+S/O` dialogs, screen-reader
  announcements (`aria-live`), mouse dragging of splitters. Rust code is
  unchanged since v1.29.0; the full Rust suite remains 225.
