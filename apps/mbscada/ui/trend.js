// mbSCADA: helper'ы графика тренда (архив → SVG-путь).
// Pure functions only: no DOM, no Tauri — testable with node --test.
"use strict";

/// Диапазоны тренда: подпись → сколько миллисекунд назад.
const TREND_RANGES = [
  { key: "5m", ms: 5 * 60 * 1000, ru: "5 мин", en: "5 min" },
  { key: "1h", ms: 60 * 60 * 1000, ru: "1 час", en: "1 h" },
  { key: "8h", ms: 8 * 60 * 60 * 1000, ru: "смена", en: "shift" },
];

/// Метка времени на оси: для коротких диапазонов — ЧЧ:ММ, для смены — ЧЧ:ММ.
function timeLabel(tsMs) {
  const d = new Date(tsMs);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return hh + ":" + mm;
}

/// Границы по Y с запасом 5 %; при постоянном значении — окно ±1, чтобы
/// линия была видна посередине, а не превращалась в деление на ноль.
function valueRange(samples) {
  if (!samples || !samples.length) return { min: 0, max: 1 };
  let min = Infinity;
  let max = -Infinity;
  for (const p of samples) {
    const v = Number(p.value);
    if (!Number.isFinite(v)) continue;
    if (v < min) min = v;
    if (v > max) max = v;
  }
  if (!Number.isFinite(min) || !Number.isFinite(max)) return { min: 0, max: 1 };
  if (min === max) {
    const pad = Math.abs(min) > 1 ? Math.abs(min) * 0.01 : 1;
    return { min: min - pad, max: max + pad };
  }
  const pad = (max - min) * 0.05;
  return { min: min - pad, max: max + pad };
}

/// Точки в координатах холста: время → X, значение → Y (Y инвертирован).
function toPoints(samples, width, height, range) {
  const out = [];
  if (!samples || samples.length === 0) return out;
  const t0 = Number(samples[0].ts_ms);
  const t1 = Number(samples[samples.length - 1].ts_ms);
  const span = t1 - t0;
  const lo = range ? range.min : valueRange(samples).min;
  const hi = range ? range.max : valueRange(samples).max;
  const vspan = hi - lo || 1;
  for (const p of samples) {
    const v = Number(p.value);
    if (!Number.isFinite(v)) continue;
    // Одна точка (span = 0) — ставим по центру, иначе получаем NaN.
    const x = span > 0 ? ((Number(p.ts_ms) - t0) / span) * width : width / 2;
    const y = height - ((v - lo) / vspan) * height;
    out.push([Math.round(x * 100) / 100, Math.round(y * 100) / 100]);
  }
  return out;
}

/// SVG-путь по точкам (M x y L x y ...).
function pathOf(points) {
  if (!points || !points.length) return "";
  let d = "M" + points[0][0] + " " + points[0][1];
  for (let i = 1; i < points.length; i++) d += " L" + points[i][0] + " " + points[i][1];
  return d;
}

/// Подпись значения в тренде: целые без дробной части, дробные — до 3 знаков.
function fmtValue(v) {
  const n = Number(v);
  if (!Number.isFinite(n)) return "—";
  if (Math.abs(n - Math.round(n)) < 1e-9) return String(Math.round(n));
  return n.toFixed(3).replace(/0+$/, "").replace(/\.$/, "");
}

/// Статистика по выборке: min / max / last / среднее.
function stats(samples) {
  const vals = (samples || []).map((p) => Number(p.value)).filter((v) => Number.isFinite(v));
  if (!vals.length) return null;
  let min = vals[0], max = vals[0], sum = 0;
  for (const v of vals) {
    if (v < min) min = v;
    if (v > max) max = v;
    sum += v;
  }
  return { min, max, last: vals[vals.length - 1], avg: sum / vals.length, count: vals.length };
}

if (typeof window !== "undefined") {
  window.Trend = { TREND_RANGES, timeLabel, valueRange, toPoints, pathOf, fmtValue, stats };
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { TREND_RANGES, timeLabel, valueRange, toPoints, pathOf, fmtValue, stats };
}
