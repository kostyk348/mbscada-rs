"use strict";
// Pure tests for the keyboard layer (v1.29.x): global shortcut mapping with
// field/modal gating, map-browser navigation bounds, Tab wrap, overlay/focus
// stack, plus static wiring checks of index.html/main.js/locales/README.
const fs = require("fs");
const path = require("path");
const test = require("node:test");
const assert = require("node:assert");
const K = require("./ui-keys.js");
const UI = __dirname;
const ROOT = path.resolve(UI, "../../..");

const ev = (key, extra) => Object.assign({ key, code: "", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, target: { tagName: "BODY" } }, extra || {});
const field = (tag, extra) => Object.assign({ tagName: tag || "INPUT", isContentEditable: false }, extra || {});
const ctx = (extra) => Object.assign({ modalOpen: false, tutorialActive: false, activeView: "tables" }, extra || {});

test("global: вкладки Ctrl+1…5 и Meta(⌘)+1…5, Alt+цифра не наша", () => {
  const views = { 1: "tables", 2: "schema", 3: "slave", 4: "monitor", 5: "scan" };
  for (const n of ["1", "2", "3", "4", "5"]) {
    assert.strictEqual(K.globalAction(ev(n, { ctrlKey: true }), ctx()), "tab:" + views[n]);
    assert.strictEqual(K.globalAction(ev(n, { metaKey: true }), ctx()), "tab:" + views[n]);
  }
  assert.strictEqual(K.globalAction(ev("1", { altKey: true }), ctx()), null);
  assert.strictEqual(K.globalAction(ev("9", { ctrlKey: true }), ctx()), null);
  assert.strictEqual(K.globalAction(ev("1"), ctx()), null);
});

test("global: масштаб Ctrl/⌘ + =/+/-/_/0 и Numpad", () => {
  assert.strictEqual(K.globalAction(ev("=", { ctrlKey: true }), ctx()), "scale-in");
  assert.strictEqual(K.globalAction(ev("+", { ctrlKey: true, shiftKey: true }), ctx()), "scale-in");
  assert.strictEqual(K.globalAction(ev("Add", { ctrlKey: true, code: "NumpadAdd" }), ctx()), "scale-in");
  assert.strictEqual(K.globalAction(ev("-", { ctrlKey: true }), ctx()), "scale-out");
  assert.strictEqual(K.globalAction(ev("_", { ctrlKey: true, shiftKey: true }), ctx()), "scale-out");
  assert.strictEqual(K.globalAction(ev("Subtract", { metaKey: true, code: "NumpadSubtract" }), ctx()), "scale-out");
  assert.strictEqual(K.globalAction(ev("0", { ctrlKey: true }), ctx()), "scale-reset");
  assert.strictEqual(K.globalAction(ev("Insert", { metaKey: true, code: "Numpad0" }), ctx()), "scale-reset");
  assert.strictEqual(K.globalAction(ev("=", {}), ctx()), null);
});

test("global: сохранить/открыть/квитировать/справка/опрос", () => {
  assert.strictEqual(K.globalAction(ev("s", { ctrlKey: true }), ctx()), "save");
  assert.strictEqual(K.globalAction(ev("S", { metaKey: true, shiftKey: true }), ctx()), "save");
  assert.strictEqual(K.globalAction(ev("o", { ctrlKey: true }), ctx()), "open");
  assert.strictEqual(K.globalAction(ev("k", { ctrlKey: true }), ctx()), "ack-all");
  assert.strictEqual(K.globalAction(ev("F1"), ctx()), "help");
  assert.strictEqual(K.globalAction(ev("?"), ctx()), "help");
  assert.strictEqual(K.globalAction(ev("F5"), ctx()), "poll-toggle");
});

test("global: клавиши не крадутся у INPUT/TEXTAREA/SELECT/contenteditable", () => {
  for (const tag of ["INPUT", "TEXTAREA", "SELECT"]) {
    const t = { target: field(tag) };
    assert.strictEqual(K.globalAction(ev("?", t), ctx()), null, tag + ": ?");
    assert.strictEqual(K.globalAction(ev("ArrowDown", t), ctx()), null, tag + ": arrows");
    assert.strictEqual(K.globalAction(ev("Enter", t), ctx()), null, tag + ": Enter");
    assert.strictEqual(K.globalAction(ev("l", Object.assign({ altKey: true }, t)), ctx()), null, tag + ": Alt+L");
    assert.strictEqual(K.globalAction(ev("r", Object.assign({ altKey: true }, t)), ctx()), null, tag + ": Alt+R");
    // Ctrl/⌘-шорткаты и F1/F5 в полях работают (как и раньше)
    assert.strictEqual(K.globalAction(ev("s", Object.assign({ ctrlKey: true }, t)), ctx()), "save", tag + ": Ctrl+S");
    assert.strictEqual(K.globalAction(ev("=", Object.assign({ metaKey: true }, t)), ctx()), "scale-in", tag + ": ⌘+=");
    assert.strictEqual(K.globalAction(ev("F1", t), ctx()), "help", tag + ": F1");
    assert.strictEqual(K.globalAction(ev("F5", t), ctx()), "poll-toggle", tag + ": F5");
  }
  const ce = { target: { tagName: "DIV", isContentEditable: true } };
  assert.strictEqual(K.globalAction(ev("?", ce), ctx()), null);
  assert.strictEqual(K.globalAction(ev("ArrowUp", ce), ctx()), null);
  assert.strictEqual(K.isFieldTarget(field("INPUT")), true);
  assert.strictEqual(K.isFieldTarget({ tagName: "BUTTON" }), false);
});

test("global: пока открыт оверлей, фон не получает шорткаты; Esc всегда сообщается", () => {
  const modal = ctx({ modalOpen: true });
  for (const e of [
    ev("1", { ctrlKey: true }), ev("s", { ctrlKey: true }), ev("=", { ctrlKey: true }),
    ev("F5"), ev("F1"), ev("?"), ev("ArrowDown"), ev("l", { altKey: true }),
    ev("Enter"), ev("ArrowRight"), ev(" ", {}),
  ]) {
    assert.strictEqual(K.globalAction(e, modal), null, "прошёл " + e.key);
  }
  assert.strictEqual(K.globalAction(ev("Escape"), modal), "esc");
  assert.strictEqual(K.globalAction(ev("Escape", { target: field("INPUT") }), modal), "esc");
  assert.strictEqual(K.globalAction(ev("Escape"), ctx({ modalOpen: false })), "esc");
});

test("global: Alt+L / Alt+R — панели, только без других модификаторов", () => {
  assert.strictEqual(K.globalAction(ev("l", { altKey: true, code: "KeyL" }), ctx()), "panel:left");
  assert.strictEqual(K.globalAction(ev("r", { altKey: true, code: "KeyR" }), ctx()), "panel:right");
  // русская раскладка: key может быть другой, code остаётся KeyL/KeyR
  assert.strictEqual(K.globalAction(ev("д", { altKey: true, code: "KeyL" }), ctx()), "panel:left");
  assert.strictEqual(K.globalAction(ev("l", { altKey: true, shiftKey: true, code: "KeyL" }), ctx()), null);
  assert.strictEqual(K.globalAction(ev("l", { ctrlKey: true, altKey: true, code: "KeyL" }), ctx()), null);
  assert.strictEqual(K.globalAction(ev("l", {}), ctx()), null);
});

test("global: навигация строк только в «Таблицах», Enter/Space на кнопке не отбираются", () => {
  for (const key of ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown", "Enter"]) {
    assert.strictEqual(K.globalAction(ev(key), ctx({ activeView: "tables" })), "grid:" + key, key);
    assert.strictEqual(K.globalAction(ev(key), ctx({ activeView: "schema" })), null, key + " вне таблиц");
  }
  const btn = { tagName: "BUTTON", closest: (sel) => (sel.includes("button") ? {} : null) };
  assert.strictEqual(K.globalAction(ev("Enter", { target: btn }), ctx()), null);
  assert.strictEqual(K.globalAction(ev(" ", { target: btn }), ctx()), null);
  assert.strictEqual(K.globalAction(ev("ArrowDown", { target: btn }), ctx()), "grid:ArrowDown");
  // Карточка аварии (div.al-item, tabindex=0) сама обрабатывает Enter/Space;
  // глобальный слой не должен открывать окно записи или двигать строку таблицы.
  const alarm = { tagName: "DIV", closest: (sel) => (sel.includes(".al-item") ? {} : null) };
  for (const key of ["Enter", " ", "ArrowDown", "ArrowUp", "Home", "End"]) {
    assert.strictEqual(K.globalAction(ev(key, { target: alarm }), ctx()), null, "alarm card: " + key);
  }
});

test("global: тур — ←/→ листают только вне полей; в поле стрелки остаются полю", () => {
  const t = ctx({ tutorialActive: true });
  assert.strictEqual(K.globalAction(ev("ArrowRight"), t), "tour-next");
  assert.strictEqual(K.globalAction(ev("ArrowLeft"), t), "tour-prev");
  assert.strictEqual(K.globalAction(ev("ArrowRight"), ctx({ tutorialActive: true, activeView: "schema" })), "tour-next");
  assert.strictEqual(K.globalAction(ev("ArrowRight", { target: field("INPUT") }), t), null);
  assert.strictEqual(K.globalAction(ev("ArrowLeft", { ctrlKey: true }), ctx({ tutorialActive: true, activeView: "schema" })), null);
});

test("mapNav: границы списка, переходы с краёв, пустой список", () => {
  assert.deepStrictEqual(K.mapNav("ArrowDown", -1, 3), { handled: true, index: 0, moved: true, empty: false });
  assert.deepStrictEqual(K.mapNav("ArrowUp", -1, 3), { handled: true, index: 2, moved: true, empty: false });
  assert.strictEqual(K.mapNav("ArrowDown", 0, 3).index, 1);
  assert.strictEqual(K.mapNav("ArrowDown", 2, 3).index, 2);
  assert.strictEqual(K.mapNav("ArrowUp", 0, 3).index, 0);
  assert.strictEqual(K.mapNav("Home", 2, 3).index, 0);
  assert.strictEqual(K.mapNav("End", 0, 3).index, 2);
  assert.strictEqual(K.mapNav("ArrowDown", 99, 3).index, 2); // индекс устарел после фильтра
  assert.deepStrictEqual(K.mapNav("ArrowDown", 1, 0), { handled: true, index: -1, moved: false, empty: true });
  assert.deepStrictEqual(K.mapNav("End", 0, 0), { handled: true, index: -1, moved: false, empty: true });
  const other = K.mapNav("a", 1, 3);
  assert.strictEqual(other.handled, false);
  assert.strictEqual(other.index, 1);
});

test("mapAction: поиск и фильтры печатают как обычно, / и стрелки ведут по карточкам", () => {
  const search = { field: true, fieldKind: "search", count: 4, index: -1, onCard: false };
  assert.deepStrictEqual(K.mapAction(ev("a"), search), { action: "pass" });
  assert.deepStrictEqual(K.mapAction(ev("/"), search), { action: "pass" });
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), search), { action: "card", index: 0 });
  assert.deepStrictEqual(K.mapAction(ev("ArrowUp"), search), { action: "card", index: 3 });
  const filter = { field: true, fieldKind: "filter", count: 4, index: -1, onCard: false };
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), filter), { action: "pass" });
  assert.deepStrictEqual(K.mapAction(ev("Enter"), filter), { action: "pass" });
  // пустой результат фильтра: из поиска не уходим
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), { field: true, fieldKind: "search", count: 0, index: -1, onCard: false }), { action: "pass" });
  // не поле: / фокусирует поиск, стрелки входят в список
  assert.deepStrictEqual(K.mapAction(ev("/"), { count: 4, index: -1, onCard: false }), { action: "search" });
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), { count: 4, index: -1, onCard: false }), { action: "card", index: 0 });
  assert.deepStrictEqual(K.mapAction(ev("End"), { count: 4, index: -1, onCard: false }), { action: "card", index: 3 });
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), { count: 0, index: -1, onCard: false }), { action: "empty" });
  // на карточке: Enter — активировать, Space/пробел — свернуть/развернуть, Tab/Esc не перехватываем
  const card = { count: 4, index: 1, onCard: true };
  assert.deepStrictEqual(K.mapAction(ev("Enter"), card), { action: "activate" });
  assert.deepStrictEqual(K.mapAction(ev(" "), card), { action: "toggle" });
  assert.deepStrictEqual(K.mapAction(ev("ArrowDown"), card), { action: "card", index: 2 });
  assert.deepStrictEqual(K.mapAction(ev("Home"), card), { action: "card", index: 0 });
  assert.deepStrictEqual(K.mapAction(ev("Tab"), card), { action: "pass" });
  assert.deepStrictEqual(K.mapAction(ev("Escape"), card), { action: "pass" });
});

test("tabWrap: закольцовывает Tab и Shift+Tab, пустой список — -1", () => {
  assert.strictEqual(K.tabWrap(false, 0, 3), 1);
  assert.strictEqual(K.tabWrap(false, 2, 3), 0);
  assert.strictEqual(K.tabWrap(true, 0, 3), 2);
  assert.strictEqual(K.tabWrap(true, 2, 3), 1);
  assert.strictEqual(K.tabWrap(false, -1, 3), -1);
  assert.strictEqual(K.tabWrap(false, 0, 0), -1);
  assert.strictEqual(K.tabWrap(false, 9, 3), 0);
});

test("overlay stack: верхний по последнему открытию, повторное открытие поднимает, close отдаёт opener", () => {
  const st = K.createOverlayStack();
  const btn = { focus() {} };
  st.open("mapModal", btn);
  st.open("modal", null);
  assert.deepStrictEqual(st.ids(), ["mapModal", "modal"]);
  assert.strictEqual(st.top().id, "modal");
  // map открыт повторно — становится верхним
  st.open("mapModal", btn);
  assert.deepStrictEqual(st.ids(), ["modal", "mapModal"]);
  assert.strictEqual(st.top().id, "mapModal");
  // topOpen пропускает уже закрытые оверлеи
  const shown = { modal: false, mapModal: true };
  assert.strictEqual(st.topOpen((id) => !!shown[id]).id, "mapModal");
  const rec = st.close("mapModal");
  assert.strictEqual(rec.id, "mapModal");
  assert.strictEqual(rec.opener, btn);
  assert.strictEqual(st.top().id, "modal");
  assert.strictEqual(st.has("mapModal"), false);
  assert.strictEqual(st.close("nope"), null);
  st.clear();
  assert.strictEqual(st.top(), null);
});

test("focus restore: только фокусируемая и видимая цель (disabled/скрытая — нет)", () => {
  const ok = { focus() {} };
  assert.strictEqual(K.canRestoreFocus(ok, true), true);
  assert.strictEqual(K.canRestoreFocus(ok, false), false);
  assert.strictEqual(K.canRestoreFocus(null, true), false);
  assert.strictEqual(K.canRestoreFocus({}, true), false);
  assert.strictEqual(K.canRestoreFocus({ focus() {}, disabled: true }, true), false);
  assert.deepStrictEqual(K.OVERLAY_ORDER,
    ["rowMenu", "mapModal", "helpModal", "reportModal", "wmodal", "trendModal", "modal"]);
});

test("index.html: ui-keys.js подключён до main.js с версией из data-app-version; aria-keyshortcuts на месте", () => {
  const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
  const ver = (html.match(/data-app-version="([^"]+)"/) || [])[1];
  assert.ok(ver, "нет data-app-version");
  const iShell = html.indexOf(`src="ui-shell.js?v=${ver}"`);
  const iKeys = html.indexOf(`src="ui-keys.js?v=${ver}"`);
  const iMain = html.indexOf(`src="main.js?v=${ver}"`);
  assert.ok(iShell > 0 && iKeys > 0 && iMain > 0, "скрипты ui-shell/ui-keys/main не найдены");
  assert.ok(iShell < iKeys && iKeys < iMain, "порядок: ui-shell.js → ui-keys.js → main.js");
  for (const frag of [
    'id="btnPanelLeft"', 'aria-keyshortcuts="Alt+L"', 'aria-controls="sideLeft"',
    'id="btnPanelRight"', 'aria-keyshortcuts="Alt+R"', 'aria-controls="sideRight"',
    'id="btnStart" class="primary" data-it="start_title" aria-keyshortcuts="F5"',
    'id="btnSave" data-it="save_title" aria-keyshortcuts="Control+S"',
    'id="btnLoad" data-it="load_title" aria-keyshortcuts="Control+O"',
    'id="btnAckAll"', 'aria-keyshortcuts="Control+K"',
    'id="btnKeys"', 'aria-keyshortcuts="F1"',
    'data-view="tables"', 'aria-keyshortcuts="Control+1"', 'aria-keyshortcuts="Control+5"',
    'id="splitLeft"', 'aria-valuemin="220"', 'aria-valuemax="460"', 'aria-valuenow="320"',
    'id="splitRight"', 'aria-valuenow="292"',
    'id="mapStatus"', 'aria-live="polite"',
  ]) {
    assert.ok(html.includes(frag), "нет разметки: " + frag);
  }
  // справка сгруппирована по контекстам
  for (const k of ["kb_sec_global", "kb_sec_tables", "kb_sec_map", "kb_sec_panels"]) {
    const id = k.replace(/_/g, "_");
    assert.ok(html.includes(`data-i="${id}"`), "нет секции справки " + k);
  }
  for (const k of ["kb_h_map_search", "kb_h_map_nav", "kb_h_map_enter", "kb_h_map_space", "kb_h_map_tab",
    "kb_h_panels", "kb_h_splitter", "kb_h_splitter_edges", "kb_h_scale"]) {
    assert.ok(html.includes(`data-i="${k}"`), "нет строки справки " + k);
  }
});

test("main.js: клавиатурный слой использует UiKeys, стек оверлеев и возврат фокуса", () => {
  const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
  for (const frag of [
    "window.UiKeys", "UK.createOverlayStack()", "UK.globalAction(", "UK.mapAction(", "UK.tabWrap(",
    "function kbOverlayOpen", "function kbOverlayClose", "function kbFocusRestore",
    "function kbCloseHelp", "function kbCloseReport", "function kbCloseWmodal",
    "kbOverlayOpen(\"mapModal\"", "kbOverlayClose(\"mapModal\"", "kbOverlayOpen(\"modal\")",
    "kbOverlayClose(\"modal\")", "kbOverlayOpen(\"helpModal\")", "kbOverlayOpen(\"reportModal\")",
    "kbOverlayOpen(\"trendModal\")", "kbOverlayOpen(\"wmodal\")", "kbOverlayOpen(\"rowMenu\"",
    "SUS.splitterKey(", "updateSplitterAria(", "togglePanel(\"left\")", "togglePanel(\"right\")",
    "function mapKeyDown", "function mapActivateCard", "function mapToggleCard", "function mapFindPollRow",
  ]) {
    assert.ok(main.includes(frag), "нет в main.js: " + frag);
  }
  // старый дублирующий Esc-слушатель тренда удалён — Esc только в kbEsc
  assert.ok(!/document\.addEventListener\("keydown", \(ev\) => \{ if \(ev\.key === "Escape" && modal/.test(main),
    "остался второй document-keydown у тренда");
  // reportClose больше не вешается только при openWidgetModal
  const ow = main.slice(main.indexOf("function openWidgetModal("), main.indexOf("function openWidgetModal(") + 3500);
  assert.ok(!ow.includes('$("reportClose").onclick'), "reportClose всё ещё привязан в openWidgetModal");
});

test("ui-shell: шаг/сброс/максимум сплиттера и диапазоны ARIA", () => {
  const S = require("./ui-shell.js");
  assert.strictEqual(S.SPLIT_STEP, 16);
  assert.strictEqual(S.SPLIT_STEP_LARGE, 64);
  assert.deepStrictEqual(S.splitterRange("left", 1440), { min: 220, max: 460, def: 320 });
  assert.deepStrictEqual(S.splitterRange("right", 1024), { min: 220, max: 284, def: 292 });
  // левая панель: → шире, ← уже
  assert.strictEqual(S.splitterKey("left", "ArrowRight", 320, { viewportW: 1440 }).width, 336);
  assert.strictEqual(S.splitterKey("left", "ArrowLeft", 320, { viewportW: 1440 }).width, 304);
  // Shift — крупный шаг
  assert.strictEqual(S.splitterKey("left", "ArrowRight", 320, { viewportW: 1440, shift: true }).width, 384);
  assert.strictEqual(S.splitterKey("left", "ArrowLeft", 320, { viewportW: 1440, shift: true }).width, 256);
  // правая панель зеркальна: ← шире, → уже
  assert.strictEqual(S.splitterKey("right", "ArrowLeft", 292, { viewportW: 1440 }).width, 308);
  assert.strictEqual(S.splitterKey("right", "ArrowRight", 292, { viewportW: 1440 }).width, 276);
  // зажим по минимуму/максимуму (центр всегда сохраняет место)
  assert.strictEqual(S.splitterKey("left", "ArrowLeft", 225, { viewportW: 1440 }).width, 220);
  assert.strictEqual(S.splitterKey("left", "ArrowRight", 1024, { viewportW: 1024 }).width, 312);
  assert.strictEqual(S.splitterKey("right", "ArrowLeft", 1024, { viewportW: 1024 }).width, 284);
  // Home — сброс к ширине по умолчанию, End — максимум
  const home = S.splitterKey("left", "Home", 400, { viewportW: 1024 });
  assert.strictEqual(home.width, 312); // дефолт 320 зажат центром на 1024
  assert.strictEqual(home.reset, true);
  assert.strictEqual(home.persist, true);
  assert.strictEqual(S.splitterKey("left", "Home", 400, { viewportW: 1440 }).width, 320);
  assert.strictEqual(S.splitterKey("right", "Home", 400, { viewportW: 1440 }).width, 292);
  const end = S.splitterKey("left", "End", 320, { viewportW: 1440 });
  assert.strictEqual(end.width, 460);
  assert.strictEqual(end.reset, false);
  assert.strictEqual(S.splitterKey("right", "End", 292, { viewportW: 1024 }).width, 284);
  // чужие клавиши не трогаем
  const other = S.splitterKey("left", "ArrowUp", 320, { viewportW: 1440 });
  assert.strictEqual(other.handled, false);
  assert.strictEqual(other.persist, false);
});

test("локали: ключи справки/панелей/карты есть во всех 4 локалях, en/es/pt без кириллицы", () => {
  const locales = ["ru", "en", "es", "pt"];
  const required = [
    "kb-sec-global", "kb-sec-tables", "kb-sec-map", "kb-sec-panels", "kb-sec-modals",
    "kb-h-map-search", "kb-h-map-nav", "kb-h-map-enter", "kb-h-map-space", "kb-h-map-tab",
    "kb-h-panels", "kb-h-splitter", "kb-h-splitter-edges", "kb-h-scale",
    "panel-left-splitter", "panel-right-splitter", "panel-left-title", "panel-right-title",
    "map-collapsed", "map-expanded",
  ];
  for (const l of locales) {
    const src = fs.readFileSync(path.join(UI, "locales", l + ".ftl"), "utf8");
    for (const k of required) assert.match(src, new RegExp("^" + k + "\\s*=", "m"), `${l}: нет ${k}`);
    if (l !== "ru") {
      const bad = src.split(/\r?\n/).filter((line) => !/^\s*#/.test(line) && /[\u0400-\u04FF]/.test(line));
      assert.deepStrictEqual(bad, [], `${l}: кириллица в сообщениях`);
    }
  }
  // подписи панелей содержат новые сочетания Alt+L / Alt+R
  const en = fs.readFileSync(path.join(UI, "locales/en.ftl"), "utf8");
  assert.match(en, /^panel-left-title = .*\(Alt\+L\)/m);
  assert.match(en, /^panel-right-title = .*\(Alt\+R\)/m);
});

test("README.md и README.ru.md: клавиатурные разделы описывают новые сочетания", () => {
  const en = fs.readFileSync(path.join(ROOT, "README.md"), "utf8");
  const ru = fs.readFileSync(path.join(ROOT, "README.ru.md"), "utf8");
  const need = ["Ctrl+1…5", "F5", "Ctrl+S", "Ctrl+K", "Alt+L", "Alt+R", "Ctrl+=", "Home", "End", "Space"];
  for (const s of need) {
    assert.ok(en.includes(s), "README.md не упоминает " + s);
    assert.ok(ru.includes(s), "README.ru.md не упоминает " + s);
  }
  for (const doc of [en, ru]) {
    assert.ok(doc.includes("Браузер карты") || doc.includes("Register-map browser"),
      "нет раздела про карту регистров");
    assert.ok(/map browser|браузер карты|окне карты/i.test(doc), "нет описания клавиатуры карты");
  }
});
