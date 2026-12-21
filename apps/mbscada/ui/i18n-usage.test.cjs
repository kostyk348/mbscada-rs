"use strict";
// Регрессия аудита v1.24: каждый литеральный ключ t()/tfmt()/data-i из main.js
// и index.html обязан быть в ru.ftl (иначе UI показывает сырой ключ), а id
// сообщений — в каноническом виде через дефис (t() заменяет «_» на «-»).
const fs = require("fs");
const path = require("path");
const test = require("node:test");
const assert = require("node:assert");

const UI = __dirname;
const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
const ru = fs.readFileSync(path.join(UI, "locales/ru.ftl"), "utf8");

const ids = new Set();
for (const m of ru.matchAll(/^([A-Za-z0-9_-]+)\s*=/gm)) ids.add(m[1]);

test("id сообщений в ru.ftl — через дефис, без подчёркиваний и дублей", () => {
  const all = [...ru.matchAll(/^([A-Za-z0-9_-]+)\s*=/gm)].map((m) => m[1]);
  const bad = all.filter((k) => k.includes("_"));
  assert.deepStrictEqual(bad, [], "в ru.ftl есть id с подчёркиванием: " + bad.join(", "));
  assert.strictEqual(ids.size, all.length, "в ru.ftl есть дублирующиеся id");
});

test("все литеральные ключи t()/tfmt()/data-i есть в ru.ftl", () => {
  const used = new Set();
  for (const m of main.matchAll(/\b(?:t|tfmt)\(\s*"([^"]+)"/g)) used.add(m[1]);
  for (const m of (html + main).matchAll(/data-i="([^"]+)"/g)) used.add(m[1]);
  const missing = [...used].filter((k) => !ids.has(k.replace(/_/g, "-")));
  assert.ok(used.size > 300, "слишком мало найденных ключей: " + used.size);
  assert.deepStrictEqual(missing, [], "ключей нет в ru.ftl: " + missing.join(", "));
});
