// mbSCADA: спецификация демо-проекта — один источник правды для мастера,
// slave-симулятора, правил, вычисляемого тэга и схемы.
// Pure functions only (no DOM, no Tauri): testable with node --test.
"use strict";
(function (root, factory) {
  const api = factory();
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  if (root) root.DemoSpec = api;
})(typeof window !== "undefined" ? window : (typeof globalThis !== "undefined" ? globalThis : null), function () {
  // Адресация демо-реактора: всё, что читает мастер и схема, и всё, что
  // пишет генератор/слайдер, должно лежать ВНУТРИ одного диапазона slave
  // (check_area в mb-sim требует, чтобы запрос целиком попал в диапазон).
  const ADDR = { T1: 0, T2: 1, P1: 2, F1: 3, VALVE: 4, LVL: 5, T3: 6, SP: 7 };
  const POLL_QTY = 8;   // опрос мастера: регистры 0..7 (FC3)
  const GEN_QTY = 7;    // генератор пишет 0..6; SP (7) не затирается
  const SLAVE_PORT = 10502;
  const SLAVE_ID = 1;
  const POLL_ID = 1;

  function build(t) {
    const L = (k) => (typeof t === "function" ? t(k) : k);
    const labels = {};
    labels[ADDR.T1] = L("demo_lbl_t1");
    labels[ADDR.T2] = L("demo_lbl_t2");
    labels[ADDR.P1] = L("demo_lbl_p1");
    labels[ADDR.F1] = L("demo_lbl_f1");
    labels[ADDR.VALVE] = L("demo_lbl_valve");
    labels[ADDR.LVL] = L("demo_lbl_lvl");
    labels[ADDR.T3] = L("demo_lbl_t3");
    labels[ADDR.SP] = L("demo_lbl_sp");

    const ser = { port: "", baud: 9600, data: 8, stop: 1, parity: "E" };
    const connections = [{
      id: "cdemo", name: "Loopback", kind: "tcp", host: "127.0.0.1", port: SLAVE_PORT,
      serial: { port: "", baud: 9600, data_bits: 8, parity: "N", stop_bits: 1 },
      timeout_ms: 800, slave: SLAVE_ID,
    }];
    const polls = [{
      id: POLL_ID, name: L("demo_poll"), conn_id: "cdemo", slave: 0,
      func: 3, start: 0, raw_start: 0, qty: POLL_QTY, scan_ms: 300, fmt: "u16",
      mult: 1, div: 1, offset: 0, unit: "", base_one: false, notation: "raw",
      enabled: true, labels, alarms: {},
    }];
    // Цвета проверены на контраст ≥ 4.5:1 (WCAG AA, обычный текст) —
    // demo.test.cjs считает контраст для каждой пары fg/bg.
    const rules = [
      { id: 1, name: "overheat", poll: POLL_ID, offset: ADDR.T1, cond: { kind: "ge", v: 75 },
        fg: "#ffffff", bg: "#b91c1c", blink: true, severity: "critical",
        message: L("demo_r_overheat"), text: L("demo_r_overheat_t") },
      { id: 2, name: "warm", poll: POLL_ID, offset: ADDR.T1, cond: { kind: "ge", v: 62 },
        fg: "#1c1917", bg: "#f59e0b", blink: false, severity: "warning",
        message: L("demo_r_warm"), text: L("demo_r_warm_t") },
      { id: 3, name: "cold", poll: POLL_ID, offset: ADDR.T1, cond: { kind: "lt", v: 15 },
        fg: "#eff6ff", bg: "#1d4ed8", blink: false, severity: "info",
        message: L("demo_r_cold"), text: L("demo_r_cold_t") },
      { id: 4, name: "valve-open", poll: POLL_ID, offset: ADDR.VALVE, cond: { kind: "ge", v: 50 },
        fg: "#052e16", bg: "#16a34a", blink: false, severity: null,
        message: L("demo_r_open"), text: L("demo_r_open_t") },
      { id: 5, name: "valve-closed", poll: POLL_ID, offset: ADDR.VALVE, cond: { kind: "lt", v: 50 },
        fg: "#e2e8f0", bg: "#475569", blink: false, severity: null,
        message: L("demo_r_closed"), text: L("demo_r_closed_t") },
      { id: 6, name: "lvl-band", poll: POLL_ID, offset: ADDR.LVL, cond: { kind: "outside_range", lo: 25, hi: 75 },
        fg: "#1c1917", bg: "#f59e0b", blink: false, severity: "warning",
        message: L("demo_r_lvl"), text: L("demo_r_lvl_t") },
    ];
    // Вычисляемый тэг: алиасы p<poll>:<addr> (не зависят от языка и переименований).
    const computed = [{ name: "ΔT", expr: "{p1:1} - {p1:0}", unit: "°C", decimals: 1 }];
    const mimic = [
      { id: 1, type: "gauge", x: 16, y: 12, poll: POLL_ID, addr: ADDR.T1, label: labels[ADDR.T1], min: 0, max: 100, unit: "°C" },
      { id: 2, type: "trend", x: 212, y: 12, poll: POLL_ID, addr: ADDR.T1, label: labels[ADDR.T1], min: 0, max: 100 },
      { id: 3, type: "value", x: 440, y: 16, calc: "ΔT", label: "ΔT" },
      { id: 4, type: "slider", x: 440, y: 70, poll: POLL_ID, addr: ADDR.SP, label: labels[ADDR.SP], min: 0, max: 100, step: 1 },
      { id: 5, type: "state", x: 16, y: 190, poll: POLL_ID, addr: ADDR.VALVE, label: labels[ADDR.VALVE] },
      { id: 6, type: "lamp", x: 176, y: 196, poll: POLL_ID, addr: ADDR.VALVE, label: labels[ADDR.VALVE] },
      { id: 7, type: "bar", x: 250, y: 192, poll: POLL_ID, addr: ADDR.LVL, label: labels[ADDR.LVL], min: 0, max: 100 },
    ];
    // Slave-симулятор: полная замена настроек (без утечек прошлого проекта).
    // Опрос слейва 0×8 RW покрывает и чтение мастера (0..7), и запись SP (7).
    const slave = {
      mode: "tcp", rtu: false, port: SLAVE_PORT, unit: SLAVE_ID, units: String(SLAVE_ID), editUnit: SLAVE_ID,
      areaSize: 65536, area: "holding", addr: 0, qty: GEN_QTY, fmt: "u16",
      gen: "sine", genAmp: 45, genBase: 45, genPeriod: 14,
      serial: Object.assign({}, ser),
      conns: [{ id: "sldemo", name: L("demo_slave_conn"), kind: "tcp", port: SLAVE_PORT,
        serial: Object.assign({}, ser) }],
      activeConn: "sldemo",
      unitsCfg: [{ unit: SLAVE_ID, size: 65536, delay: 0, mode: "ok", ranges: [] }],
      polls: [{ id: "slp_demo", name: L("demo_slave_poll"), unit: SLAVE_ID, area: "holding",
        start: 0, qty: POLL_QTY, writable: true, fmt: "u16" }],
      pollsDeleted: false,
    };
    return {
      connections, polls, rules, computed, mimic, slave,
      meta: { addr: ADDR, pollQty: POLL_QTY, genQty: GEN_QTY, slavePort: SLAVE_PORT, slaveId: SLAVE_ID, pollId: POLL_ID },
    };
  }

  return { ADDR, POLL_QTY, GEN_QTY, SLAVE_PORT, SLAVE_ID, POLL_ID, build };
});
