"use strict";
// Паритет словарей i18n: все локали обязаны иметь одинаковый набор ключей и
// одинаковые подставляемые плейсхолдеры ({N}, {v}, {s}…). Литеральные примеры
// вроде {T1} или p{poll}:{addr} игнорируются — они не подставляются из кода,
// а печатаются в сообщении как есть.
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const test = require("node:test");
const assert = require("node:assert");

const src = fs.readFileSync(path.join(__dirname, "i18n.js"), "utf8");

const LOCALES = ["ru", "en", "es", "pt"];
// плейсхолдеры, которые реально подставляет main.js (замены в строках t(...))
const KNOWN = new Set(["N", "v", "e", "s", "n", "m", "ok", "bad", "p", "path", "cur", "addr", "func", "name"]);
const PH = /\{([A-Za-z]+)\}|\$N/g;

// тело объекта со строками, содержащими {…}, сканируем с учётом кавычек
function blockEnd(openBrace) {
  let depth = 0, inStr = false, esc = false;
  for (let i = openBrace; i < src.length; i++) {
    const ch = src[i];
    if (inStr) {
      if (esc) esc = false;
      else if (ch === "\\") esc = true;
      else if (ch === '"') inStr = false;
    } else {
      if (ch === '"') inStr = true;
      else if (ch === "{") depth++;
      else if (ch === "}") { depth--; if (depth === 0) return i; }
    }
  }
  return -1;
}

function dictOf(locale) {
  const open = src.indexOf(`${locale}: {`);
  assert.notStrictEqual(open, -1, `словарь ${locale} не найден`);
  const end = blockEnd(src.indexOf("{", open));
  assert.notStrictEqual(end, -1, `словарь ${locale} не закрыт`);
  const body = src.slice(open, end + 1);
  const out = {};
  const re = /([A-Za-z0-9_]+):\s*"((?:[^"\\]|\\.)*)"/g;
  let m;
  while ((m = re.exec(body)) !== null) out[m[1]] = m[2];
  assert.ok(Object.keys(out).length > 100, `в ${locale} подозрительно мало ключей`);
  return out;
}

const dicts = Object.fromEntries(LOCALES.map((l) => [l, dictOf(l)]));

const placeholders = (s) =>
  (s
    .replace(/p\{[^}]+\}:\{[^}]+\}/g, "") // пример алиаса p{poll}:{addr} — литерал
    .match(PH) || [])
    .map((p) => (p === "$N" ? "$N" : p.slice(1, -1)))
    .filter((k) => k === "$N" || KNOWN.has(k))
    .sort()
    .join(",");

test("все четыре локали имеют одинаковый набор ключей", () => {
  const ruKeys = Object.keys(dicts.ru).sort();
  for (const l of ["en", "es", "pt"]) {
    assert.deepStrictEqual(
      Object.keys(dicts[l]).sort(),
      ruKeys,
      `локаль ${l}: набор ключей не совпадает с ru`
    );
  }
});

test("плейсхолдеры каждой локали совпадают с ru", () => {
  for (const key of Object.keys(dicts.ru)) {
    const want = placeholders(dicts.ru[key]);
    for (const l of ["en", "es", "pt"]) {
      assert.strictEqual(
        placeholders(dicts[l][key]),
        want,
        `${l}.${key}: плейсхолдеры отличаются от ru (${want} vs ${placeholders(dicts[l][key])})`
      );
    }
  }
});

test("t() работает и переключается (vm, без DOM)", () => {
  const sandbox = {
    window: {},
    navigator: { language: "ru" },
    localStorage: { getItem: () => null, setItem: () => {} },
    document: { querySelectorAll: () => [], documentElement: { lang: "ru" } },
  };
  vm.createContext(sandbox);
  vm.runInContext(src, sandbox);
  const t = sandbox.window.t;
  assert.strictEqual(sandbox.window.i18nLang(), "ru");
  sandbox.window.LANG = "es";
  assert.strictEqual(t("start"), dicts.es.start);
  sandbox.window.LANG = "pt";
  assert.strictEqual(t("p_conns"), dicts.pt.p_conns);
  sandbox.window.LANG = "en";
  assert.strictEqual(t("tab_schema"), dicts.en.tab_schema);
  sandbox.window.LANG = "zz";
  assert.strictEqual(t("stop"), dicts.ru.stop); // неизвестная локаль → ru
  assert.strictEqual(t("no_such_key"), "no_such_key"); // ключ без перевода → сам ключ
});
