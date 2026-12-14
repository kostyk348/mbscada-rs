// node --test для чистых helper'ов графика тренда (apps/mbscada/ui/trend.js).
"use strict";
const test = require("node:test");
const assert = require("node:assert");
const T = require("./trend.js");

const s = (ts, v) => ({ ts_ms: ts, value: v });

test("valueRange: запас 5 % и защита от деления на ноль", () => {
  const r = T.valueRange([s(0, 10), s(1, 20)]);
  assert.ok(r.min < 10 && r.min > 9.4, "нижняя граница с запасом: " + r.min);
  assert.ok(r.max > 20 && r.max < 20.6, "верхняя граница с запасом: " + r.max);
  const flat = T.valueRange([s(0, 5), s(1, 5)]);
  assert.ok(flat.min < 5 && flat.max > 5, "постоянное значение — окно вокруг");
  assert.deepEqual(T.valueRange([]), { min: 0, max: 1 }, "пусто — безопасный диапазон");
});

test("toPoints: края по X и инверсия по Y", () => {
  const samples = [s(1000, 0), s(2000, 10)];
  const pts = T.toPoints(samples, 100, 50, { min: 0, max: 10 });
  assert.deepEqual(pts[0], [0, 50], "первая точка — левый низ");
  assert.deepEqual(pts[1], [100, 0], "последняя — правый верх");
});

test("toPoints: одна точка не даёт NaN", () => {
  const pts = T.toPoints([s(5000, 42)], 100, 50, { min: 40, max: 44 });
  assert.equal(pts.length, 1);
  assert.equal(pts[0][0], 50, "по центру по X");
  assert.ok(Number.isFinite(pts[0][1]), "Y конечный");
});

test("toPoints: пропускает нечисловые значения", () => {
  const pts = T.toPoints([s(0, 1), s(1, NaN), s(2, 3)], 10, 10, { min: 0, max: 4 });
  assert.equal(pts.length, 2);
});

test("pathOf: SVG-путь", () => {
  assert.equal(T.pathOf([[0, 10], [5, 20]]), "M0 10 L5 20");
  assert.equal(T.pathOf([]), "");
});

test("fmtValue: целые и дробные", () => {
  assert.equal(T.fmtValue(42), "42");
  assert.equal(T.fmtValue(42.0), "42");
  assert.equal(T.fmtValue(42.5), "42.5");
  assert.equal(T.fmtValue(1.23456), "1.235");
  assert.equal(T.fmtValue(NaN), "—");
});

test("stats: min/max/last/avg", () => {
  const st = T.stats([s(0, 10), s(1, 20), s(2, 30)]);
  assert.deepEqual(st, { min: 10, max: 30, last: 30, avg: 20, count: 3 });
  assert.equal(T.stats([]), null);
});

test("timeLabel: ЧЧ:ММ", () => {
  const ts = new Date(2026, 11, 7, 9, 5, 0).getTime();
  assert.equal(T.timeLabel(ts), "09:05");
});

test("TREND_RANGES: три диапазона, по возрастанию", () => {
  assert.equal(T.TREND_RANGES.length, 3);
  assert.ok(T.TREND_RANGES[0].ms < T.TREND_RANGES[1].ms);
  assert.ok(T.TREND_RANGES[1].ms < T.TREND_RANGES[2].ms);
});
