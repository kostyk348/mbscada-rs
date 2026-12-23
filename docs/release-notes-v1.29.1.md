# mbSCADA v1.29.1 — шапка карты регистров больше не сплющивается (описание и заметки видны)

## RU

Исправление модалки «Карта регистров» (v1.28–v1.29.0): в невысоком окне
блок метаданных карты сжимался flex-раскладкой почти до высоты одной строки,
поэтому описание и заметки карты были не видны (заголовок и первая строка
обрезались). Теперь шапка карты читается на любом размере окна.

### Что изменено

- **Модалка карты** (`styles.css`):
  - `.map-meta`, шапка, фильтры, счётчик и кнопки — `flex: 0 0 auto` (не
    сжимаются); высота метаданных `max-height: 24vh; min-height: 50px` с
    внутренней прокруткой, а не схлопыванием;
  - `.map-box` — `max-height: 92vh`, при нехватке высоты прокручивается сама
    модалка (`overflow-y: auto`);
  - `.map-body` (список регистров) — `flex: 1 1 auto; min-height: 90px` со своей
    прокруткой; на окне 1290×432 метаданные получают 104 px, список — 131 px.
- **Порядок паспорта карты** (`main.js`, `mapMetaHTML`): производитель/модель и
  модели → **описание** → **заметки** → технические поля (ревизия, прошивка,
  источник, сайт, identify). Описание и заметки теперь видны в шапке сразу, даже
  если метаданные приходится прокручивать.
- **Тесты**: `node --test apps/mbscada/ui/*.test.cjs` — 66/66; браузерный мок
  1290×432: `#mapMeta` высота 104 px, `.map-meta-desc` полностью внутри видимой
  области (`descVisible=true`), список регистров — 131 px со своим скроллом.
  Rust-код не менялся с v1.29.0.

### Ограничения

- Шапка метаданных при нехватке высоты остаётся прокручиваемой (24vh): на очень
  низком окне технические поля (ревизия/прошивка/источник) нужно прокрутить
  внутри шапки; описание и заметки идут в ней первыми.
- Остальное — без изменений от v1.29.0.

## EN

Fixes the “Register map” modal (v1.28–v1.29.0): in a short window the map
metadata block was flex-shrunk to roughly one clipped line, so the map
description and notes were invisible (the header and first row were cut off).
The map header is now readable at any window size.

### Changed

- **Map modal** (`styles.css`):
  - `.map-meta`, header, filters, counter and buttons are `flex: 0 0 auto`
    (never shrink); metadata height is `max-height: 24vh; min-height: 50px`
    with its own scroll instead of collapsing;
  - `.map-box` is `max-height: 92vh` and scrolls itself when height is tight
    (`overflow-y: auto`);
  - `.map-body` (register list) is `flex: 1 1 auto; min-height: 90px` with its
    own scroll; at 1290×432 the metadata gets 104 px and the list 131 px.
- **Passport order** (`main.js`, `mapMetaHTML`): vendor/model + models →
  **description** → **notes** → technical fields (revision, firmware, source,
  website, identify). Description and notes are visible right away even when
  the header needs scrolling.
- **Tests**: `node --test apps/mbscada/ui/*.test.cjs` — 66/66; browser mock at
  1290×432: `#mapMeta` is 104 px high, `.map-meta-desc` is fully inside the
  visible area (`descVisible=true`), the register list is 131 px with its own
  scroll. Rust code unchanged since v1.29.0.

### Limitations

- The metadata header stays scrollable when space is tight (24vh): on very
  short windows the technical fields (revision/firmware/source) need scrolling
  inside the header; description and notes come first.
- Everything else is unchanged from v1.29.0.
