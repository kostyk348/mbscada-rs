// mbSCADA i18n: Project Fluent (FTL) + вендоренный рантайм FluentBundle.
// Источники строк — ui/locales/{ru,en,es,pt}.ftl (загружаются fetch'ем).
// Статический HTML размечается data-i (текст), data-ip (placeholder),
// data-it (title). Динамические строки: t("key") или t("key", {n: "5"})
// (в main.js tfmt — алиас). Язык хранится в localStorage (mbscada.lang).
// Аргументы передаются строками — числа форматтер не переносит по Intl,
// чтобы вид значений совпадал со старым словарным рантаймом.
(function () {
  const LOCALES = ["ru", "en", "es", "pt"];
  const sources = {};   // lang → текст .ftl
  const bundles = {};   // lang → FluentBundle
  let loading = null;

  window.i18nLang = function () {
    const ok = (x) => LOCALES.indexOf(x) >= 0;
    if (ok(window.LANG)) return window.LANG;
    let saved = null;
    try { saved = localStorage.getItem("mbscada.lang"); } catch (e) {}
    if (ok(saved)) return saved;
    const nav = (navigator.language || "ru").toLowerCase();
    if (nav.indexOf("ru") === 0) return "ru";
    if (nav.indexOf("es") === 0) return "es";
    if (nav.indexOf("pt") === 0) return "pt";
    return "en";
  };

  function bundleOf(lang) {
    if (bundles[lang]) return bundles[lang];
    const b = new FluentBundle.FluentBundle(lang, { useIsolating: false });
    if (sources[lang]) {
      const errs = b.addResource(new FluentBundle.FluentResource(sources[lang]));
      if (errs.length) errs.forEach((e) => console.warn("i18n:", e.message));
    }
    bundles[lang] = b;
    return b;
  }

  // Загрузить локали и собрать бандлы; идемпотентно, вызывается из main.js
  // перед первой applyLangStatic().
  window.i18nLoad = function () {
    if (loading) return loading;
    // Версия в URL: ?v=<версия сборки> — иначе WebView2 может отдать
    // закэшированный старый .ftl без новых строк (сырые ключи в UI).
    const de = document.documentElement;
    const ver = encodeURIComponent((de && de.dataset && de.dataset.appVersion) || "1");
    loading = Promise.all(
      LOCALES.map((l) =>
        fetch("locales/" + l + ".ftl?v=" + ver)
          .then((r) => {
            if (!r.ok) throw new Error("HTTP " + r.status + " для " + l + ".ftl");
            return r.text();
          })
          .then((text) => { sources[l] = text; bundleOf(l); })
      )
    );
    return loading;
  };

  function argsToStrings(args) {
    const out = {};
    if (args) {
      for (const k in args) {
        const v = args[k];
        out[k] = typeof v === "number" ? String(v) : v;
      }
    }
    return out;
  }

  window.t = function (key, args) {
    const id = key.replace(/_/g, "-"); // snake_case вызовы → kebab-case FTL
    const lang = window.i18nLang();
    const b = bundles[lang] || bundleOf(lang);
    let m = b.getMessage(id);
    if (!m || !m.value) m = bundleOf("ru").getMessage(id); // фолбэк на ru
    if (!m || !m.value) return key;
    const errs = [];
    const out = b.formatPattern(m.value, argsToStrings(args), errs);
    if (errs.length) errs.forEach((e) => console.warn("i18n:", e.message));
    return out;
  };

  window.applyLangStatic = function () {
    document.querySelectorAll("[data-i]").forEach((el) => { el.textContent = t(el.dataset.i); });
    document.querySelectorAll("[data-ip]").forEach((el) => { el.placeholder = t(el.dataset.ip); });
    document.querySelectorAll("[data-it]").forEach((el) => {
      const txt = t(el.dataset.it);
      el.title = txt;
      // S12: иконочные кнопки без видимого текста получают aria-label.
      if (!el.textContent.trim()) el.setAttribute("aria-label", txt);
    });
    document.documentElement.lang = window.i18nLang();
  };
})();
