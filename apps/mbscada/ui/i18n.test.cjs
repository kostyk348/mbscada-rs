"use strict";
// Локализация на Project Fluent: паритет .ftl-файлов по сообщениям и
// плейсхолдерам + раундтрип форматирования через вендоренный FluentBundle
// + проверка t()/i18nLoad из i18n.js (fetch замокан на файлы).
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const test = require("node:test");
const assert = require("node:assert");

const UI = __dirname;
const FB = (() => {
  const sandbox = {};
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(UI, "vendor/fluent-bundle.js"), "utf8"), sandbox);
  return sandbox.FluentBundle;
})();

const LOCALES = ["ru", "en", "es", "pt"];
const ftl = Object.fromEntries(
  LOCALES.map((l) => [l, fs.readFileSync(path.join(UI, "locales/" + l + ".ftl"), "utf8")])
);
const idsOf = (src) =>
  [...src.matchAll(/^([a-zA-Z][a-zA-Z0-9-]*)\s*=/gm)].map((m) => m[1]);

function bundleOf(lang) {
  const b = new FB.FluentBundle(lang, { useIsolating: false });
  const errs = b.addResource(new FB.FluentResource(ftl[lang]));
  // errs — массив из vm-реалма: deepStrictEqual сравнивает прототипы и
  // падает на «reference-equal», поэтому проверяем длину
  assert.strictEqual(errs.length, 0, lang + ": ошибки парса FTL: " + errs.map((e) => e.message).join("; "));
  return b;
}
const bundles = Object.fromEntries(LOCALES.map((l) => [l, bundleOf(l)]));

function blockOf(src, id) {
  // тело сообщения: от начала строки id до следующего сообщения верхнего уровня
  const m = src.match(new RegExp("^" + id + "\\s*=([\\s\\S]*?)(?=\\n[a-zA-Z][a-zA-Z0-9-]*\\s*=|\\n#|\\n$|$)", "m"));
  return m ? m[0] : "";
}
const phOf = (chunk) =>
  [...chunk.matchAll(/\{\s*\$([A-Za-z]+)\s*\}/g)].map((m) => m[1]).sort().join(",");

test("все четыре .ftl содержат одинаковый набор сообщений", () => {
  const ru = idsOf(ftl.ru).sort();
  assert.ok(ru.length > 400, "в ru.ftl подозрительно мало сообщений: " + ru.length);
  for (const l of ["en", "es", "pt"]) {
    assert.deepStrictEqual(idsOf(ftl[l]).sort(), ru, `locale ${l}: набор id не совпадает с ru`);
  }
});

test("плейсхолдеры каждого сообщения совпадают с ru", () => {
  for (const id of idsOf(ftl.ru)) {
    const want = phOf(blockOf(ftl.ru, id));
    for (const l of ["en", "es", "pt"]) {
      assert.strictEqual(
        phOf(blockOf(ftl[l], id)),
        want,
        `${l}: ${id} — плейсхолдеры отличаются от ru (${want})`
      );
    }
  }
});

test("форматирование: подстановки, литеральные скобки, краевые пробелы", () => {
  const f = (lang, id, args) => {
    const m = bundles[lang].getMessage(id);
    assert.ok(m && m.value, lang + ": нет сообщения " + id);
    return bundles[lang].formatPattern(m.value, args || {});
  };
  assert.strictEqual(
    f("ru", "imp-summary", { n: "3", ok: "2", bad: "1", p: "5" }),
    "Импорт: 3 записей — ок 2, ошибок 1; +5 опросов → ваши соединения (из файлов не добавляются)"
  );
  assert.strictEqual(
    f("ru", "write-title", { func: "FC06", addr: 100, name: "Уставка", cur: "42" }),
    "Запись FC06 @ 100\nУставка\nтекущее: 42"
  );
  const hint = f("ru", "calc-hint");
  assert.ok(hint.includes("{T2 jacket}"), "литерал {T2 jacket} потерян");
  assert.ok(hint.includes("p{опрос}:{адрес}"), "литерал алиаса потерян");
  assert.ok(hint.includes("в {} по имени"), "литерал {} потерян");
  assert.strictEqual(f("ru", "bits-prefill").endsWith("бит "), true, "хвостовой пробел потерян");
  assert.strictEqual(f("ru", "scan-found", { N: "7" }), "ответили: 7");
  assert.strictEqual(f("es", "scan-found", { N: "7" }), "respondieron: 7");
  assert.strictEqual(f("pt", "p-conns"), "Conexões");
  assert.ok(f("es", "calc-hint").includes("p{poll}:{addr}"));
});

test("t() и i18nLoad(): fetch замокан, переключение языков работает", async () => {
  const sandbox = {
    window: {},
    navigator: { language: "ru" },
    localStorage: { getItem: () => null, setItem: () => {} },
    document: { querySelectorAll: () => [], documentElement: {} },
    FluentBundle: FB, // вендоренный рантайм — глобал для i18n.js
    fetch: (url) => {
      // URL может нести cache-bust «?v=<версия сборки>» (v1.23.0)
      const l = String(url).match(/locales\/([a-z]+)\.ftl(\?v=[^&]*)?$/);
      assert.ok(l, "i18nLoad запросил неожиданный URL: " + url);
      return Promise.resolve({ ok: true, status: 200, text: () => Promise.resolve(ftl[l[1]]) });
    },
    console,
  };
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(UI, "i18n.js"), "utf8"), sandbox);
  await sandbox.window.i18nLoad();
  const t = sandbox.window.t;
  assert.strictEqual(sandbox.window.i18nLang(), "ru");
  sandbox.window.LANG = "es";
  assert.strictEqual(t("p_conns"), "Conexiones");
  assert.strictEqual(t("scan_found", { N: "7" }), "respondieron: 7");
  sandbox.window.LANG = "pt";
  assert.strictEqual(t("tab_schema"), "Sinóptico (SCADA)");
  sandbox.window.LANG = "zz";
  assert.strictEqual(t("stop"), "Стоп"); // фолбэк на ru при неизвестной локали
  assert.strictEqual(t("no_such_key"), "no_such_key"); // ключ без перевода → сам ключ
});
