# mbSCADA v1.29.0 — масштаб интерфейса, регулируемые панели и адаптивный каркас

## RU

Удобство и масштабируемость интерфейса на любом экране и при любом системном
масштабе: собственный масштаб UI 80–200 %, перетаскиваемые/скрываемые боковые
панели и адаптивная вёрстка, которая переживает узкое окно и сильный зум.
Включает исправление импорта `.mbmap` из v1.28.1 (описания и кнопка «Карта»).

### Масштаб интерфейса

- **Селект масштаба в тулбаре** (80 / 90 / 100 / 110 / 125 / 150 / 175 / 200 %)
  и горячие клавиши **`Ctrl+=` / `Ctrl+−` / `Ctrl+0`** (сброс на 100 %); шаг — по
  пресетам, клавиши работают и из полей ввода, и при открытых вкладках.
- Масштаб применяется **нативным зумом WebView** (новая Tauri-команда
  `set_ui_zoom(window, scale)` с ограничением 0.8–2.0): CSS-viewport реально
  меняет размер, поэтому layout, таблицы, модалки и `window.innerWidth` для
  JS/DOM согласованы (не CSS `zoom`, который ломает `100vh` и координаты).
- Выбор сохраняется в `localStorage` (`mbscada.uiScale`) и применяется при
  старте; в моке/без Tauri остаётся только метка, приложение не падает.
- `ui-shell.js` (dual-модуль, без DOM/Tauri) — чистые функции `clampScale`,
  `stepScale`, `scaleLabel`, `parseScale`, покрыты тестами.

### Боковые панели и адаптивный каркас

- **Сплиттеры** между центром и панелями: тянем мышью, ширина ограничивается
  так, чтобы центру оставалось ≥ 420 px; **двойной клик / `Home`** — сброс к
  ширине по умолчанию, `←`/`→` на фокусе сплиттера — шаг 16 px. Ширины
  сохраняются (`mbscada.leftW`, `mbscada.rightW`).
- **Кнопки панелей в тулбаре** (иконки слева/справа от версии): скрыть/показать
  левую и правую панели; состояние запоминается (`mbscada.leftOpen/rightOpen`).
- **Узкий режим** (`innerWidth < 980` CSS px — маленькое окно или зум 150–200 %):
  панели автоматически прячутся, центр занимает всю ширину; кнопки в тулбаре
  открывают нужную панель **поверх** центра (одна за раз), повторный клик или
  переключение на другую закрывает; возврат к широкому окну восстанавливает
  прежние ширины/видимость.
- **Адаптивная вёрстка**: ширины панелей — `clamp(…vw…)`; сетка карточек
  `minmax(min(100%, Npx), 1fr)` (380 → 340 → 300 → одна колонка); на узких
  окнах заголовки карточек переносятся, отступы уменьшаются; модалки ограничены
  `calc(100vw/100vh − 24px)`.
- **Компактный тулбар**: вторичные действия при ширине ≤ 1400 px становятся
  иконками (подписи остаются в `title`), версия при ≤ 1500 px скрыта; тулбар
  снова помещается в одну строку на 1024–1440 px и не съедает высоту таблиц.
- **Справка `F1`** дополнена строкой про масштаб; локализация ru/en/es/pt
  (`scale-title`, `panel-left-title`, `panel-right-title`, `kb-h-scale`).

### Тесты и проверка

- `node --test apps/mbscada/ui/*.test.cjs` → **66 tests, 66 pass** (+5 новых:
  `ui-shell.test.cjs`: clamp/пресеты/подписи/парсинг сохранённого, ограничения
  ширин панелей, разметка контролов/порядок скриптов, подключение в `main.js`,
  ключи локалей).
- `cargo check -p mbscada` (Tauri, включая новую команду `set_ui_zoom`) — чисто.
- Браузерный мок UI: ширины 1360/1440 — тулбар 35 px в одну строку; 1024 —
  панели 312/284 px, центр 418 px без горизонтального скролла; 900 — узкий
  режим, панели скрыты, кнопка открывает левую панель поверх центра (372 px);
  перетаскивание сплиттера и сохранение ширины работают; `Ctrl+=`/`Ctrl+−`/
  `Ctrl+0` и селект меняют значение/сохраняют `mbscada.uiScale`.
- Rust-часть не менялась с v1.28.1: `cargo test --workspace --exclude mbscada`
  — 225 passed; импорт `.mbmap` с описаниями исправлен в v1.28.1.

### Ограничения

- Нативный зум WebView нельзя проверить в браузерном моке (там `set_ui_zoom`
  заглушка); проверено на уровне Rust-компиляции и логики UI (метка/сохранение/
  адаптация по ширине мока).
- В узком режиме открыта максимум одна боковая панель (поверх центра); это
  сознательный выбор для малых окон/зума — обе панели одновременно доступны на
  ширине ≥ 980 CSS px.
- Ширины панелей и масштаб хранятся на рабочей станции (`localStorage`), в файл
  проекта не пишутся; версия приложения скрыта в тулбаре при ширине ≤ 1500 px.
- Горячие клавиши масштаба не действуют, пока открыта модалка/меню (как и
  остальные Ctrl-шорткаты при `kbModalOpen`).

## EN

Interface ergonomics and scalability on any screen and system scale: a built-in
80–200 % UI scale, resizable/hideable side panels, and a responsive frame that
survives narrow windows and high zoom. Includes the v1.28.1 `.mbmap` import fix
(descriptions and the Map button).

### UI scale

- **Toolbar scale select** (80 / 90 / 100 / 110 / 125 / 150 / 175 / 200 %) and
  **`Ctrl+=` / `Ctrl+−` / `Ctrl+0`** (reset to 100 %); preset stepping, works
  from inputs and across tabs.
- Scale is applied as **native WebView zoom** (new Tauri command
  `set_ui_zoom(window, scale)`, clamped 0.8–2.0): the CSS viewport really
  changes, so layout, tables, modals and `window.innerWidth` in JS stay
  consistent (unlike CSS `zoom`, which breaks `100vh` and pointer coordinates).
- The choice persists in `localStorage` (`mbscada.uiScale`) and is applied on
  start; without Tauri (mock) the label still updates and nothing throws.
- `ui-shell.js` (dual browser/node module, no DOM/Tauri): pure `clampScale`,
  `stepScale`, `scaleLabel`, `parseScale`, covered by tests.

### Side panels and responsive frame

- **Splitters** between the center and each panel: drag with the mouse, widths
  are clamped so the center keeps ≥ 420 px; **double-click / `Home`** resets to
  the default width, `←`/`→` while the splitter is focused moves 16 px. Widths
  persist in `localStorage` (`mbscada.leftW`, `mbscada.rightW`).
- **Toolbar panel toggles** (icons on either side of the version badge) hide or
  show the left/right panel; the state persists (`mbscada.leftOpen/rightOpen`).
- **Narrow mode** (`innerWidth < 980` CSS px — small window or 150–200 % zoom):
  panels auto-hide and the center gets the full width; the toolbar buttons open
  one panel **over** the center at a time, clicking again or the other button
  closes it; returning to a wide window restores the stored widths/visibility.
- **Responsive CSS**: panel widths use `clamp(…vw…)`; card grids use
  `minmax(min(100%, Npx), 1fr)` (380 → 340 → 300 → one column); on narrow
  windows card headers wrap and paddings shrink; modal boxes are capped at
  `calc(100vw/100vh − 24px)`.
- **Compact toolbar**: secondary actions turn into icon buttons with `title`
  tooltips at ≤ 1400 px, the version badge hides at ≤ 1500 px; the toolbar is a
  single 35 px row again at 1024–1440 px and leaves height to the tables.
- **`F1` help** gained the scale shortcut line; ru/en/es/pt localization
  (`scale-title`, `panel-left-title`, `panel-right-title`, `kb-h-scale`).

### Tests and verification

- `node --test apps/mbscada/ui/*.test.cjs` → **66 tests, 66 pass** (+5 new in
  `ui-shell.test.cjs`: clamp/presets/labels/stored parsing, panel width limits,
  control markup/script order, `main.js` wiring, locale keys).
- `cargo check -p mbscada` (Tauri, including the new `set_ui_zoom` command) —
  clean.
- Browser-mock UI: widths 1360/1440 — 35 px single-row toolbar; 1024 — panels
  312/284 px, center 418 px without horizontal overflow; 900 — narrow mode,
  panels hidden, the button opens the left panel over the center (372 px);
  splitter dragging persists the width; `Ctrl+=`/`Ctrl+−`/`Ctrl+0` and the
  select update/persist `mbscada.uiScale`.
- Rust unchanged since v1.28.1: `cargo test --workspace --exclude mbscada` —
  225 passed; `.mbmap` import with descriptions was fixed in v1.28.1.

### Limitations

- Native WebView zoom cannot be exercised in the browser mock (`set_ui_zoom`
  is stubbed there); verified via Rust compile + UI logic (label, persistence,
  responsive layout at mock widths).
- Narrow mode shows at most one side panel at a time (over the center); both
  panels are simultaneously available at widths ≥ 980 CSS px.
- Panel widths and UI scale are per-workstation (`localStorage`), not stored in
  the project file; the version label hides in the toolbar at ≤ 1500 px.
- Scale shortcuts are inactive while a modal/menu is open (same as other Ctrl
  shortcuts under `kbModalOpen`).
