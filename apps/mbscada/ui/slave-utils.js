// mbSCADA: helper'ы симулятора и «сырого монитора».
// Pure functions only: no DOM, no Tauri — testable with node --test.
// In the browser these are plain globals loaded before main.js.
"use strict";

/// Максимум устройств в одном банке (совпадает с Rust MAX_SLAVE_UNITS).
const MAX_SLAVE_UNITS = 64;

/// Список slave ID из строки "1,2,3" → [1,2,3].
/// Отбрасывает не-числа и значения вне 0..247, убирает дубликаты,
/// сортирует, ограничивает MAX_SLAVE_UNITS. Пустой ввод → [fallback].
function parseSlaveUnits(v, fallback) {
  // match(/\d+/g) вместо split: split на ведущем пробеле даёт пустой токен,
  // а Number("") === 0 — в банк попадал лишний unit 0 (регрессия из теста).
  const list = (String(v == null ? "" : v).match(/-?\d+/g) || [])
    .map((x) => Number(x))
    .filter((n) => Number.isFinite(n) && n >= 0 && n <= 247);
  const uniq = [...new Set(list)].sort((a, b) => a - b).slice(0, MAX_SLAVE_UNITS);
  const fb = Number(fallback);
  return uniq.length ? uniq : [Number.isFinite(fb) && fb >= 0 && fb <= 247 ? fb : 1];
}

/// Размер области (диапазон адресов) в допустимых границах 1..65536.
function clampAreaSize(v, fallback) {
  const n = Number(v);
  if (!Number.isFinite(n) || n < 1) return fallback == null ? 65536 : fallback;
  return Math.min(65536, Math.round(n));
}

/// Фильтр записи монитора: по коду функции и/или slave ID ("" = без фильтра).
function logPass(e, func, unit) {
  if (!e) return false;
  if (func && String(e.func) !== String(func)) return false;
  if (unit && String(e.unit) !== String(unit)) return false;
  return true;
}

/// Уникальные значения поля из журнала — для выпадающих фильтров.
function uniqueLogValues(log, field) {
  const set = new Set();
  for (const e of log || []) {
    if (e && e[field] != null) set.add(e[field]);
  }
  return [...set].sort((a, b) => a - b);
}


/// Какой COM-порт выбрать в селекте симулятора: сохранённый, если он ещё
/// существует; иначе единственный/первый из списка; иначе пусто. Селект —
/// источник истины: программный автоселект не порождает change.
function pickSerialPort(names, configured) {
  const list = (names || []).filter(Boolean);
  if (configured && list.includes(configured)) return configured;
  return list[0] || "";
}


/// Контрастный цвет текста для фона: яркий фон → тёмный текст, тёмный → белый.
/// (#RGB и #RRGGBB; отдаёт "#0f172a" или "#ffffff")
function autoFg(bgHex) {
  const h = String(bgHex || "").trim().replace(/^#/, "");
  let r = 0, g = 0, b = 0;
  if (h.length === 3) r = parseInt(h[0] + h[0], 16), g = parseInt(h[1] + h[1], 16), b = parseInt(h[2] + h[2], 16);
  else if (h.length === 6) r = parseInt(h.slice(0, 2), 16), g = parseInt(h.slice(2, 4), 16), b = parseInt(h.slice(4, 6), 16);
  const lum = 0.299 * r + 0.587 * g + 0.114 * b;
  return lum > 150 ? "#0f172a" : "#ffffff";
}

/// Разбор «диапазона ID» для массового добавления: "1-8, 10 12-14".
/// Возвращает { ids: уникальные по возрастанию, bad: нераспознанные токены }.
function parseUnitSpec(text) {
  const ids = new Set();
  const bad = [];
  const raw = String(text == null ? "" : text).trim();
  if (!raw) return { ids: [], bad: [] };
  for (const tok of raw.split(/[,;\s]+/).filter(Boolean)) {
    let m;
    if ((m = /^(\d+)$/.exec(tok))) {
      const n = Number(m[1]);
      if (n >= 0 && n <= 247) ids.add(n); else bad.push(tok);
    } else if ((m = /^(\d+)[-–—](\d+)$/.exec(tok))) {
      const a = Number(m[1]), b = Number(m[2]);
      if (a <= b && b <= 247) { for (let i = a; i <= b; i++) ids.add(i); }
      else bad.push(tok);
    } else {
      bad.push(tok);
    }
  }
  return { ids: [...ids].sort((x, y) => x - y), bad };
}

/// Первый свободный Slave ID из 1..247 (null — свободных нет).
function nextFreeUnitId(used) {
  const s = new Set((used || []).map(Number));
  for (let i = 1; i <= 247; i++) if (!s.has(i)) return i;
  return null;
}

/// Шаблоны «Ошибок» для нового устройства / быстрого выбора.
const UNIT_TEMPLATES = {
  ok: { mode: "ok", delay: 0 },
  silent: { mode: "silent", delay: 0 },
  exc: { mode: "exc", delay: 0, exc: 2 },
  slow: { mode: "ok", delay: 500 },
};
function unitTemplate(key) {
  return Object.assign({ mode: "ok", delay: 0 }, UNIT_TEMPLATES[key] || UNIT_TEMPLATES.ok);
}

/// Валидация поля строки «Устройства на шине» без молчаливого clamp.
/// field: "unit" | "size" | "delay"; units — список устройств; self — редактируемое.
function validateUnitField(field, raw, units, self) {
  const txt = String(raw == null ? "" : raw).trim();
  const n = Number(txt);
  if (txt === "" || !Number.isFinite(n) || !Number.isInteger(n)) return { ok: false, code: "nan" };
  if (field === "unit") {
    if (n < 0 || n > 247) return { ok: false, code: "range", lo: 0, hi: 247 };
    const dup = (units || []).find((u) => u !== self && Number(u.unit) === n);
    if (dup) return { ok: false, code: "dup", n };
    return { ok: true, value: n };
  }
  if (field === "size") {
    if (n < 1 || n > 65536) return { ok: false, code: "range", lo: 1, hi: 65536 };
    return { ok: true, value: n };
  }
  if (field === "delay") {
    if (n < 0 || n > 60000) return { ok: false, code: "range", lo: 0, hi: 60000 };
    return { ok: true, value: n };
  }
  return { ok: false, code: "field" };
}

/// Перенести опросы при переименовании устройства (from → to); вернуть число перенесённых.
function renameUnitRefs(polls, from, to) {
  let n = 0;
  for (const p of polls || []) if (Number(p.unit) === Number(from)) { p.unit = Number(to); n++; }
  return n;
}

/// Удалить опросы устройства; вернуть число удалённых.
function removeUnitRefs(polls, unit) {
  const arr = polls || [];
  let w = 0;
  for (let i = arr.length - 1; i >= 0; i--) {
    if (Number(arr[i].unit) === Number(unit)) { arr.splice(i, 1); w++; }
  }
  return w;
}

const API = {
  MAX_SLAVE_UNITS, parseSlaveUnits, clampAreaSize, logPass, uniqueLogValues, pickSerialPort, autoFg,
  parseUnitSpec, nextFreeUnitId, UNIT_TEMPLATES, unitTemplate, validateUnitField, renameUnitRefs, removeUnitRefs,
};

// Браузер: main.js работает через window.SlaveUtils (classic script, без модулей).
if (typeof window !== "undefined") window.SlaveUtils = API;
if (typeof module !== "undefined" && module.exports) module.exports = API;
