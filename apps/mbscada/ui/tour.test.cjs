"use strict";
// Регрессия тура/демо и CSS-анимаций (v1.26):
//  - цели шагов тура существуют в разметке и вкладки валидны;
//  - авто-туреля при старте нет, demoProject не трогает TUT напрямую;
//  - автогенерация slave не глушится скрытой вкладкой;
//  - у каждой animation: в styles.css есть @keyframes, и мигание строки
//    не перекрывает inline-фон правил (box-shadow, а не background).
const fs = require("fs");
const path = require("path");
const test = require("node:test");
const assert = require("node:assert");

const UI = __dirname;
const main = fs.readFileSync(path.join(UI, "main.js"), "utf8");
const html = fs.readFileSync(path.join(UI, "index.html"), "utf8");
const css = fs.readFileSync(path.join(UI, "styles.css"), "utf8");

test("шаги тура: цели и вкладки существуют в index.html", () => {
  const block = main.slice(main.indexOf("function tutSteps()"), main.indexOf("function tourEnsureVisible"));
  assert.ok(block.length > 100, "tutSteps не найден");
  const sels = [...block.matchAll(/sel:\s*"([^"]+)"/g)].map((m) => m[1]);
  assert.ok(sels.length >= 8, "мало шагов");
  for (const sel of sels) {
    if (sel.startsWith("#")) {
      assert.ok(html.includes(`id="${sel.slice(1)}"`), `нет цели ${sel}`);
    } else if (sel.startsWith(".")) {
      const rx = new RegExp(`class="[^"]*\\b${sel.slice(1)}\\b`);
      assert.ok(rx.test(html), `нет класса ${sel}`);
    }
  }
  const tabs = [...block.matchAll(/tab:\s*"([^"]+)"/g)].map((m) => m[1]);
  for (const v of tabs) assert.ok(html.includes(`data-view="${v}"`), `нет вкладки ${v}`);
});

test("тур: нет авто-оверлея при старте, demoProject не двигает TUT напрямую", () => {
  const boot = main.slice(main.indexOf("async function boot()"), main.indexOf("async function boot()") + 3000);
  assert.ok(!/tourStart\s*\(/.test(boot), "boot не должен сам запускать тур");
  const dp = main.slice(main.indexOf("async function demoProject("), main.indexOf("async function demoProject(") + 3500);
  assert.ok(!/TUT\.i\s*=/.test(dp), "demoProject не должен сам переключать шаг тура");
  assert.ok(dp.includes("mbscada:demo-done"), "demoProject должен слать событие окончания");
  assert.ok(main.includes("tourAfterDemo"), "нет обработчика окончания демо для тура");
  assert.ok(main.includes("tourEnsureVisible"), "тур должен раскрывать details к цели");
  assert.ok(main.includes("TUT.advBase"), "нужен снимок условия adv на входе в шаг");
});

test("demoProject: проект заменяется целиком, slave стартует до опроса", () => {
  const dp = main.slice(main.indexOf("async function demoProject("), main.indexOf("async function demoProject(") + 3500);
  const iStop = dp.indexOf("await slaveStop()");
  const iApply = dp.indexOf("await apply()");
  const iSlave = dp.indexOf("await slaveStart()");
  const iStart = dp.indexOf("await startPolling()");
  assert.ok(iStop >= 0 && iApply >= 0 && iSlave >= 0 && iStart >= 0, "порядок вызовов демо нарушен");
  assert.ok(iStop < iApply && iApply < iSlave && iSlave < iStart, "порядок: stop → apply → slaveStart → startPolling");
  assert.ok(dp.includes("cfg.slave = D.slave"), "cfg.slave должен заменяться целиком");
  assert.ok(dp.includes("DemoSpec.build"), "демо должно строиться из DemoSpec");
  assert.ok(main.includes('slaveGen(); }') || /if \(SLV\.running\) \{ SLV\.err = ""; slaveGen\(\); \}/.test(main),
    "автогенерация slave должна идти при SLV.running независимо от вкладки");
  assert.ok(/if \(SLV\.running\) \{ SLV\.err = ""; slaveGen\(\); \}/.test(main), "slaveGen без vis-гейта");
  assert.ok(!/if \(vis\) slaveGen\(\)/.test(main), "vis-гейт slaveGen вернулся");
});

test("index.html: demo-spec.js подключён до main.js", () => {
  const iD = html.indexOf('src="demo-spec.js');
  const iM = html.indexOf('src="main.js');
  assert.ok(iD > 0 && iM > 0 && iD < iM, "demo-spec.js должен идти до main.js");
});

test("styles.css: каждая animation: имеет @keyframes; blink строки — без background", () => {
  const keyframes = new Set([...css.matchAll(/@keyframes\s+([A-Za-z0-9_-]+)/g)].map((m) => m[1]));
  const used = new Set();
  for (const m of css.matchAll(/animation(?:-name)?\s*:\s*([^;{}]+);/g)) {
    for (const part of m[1].split(",")) {
      const name = part.trim().split(/\s+/)[0];
      if (!name || ["none", "inherit", "initial", "unset"].includes(name) || name.startsWith("var(")) continue;
      if (/^[A-Za-z][A-Za-z0-9_-]*$/.test(name)) used.add(name);
    }
  }
  const missing = [...used].filter((n) => !keyframes.has(n));
  assert.deepStrictEqual(missing, [], "animation без @keyframes: " + missing.join(", "));
  // rowPulse: только box-shadow (иначе перекрывает inline background правила)
  const mKf = /@keyframes\s+rowPulse\s*\{([\s\S]*?)\n\}/.exec(css);
  assert.ok(mKf, "нет @keyframes rowPulse");
  const body = mKf[1];
  assert.ok(!/background\s*:/.test(body), "rowPulse не должен трогать background");
  assert.ok(/box-shadow\s*:/.test(body), "rowPulse должен затемнять inset box-shadow");
  // reduced-motion покрывает виджеты/спарклайны и переходы рамки тура
  const rm = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce)"));
  assert.ok(rm.includes(".widget.blink") && rm.includes(".tour-hole"), "reduced-motion неполный");
  // тур выше floatLayer (70)
  const ov = css.slice(css.indexOf(".tour-overlay {"), css.indexOf(".tour-card {"));
  const z = /z-index:\s*(\d+)/.exec(ov);
  assert.ok(z && Number(z[1]) >= 80, "z-index тура должен быть выше floatLayer");
});
