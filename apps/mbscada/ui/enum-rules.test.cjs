"use strict";
// Pure tests for enum labels in the rules panel (apps/mbscada/ui/enum-rules.js)
// plus static wiring checks: script order, form IDs, main.js hooks, locales and
// docs. Run: node --test apps/mbscada/ui/*.test.cjs
const fs = require("fs");
const path = require("path");
const vm = require("vm");
const test = require("node:test");
const assert = require("node:assert");
const E = require("./enum-rules.js");

const UI = __dirname;
const ROOT = path.resolve(UI, "../../..");

test("parseKey: decimal, hex, signed, whitespace; rejects non-integers", () => {
  assert.strictEqual(E.parseKey("0"), 0);
  assert.strictEqual(E.parseKey(" 42 "), 42);
  assert.strictEqual(E.parseKey("-1"), -1);
  assert.strictEqual(E.parseKey("+7"), 7);
  assert.strictEqual(E.parseKey("0x10"), 16);
  assert.strictEqual(E.parseKey("0xFF"), 255);
  assert.strictEqual(E.parseKey("-0x10"), -16);
  assert.strictEqual(E.parseKey(12), 12);
  assert.strictEqual(E.parseKey(3.9), 3);
  assert.strictEqual(E.parseKey(""), null);
  assert.strictEqual(E.parseKey("   "), null);
  assert.strictEqual(E.parseKey("abc"), null);
  assert.strictEqual(E.parseKey("1.5"), null);
  assert.strictEqual(E.parseKey("0x"), null);
  assert.strictEqual(E.parseKey(null), null);
  assert.strictEqual(E.parseKey(NaN), null);
});

test("ruleRawOf: u16/hex/bin keep raw, i16 signed, swapped swaps bytes", () => {
  for (const fmt of ["u16", "hex", "bin"]) {
    assert.strictEqual(E.ruleRawOf(fmt, "2"), 2, fmt + " 2");
    assert.strictEqual(E.ruleRawOf(fmt, "0x10"), 16, fmt + " 0x10");
    assert.strictEqual(E.ruleRawOf(fmt, "-1"), 65535, fmt + " -1 wraps to 0xffff");
    assert.strictEqual(E.ruleRawOf(fmt, "65539"), 3, fmt + " wraps mod 65536");
  }
  // i16: engine raw_int returns a signed value; the rule compares the physical u16.
  assert.strictEqual(E.ruleRawOf("i16", "-1"), 65535);
  assert.strictEqual(E.ruleRawOf("i16", "-32768"), 32768);
  assert.strictEqual(E.ruleRawOf("i16", "32767"), 32767);
  assert.strictEqual(E.ruleRawOf("i16", "0xFFFF"), 65535);
  // swapped: raw_int = swap16(register) -> rule register = swap16(key)
  assert.strictEqual(E.ruleRawOf("u16_swapped", "0x0100"), 1);
  assert.strictEqual(E.ruleRawOf("u16_swapped", "1"), 256);
  assert.strictEqual(E.ruleRawOf("u16_swapped", "0x1234"), 0x3412);
  assert.strictEqual(E.ruleRawOf("i16_swapped", "-1"), 65535);
  assert.strictEqual(E.ruleRawOf("i16_swapped", "-256"), 255);
  assert.strictEqual(E.ruleRawOf("i16_swapped", "0x0100"), 1);
});

test("ruleRawOf: non-16-bit formats and bad keys return null", () => {
  for (const fmt of ["u32", "i32", "hex32", "f32_abcd", "u64", "f64", "ascii16", "ascii16_swapped", "u32_cdab"]) {
    assert.strictEqual(E.ruleRawOf(fmt, "2"), null, fmt);
    assert.strictEqual(E.ruleRawOf(fmt, "0"), null, fmt);
  }
  assert.strictEqual(E.is16Fmt("u16"), true);
  assert.strictEqual(E.is16Fmt("f32_abcd"), false);
  assert.strictEqual(E.ruleRawOf("u16", "abc"), null);
  assert.strictEqual(E.ruleRawOf("u16", null), null);
  assert.strictEqual(E.ruleRawOf("u16", ""), null);
});

test("enumOptions: merge poll.enums + doc.enum_labels, trim/skip/dedupe/sort", () => {
  const poll = {
    fmt: "u16",
    enums: { "2": " Running ", "0": "Off", "1": "", "0x10": "Hex 16", "x": "bad key", "3": "   " },
  };
  const doc = {
    enum_labels: { "0": "Doc Off", "1": "Starting", "2": "Doc Running", "4": "Fault", "0x5": "Hex 5" },
  };
  const opts = E.enumOptions(poll, doc);
  assert.deepStrictEqual(opts, [
    { key: "0", raw: 0, label: "Off" },
    { key: "1", raw: 1, label: "Starting" },
    { key: "2", raw: 2, label: "Running" }, // poll.enums wins over doc
    { key: "4", raw: 4, label: "Fault" },
    { key: "5", raw: 5, label: "Hex 5" },
    { key: "16", raw: 16, label: "Hex 16" },
  ]);
  // doc only (no poll enums) still yields options; missing doc tolerated
  assert.deepStrictEqual(E.enumOptions({ fmt: "u16" }, doc).map((o) => o.raw), [0, 1, 2, 4, 5]);
  assert.deepStrictEqual(E.enumOptions({ fmt: "u16", enums: { "1": "One" } }, null), [
    { key: "1", raw: 1, label: "One" },
  ]);
});

test("enumOptions: signed i16 keys dedupe by mapped raw; swapped formats remap", () => {
  // -1 and 65535 are the same physical register 0xffff: poll.enums label wins.
  const i16 = E.enumOptions(
    { fmt: "i16", enums: { "-1": "Off", "0": "Zero" } },
    { enum_labels: { "65535": "DocOff", "1": "One" } }
  );
  assert.deepStrictEqual(i16, [
    { key: "0", raw: 0, label: "Zero" },
    { key: "1", raw: 1, label: "One" },
    { key: "-1", raw: 65535, label: "Off" },
  ]);
  const sw = E.enumOptions(
    { fmt: "u16_swapped", enums: { "0x0100": "One", "2": "Two" } },
    { enum_labels: { "1": "DocOne", "2": "DocTwo" } }
  );
  assert.deepStrictEqual(sw, [
    { key: "256", raw: 1, label: "One" }, // 0x0100 -> swap16 -> 1
    { key: "1", raw: 256, label: "DocOne" },
    { key: "2", raw: 512, label: "Two" }, // poll wins over doc for raw 512
  ]);
  const isw = E.enumOptions({ fmt: "i16_swapped", enums: { "-256": "Minus256" } }, null);
  assert.deepStrictEqual(isw, [{ key: "-256", raw: 255, label: "Minus256" }]);
});

test("enumOptions: unsupported formats and parts enums yield []", () => {
  const doc = {
    enum_labels: {},
    parts: [{ name: "P", enum_labels: { "0": "PartOff", "1": "PartOn" } }],
  };
  for (const fmt of ["u32", "i32", "f32_abcd", "u64", "ascii16", "hex32"]) {
    assert.deepStrictEqual(E.enumOptions({ fmt, enums: { "0": "Off" } }, doc), [], fmt);
  }
  assert.deepStrictEqual(E.enumOptions({ fmt: "u16", enums: {} }, doc), []);
  assert.deepStrictEqual(E.enumOptions(null, null), []);
  assert.deepStrictEqual(E.enumOptions({ fmt: "u16", enums: "nope" }, null), []);
});

test("matchRaw: numeric/string raw lookup, null on miss/bad input", () => {
  const opts = E.enumOptions({ fmt: "u16", enums: { "0": "Off", "2": "Run", "5": "Fault" } }, null);
  assert.strictEqual(E.matchRaw(opts, 2).label, "Run");
  assert.strictEqual(E.matchRaw(opts, "5").label, "Fault");
  assert.strictEqual(E.matchRaw(opts, 0).label, "Off");
  assert.strictEqual(E.matchRaw(opts, 3), null);
  assert.strictEqual(E.matchRaw(opts, null), null);
  assert.strictEqual(E.matchRaw(opts, ""), null);
  assert.strictEqual(E.matchRaw(opts, "abc"), null);
  assert.strictEqual(E.matchRaw(null, 2), null);
});

test("formatCond/formatCondText: labels for eq/ne/ranges, numeric fallback", () => {
  const opts = E.enumOptions({ fmt: "u16", enums: { "0": "Off", "1": "Starting", "2": "Running" } }, null);
  assert.strictEqual(E.formatCond({ kind: "eq", v: 2 }, opts), "= Running (2)");
  assert.strictEqual(E.formatCondText({ kind: "eq", v: 2 }, opts), "= Running (2)");
  assert.strictEqual(E.formatCond({ kind: "ne", v: 0 }, opts), "≠ Off (0)");
  assert.strictEqual(E.formatCond({ kind: "eq", v: 7 }, opts), "= 7");
  assert.strictEqual(E.formatCond({ kind: "ne", v: 7 }, opts), "≠ 7");
  assert.strictEqual(E.formatCond({ kind: "in_range", lo: 0, hi: 2 }, opts), "0..2 (Off..Running)");
  assert.strictEqual(E.formatCond({ kind: "in_range", lo: 1, hi: 1 }, opts), "1..1 (Starting)");
  assert.strictEqual(E.formatCond({ kind: "in_range", lo: 0, hi: 9 }, opts), "0..9");
  assert.strictEqual(E.formatCond({ kind: "in_range", lo: 8, hi: 9 }, opts), "8..9");
  assert.strictEqual(E.formatCond({ kind: "outside_range", lo: 0, hi: 2 }, opts), "вне 0..2 (Off..Running)");
  assert.strictEqual(E.formatCond({ kind: "outside_range", lo: 5, hi: 6 }, opts), "вне 5..6");
  // ordering comparisons stay numeric even when the operand has a label
  assert.strictEqual(E.formatCond({ kind: "gt", v: 2 }, opts), "> 2");
  assert.strictEqual(E.formatCond({ kind: "ge", v: 2 }, opts), "≥ 2");
  assert.strictEqual(E.formatCond({ kind: "lt", v: 2 }, opts), "< 2");
  assert.strictEqual(E.formatCond({ kind: "le", v: 2 }, opts), "≤ 2");
  // not handled here: bit / always / unknown
  assert.strictEqual(E.formatCond({ kind: "bit", n: 3, set: true }, opts), null);
  assert.strictEqual(E.formatCond({ kind: "always" }, opts), null);
  assert.strictEqual(E.formatCond({ kind: "weird" }, opts), null);
  assert.strictEqual(E.formatCond(null, opts), null);
  // no options at all -> numeric fallback
  assert.strictEqual(E.formatCond({ kind: "eq", v: 2 }, []), "= 2");
  // swapped option raw matches the rule value stored in cond, not the enum key
  const sw = E.enumOptions({ fmt: "u16_swapped", enums: { "0x0100": "One" } }, null);
  assert.strictEqual(E.formatCond({ kind: "eq", v: 1 }, sw), "= One (1)");
  assert.strictEqual(E.formatCond({ kind: "eq", v: 256 }, sw), "= 256");
});

test("batchPlan: one eq branch per enum value, labels and conds", () => {
  const opts = E.enumOptions({ fmt: "u16", enums: { "0": "Off", "1": "Run", "2": "Fault" } }, null);
  const plan = E.batchPlan(opts, [], 32);
  assert.strictEqual(plan.skipped, 0);
  assert.strictEqual(plan.limited, 0);
  assert.deepStrictEqual(plan.branches, [
    { cond: { kind: "eq", v: 0 }, label: "Off" },
    { cond: { kind: "eq", v: 1 }, label: "Run" },
    { cond: { kind: "eq", v: 2 }, label: "Fault" },
  ]);
});

test("batchPlan: skips existing eq values only, handles cap and duplicates", () => {
  const opts = E.enumOptions({ fmt: "u16", enums: { "0": "Off", "1": "Run", "2": "Fault", "3": "Alarm" } }, null);
  // existing eq 1 -> skipped; ne 0 / in_range are not eq and do not skip
  const plan = E.batchPlan(opts, [
    { kind: "eq", v: 1 },
    { kind: "ne", v: 0 },
    { kind: "in_range", lo: 2, hi: 3 },
    { kind: "bit", n: 0, set: true },
    { kind: "eq", v: "2" },
  ], 32);
  assert.deepStrictEqual(plan.branches.map((b) => b.cond.v), [0, 3]);
  assert.strictEqual(plan.skipped, 2);
  assert.strictEqual(plan.limited, 0);
  // remainingSlots limits branches; skipped values are counted separately
  const limited = E.batchPlan(opts, [{ kind: "eq", v: 2 }], 2);
  assert.deepStrictEqual(limited.branches.map((b) => b.cond.v), [0, 1]);
  assert.strictEqual(limited.skipped, 1);
  assert.strictEqual(limited.limited, 1);
  // zero slots -> nothing added, all unique values limited
  const zero = E.batchPlan(opts, [], 0);
  assert.deepStrictEqual(zero.branches, []);
  assert.strictEqual(zero.limited, 4);
  assert.strictEqual(zero.skipped, 0);
  // duplicate options dedupe by raw (no double branch / double skipped/limited)
  const dup = [
    { key: "1", raw: 1, label: "A" },
    { key: "1", raw: 1, label: "B" },
    { key: "2", raw: 2, label: "C" },
  ];
  const dupPlan = E.batchPlan(dup, [], 32);
  assert.deepStrictEqual(dupPlan.branches, [
    { cond: { kind: "eq", v: 1 }, label: "A" },
    { cond: { kind: "eq", v: 2 }, label: "C" },
  ]);
  const dupSkipped = E.batchPlan(dup, [{ kind: "eq", v: 1 }], 32);
  assert.deepStrictEqual(dupSkipped.branches, [{ cond: { kind: "eq", v: 2 }, label: "C" }]);
  assert.strictEqual(dupSkipped.skipped, 1);
  assert.strictEqual(dupSkipped.limited, 0);
  // 40 values with 32 slots -> 32 branches, 8 limited
  const many = Array.from({ length: 40 }, (_, i) => ({ key: String(i), raw: i, label: "L" + i }));
  const capped = E.batchPlan(many, [], 32);
  assert.strictEqual(capped.branches.length, 32);
  assert.strictEqual(capped.limited, 8);
  // slots above 32 are capped at 32; bad inputs tolerated
  assert.strictEqual(E.batchPlan(many, [], 99).branches.length, 32);
  assert.deepStrictEqual(E.batchPlan(null, null, null).branches, []);
  assert.strictEqual(E.batchPlan(opts, [], -5).branches.length, 0);
});

test("dead references: enum key -> rule raw matches engine raw_int fixtures", () => {
  // Mirrors crates/mb-engine/src/format.rs raw_int and rules.rs Cond::matches(x=raw):
  // for a given physical register value, the enum key the engine would tag is
  // raw_int(regs, fmt); translating that key back must return the register.
  const cases = [
    ["u16", 0x1234, "u16"],
    ["hex", 0xabcd, "u16"],
    ["bin", 0xffff, "u16"],
    ["u16_swapped", 0x1234, "u16_swapped"],
    ["i16", 0xffff, "i16"],
    ["i16_swapped", 0x8001, "i16_swapped"],
  ];
  const swap = (v) => ((v & 0xff) << 8) | ((v >> 8) & 0xff);
  const rawInt = (reg, fmt) => {
    if (fmt === "i16") return (reg << 16) >> 16;
    if (fmt === "i16_swapped") return (swap(reg) << 16) >> 16;
    if (fmt === "u16_swapped") return swap(reg);
    return reg;
  };
  for (const [fmt, reg] of cases) {
    const key = rawInt(reg, fmt);
    assert.strictEqual(E.ruleRawOf(fmt, String(key)), reg, `${fmt}: key ${key} -> ${reg}`);
  }
  // every 16-bit key maps to some physical u16
  for (const fmt of E.ENUM_FMTS) {
    for (const key of ["-32768", "-1", "0", "1", "255", "256", "32767", "65535"]) {
      const raw = E.ruleRawOf(fmt, key);
      assert.ok(raw >= 0 && raw <= 0xffff, `${fmt} ${key} -> ${raw}`);
    }
  }
});

test("UMD: window.EnumRules is exposed for the browser", () => {
  const sandbox = { window: {} };
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(UI, "enum-rules.js"), "utf8"), sandbox);
  assert.ok(sandbox.window.EnumRules, "window.EnumRules не выставлен");
  assert.strictEqual(typeof sandbox.window.EnumRules.enumOptions, "function");
  assert.strictEqual(typeof sandbox.window.EnumRules.formatCond, "function");
  assert.strictEqual(typeof sandbox.window.EnumRules.batchPlan, "function");
  const opts = sandbox.window.EnumRules.enumOptions({ fmt: "u16", enums: { "1": "On" } }, null);
  assert.deepStrictEqual(JSON.parse(JSON.stringify(opts)), [{ key: "1", raw: 1, label: "On" }]);
});

test("index.html: enum-rules.js after mbmap.js before main.js; enum form controls present", () => {
  const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
  const mb = html.indexOf("mbmap.js?v=");
  const en = html.indexOf("enum-rules.js?v=");
  const main = html.indexOf("main.js?v=");
  assert.ok(mb > 0 && en > mb && main > en, "порядок скриптов: mbmap.js → enum-rules.js → main.js");
  for (const id of [
    "rEnumWrap", "rEnum", "rEnum2Wrap", "rEnum2", "enumPanel", "enumPanelRows", "btnEnumBatch", "enumCount",
  ]) {
    assert.match(html, new RegExp(`id="${id}"`), "нет #" + id);
  }
  assert.match(html, /data-i="f_enum"/);
  assert.match(html, /data-i="f_enum2"/);
  assert.match(html, /data-i="enum_panel"/);
  assert.match(html, /data-i="enum_batch"/);
  assert.match(html, /data-i="enum_hint"/);
});

test("main.js: enum helpers wired to the rule form, list and batch", () => {
  const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
  for (const s of [
    "function ruleEnumCtx(",
    "EnumRules.enumOptions(poll, doc)",
    "EnumRules.formatCond(c, enums || [])",
    "EnumRules.batchPlan(options",
    "EnumRules.isEnumKind(kind)",
    "function syncRuleEnumUI(",
    "function batchEnumRules(",
    "function syncEnumSelection(",
    "function ruleEnumCtx(",
    't("enum_manual")',
    't("enum_row_title")',
    'tfmt("enum_batch_done"',
    'tfmt("enum_batch_skipped"',
    'tfmt("enum_batch_limited"',
  ]) {
    assert.ok(main.includes(s), "main.js не содержит " + s);
  }
  assert.ok(main.includes("rEnum.onchange"), "нет обработчика rEnum");
  assert.ok(main.includes("rEnum2.onchange"), "нет обработчика rEnum2");
  assert.ok(main.includes("rv.oninput"), "нет синхронизации rValue");
  assert.ok(main.includes("rv2.oninput"), "нет синхронизации rValue2");
  assert.ok(main.includes("ebtn.onclick = () => batchEnumRules()"), "нет кнопки батча enum");
  // condText passes enum options from the rule target
  assert.ok(main.includes("condText(r.cond, bitLabelsOf(cfg, r.poll, r.offset), eopts)"), "renderRuleList не передаёт enum-опции");
});

test("locales: enum keys in all four, en/es/pt Cyrillic-free", () => {
  const locales = ["ru", "en", "es", "pt"];
  const required = [
    "enum-batch", "enum-batch-done", "enum-batch-limited", "enum-batch-none",
    "enum-batch-skipped", "enum-batch-title", "enum-hint", "enum-manual",
    "enum-panel", "enum-row-title", "enum-select-title", "f-enum", "f-enum2",
  ];
  for (const l of locales) {
    const src = fs.readFileSync(path.join(UI, "locales", l + ".ftl"), "utf8");
    for (const k of required) {
      assert.match(src, new RegExp("^" + k + "\\s*=", "m"), `${l}: нет ${k}`);
    }
    if (l !== "ru") {
      const bad = src.split(/\r?\n/).filter((line) => !/^\s*#/.test(line) && /[\u0400-\u04FF]/.test(line));
      assert.deepStrictEqual(bad, [], `${l}: кириллица в сообщениях`);
    }
  }
  // every key carries the same placeholders as ru
  const ph = (src, id) => {
    const m = src.match(new RegExp("^" + id + "\\s*=(.*)$", "m"));
    assert.ok(m, "нет " + id);
    return [...m[1].matchAll(/\{\s*\$([A-Za-z]+)\s*\}/g)].map((x) => x[1]).sort().join(",");
  };
  const ru = fs.readFileSync(path.join(UI, "locales", "ru.ftl"), "utf8");
  for (const l of ["en", "es", "pt"]) {
    const src = fs.readFileSync(path.join(UI, "locales", l + ".ftl"), "utf8");
    for (const k of required) assert.strictEqual(ph(src, k), ph(ru, k), `${l}: плейсхолдеры ${k}`);
  }
});

test("docs: README.md / README.ru.md / guide-app-ru.md describe enum rules", () => {
  const en = fs.readFileSync(path.join(ROOT, "README.md"), "utf8");
  const ru = fs.readFileSync(path.join(ROOT, "README.ru.md"), "utf8");
  const guide = fs.readFileSync(path.join(ROOT, "docs/guide-app-ru.md"), "utf8");
  for (const s of ["v1.31.0", "enum", "Running (2)", "32-branch"]) {
    assert.ok(en.includes(s), "README.md не упоминает " + s);
  }
  for (const s of ["v1.31.0", "enum", "Работа (2)", "32 ветки"]) {
    assert.ok(ru.includes(s), "README.ru.md не упоминает " + s);
  }
  for (const s of ["6.1", "enum", "Работа (1)", "ветки по всем значениям карты", "65535"]) {
    assert.ok(guide.includes(s), "guide-app-ru.md не упоминает " + s);
  }
});
