# mbSCADA v1.12.0

## RU

Точечный фиксы по отзыву после v1.11.0.

### Fixed

- **Тренд не закрывался** — кнопка ✕, Esc и клик по фону не работали. Причина: HTML-блок
  модалки стоял в разметке *после* тегов `<script>`, и при инициализации элементы ещё
  не существовали — привязки обработчиков молча пропускались. Модалка перенесена выше
  скриптов, инициализация отложена до `DOMContentLoaded`.
- **Белые поля форм — белый текст невидим** («не видно имя»): у текстовых полей не был
  задан фон, и WebView2 рисовал дефолтный белый. Теперь у всех текстовых полей тёмный
  фон, светлая рамка, приглушённый placeholder и акцентная подсветка фокуса — единый
  вид во всех формах.

### Тесты

26 UI node-тестов; все три пути закрытия тренда проверены в браузере.

---

# mbSCADA v1.12.0 (EN)

Targeted fixes from the post-v1.11.0 feedback.

### Fixed

- **The trend modal would not close** — ✕ button, Esc and backdrop click were dead.
  The modal's HTML block sat *after* the `<script>` tags, so at init time the elements
  did not exist yet and handler bindings were silently skipped. The modal block now
  precedes the scripts and initialization is deferred to `DOMContentLoaded`.
- **White input fields — invisible white text** («can't see the name»): text inputs
  had no background, so WebView2 rendered the default white. All text fields now use
  the dark field background, a light border, muted placeholders and an accent focus
  ring — consistent across every form.

### Tests

26 UI node tests; all three ways of closing the trend verified in a browser.
