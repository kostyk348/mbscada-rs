"use strict";
// Pure tests for UI scale + resizable/collapsible panels helper and static
// checks that index.html/main.js wire them (ui ui-shell).
const fs = require("fs");
const path = require("path");
const test = require("node:test");
const assert = require("node:assert");
const S = require("./ui-shell.js");
const UI = __dirname;

test("ui scale: clamp, presets, labels, stored values", () => {
  assert.strictEqual(S.clampScale(0.5), 0.8);
  assert.strictEqual(S.clampScale(3), 2.0);
  assert.strictEqual(S.clampScale("abc"), 1.0);
  assert.strictEqual(S.clampScale(1.2500001), 1.25);
  assert.strictEqual(S.stepScale(1.0, 1), 1.1);
  assert.strictEqual(S.stepScale(1.0, -1), 0.9);
  assert.strictEqual(S.stepScale(2.0, 1), 2.0);
  assert.strictEqual(S.stepScale(0.8, -1), 0.8);
  assert.strictEqual(S.stepScale(1.12, 1), 1.25);
  assert.strictEqual(S.stepScale(1.12, -1), 1.1);
  assert.strictEqual(S.scaleLabel(1.25), "125%");
  assert.strictEqual(S.parseScale("1.5"), 1.5);
  assert.strictEqual(S.parseScale("125"), 1.25);
  assert.strictEqual(S.parseScale("125%"), 1.25);
  assert.strictEqual(S.parseScale("bad", 0.9), 0.9);
  assert.strictEqual(S.parseScale("", 1.0), 1.0);
});

test("panel widths: clamped to viewport and keep room for the center", () => {
  assert.strictEqual(S.DEFAULT_LEFT, 320);
  assert.strictEqual(S.DEFAULT_RIGHT, 292);
  assert.strictEqual(S.clampPanelWidth("left", 100, 1440), 220);
  assert.strictEqual(S.clampPanelWidth("left", 999, 1440), 460);
  // 1024 wide: 1024 - 292 - 420 = 312 max for the left panel
  assert.strictEqual(S.clampPanelWidth("left", 400, 1024), 312);
  // right: 1024 - 320 - 420 = 284 max
  assert.strictEqual(S.clampPanelWidth("right", 400, 1024), 284);
  // narrow windows never go below the 220 floor
  assert.strictEqual(S.clampPanelWidth("right", 300, 900), 220);
  assert.strictEqual(S.parsePanelWidth("left", "360px", 1440), 360);
  assert.strictEqual(S.parsePanelWidth("left", "", 1440), 320);
  assert.strictEqual(S.parsePanelWidth("right", "bad", 1440), 292);
  assert.strictEqual(S.parsePanelWidth("left", "9999", 1024), 312);
  assert.strictEqual(S.isNarrow(979), true);
  assert.strictEqual(S.isNarrow(980), false);
  assert.strictEqual(S.isNarrow(1360), false);
});

test("index.html: ui-shell.js до main.js, контролы масштаба, сплиттеры и кнопки панелей", () => {
  const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
  const vm = html.match(/data-app-version="([^"]+)"/);
  assert.ok(vm, "нет data-app-version");
  const ver = vm[1];
  const iShell = html.indexOf(`src="ui-shell.js?v=${ver}"`);
  const iMain = html.indexOf(`src="main.js?v=${ver}"`);
  assert.ok(iShell > 0, `ui-shell.js?v=${ver} не найден`);
  assert.ok(iMain > 0, "main.js не найден");
  assert.ok(iShell < iMain, "ui-shell.js должен идти до main.js");
  assert.ok(html.includes('id="uiScaleSel"'), "нет селекта масштаба");
  for (const v of ["0.8", "0.9", "1", "1.1", "1.25", "1.5", "1.75", "2"]) {
    assert.ok(html.includes(`value="${v}"`), `нет опции масштаба ${v}`);
  }
  assert.ok(html.includes('id="btnPanelLeft"') && html.includes('id="btnPanelRight"'), "нет кнопок панелей");
  assert.ok(html.includes('id="splitLeft"') && html.includes('id="splitRight"'), "нет сплиттеров");
  const iSplit = html.indexOf('id="splitLeft"');
  const iAsideL = html.indexOf('<aside class="side left">');
  assert.ok(iAsideL > 0 && iSplit > iAsideL, "сплиттер слева должен быть после левой панели");
  assert.ok(html.includes('id="splitRight"') && html.indexOf('id="splitRight"') < html.indexOf('<aside class="side right">'), "сплиттер справа — перед правой панелью");
  assert.ok(html.includes('kb-h-scale') || html.includes('kb_h_scale'), "нет строки справки про масштаб");
});

test("main.js: масштаб и панели подключены (set_ui_zoom, UiShell, resize)", () => {
  const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
  assert.ok(main.includes("UiShell"), "main.js должен использовать UiShell");
  assert.ok(main.includes('invoke("set_ui_zoom"'), "нет вызова set_ui_zoom");
  assert.ok(main.includes("function initUiShell"), "нет initUiShell");
  assert.ok(main.includes("function applyPanels"), "нет applyPanels");
  assert.ok(main.includes("function togglePanel"), "нет togglePanel");
  assert.ok(main.includes('"splitLeft"') && main.includes('"splitRight"'), "сплиттеры не привязаны");
  assert.ok(main.includes("uiScaleSel"), "селект масштаба не привязан");
  assert.ok(main.includes("mbscada.uiScale"), "масштаб не сохраняется");
  assert.ok(main.includes("mbscada.leftW") && main.includes("mbscada.rightW"), "ширины панелей не сохраняются");
});

test("UI shell: ключи масштаба/панелей/справки есть во всех локалях, en/es/pt без кириллицы", () => {
  const locales = ["ru", "en", "es", "pt"];
  const required = ["scale-title", "panel-left-title", "panel-right-title", "kb-h-scale"];
  for (const l of locales) {
    const src = fs.readFileSync(path.join(UI, "locales", l + ".ftl"), "utf8");
    for (const k of required) assert.match(src, new RegExp("^" + k + "\\s*=", "m"), `${l}: нет ${k}`);
    if (l !== "ru") {
      const bad = src.split(/\r?\n/).filter((line) => !/^\s*#/.test(line) && /[\u0400-\u04FF]/.test(line));
      assert.deepStrictEqual(bad, [], `${l}: кириллица в сообщениях`);
    }
  }
});
