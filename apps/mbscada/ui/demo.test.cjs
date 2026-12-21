"use strict";
// Регрессия демо-проекта (v1.26): один источник правды DemoSpec — мастер,
// правила, схема и slave-симулятор должны сходиться по адресам, иначе мастер
// получает exception 02 на весь опрос (check_area в mb-sim требует, чтобы
// запрос целиком лежал в одном диапазоне slave), а слайдер пишет мимо RW.
const test = require("node:test");
const assert = require("node:assert");
const D = require("./demo-spec.js");

function lum(hex) {
  const h = hex.replace("#", "");
  const c = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function contrast(a, b) {
  const l1 = lum(a), l2 = lum(b);
  const hi = Math.max(l1, l2), lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

test("демо: адресация мастера, правил, схемы и slave сходится", () => {
  const spec = D.build((k) => k);
  const poll = spec.polls[0];
  assert.strictEqual(poll.qty, D.POLL_QTY);
  const lo = poll.start, hi = poll.start + poll.qty;
  // метки — на каждый адрес опроса
  for (let a = lo; a < hi; a++) assert.ok(poll.labels[a], `нет метки для адреса ${a}`);
  assert.strictEqual(Object.keys(poll.labels).length, D.POLL_QTY);
  // правила и виджеты — внутри опроса
  for (const r of spec.rules) assert.ok(r.offset >= lo && r.offset < hi, `правило ${r.name} вне опроса`);
  for (const w of spec.mimic) {
    if (w.calc) continue;
    assert.strictEqual(w.poll, poll.id);
    assert.ok(w.addr >= lo && w.addr < hi, `виджет ${w.type} @${w.addr} вне опроса`);
  }
  // slave: опрос слейва покрывает опрос мастера целиком и разрешает запись
  const sp = spec.slave.polls[0];
  assert.ok(sp.start <= lo && sp.start + sp.qty >= hi, "диапазон slave не покрывает опрос мастера");
  assert.strictEqual(sp.writable, true, "диапазон slave должен быть RW");
  // генератор не затирает SP (слайдер)
  const slider = spec.mimic.find((w) => w.type === "slider");
  assert.ok(slider, "нужен слайдер в демо");
  assert.ok(slider.addr >= spec.slave.addr + spec.slave.qty, "SP должен лежать вне зоны генератора");
  assert.ok(slider.addr < sp.start + sp.qty, "SP должен входить в RW-диапазон slave");
  // в slave нет чужих/дублирующихся устройств
  assert.deepStrictEqual(spec.slave.unitsCfg.map((u) => u.unit), [spec.meta.slaveId]);
  assert.strictEqual(spec.slave.polls.length, 1);
});

test("демо: контраст цветов правил ≥ 4.5:1 (WCAG AA) и валидные severity", () => {
  const spec = D.build((k) => k);
  for (const r of spec.rules) {
    assert.match(r.bg, /^#[0-9a-f]{6}$/i, `${r.name}: bg не hex`);
    assert.match(r.fg, /^#[0-9a-f]{6}$/i, `${r.name}: fg не hex`);
    const c = contrast(r.fg, r.bg);
    assert.ok(c >= 4.5, `${r.name}: контраст ${c.toFixed(2)} < 4.5`);
    assert.ok([null, "critical", "warning", "info"].includes(r.severity), `${r.name}: severity`);
  }
});

test("демо: у каждого правила корректное условие и текст ветки", () => {
  const spec = D.build((k) => k);
  const allowed = new Set(["ge", "gt", "le", "lt", "eq", "ne", "outside_range", "always", "bit"]);
  for (const r of spec.rules) {
    assert.ok(allowed.has(r.cond.kind), `${r.name}: неизвестное условие ${r.cond.kind}`);
    assert.ok(r.text && r.text.length > 0, `${r.name}: пустой текст ветки`);
    assert.ok(r.message && r.message.length > 0, `${r.name}: пустое сообщение`);
  }
  // клапан покрыт обоими ветками (открыт/закрыт), уровень — полосой
  const valveRules = spec.rules.filter((r) => r.offset === D.ADDR.VALVE).map((r) => r.cond.kind);
  assert.deepStrictEqual(valveRules.sort(), ["ge", "lt"]);
  assert.ok(spec.rules.some((r) => r.offset === D.ADDR.LVL && r.cond.kind === "outside_range"));
});

test("демо: вычисляемый тэг ΔT ссылается на реальные адреса через алиасы", () => {
  const spec = D.build((k) => k);
  const c = spec.computed[0];
  assert.strictEqual(c.name, "ΔT");
  const refs = [...c.expr.matchAll(/p(\d+):(\d+)/g)].map((m) => [Number(m[1]), Number(m[2])]);
  assert.ok(refs.length >= 2, "выражение должно ссылаться на регистры");
  for (const [pid, addr] of refs) {
    assert.strictEqual(pid, spec.meta.pollId);
    assert.ok(addr >= 0 && addr < D.POLL_QTY, `адрес ${addr} вне опроса`);
  }
});

test("демо: build() отдаёт свежие объекты (без общего состояния)", () => {
  const a = D.build((k) => k);
  a.polls[0].labels[0] = "MUTATED";
  a.slave.unitsCfg.push({ unit: 9 });
  a.rules.push({ id: 99 });
  const b = D.build((k) => k);
  assert.strictEqual(b.polls[0].labels[0], "demo_lbl_t1");
  assert.strictEqual(b.slave.unitsCfg.length, 1);
  assert.strictEqual(b.rules.length, 6);
  // slave-соединение указывает на тот же порт, что и мастер
  assert.strictEqual(b.connections[0].port, b.meta.slavePort);
  assert.strictEqual(b.slave.conns[0].port, b.meta.slavePort);
});
