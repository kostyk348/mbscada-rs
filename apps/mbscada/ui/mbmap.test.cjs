"use strict";
// Pure tests for the mbmap register-map helper (apps/mbscada/ui/mbmap.js)
// plus static checks that the UI wires the map modal and script order.
const fs = require("fs");
const path = require("path");
const test = require("node:test");
const assert = require("node:assert");
const M = require("./mbmap.js");

const UI = __dirname;

const MAP = {
  vendor: "Acme",
  model: "T-100",
  models: ["T-100", "T-101"],
  firmware_min: "1.0",
  firmware_max: "2.5",
  identify: { function: 43, fields: [{ name: "Model", role: "model", object: 1 }] },
  description: "Термостат с внешним датчиком",
  notes: ["Проверить адрес 400", { text: "вторая заметка" }, ""],
  vendor_website: "https://example.test",
  revision: 4,
  revised: "2025-11-02",
  firmware: "1.4.2",
  source: "acme.mbmap.json",
  registers: [
    {
      name: "Температура",
      group: "Измерения",
      area: "holding",
      func: 3,
      address: 100,
      raw_address: 101,
      type_name: "int16",
      access: "R",
      unit: "°C",
      scale: 0.1,
      offset: -40,
      description: "Температура теплоносителя",
      comment: "датчик T1",
      role: "measurement",
      enum_labels: { "0": "нет датчика", "1": "норма" },
      parts: [
        {
          name: "Старший байт", offset: 0, length: 1, type_name: "uint8",
          description: "старший байт сырого значения", enum_labels: {},
        },
        {
          name: "Флаг", bit: 3, bits: 1, type_name: "bool",
          description: "бит готовности", enum_labels: { "0": "нет", "1": "да" },
        },
      ],
      write_min: null,
      write_max: null,
    },
    {
      name: "Уставка",
      group: "Уставки",
      area: "holding",
      func: 3,
      address: 200,
      raw_address: 201,
      type_name: "uint16",
      access: "RW",
      unit: "°C",
      scale: 0.1,
      offset: 0,
      description: "Целевая температура",
      comment: "пишется оператором",
      write_min: 5,
      write_max: 95,
      role: "setpoint",
      parts: [],
    },
    {
      name: "Готовность",
      group: "Состояние",
      area: "coil",
      func: 1,
      address: 10,
      raw_address: 10,
      type_name: "bool",
      access: "RW",
      description: "Флаг готовности устройства",
      bits: 1,
      bit: 0,
    },
    {
      name: "Широкий регистр",
      group: "Измерения",
      area: "holding",
      func: 3,
      address: 300,
      raw_address: 301,
      type_name: "float32",
      access: "R",
      description: "Занимает два регистра",
      length: null,
    },
    {
      name: "Пропущенный",
      group: "Измерения",
      area: "holding",
      func: 3,
      address: 400,
      raw_address: 401,
      type_name: "uint16",
      access: "R",
      description: "Регистр не попал в таблицу",
      imported: false,
      skip_reason: "scaled by another register (scale_factor)",
    },
  ],
};

test("normalize: полная карта и старые сохранённые проекты без новых полей", () => {
  const conn = { id: "c1", name: "Conn", mbmap: MAP };
  const m = M.normalize(conn);
  assert.ok(m);
  assert.strictEqual(m.vendor, "Acme");
  assert.strictEqual(m.model, "T-100");
  assert.deepStrictEqual(m.models, ["T-100", "T-101"]);
  assert.strictEqual(m.description, "Термостат с внешним датчиком");
  assert.deepStrictEqual(m.notes, ["Проверить адрес 400", "вторая заметка"]);
  assert.strictEqual(m.revision, 4);
  assert.strictEqual(m.registers.length, 5);
  const t = m.registers[0];
  assert.strictEqual(t.name, "Температура");
  assert.strictEqual(t.func, 3);
  assert.strictEqual(t.area, "holding");
  assert.strictEqual(t.address, 100);
  assert.strictEqual(t.raw_address, 101);
  assert.strictEqual(t.scale, 0.1);
  assert.strictEqual(t.offset, -40);
  assert.strictEqual(t.access, "R");
  assert.deepStrictEqual(Object.keys(t.enum_labels).sort(), ["0", "1"]);
  assert.strictEqual(t.parts.length, 2);
  assert.strictEqual(t.parts[0].description, "старший байт сырого значения");
  assert.strictEqual(t.parts[1].bit, 3);
  assert.strictEqual(t.parts[1].enum_labels["1"], "да");
  assert.strictEqual(t.imported, true);

  // old project: map exists but has only vendor/model/identify
  const old = M.normalize({ mbmap: { vendor: "OldCo", model: "M1", identify: { function: 17, fields: [] } } });
  assert.ok(old);
  assert.strictEqual(old.vendor, "OldCo");
  assert.deepStrictEqual(old.registers, []);
  assert.strictEqual(old.description, "");
  assert.deepStrictEqual(old.notes, []);
  assert.strictEqual(old.source, "");
  // old register: no area/func/parts/enum_labels/imported/description
  const legacyReg = M.normalize({
    mbmap: {
      vendor: "OldCo",
      registers: [{ name: "U", address: 5, type: "uint16", access: "RW" }],
    },
  }).registers[0];
  assert.strictEqual(legacyReg.func, null);
  assert.strictEqual(legacyReg.area, "");
  assert.strictEqual(legacyReg.type_name, "uint16");
  assert.deepStrictEqual(legacyReg.parts, []);
  assert.deepStrictEqual(legacyReg.enum_labels, {});
  assert.strictEqual(legacyReg.imported, true);
  assert.strictEqual(legacyReg.description, "");

  // not a map at all
  assert.strictEqual(M.normalize(null), null);
  assert.strictEqual(M.normalize({ id: "c1", name: "No map" }), null);
  assert.strictEqual(M.normalize({ mbmap: null }), null);
  assert.strictEqual(M.normalize({ mbmap: "bad" }), null);
});

test("доступ по адресу: func + protocol address, диапазон многоргистровых полей", () => {
  const conn = { mbmap: MAP };
  const t = M.docByAddress(conn, 3, 100);
  assert.ok(t);
  assert.strictEqual(t.name, "Температура");
  // row in the middle of a float32 still resolves to the doc
  assert.strictEqual(M.docByAddress(conn, 3, 301).name, "Широкий регистр");
  assert.strictEqual(M.docByAddress(conn, 3, 300).name, "Широкий регистр");
  // wrong function / unknown address
  assert.strictEqual(M.docByAddress(conn, 4, 100), null);
  assert.strictEqual(M.docByAddress(conn, 3, 999), null);
  // coil doc
  assert.strictEqual(M.docByAddress(conn, 1, 10).name, "Готовность");
  // skipped doc still found by address lookup, but imported sorts first
  assert.strictEqual(M.docByAddress(conn, 3, 400).imported, false);
  assert.strictEqual(M.docsAt(conn, 3, 100).length, 1);
});

test("доступ по имени: регистр и кортеж/длинное слово; ё=е; старые карты", () => {
  const conn = { mbmap: MAP };
  assert.strictEqual(M.docByName(conn, "уставка").name, "Уставка");
  assert.strictEqual(M.docByName(conn, "  ТЕМПЕРАТУРА  ").name, "Температура");
  assert.strictEqual(M.docByName(conn, "нет такого"), null);
  const yo = { mbmap: { registers: [{ name: "Ёмкость", address: 1 }] } };
  assert.strictEqual(M.docByName(yo, "емкость").name, "Ёмкость");
  assert.strictEqual(M.docByName({ id: "x" }, "Уставка"), null);
});

test("docText: имя, группа/область/ФК, raw→protocol, тип, доступ, ед., пределы, части, enum", () => {
  const conn = { mbmap: MAP };
  const t = M.docByAddress(conn, 3, 100);
  const txt = M.docText(t);
  assert.ok(txt.includes("Температура"));
  assert.ok(txt.includes("Измерения"));
  assert.ok(txt.includes("holding"));
  assert.ok(txt.includes("FC 03"));
  assert.ok(txt.includes("raw 101"), "raw address в тексте: " + txt);
  assert.ok(txt.includes("proto 100"), "protocol address в тексте: " + txt);
  assert.ok(txt.includes("type int16"));
  assert.ok(txt.includes("access R"));
  assert.ok(txt.includes("unit °C"));
  assert.ok(txt.includes("scale 0.1"));
  assert.ok(txt.includes("offset -40"));
  assert.ok(txt.includes("role measurement"));
  assert.ok(txt.includes("desc: Температура теплоносителя"));
  assert.ok(txt.includes("comment: датчик T1"));
  assert.ok(txt.includes("Старший байт"));
  assert.ok(txt.includes("старший байт сырого значения"));
  assert.ok(txt.includes("бит готовности"));
  assert.ok(txt.includes("enum: 0=нет датчика, 1=норма"));
  assert.ok(txt.includes("Флаг [bit 3 bits 1 bool]"));

  const u = M.docByName(conn, "Уставка");
  const ut = M.docText(u);
  assert.ok(ut.includes("write 5..95"));
  assert.ok(ut.includes("access RW"));
  assert.ok(ut.includes("comment: пишется оператором"));

  const skipped = M.docByAddress(conn, 3, 400);
  const st = M.docText(skipped);
  assert.ok(st.includes("skipped: scaled by another register"));

  assert.strictEqual(M.docText(null), "");
  assert.strictEqual(M.docShortText(t), "Температура теплоносителя — датчик T1");
  assert.strictEqual(M.writeBounds(u), "5..95");
  assert.strictEqual(M.addressText(t), "raw 101 → proto 100");
});

test("searchDocs: регистронезависимый поиск с ё→е по имени/описанию/комментарию/группе/частям/адресу", () => {
  const docs = M.normalize(MAP).registers;
  const names = (list) => list.map((d) => d.name);
  assert.deepStrictEqual(names(M.searchDocs(docs, "УСТАВКА")), ["Уставка"]);
  // ё in query matches е in data and vice versa
  assert.deepStrictEqual(names(M.searchDocs(docs, "тёплоносителя")), ["Температура"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "тЕмпература")), ["Температура", "Уставка"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "ТЕПЛОНОСИТЕЛЯ")), ["Температура"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "датчик t1")), ["Температура"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "уставки")), ["Уставка"]);
  // parts search
  assert.deepStrictEqual(names(M.searchDocs(docs, "старший байт")), ["Температура"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "бит готовности")), ["Температура"]);
  // address search (protocol / raw / hex)
  assert.deepStrictEqual(names(M.searchDocs(docs, "200")), ["Уставка"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "0xc8")), ["Уставка"]);
  // empty query returns everything
  assert.strictEqual(M.searchDocs(docs, "").length, docs.length);
  assert.strictEqual(M.searchDocs(docs, "   ").length, docs.length);
  // no matches
  assert.deepStrictEqual(M.searchDocs(docs, "несуществующее"), []);
  // accepts a connection directly
  assert.strictEqual(M.searchDocs({ mbmap: MAP }, "уставка").length, 1);
});

test("searchDocs: фильтры group/area/access комбинируются с поиском", () => {
  const docs = M.normalize(MAP).registers;
  const names = (list) => list.map((d) => d.name);
  assert.deepStrictEqual(names(M.searchDocs(docs, "", { area: "coil" })), ["Готовность"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "", { group: "Уставки" })), ["Уставка"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "", { access: "RW" })),
    ["Уставка", "Готовность"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "регистр", { area: "holding", access: "R" })),
    ["Широкий регистр", "Пропущенный"]);
  assert.deepStrictEqual(names(M.searchDocs(docs, "теплоносителя", { group: "Уставки" })), []);
  // "all" / empty filter values are ignored
  assert.strictEqual(M.searchDocs(docs, "", { group: "all", area: "all", access: "ALL" }).length, docs.length);
  assert.strictEqual(M.filterDocs(docs, { group: "Измерения", access: "R" }).length, 3);
});

test("группировка и сводка: порядок групп, счётчики, пропущенные регистры", () => {
  const docs = M.normalize(MAP).registers;
  const groups = M.groupDocs(docs);
  assert.deepStrictEqual(groups.map((g) => g.group), ["Измерения", "Состояние", "Уставки"]);
  assert.deepStrictEqual(groups.map((g) => g.count), [3, 1, 1]);
  assert.strictEqual(groups.reduce((n, g) => n + g.docs.length, 0), docs.length);
  // empty group goes last
  const withEmpty = M.groupDocs([{ name: "A", group: "" }, { name: "B", group: "Z" }]);
  assert.deepStrictEqual(withEmpty.map((g) => g.group), ["Z", ""]);

  const s = M.summarize(docs);
  assert.strictEqual(s.total, 5);
  assert.strictEqual(s.imported, 4);
  assert.strictEqual(s.skipped, 1);
  assert.strictEqual(s.groups, 3);
  assert.strictEqual(s.byArea.holding, 4);
  assert.strictEqual(s.byArea.coil, 1);
  assert.strictEqual(s.byAccess.R, 3);
  assert.strictEqual(s.byAccess.RW, 2);
  assert.strictEqual(s.byAccess.W, 0);
});

test("metaSummary/metaText: поля паспорта и терпимость к старой карте", () => {
  const s = M.metaSummary({ mbmap: MAP });
  assert.strictEqual(s.vendor, "Acme");
  assert.strictEqual(s.model, "T-100");
  assert.strictEqual(s.revision, 4);
  assert.strictEqual(s.revised, "2025-11-02");
  assert.strictEqual(s.firmware, "1.4.2");
  assert.strictEqual(s.source, "acme.mbmap.json");
  assert.strictEqual(s.registerCount, 5);
  assert.strictEqual(s.skippedCount, 1);
  assert.strictEqual(s.importedCount, 4);
  const txt = M.metaText({ mbmap: MAP });
  assert.ok(txt.includes("Acme T-100"));
  assert.ok(txt.includes("revision 4"));
  assert.ok(txt.includes("revised 2025-11-02"));
  assert.ok(txt.includes("firmware 1.4.2"));
  assert.ok(txt.includes("source acme.mbmap.json"));
  assert.ok(txt.includes("Термостат"));
  assert.ok(txt.includes("note: Проверить адрес 400"));

  assert.strictEqual(M.metaSummary({ id: "c1" }), null);
  const old = M.metaSummary({ mbmap: { vendor: "OldCo", model: "M1" } });
  assert.strictEqual(old.vendor, "OldCo");
  assert.strictEqual(old.registerCount, 0);
  assert.deepStrictEqual(old.notes, []);
  assert.strictEqual(M.metaText({ mbmap: { vendor: "", model: "" } }), "");
});

test("старые сохранённые проекты: отсутствие mbmap/registers не роняет lookup и сводки", () => {
  assert.strictEqual(M.docByAddress({ id: "c", name: "old" }, 3, 100), null);
  assert.deepStrictEqual(M.registersOf({ id: "c" }), []);
  assert.deepStrictEqual(M.searchDocs([], "x", { group: "g" }), []);
  assert.deepStrictEqual(M.groupDocs([]), []);
  assert.deepStrictEqual(M.summarize([]).byArea, { coil: 0, discrete: 0, holding: 0, input: 0 });
  assert.strictEqual(M.docByName({ mbmap: {} }, "x"), null);
  // register with nullish name/address doesn't crash
  const odd = M.normalize({ mbmap: { registers: [{ name: null, address: null, parts: [null] }] } });
  assert.strictEqual(odd.registers.length, 1);
  assert.strictEqual(odd.registers[0].name, "");
  assert.strictEqual(odd.registers[0].parts.length, 1);
  assert.strictEqual(M.docByAddress({ mbmap: { registers: [{ name: "x" }] } }, 3, 0), null);
});

test("index.html: mbmap.js подключён до main.js с ?v=<версия> и #mapModal есть до скриптов", () => {
  const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
  const vm = html.match(/data-app-version="([^"]+)"/);
  assert.ok(vm, "нет data-app-version");
  const ver = vm[1];
  const iM = html.indexOf(`src="main.js?v=${ver}"`);
  const iMap = html.indexOf(`src="mbmap.js?v=${ver}"`);
  assert.ok(iM > 0, `main.js?v=${ver} не найден`);
  assert.ok(iMap > 0, `mbmap.js?v=${ver} не найден`);
  assert.ok(html.indexOf(`styles.css?v=${ver}`) > 0, "styles.css должен иметь тот же ?v");
  assert.ok(iMap < iM, "mbmap.js должен идти до main.js");
  const iModal = html.indexOf('id="mapModal"');
  assert.ok(iModal > 0, "нет #mapModal");
  assert.ok(iModal < html.indexOf("<script src="), "#mapModal должен быть в разметке до подключаемых скриптов");
  assert.ok(html.includes('id="reportMeta"'));
  assert.ok(html.includes('id="modalInfo"'));
});

test("bindImported: карта .mbmap привязывается к соединению проекта, описания не теряются", () => {
  const map = {
    vendor: "Acme", model: "EM-100", description: "Счётчик энергии",
    registers: [{ name: "Voltage", group: "Measurements", area: "input", func: 4, address: 0,
      type_name: "float32", access: "R", unit: "V", description: "RMS voltage", imported: true }],
  };
  // 1) совпадение host:port — карта ложится на своё соединение
  const cfg1 = { connections: [{ id: "u1", name: "My", host: "127.0.0.1", port: 502 }] };
  const res1 = { connections: [{ id: "c1", host: "127.0.0.1", port: 502, mbmap: map }], polls: [] };
  const id1 = M.bindImported(cfg1, res1);
  assert.strictEqual(id1.c1, "u1");
  assert.strictEqual(cfg1.connections.length, 1);
  assert.strictEqual(M.normalize(cfg1.connections[0]).description, "Счётчик энергии");
  assert.strictEqual(M.normalize(cfg1.connections[0]).registers[0].description, "RMS voltage");
  assert.strictEqual(M.docByAddress(cfg1.connections[0], 4, 0).name, "Voltage");
  // 2) соединений нет — импортированное соединение с картой добавляется
  const cfg2 = { connections: [] };
  const id2 = M.bindImported(cfg2, { connections: [{ id: "c1", host: "127.0.0.1", port: 502, mbmap: map }] });
  assert.strictEqual(id2.c1, "c1");
  assert.strictEqual(cfg2.connections.length, 1);
  assert.strictEqual(M.normalize(cfg2.connections[0]).registers.length, 1);
  // 3) старая карта без registers (проект до v1.28) — реимпорт того же модели обновляет описания
  const cfg3 = { connections: [{ id: "u1", host: "127.0.0.1", port: 502, mbmap: { vendor: "Acme", model: "EM-100" } }] };
  M.bindImported(cfg3, { connections: [{ id: "c1", host: "127.0.0.1", port: 502, mbmap: map }] });
  assert.strictEqual(cfg3.connections.length, 1);
  assert.strictEqual(M.normalize(cfg3.connections[0]).registers[0].description, "RMS voltage");
  // 4) карта другой модели не затирает существующую — создаётся новое соединение
  const cfg4 = { connections: [{ id: "u1", host: "127.0.0.1", port: 502, mbmap: { vendor: "Acme", model: "EM-100", registers: [] } }] };
  const map2 = Object.assign({}, map, { model: "EM-200" });
  const id4 = M.bindImported(cfg4, { connections: [{ id: "c1", host: "127.0.0.1", port: 502, mbmap: map2 }] });
  assert.strictEqual(cfg4.connections.length, 2);
  assert.notStrictEqual(id4.c1, "u1");
  assert.strictEqual(cfg4.connections[0].mbmap.model, "EM-100");
  assert.strictEqual(cfg4.connections.find((c) => c.id === id4.c1).mbmap.model, "EM-200");
});

test("main.js: doImport привязывает карту через MbmapUi.bindImported", () => {
  const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
  assert.ok(main.includes('MU.bindImported(cfg, res)'), "doImport теряет res.connections.mbmap");
});

test("main.js: интеграция карты использует MbmapUi и не перестраивает таблицу каждый тик", () => {
  const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
  assert.ok(main.includes("MbmapUi"), "main.js должен использовать MbmapUi");
  assert.ok(main.includes("openMapModal"), "нет открытия карты");
  assert.ok(main.includes("map-doc"), "нет разметки карточки регистра");
  assert.ok(/docTip/.test(main) && /row_info_hint/.test(main), "тултип строки с описанием");
});
test("i18n: динамические ключи карты есть во всех локалях; в en/es/pt нет кириллицы в сообщениях", () => {
  const locales = ["ru", "en", "es", "pt"];
  const src = Object.fromEntries(locales.map((l) =>
    [l, fs.readFileSync(path.join(UI, "locales", l + ".ftl"), "utf8")]));
  const required = [
    "map-access-ro", "map-access-wo", "map-access-rw",
    "map-area-coil", "map-area-discrete", "map-area-holding", "map-area-input",
    "map-field-access", "map-field-desc", "map-field-comment", "map-field-write",
    "map-meta-vendor-model", "map-meta-revision", "map-meta-revised", "map-meta-firmware",
    "map-meta-firmware-range", "map-meta-source", "map-meta-website", "map-meta-identify",
    "map-meta-identify-val", "map-meta-desc", "map-meta-notes", "map-meta-none",
    "map-write-bounds", "map-write-min", "map-write-max", "map-write-none",
    "map-part-offset", "map-part-bit", "map-part-bits", "map-part-len",
    "map-addr-raw-proto", "map-addr-proto", "map-addr-raw",
    "rep-meta", "row-info-hint", "row-info-label",
  ];
  for (const l of locales) {
    for (const k of required) {
      assert.match(src[l], new RegExp("^" + k + "\\s*=", "m"), `${l}: нет ключа ${k}`);
    }
  }
  for (const l of ["en", "es", "pt"]) {
    const bad = src[l].split(/\r?\n/).filter((line) => !/^\s*#/.test(line) && /[\u0400-\u04FF]/.test(line));
    assert.deepStrictEqual(bad, [], `${l}: кириллица в сообщениях`);
  }
});
