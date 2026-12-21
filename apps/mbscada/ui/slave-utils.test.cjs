// node --test for the pure slave/monitor helpers of apps/mbscada/ui/slave-utils.js.
"use strict";
const test = require("node:test");
const assert = require("node:assert");
const U = require("./slave-utils.js");

test("parseSlaveUnits: список устройств из свободного ввода", () => {
  assert.deepEqual(U.parseSlaveUnits("1,2,3", 1), [1, 2, 3]);
  assert.deepEqual(U.parseSlaveUnits(" 3 , 1 ,2 ", 1), [1, 2, 3], "сортирует");
  assert.deepEqual(U.parseSlaveUnits("1,1,2", 1), [1, 2], "убирает дубли");
  assert.deepEqual(U.parseSlaveUnits("300, -5, abc, 7", 1), [7], "только 0..247");
  assert.deepEqual(U.parseSlaveUnits("", 5), [5], "пусто → fallback");
  assert.deepEqual(U.parseSlaveUnits("abc", 9), [9], "мусор → fallback");
});

test("parseSlaveUnits: 0 — валидный broadcast-адрес", () => {
  assert.deepEqual(U.parseSlaveUnits("0", 1), [0]);
});

test("parseSlaveUnits: не больше MAX_SLAVE_UNITS устройств", () => {
  const many = Array.from({ length: 100 }, (_, i) => i).join(",");
  const got = U.parseSlaveUnits(many, 1);
  assert.equal(got.length, U.MAX_SLAVE_UNITS);
  assert.equal(got[0], 0);
});

test("clampAreaSize: диапазон адресов в границах 1..65536", () => {
  assert.equal(U.clampAreaSize(0), 65536, "0 → умолчание");
  assert.equal(U.clampAreaSize(-5), 65536);
  assert.equal(U.clampAreaSize(1), 1);
  assert.equal(U.clampAreaSize(100000), 65536, "потолок");
  assert.equal(U.clampAreaSize("128"), 128);
  assert.equal(U.clampAreaSize("abc", 64), 64, "мусор → fallback");
});

test("logPass: фильтр по функции и устройству", () => {
  const e = { func: 3, unit: 2, text: "HR: 4 значений" };
  assert.equal(U.logPass(e, "", ""), true, "без фильтров проходит");
  assert.equal(U.logPass(e, 3, ""), true);
  assert.equal(U.logPass(e, "3", ""), true, "строка из <select>");
  assert.equal(U.logPass(e, 4, ""), false);
  assert.equal(U.logPass(e, "", 2), true);
  assert.equal(U.logPass(e, "", 1), false);
  assert.equal(U.logPass(e, 3, 2), true);
  assert.equal(U.logPass(e, 3, 1), false);
  assert.equal(U.logPass({ time: "", dir: "SYS", text: "старт" }, 3, ""), false,
    "SYS-записи отсекаются фильтром по функции");
});

test("uniqueLogValues: списки для выпадающих фильтров", () => {
  const log = [{ func: 3, unit: 1 }, { func: 4, unit: 2 }, { func: 3, unit: 2 }, { func: null }];
  assert.deepEqual(U.uniqueLogValues(log, "func"), [3, 4]);
  assert.deepEqual(U.uniqueLogValues(log, "unit"), [1, 2]);
  assert.deepEqual(U.uniqueLogValues([], "func"), []);
});

test("pickSerialPort: единственный COM выбирается сам", () => {
  const U = require("./slave-utils.js");
  assert.equal(U.pickSerialPort(["COM3"], ""), "COM3");
  assert.equal(U.pickSerialPort(["COM3"], undefined), "COM3");
});

test("pickSerialPort: сохранённый порт жив — остаётся, мёртв — сбрасывается на первый", () => {
  const U = require("./slave-utils.js");
  assert.equal(U.pickSerialPort(["COM3", "COM7"], "COM7"), "COM7");
  assert.equal(U.pickSerialPort(["COM3"], "COM9"), "COM3");
});

test("pickSerialPort: нет портов — пусто", () => {
  const U = require("./slave-utils.js");
  assert.equal(U.pickSerialPort([], "COM3"), "");
  assert.equal(U.pickSerialPort(null), "");
});

test("autoFg: контрастный текст для фона", () => {
  const U = require("./slave-utils.js");
  assert.equal(U.autoFg("#ffffff"), "#0f172a");
  assert.equal(U.autoFg("#fff"), "#0f172a");
  assert.equal(U.autoFg("#001122"), "#ffffff");
  assert.equal(U.autoFg(""), "#ffffff");
});

test("parseUnitSpec: диапазоны, список, мусор", () => {
  assert.deepEqual(U.parseUnitSpec("1-4, 7").ids, [1, 2, 3, 4, 7]);
  assert.deepEqual(U.parseUnitSpec("3-1").ids, [], "перевёрнутый диапазон — ошибка");
  assert.deepEqual(U.parseUnitSpec("3-1").bad, ["3-1"]);
  assert.deepEqual(U.parseUnitSpec("1-3 2").ids, [1, 2, 3], "без дублей и по возрастанию");
  assert.deepEqual(U.parseUnitSpec("248, a, 5").ids, [5]);
  assert.deepEqual(U.parseUnitSpec("248, a, 5").bad, ["248", "a"]);
  assert.deepEqual(U.parseUnitSpec("").ids, []);
  assert.deepEqual(U.parseUnitSpec("0").ids, [0]);
});

test("nextFreeUnitId: первый свободный из 1..247", () => {
  assert.equal(U.nextFreeUnitId([]), 1);
  assert.equal(U.nextFreeUnitId([1, 2, 4]), 3);
  assert.equal(U.nextFreeUnitId([0]), 1, "0 не занимает 1");
  assert.equal(U.nextFreeUnitId([1, 2]), 3);
  const all = Array.from({ length: 247 }, (_, i) => i + 1);
  assert.equal(U.nextFreeUnitId(all), null);
});

test("unitTemplate: шаблоны ошибок", () => {
  assert.deepEqual(U.unitTemplate("ok"), { mode: "ok", delay: 0 });
  assert.deepEqual(U.unitTemplate("silent"), { mode: "silent", delay: 0 });
  assert.deepEqual(U.unitTemplate("exc"), { mode: "exc", delay: 0, exc: 2 });
  assert.deepEqual(U.unitTemplate("slow"), { mode: "ok", delay: 500 });
  assert.deepEqual(U.unitTemplate("nope"), { mode: "ok", delay: 0 });
});

test("validateUnitField: без молчаливого clamp, дубли отклоняются", () => {
  const units = [{ unit: 1 }, { unit: 5 }];
  const self = units[0];
  assert.deepEqual(U.validateUnitField("unit", "3", units, self), { ok: true, value: 3 });
  assert.deepEqual(U.validateUnitField("unit", "5", units, self), { ok: false, code: "dup", n: 5 });
  assert.deepEqual(U.validateUnitField("unit", "1", units, self), { ok: true, value: 1 });
  assert.deepEqual(U.validateUnitField("unit", "0", units, self), { ok: true, value: 0 }, "0 допустим");
  assert.deepEqual(U.validateUnitField("unit", "248", units, self), { ok: false, code: "range", lo: 0, hi: 247 });
  assert.deepEqual(U.validateUnitField("unit", "x", units, self), { ok: false, code: "nan" });
  assert.deepEqual(U.validateUnitField("size", "65536", units, self), { ok: true, value: 65536 });
  assert.deepEqual(U.validateUnitField("size", "0", units, self), { ok: false, code: "range", lo: 1, hi: 65536 });
  assert.deepEqual(U.validateUnitField("delay", "60000", units, self), { ok: true, value: 60000 });
  assert.deepEqual(U.validateUnitField("delay", "-1", units, self), { ok: false, code: "range", lo: 0, hi: 60000 });
});

test("renameUnitRefs / removeUnitRefs: опросы переезжают и удаляются вместе с устройством", () => {
  const polls = [{ unit: 1, name: "a" }, { unit: 2, name: "b" }, { unit: 1, name: "c" }];
  assert.equal(U.renameUnitRefs(polls, 1, 7), 2);
  assert.deepEqual(polls.map((p) => p.unit), [7, 2, 7]);
  assert.equal(U.removeUnitRefs(polls, 7), 2);
  assert.deepEqual(polls.map((p) => p.name), ["b"]);
});
