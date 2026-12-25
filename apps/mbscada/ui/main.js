// mbSCADA frontend (Modbus Poll style). Config-driven; talks to Rust via IPC.

const hasTauri = !!(window.__TAURI__ && window.__TAURI__.core);
const invoke = hasTauri ? window.__TAURI__.core.invoke : null;

let cfg = { connections: [], polls: [], rules: [], computed: [],
  logfile: { enabled: false, path: "" },
  archive: { enabled: false, path: "", interval_s: 5, all_values: false } };
let snap = null;
let editingPoll = null;
let editingConn = null;
let editingRule = null;
let editingCalc = null;
let guideKey = "";
const $ = (id) => document.getElementById(id);
// mbmap register-map helpers (mbmap.js loaded before main.js in index.html).
const MU = (typeof window !== "undefined" && window.MbmapUi) ? window.MbmapUi : null;
// UI scale + side panels helpers (ui-shell.js loaded before main.js).
const SUS = (typeof window !== "undefined" && window.UiShell) ? window.UiShell : null;
// Keyboard helpers: shortcut mapping, map navigation, overlay/focus stack (ui-keys.js).
const UK = (typeof window !== "undefined" && window.UiKeys) ? window.UiKeys : null;
const MAP_AREA_LABEL = {
  coil: "map_area_coil", discrete: "map_area_discrete",
  holding: "map_area_holding", input: "map_area_input",
};
const MAP_ACCESS_LABEL = { R: "map_access_ro", W: "map_access_wo", RW: "map_access_rw" };

/* Инлайновые иконки (спрайт в index.html): JS-генерируемый HTML не должен
   пользоваться эмодзи — только те же 16px штриховые SVG, что и в тулбаре. */
const ICO = {
  edit: '<svg class="ic sm"><use href="#i-edit"/></svg>',
  x: '<svg class="ic sm"><use href="#i-x"/></svg>',
  plus: '<svg class="ic sm"><use href="#i-plus"/></svg>',
  play: '<svg class="ic"><use href="#i-play"/></svg>',
  stop: '<svg class="ic"><use href="#i-stop"/></svg>',
  table: '<svg class="ic"><use href="#i-table"/></svg>',
  warn: '<svg class="alflag"><use href="#i-warn"/></svg>',
  sound: '<svg class="ic sm"><use href="#i-sound"/></svg>',
  mute: '<svg class="ic sm"><use href="#i-mute"/></svg>',
};

const FUNC = { 1: "01 Coils", 2: "02 Discr", 3: "03 Holding", 4: "04 Input" };
const FMTL = { u16: "u16", i16: "i16", hex: "hex16", bin: "bin16", ascii16: "ascii16",
  u16_swapped: "u16 swp", u32: "u32", i32: "i32", hex32: "hex32",
  f32_abcd: "f32 ABCD", f32_cdab: "f32 CDAB", f32_badc: "f32 BADC", f32_dcba: "f32 DCBA",
  u64: "u64", i64: "i64", f64: "f64",
  // порядки байт/слов из mbmap (§6 спецификации)
  i16_swapped: "i16 swp", ascii16_swapped: "ascii16 swp",
  u32_cdab: "u32 CDAB", u32_badc: "u32 BADC", u32_dcba: "u32 DCBA",
  i32_cdab: "i32 CDAB", i32_badc: "i32 BADC", i32_dcba: "i32 DCBA",
  u64_word_swap: "u64 WS", u64_byte_swap: "u64 BS", u64_full_swap: "u64 LE",
  i64_word_swap: "i64 WS", i64_byte_swap: "i64 BS", i64_full_swap: "i64 LE",
  f64_word_swap: "f64 WS", f64_byte_swap: "f64 BS", f64_full_swap: "f64 LE" };
const KINDL = { tcp: "TCP", rtu: "Serial", rtu_over_tcp: "RTU/TCP", ascii: "ASCII", ascii_over_tcp: "ASCII/TCP" };

/* --------------------------------------------------- register formats ---- */
/* JS mirror of crates/mb-engine/src/format.rs: decode/encode register blocks
   per poll fmt. Powers typed writes (float / 32-bit / swapped words), the
   per-cell dec/hex/bin display and the slave-panel grid. */
const FMT_OPTS = Object.entries(FMTL).map(([v, lab]) => `<option value="${v}">${lab}</option>`).join("");

function fmtRegs(fmt) {
  const f = String(fmt || "u16");
  if (f === "u64" || f === "i64" || f === "f64") return 4;
  if (f.startsWith("u64_") || f.startsWith("i64_") || f.startsWith("f64_")) return 4;
  if (f === "u32" || f === "i32" || f === "hex32") return 2;
  if (f.startsWith("u32_") || f.startsWith("i32_") || f.startsWith("f32")) return 2;
  return 1;
}
function swap16(x) { return ((x & 0xff) << 8) | ((x >> 8) & 0xff); }

function f32FromWords(hi, lo) {
  const dv = new DataView(new ArrayBuffer(4));
  dv.setUint16(0, hi); dv.setUint16(2, lo);
  return dv.getFloat32(0);
}

function regDecode(regs, fmt) {
  const f = fmt || "u16";
  const r = (i) => Number(regs[i]) || 0;
  const w32 = (a, b) => (((a << 16) | b) >>> 0);
  switch (f) {
    case "i16": return [(r(0) << 16) >> 16];
    case "u16_swapped": return [swap16(r(0))];
    case "i16_swapped": return [(swap16(r(0)) << 16) >> 16];
    case "u32": case "hex32": return [w32(r(0), r(1))];
    case "i32": return [(w32(r(0), r(1)) | 0)];
    case "u32_cdab": return [w32(r(1), r(0))];
    case "u32_badc": return [w32(swap16(r(0)), swap16(r(1)))];
    case "u32_dcba": return [w32(swap16(r(1)), swap16(r(0)))];
    case "i32_cdab": return [(w32(r(1), r(0)) | 0)];
    case "i32_badc": return [(w32(swap16(r(0)), swap16(r(1))) | 0)];
    case "i32_dcba": return [(w32(swap16(r(1)), swap16(r(0))) | 0)];
    case "f32_abcd": return [f32FromWords(r(0), r(1))];
    case "f32_cdab": return [f32FromWords(r(1), r(0))];
    case "f32_badc": return [f32FromWords(swap16(r(0)), swap16(r(1)))];
    case "f32_dcba": return [f32FromWords(swap16(r(1)), swap16(r(0)))];
    case "u64": case "i64": case "f64": {
      const dv = new DataView(new ArrayBuffer(8));
      dv.setUint16(0, r(0)); dv.setUint16(2, r(1)); dv.setUint16(4, r(2)); dv.setUint16(6, r(3));
      if (f === "f64") return [dv.getFloat64(0)];
      const bits = dv.getBigUint64(0);
      return [Number(f === "i64" ? BigInt.asIntN(64, bits) : bits)];
    }
    // порядки mbmap §6: byte_order=little меняет байты внутри слов,
    // word_order=little переворачивает последовательность слов
    case "u64_word_swap": case "i64_word_swap": case "f64_word_swap":
    case "u64_byte_swap": case "i64_byte_swap": case "f64_byte_swap":
    case "u64_full_swap": case "i64_full_swap": case "f64_full_swap": {
      const ws = f.endsWith("_word_swap") || f.endsWith("_full_swap");
      const bs = f.endsWith("_byte_swap") || f.endsWith("_full_swap");
      const in0 = bs ? swap16(r(0)) : r(0), in1 = bs ? swap16(r(1)) : r(1);
      const in2 = bs ? swap16(r(2)) : r(2), in3 = bs ? swap16(r(3)) : r(3);
      const s = ws ? [in3, in2, in1, in0] : [in0, in1, in2, in3];
      const dv = new DataView(new ArrayBuffer(8));
      dv.setUint16(0, s[0]); dv.setUint16(2, s[1]); dv.setUint16(4, s[2]); dv.setUint16(6, s[3]);
      if (f.startsWith("f64")) return [dv.getFloat64(0)];
      const bits = dv.getBigUint64(0);
      return [Number(f.startsWith("i64") ? BigInt.asIntN(64, bits) : bits)];
    }
    default: return [r(0)]; // u16 / hex / bin / ascii16 / ascii16_swapped
  }
}

function regEncode(value, fmt) {
  const f = fmt || "u16";
  const w32 = (bits) => [((Number(bits) >>> 16) & 0xffff), (Number(bits) & 0xffff)];
  switch (f) {
    case "i16": return [(Math.round(Number(value)) << 16) >> 16 & 0xffff];
    case "u16_swapped": return [swap16(Math.round(Number(value)) & 0xffff)];
    case "i16_swapped": return [swap16((Math.round(Number(value)) << 16) >> 16 & 0xffff)];
    case "u32": return w32(Math.trunc(Number(value)) >>> 0);
    case "i32": return w32(Math.trunc(Number(value)) | 0);
    case "hex32": return w32(Number(value) >>> 0); // Number("0xDEADBEEF") parses
    case "u32_cdab": case "i32_cdab": case "u32_badc": case "i32_badc":
    case "u32_dcba": case "i32_dcba": {
      const bits32 = f.startsWith("i32") ? (Math.trunc(Number(value)) | 0) >>> 0
                                          : Math.trunc(Number(value)) >>> 0;
      const hi = bits32 >>> 16, lo = bits32 & 0xffff;
      if (f.endsWith("cdab")) return [lo, hi];
      if (f.endsWith("badc")) return [swap16(hi), swap16(lo)];
      return [swap16(lo), swap16(hi)];
    }
    case "f32_abcd": case "f32_cdab": case "f32_badc": case "f32_dcba": {
      const dv = new DataView(new ArrayBuffer(4));
      dv.setFloat32(0, Number(value));
      const b = [dv.getUint8(0), dv.getUint8(1), dv.getUint8(2), dv.getUint8(3)];
      const w = (hi, lo) => (((hi << 8) | lo) & 0xffff);
      if (f === "f32_abcd") return [w(b[0], b[1]), w(b[2], b[3])];
      if (f === "f32_cdab") return [w(b[2], b[3]), w(b[0], b[1])];
      if (f === "f32_badc") return [w(b[1], b[0]), w(b[3], b[2])];
      return [w(b[3], b[2]), w(b[1], b[0])];
    }
    case "u64": case "i64": case "f64":
    case "u64_word_swap": case "i64_word_swap": case "f64_word_swap":
    case "u64_byte_swap": case "i64_byte_swap": case "f64_byte_swap":
    case "u64_full_swap": case "i64_full_swap": case "f64_full_swap": {
      const dv = new DataView(new ArrayBuffer(8));
      if (f.startsWith("f64")) dv.setFloat64(0, Number(value));
      else {
        let x = BigInt(Math.round(Number(value)));
        if (f.startsWith("i64")) x = BigInt.asUintN(64, x);
        dv.setBigUint64(0, x & 0xFFFFFFFFFFFFFFFFn);
      }
      const w = [dv.getUint16(0), dv.getUint16(2), dv.getUint16(4), dv.getUint16(6)];
      if (f === "u64" || f === "i64" || f === "f64") return w;
      // перестановки инволютивны: кодирование тем же правилом, что и декодирование
      const ws = f.endsWith("_word_swap") || f.endsWith("_full_swap");
      const bs = f.endsWith("_byte_swap") || f.endsWith("_full_swap");
      if (bs) for (let i = 0; i < 4; i++) w[i] = swap16(w[i]);
      if (ws) w.reverse();
      return w;
    }
    case "ascii16": {
      const s = String(value ?? "").padEnd(2).slice(0, 2);
      return [(((s.charCodeAt(0) & 0xff) << 8) | (s.charCodeAt(1) & 0xff))];
    }
    case "ascii16_swapped": {
      const s = String(value ?? "").padEnd(2).slice(0, 2);
      return [(((s.charCodeAt(1) & 0xff) << 8) | (s.charCodeAt(0) & 0xff))];
    }
    case "hex": case "hex16": return [Number(value) & 0xffff];   // Number("0x1F") parses
    case "bin": case "bin16": return [Number(value) & 0xffff];   // Number("0b101") parses
    default: return [Math.round(Number(value)) & 0xffff];
  }
}

function regBitsText(regs, kind) {
  const rs = (regs && regs.length ? regs : [0]).map((x) => Number(x) || 0);
  if (kind === "hex") return "0x" + rs.map((x) => x.toString(16).padStart(4, "0")).join("").toUpperCase();
  return rs.map((x) => x.toString(2).padStart(16, "0")).join(" ");
}

/* ------------------------------------------------------------ sparklines -- */
/* Per-row value history + inline SVG polyline. Lives only in this session.  */
const SPARK_N = 40;
const SPARK_HIST = {};          // "pollId:addr" -> {vals:[], t0, t1, min, max}
const SPARK_W = 110, SPARK_H = 22;

function sparkPushVal(key, num, blink) {
  let h = SPARK_HIST[key];
  if (!h) h = (SPARK_HIST[key] = { vals: [], min: Infinity, max: -Infinity });
  if (Number.isFinite(num)) {
    h.vals.push(num);
    if (h.vals.length > SPARK_N) h.vals.shift();
    if (num < h.min) h.min = num;
    if (num > h.max) h.max = num;
  }
  if (blink) h.blink = Date.now();
  return h;
}

function pushSpark(pollId, r, value) {
  const key = pollId + ":" + r.addr;
  sparkPushVal(key, parseFloat(value), r.blink);
  return key;
}

function sparkLineSvg(h) {
  const v = h && h.vals.length ? h.vals : [];
  const span = h ? Math.max(h.max - h.min, 1e-9, Math.abs(h.max || 1) * 1e-6) : 1;
  const pts = v.map((y, i) => `${(i / Math.max(v.length - 1, 1) * SPARK_W).toFixed(1)},${(SPARK_H - 2 - ((y - h.min) / span) * (SPARK_H - 4)).toFixed(1)}`);
  const now = Date.now();
  const fresh = h && h.blink && now - h.blink < 900;
  return `<svg class="spark${fresh ? " blink-spark" : ""}" width="${SPARK_W}" height="${SPARK_H}" viewBox="0 0 ${SPARK_W} ${SPARK_H}">` +
    (pts.length > 1 ? `<polyline points="${pts.join(" ")}" fill="none" stroke="currentColor" stroke-width="1.2"/>` : "") +
    `</svg>`;
}

function sparkline(pollId, r, display) {
  const key = pushSpark(pollId, r, display);
  return sparkLineSvg(SPARK_HIST[key]);
}

/* ------------------------------------------------------------ CSV logging -- */
/* Data archive (historian). Driven by cfg.archive: enabled, path, interval_s,
   all_values. Modes: change-only (default) writes a row when display/quality
   changes; "all values" mode rewrites every tag (plus computed tags) every
   interval_s seconds. The file path is stored in the project and resumes on
   boot. Backend appends raw lines (`csv_log`). */
const CSV = { on: false, path: "", last: {}, lastAll: 0 };

function csvEnabled() {
  return !!(cfg.archive && cfg.archive.enabled && cfg.archive.path);
}

async function csvStart(path) {
  CSV.on = true;
  CSV.path = path;
  CSV.last = {};
  CSV.lastAll = 0;
  cfg.archive.enabled = true;
  cfg.archive.path = path;
  await invoke("csv_log", { path: CSV.path, lines: ["time,poll_id,poll,func,addr,name,display,quality"] });
  csvBtnState();
  await apply();
  footer(t("csv_running") + path);
}

async function csvStop() {
  CSV.on = false;
  cfg.archive.enabled = false;
  csvBtnState();
  await apply();
  footer(t("csv_stopped"));
}

// Save one poll back as a Modbus Poll .mbp file. Byte-preserving when the
// poll was imported from a .mbp and the original is still on disk.
async function saveMbp(pid, name) {
  if (!hasTauri) { footer(t("csv_only_tauri"), true); return; }
  try {
    const path = await invoke("plugin:dialog|save", {
      options: {
        title: t("mbp_dialog"),
        defaultPath: `${(name || "poll").replace(/[\\/:*?"<>|]+/g, "_")}.mbp`,
        filters: [{ name: "Modbus Poll table", extensions: ["mbp"] }],
      },
    });
    if (!path) { footer(t("csv_cancelled")); return; }
    const how = await invoke("save_poll_mbp", { pollId: pid, path });
    footer(how === "original" ? t("mbp_saved_original") : t("mbp_saved_new"));
  } catch (e) { footer(String(e), true); }
}

async function csvToggle() {
  if (!hasTauri) { footer(t("csv_only_tauri"), true); return; }
  if (csvEnabled()) { await csvStop(); return; }
  try {
    const path = await invoke("plugin:dialog|save", {
      options: {
        title: t("csv_dialog"),
        defaultPath: (cfg.archive && cfg.archive.path) || "mbscada-log.csv",
        filters: [{ name: "CSV", extensions: ["csv"] }],
      },
    });
    if (!path) { footer(t("csv_cancelled")); return; }
    await csvStart(path);
  } catch (e) { footer(String(e), true); }
}

function csvBtnState() {
  const b = $("csvBtn");
  if (!b) return;
  const on = csvEnabled();
  b.innerHTML = (on ? ICO.stop : ICO.table) + "<span>CSV</span>";
  b.classList.toggle("accent", on);
}

function csvRowsFor(polls, computed) {
  const lines = [];
  const t = new Date().toISOString();
  for (const p of polls) {
    for (const r of p.rows || []) {
      if (r.tag) continue; // sentinel (mbmap §4.2) — не измерение, в CSV не пишем
      const key = p.id + ":" + r.disp_addr;
      const sig = r.display + "\u0001" + r.quality;
      if (!cfg.archive.all_values && CSV.last[key] === sig) continue;
      CSV.last[key] = sig;
      lines.push(`${t},${p.id},${csvField(p.name)},${p.func},${r.disp_addr},${csvField(r.name)},${csvField(r.display)},${r.quality}`);
    }
  }
  for (const c of computed || []) {
    const key = "calc:" + c.name;
    const sig = c.display + "\u0001" + (c.ok ? "ok" : "bad");
    if (!cfg.archive.all_values && CSV.last[key] === sig) continue;
    CSV.last[key] = sig;
    lines.push(`${t},,${csvField(c.name)},,calc,${csvField(c.name)},${csvField(c.display)},${c.ok ? "good" : "bad"}`);
  }
  return lines;
}

async function csvMaybeAppend(polls, computed) {
  if (!hasTauri || !csvEnabled() || !snap) return;
  // In "all values" mode throttle to cfg.archive.interval_s seconds;
  // change-only mode reacts to every refresh tick.
  if (cfg.archive.all_values) {
    const iv = Math.max(1, Number(cfg.archive.interval_s) || 5) * 1000;
    if (Date.now() - CSV.lastAll < iv) return;
    CSV.lastAll = Date.now();
  }
  const lines = csvRowsFor(polls, computed);
  if (!lines.length) return;
  try { await invoke("csv_log", { path: CSV.path, lines }); } catch { /* keep ticking */ }
}

function csvField(v) {
  const s = String(v == null ? "" : v);
  return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
}

/* --------------------------------------------------------- computed tags -- */
/* Virtual tags evaluated by the engine from other tags' values:
   {Label} references, p<poll>:<addr> aliases, + - * / % ^ and min/max/avg/
   abs/sqrt/round/floor/ceil/pow. Shown as a separate card above the tables. */
function calcFromForm() {
  return {
    name: $("kName").value.trim(),
    expr: $("kExpr").value.trim(),
    unit: $("kUnit").value.trim(),
    decimals: Math.max(0, Math.min(6, Number($("kDec").value) || 0)),
  };
}

function editCalc(c) {
  editingCalc = c;
  $("kName").value = c.name;
  $("kExpr").value = c.expr;
  $("kUnit").value = c.unit || "";
  $("kDec").value = c.decimals != null ? c.decimals : 2;
  $("detCalc").open = true;
  $("btnCalcSubmit").textContent = t("edit_calc");
  $("btnCalcCancel").hidden = false;
}

function endCalcEdit() {
  editingCalc = null;
  $("btnCalcSubmit").textContent = t("b_add_calc");
  $("btnCalcCancel").hidden = true;
}

function renderCalcList() {
  const box = $("calcList");
  if (!sigChanged("calcs", [window.LANG, cfg.computed, editingCalc ? cfg.computed.indexOf(editingCalc) : -1])) return;
  if (!box) return;
  box.innerHTML = "";
  if (!(cfg.computed || []).length) { box.innerHTML = `<div class="empty">${esc(t("calc_none"))}</div>`; return; }
  cfg.computed.forEach((c, i) => {
    const el = document.createElement("div");
    el.className = "item" + (editingCalc === c ? " editing" : "");
    el.innerHTML = `<span class="grow"><b>${esc(c.name)}</b> <span class="sub">${esc(c.expr)}${c.unit ? " · " + esc(c.unit) : ""}</span></span>`;
    el.appendChild(miniBtn(ICO.edit, () => editCalc(c)));
    el.appendChild(miniBtn(ICO.x, () => {
      if (editingCalc === c) endCalcEdit();
      cfg.computed.splice(i, 1);
      apply();
    }));
    box.appendChild(el);
  });
}

/* --------------------------------------------------------------- alarms -- */
/* Alarm panel: rows with alarm_level != "ok" surface here, not only as row
   colours in the table. State machine (active ↔ history, acknowledgement)
   lives in this session; the engine keeps evaluating levels as before. */
const AL = { active: {}, hist: [], sound: localStorage.getItem("mbscada.alSound") !== "0", tab: "active" };
const JUMP = { key: null, until: 0, scrolled: true };
/* Критичность уровня: порядок сортировки панели и решение об эскалации
   (движок отдаёт hihi / hi / lo / lolo). */
const SEV_RANK = { hihi: 0, lolo: 1, hi: 2, lo: 3 };

function alKey(pollId, addr) { return pollId + ":" + addr; }

function updateAlarms() {
  if (!snap) return;
  const seen = new Set();
  let soundOnce = false;
  for (const p of snap.polls) {
    for (const r of p.rows || []) {
      const rowKey = alKey(p.id, r.addr);
      // Все сработавшие сейчас пороги строки (отзыв v1.14): при значении выше
      // hihi активны сразу hi и hihi — обе карточки видны в панели справа, а в
      // таблице мигает только самая важная (r.alarm_level — её выбрал движок).
      const hits = (Array.isArray(r.alarms) && r.alarms.length)
        ? r.alarms
        : (r.alarm_level && r.alarm_level !== "ok"
          ? [{ level: r.alarm_level, msg: r.alarm_msg || r.alarm_level }] : []);
      for (const h of hits) {
        if (!h || !h.level || h.level === "ok") continue;
        const key = rowKey + ":" + h.level;
        seen.add(key);
        let a = AL.active[key];
        if (!a) {
          a = (AL.active[key] = {
            key, rowKey, pollId: p.id, poll: p.name, addr: r.addr, disp: r.disp_addr,
            name: r.name, level: h.level, msg: h.msg || h.level,
            display: r.display, unit: r.unit, quality: r.quality,
            since: Date.now(), ack: false,
          });
          // info-уровень (lo) не звучит; звук — один сигнал на тик, даже если
          // порогов сработало несколько.
          if (AL.sound && h.level !== "lo") soundOnce = true;
        } else {
          a.poll = p.name; a.name = r.name; a.display = r.display;
          a.msg = h.msg || h.level;
          a.quality = r.quality;
        }
      }
    }
  }
  if (soundOnce) beep();
  // Авария пропала — уходит в историю с длительностью.
  for (const key of Object.keys(AL.active)) {
    if (seen.has(key)) continue;
    const a = AL.active[key];
    delete AL.active[key];
    a.cleared = Date.now();
    a.dur = a.cleared - a.since;
    AL.hist.unshift(a);
    if (AL.hist.length > 100) AL.hist.pop();
  }
}

// Сигнатура панели аварий — БЕЗ живых display/msg/quality: они меняются каждый
// опрос и раньше пересобирали список (сбрасывая scrollTop и фокус — аудит v1.24).
function alarmsSig() {
  return JSON.stringify([window.LANG,
    Object.values(AL.active).map((a) => [a.key, a.ack, a.level, a.since, a.poll, a.name, a.disp]),
    AL.hist.length,
    AL.hist.map((a) => [a.key, a.since, a.cleared])]);
}

/** Точечно обновить значения/тексты существующих карточек аварий. */
function updateAlarmValues() {
  if (!AL.dom) return;
  for (const [key, refs] of AL.dom) {
    const a = AL.active[key];
    if (!a || !refs || !refs.el || !refs.el.isConnected) continue;
    if (refs.val) refs.val.textContent = (a.display || "") + (a.unit ? " " + a.unit : "");
    if (refs.msg) {
      refs.msg.innerHTML = esc(a.msg) +
        (a.quality === "bad" ? ' · <span class="bad">' + esc(t("al_bad_conn")) + "</span>" : "");
    }
  }
}

/* Цветная метка уровня рядом со значением — критичность читается сразу,
   а не только по точке и рамке ряда. */
const SEV_LABEL = { hihi: "al_sev_hihi", lolo: "al_sev_lolo", hi: "al_sev_hi", lo: "al_sev_lo" };
function sevChip(level) {
  const k = SEV_LABEL[level];
  return k ? `<span class="al-sev sev-${level}">${esc(t(k))}</span>` : "";
}

function renderAlarms() {
  if (!sigChanged("alarms", alarmsSig())) { updateAlarmValues(); return; }
  const badge = $("alarmBadge");
  if (badge) {
    const unacked = Object.values(AL.active).filter((a) => !a.ack).length;
    badge.hidden = unacked === 0;
    badge.textContent = unacked;
  }
  const act = $("alarmActive"), hist = $("alarmHist");
  if (!act || !hist) return;
  act.innerHTML = "";
  const items = Object.values(AL.active).sort((a, b) => (a.ack - b.ack)
    || ((SEV_RANK[a.level] ?? 9) - (SEV_RANK[b.level] ?? 9)) || (b.since - a.since));
  if (!items.length) act.innerHTML = `<div class="empty">${esc(t("al_none"))}</div>`;
  AL.dom = new Map();
  for (const a of items) {
    const el = document.createElement("div");
    el.className = "al-item lv-" + a.level + (a.ack ? " ack" : "");
    el.innerHTML = `<div class="al-top"><span class="al-dot"></span>
        <span class="al-time">${hms(a.since)}</span>
        <b class="grow">${esc(a.name)}</b>
        <span class="mono al-val">${esc(a.display)}${a.unit ? " " + esc(a.unit) : ""}</span>${sevChip(a.level)}</div>
      <div class="al-bot"><span class="grow al-msg">${esc(a.msg)}${a.quality === "bad" ? ' · <span class="bad">' + esc(t("al_bad_conn")) + "</span>" : ""}</span>
        <span class="sub">${esc(a.poll)} @${esc(a.disp)}</span></div>`;
    AL.dom.set(a.key, { el, val: el.querySelector(".al-val"), msg: el.querySelector(".al-msg") });
    el.title = t("al_jump_hint") + " · Enter / Space";
    el.onclick = () => alarmJump(a.rowKey || a.key);
    // Карточка аварии управляется с клавиатуры (v1.14): Tab до неё,
    // Enter — переход к строке, Space — квитировать.
    el.tabIndex = 0;
    el.onkeydown = (e) => {
      if (e.key === "Enter") { e.preventDefault(); alarmJump(a.rowKey || a.key); }
      else if (e.key === " ") { e.preventDefault(); if (!a.ack) { a.ack = true; renderAlarms(); } }
    };
    el.appendChild(miniBtn(a.ack ? t("al_acked") : t("al_ack"), (ev) => { ev.stopPropagation(); a.ack = true; renderAlarms(); }));
    act.appendChild(el);
  }
  hist.innerHTML = "";
  if (!AL.hist.length) hist.innerHTML = `<div class="empty">${esc(t("al_hist_empty"))}</div>`;
  for (const a of AL.hist) {
    const el = document.createElement("div");
    el.className = "al-item lv-" + a.level + " ack hist";
    el.innerHTML = `<div class="al-top"><span class="al-dot"></span>
        <b class="grow">${esc(a.name)}</b>${sevChip(a.level)}<span class="sub">${esc(a.msg)}</span></div>
      <div class="al-bot"><span class="sub">${hms(a.since)} → ${hms(a.cleared)} · ${fmtDur(a.dur)}</span>
        <span class="sub">${esc(a.poll)} @${esc(a.disp)}</span></div>`;
    hist.appendChild(el);
  }
}

function alarmJump(key) {
  JUMP.key = key; JUMP.until = Date.now() + 2500; JUMP.scrolled = false;
  const tab = document.querySelector('.tab[data-view="tables"]');
  if (tab) tab.click();
  render(); // перерисовать немедленно — затем подсветка и скролл в renderGrid
}

function beep() {
  try {
    const ctx = beep.ctx || (beep.ctx = new (window.AudioContext || window.webkitAudioContext)());
    const o = ctx.createOscillator(), g = ctx.createGain();
    o.type = "square"; o.frequency.value = 880;
    g.gain.setValueAtTime(0.07, ctx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.35);
    o.connect(g).connect(ctx.destination);
    o.start(); o.stop(ctx.currentTime + 0.35);
  } catch { /* аудио недоступно */ }
}

function hms(t) {
  const d = new Date(t);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((x) => String(x).padStart(2, "0")).join(":");
}
function fmtDur(ms) {
  const s = Math.max(0, Math.round(ms / 1000));
  if (s < 60) return s + t("dur_s");
  const m = Math.floor(s / 60);
  if (m < 60) return m + t("dur_m") + (s % 60) + t("dur_s");
  return Math.floor(m / 60) + t("dur_h") + (m % 60) + t("dur_m");
}

/* --------------------------------------------------------- watch window -- */
/* Floating "viewable parameters" window: pin any register (or a computed tag)
   and get a big live readout with alarm colours, session min/max and
   jump-to-row. Items are references (poll id + addr, or computed tag name)
   resolved from the snapshot at render time, so table renames propagate
   automatically. The item list persists in the project (cfg.watch); window
   visibility and position are per-workstation (localStorage). */
const WATCH = { stats: {}, pos: null, hover: false };
let wdrag = null;

function watchCfg() {
  if (!cfg.watch || typeof cfg.watch !== "object") cfg.watch = {};
  if (!Array.isArray(cfg.watch.items)) cfg.watch.items = [];
  return cfg.watch;
}

function watchKey(it) { return it.kind === "calc" ? "calc:" + it.name : it.poll + ":" + it.addr; }

function watchPlace() {
  const win = $("watchwin");
  if (win && WATCH.pos) { win.style.left = WATCH.pos.x + "px"; win.style.top = WATCH.pos.y + "px"; }
}

function watchSavePos() { localStorage.setItem("mbscada.watchPos", JSON.stringify(WATCH.pos)); }

// Restores window position and (re)opens it if it was open last session.
function watchLoadPos() {
  try { WATCH.pos = JSON.parse(localStorage.getItem("mbscada.watchPos") || "null"); } catch { WATCH.pos = null; }
  try { if (localStorage.getItem("mbscada.watchOpen") === "1") watchToggle(true); } catch { /* no storage */ }
}

function watchToggle(force) {
  const win = $("watchwin");
  if (!win) return;
  const open = force != null ? !!force : !!win.hidden;
  win.hidden = !open;
  localStorage.setItem("mbscada.watchOpen", open ? "1" : "0");
  const b = $("btnWatch");
  if (b) b.classList.toggle("accent", open);
  if (open) {
    if (!WATCH.pos) {
      WATCH.pos = { x: Math.max(10, window.innerWidth - 352), y: 62 };
    }
    watchPlace();
    watchFillPicker();
    renderWatch();
  }
}

function watchFillPicker() {
  const sel = $("watchPick");
  if (!sel) return;
  const cur = sel.value;
  sel.innerHTML = "";
  for (const p of cfg.polls) {
    const step = stepOf(p.fmt);
    const n = Math.max(1, Math.floor((p.qty || 1) / step));
    const g = document.createElement("optgroup");
    g.label = p.name;
    for (let i = 0; i < n; i++) {
      const addr = (p.start || 0) + i * step;
      const o = document.createElement("option");
      o.value = "reg:" + p.id + ":" + addr;
      o.textContent = addr + " — " + regLabel(p, addr);
      g.appendChild(o);
    }
    sel.appendChild(g);
  }
  if ((cfg.computed || []).length) {
    const g = document.createElement("optgroup");
    g.label = t("watch_group_calc");
    for (const c of cfg.computed) {
      const o = document.createElement("option");
      o.value = "calc:" + c.name;
      o.textContent = "∑ " + c.name;
      g.appendChild(o);
    }
    sel.appendChild(g);
  }
  if (cur && [...sel.options].some((o) => o.value === cur)) sel.value = cur;
}

function watchAdd() {
  const v = $("watchPick").value;
  if (!v) { footer(t("pick_reg_first"), true); return; }
  const items = watchCfg().items;
  if (items.length >= 32) { footer(t("watch_limit"), true); return; }
  let it;
  if (v.startsWith("calc:")) it = { kind: "calc", name: v.slice(5) };
  else {
    const [pid, addr] = v.slice(4).split(":").map(Number);
    it = { kind: "reg", poll: pid, addr };
  }
  if (items.some((x) => watchKey(x) === watchKey(it))) { footer(t("watch_already"), true); return; }
  items.push(it);
  apply();
}

function watchRemove(it) {
  const items = watchCfg().items;
  const i = items.findIndex((x) => watchKey(x) === watchKey(it));
  if (i >= 0) items.splice(i, 1);
  delete WATCH.stats[watchKey(it)];
  apply();
}

// Live state of one watched item, resolved from the snapshot every tick.
function watchResolve(it) {
  if (it.kind === "calc") {
    const c = ((snap && snap.computed) || []).find((x) => x.name === it.name);
    return {
      name: it.caption || it.name, src: t("watch_src_calc"),
      display: c ? c.display : "—", unit: c && c.unit ? c.unit : "",
      level: "", fg: null, bg: null, blink: false,
      quality: c ? (c.ok ? "good" : "bad") : "off", stale: !c,
      num: c ? parseFloat(c.display) : NaN, pollId: null, addr: null,
    };
  }
  const p = findCfgPoll(it.poll);
  const sp = snap ? snap.polls.find((x) => x.id === it.poll) : null;
  const row = sp && sp.rows ? sp.rows.find((r) => r.addr === it.addr) : null;
  return {
    name: it.caption || (p ? regLabel(p, it.addr) : `p${it.poll}@${it.addr}`),
    src: p ? p.name + " @" + dispAddr(p, it.addr) : t("watch_src_lost"),
    display: row ? row.display : "—",
    unit: row && row.unit ? row.unit : p && p.unit ? p.unit : "",
    level: row && row.alarm_level && row.alarm_level !== "ok" ? row.alarm_level : "",
    fg: row ? row.fg : null, bg: row ? row.bg : null, blink: row ? !!row.blink : false,
    quality: row ? row.quality : "off", stale: !p || !row,
    num: row ? parseFloat(row.display) : NaN, pollId: it.poll, addr: it.addr,
  };
}

function renderWatch() {
  const win = $("watchwin"), list = $("watchList");
  if (!win || !list || win.hidden) return;
  // Не перерисовываем под курсором — иначе dblclick по имени рвётся.
  if (WATCH.hover) return;
  const items = watchCfg().items;
  list.innerHTML = "";
  if (!items.length) { list.innerHTML = `<div class="empty">${esc(t("watch_none"))}</div>`; return; }
  for (const it of items) {
    const key = watchKey(it);
    const v = watchResolve(it);
    let st = WATCH.stats[key];
    if (!st) st = (WATCH.stats[key] = { min: Infinity, max: -Infinity });
    if (Number.isFinite(v.num) && v.quality !== "off") {
      if (v.num < st.min) st.min = v.num;
      if (v.num > st.max) st.max = v.num;
    }
    const el = document.createElement("div");
    el.className = "wparam" + (v.level ? " lv-" + v.level : "") +
      (v.quality === "bad" ? " q-bad" : "") + (v.stale ? " stale" : "") + (v.blink ? " blink" : "");
    if (v.fg) el.style.color = v.fg;
    if (v.bg) el.style.background = v.bg;
    const unit = v.unit ? `<span class="wp-unit">${esc(v.unit)}</span>` : "";
    const mn = Number.isFinite(st.min) ? String(st.min) : "—";
    const mx = Number.isFinite(st.max) ? String(st.max) : "—";
    const q = v.quality === "bad" ? `<span class="bad">${esc(t("al_bad_conn"))}</span>` : "";
    el.innerHTML = `<div class="wp-top"><span class="wp-name">${esc(v.name)}</span><span class="wp-src">${esc(v.src)}</span></div>
      <div class="wp-val" title="${esc(t("al_jump_hint"))}">${esc(v.display)}${unit}</div>
      <div class="wp-bot"><span>${t("watch_min")} ${esc(mn)}</span><span>${t("watch_max")} ${esc(mx)}</span>${q}</div>`;
    if (v.pollId != null) {
      el.querySelector(".wp-val").onclick = (ev) => { ev.stopPropagation(); watchJump(v.pollId, v.addr); };
    } else {
      el.querySelector(".wp-val").style.cursor = "default";
    }
    el.title = t("watch_cap_hint");
    el.ondblclick = () => {
      openValueModal(t("watch_cap_title") + "\n" + v.name, it.caption || "", (val) => {
        it.caption = String(val).trim();
        if (!it.caption) delete it.caption;
        apply();
      }, t("m_save"));
    };
    el.appendChild(miniBtn(ICO.x, (ev) => { ev.stopPropagation(); watchRemove(it); }));
    list.appendChild(el);
  }
}

function watchJump(pollId, addr) { alarmJump(pollId + ":" + addr); }

// Подстановка {ключей} в словарные строки: tfmt("write_title", {addr: 5, ...})
// Строки теперь из Project Fluent (locales/*.ftl): tfmt передаёт аргументы
// плейсхолдерам { $addr } — вывод тот же, что у старого словарного рантайма.
function tfmt(key, vars) {
  return t(key, vars);
}

/* ------------------------------------------------------------ bootstrap -- */
// ------------------------------------------------------------------ updater --

function updBannerShow(info) {
  const b = $("updbanner");
  if (!b) return;
  $("updtext").textContent = tfmt("upd_available", { v: info.version });
  b.hidden = false;
}

async function updInstall() {
  const btn = $("btnUpdInstall");
  if (btn) { btn.disabled = true; btn.textContent = t("upd_starting"); }
  try {
    await invoke("update_install");
    // Приложение перезапустится само (updater делает relaunch).
  } catch (e) {
    if (btn) { btn.disabled = false; btn.textContent = t("upd_install"); }
    footer(String(e), true);
  }
}

async function updCheck(auto) {
  if (!hasTauri) return;
  try {
    const info = await invoke("update_check");
    if (info && info.version) {
      updBannerShow(info);
    } else if (!auto) {
      footer(t("upd_none"));
    }
  } catch (e) {
    // Сети нет или манифест ещё не выпущен — молчим, если проверка тихая.
    if (!auto) footer(tfmt("upd_failed", { e: String(e) }), true);
  }
}

/** Версия сборки в шапке (v1.22.1): в Tauri — plugin:app|version, в
    браузере/wasm — data-app-version из index.html. Сразу видно, какая
    сборка запущена (претензии «ничего не поменялось» = старая сборка). */
async function showAppVersion() {
  const el = $("appVer");
  if (!el) return;
  let v = "";
  try {
    if (window.__TAURI && window.__TAURI.app && window.__TAURI.app.getVersion) {
      v = await window.__TAURI.app.getVersion();
    } else if (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke) {
      v = await window.__TAURI_INTERNALS__.invoke("plugin:app|version");
    }
  } catch (e) { /* wasm/веб — берём из разметки */ }
  if (!v) v = document.documentElement.dataset.appVersion || "";
  if (v) el.textContent = "v" + v;
}


/* ============================ UI scale & side panels (v1.29) ============ */
// Масштаб применяется нативным зумом WebView (Tauri-команда set_ui_zoom):
// меняется CSS-viewport, поэтому раскладка пересчитывается штатными
// media-запросами. Панели можно тянуть за сплиттеры, скрывать кнопками в
// тулбаре (запоминается в localStorage); на узком окне они выезжают поверх.
let UI_SCALE = 1;
let PANEL_PREF = { left: true, right: true };
let NARROW_OPEN = null;
let LAST_NARROW = null;

function applyShellLabels() {
  const ss = $("uiScaleSel");
  if (ss) ss.setAttribute("aria-label", t("scale_title"));
  const bl = $("btnPanelLeft");
  if (bl) bl.setAttribute("aria-label", t("panel_left_title"));
  const br = $("btnPanelRight");
  if (br) br.setAttribute("aria-label", t("panel_right_title"));
  const sl = $("splitLeft");
  if (sl) sl.setAttribute("aria-label", t("panel_left_splitter"));
  const sr = $("splitRight");
  if (sr) sr.setAttribute("aria-label", t("panel_right_splitter"));
}

function paintPanelWidths() {
  if (!SUS) return;
  const lay = document.querySelector(".layout");
  if (!lay || SUS.isNarrow(window.innerWidth)) return;
  let lw = null, rw = null;
  try { lw = localStorage.getItem("mbscada.leftW"); rw = localStorage.getItem("mbscada.rightW"); } catch (e) {}
  const l = SUS.parsePanelWidth("left", lw, window.innerWidth);
  const r = SUS.parsePanelWidth("right", rw, window.innerWidth);
  lay.style.setProperty("--left-w", l + "px");
  lay.style.setProperty("--right-w", r + "px");
}

/** ARIA separator state for a splitter: value/limits/disabled when hidden. */
function updateSplitterAria(side) {
  if (!SUS) return;
  const sp = $(side === "left" ? "splitLeft" : "splitRight");
  const el = document.querySelector(".side." + side);
  const lay = document.querySelector(".layout");
  if (!sp || !el) return;
  const narrow = SUS.isNarrow(window.innerWidth);
  const hidden = narrow || !!(lay && lay.classList.contains(side === "left" ? "hide-left" : "hide-right"));
  const range = SUS.splitterRange
    ? SUS.splitterRange(side, window.innerWidth)
    : { min: SUS.MIN_PANEL, max: SUS.clampPanelWidth(side, 99999, window.innerWidth), def: side === "left" ? SUS.DEFAULT_LEFT : SUS.DEFAULT_RIGHT };
  let w = narrow ? range.def : el.getBoundingClientRect().width;
  if (!w) w = range.def;
  w = Math.round(Math.min(range.max, Math.max(range.min, w)));
  sp.setAttribute("aria-valuemin", String(range.min));
  sp.setAttribute("aria-valuemax", String(range.max));
  sp.setAttribute("aria-valuenow", String(w));
  sp.setAttribute("aria-valuetext", w + " px");
  sp.setAttribute("aria-disabled", hidden ? "true" : "false");
  sp.tabIndex = hidden ? -1 : 0;
  sp.setAttribute("aria-controls", side === "left" ? "sideLeft" : "sideRight");
}

function applyPanels() {
  const lay = document.querySelector(".layout");
  if (!lay) return;
  const narrow = SUS ? SUS.isNarrow(window.innerWidth) : window.innerWidth < 980;
  lay.classList.toggle("narrow", narrow);
  let l, r;
  if (narrow) {
    l = NARROW_OPEN === "left";
    r = NARROW_OPEN === "right";
  } else {
    l = PANEL_PREF.left;
    r = PANEL_PREF.right;
  }
  lay.classList.toggle("hide-left", !l);
  lay.classList.toggle("hide-right", !r);
  const bl = $("btnPanelLeft"), br = $("btnPanelRight");
  if (bl) { bl.classList.toggle("is-on", l); bl.setAttribute("aria-expanded", l ? "true" : "false"); }
  if (br) { br.classList.toggle("is-on", r); br.setAttribute("aria-expanded", r ? "true" : "false"); }
  updateSplitterAria("left");
  updateSplitterAria("right");
}

function togglePanel(side) {
  if (!SUS) return;
  const narrow = SUS.isNarrow(window.innerWidth);
  const active = document.activeElement;
  const sideEl = document.querySelector(".side." + side);
  const otherEl = document.querySelector(".side." + (side === "left" ? "right" : "left"));
  const sp = $(side === "left" ? "splitLeft" : "splitRight");
  const btn = $(side === "left" ? "btnPanelLeft" : "btnPanelRight");
  const focusWasInside = !!(active && sideEl && sideEl.contains(active));
  const focusInAnySide = !!(active && active.closest && active.closest(".layout > .side"));
  const focusWasSplitter = active === sp || active === $(side === "left" ? "splitRight" : "splitLeft") || active === otherEl;
  let opens = false;
  if (narrow) {
    NARROW_OPEN = NARROW_OPEN === side ? null : side;
    opens = NARROW_OPEN === side;
  } else {
    PANEL_PREF[side] = !PANEL_PREF[side];
    opens = PANEL_PREF[side];
    try { localStorage.setItem(side === "left" ? "mbscada.leftOpen" : "mbscada.rightOpen", PANEL_PREF[side] ? "1" : "0"); } catch (e) {}
  }
  applyPanels();
  if (narrow) {
    if (opens && sideEl) {
      // Overlay panel: move focus into it so Tab continues inside the panel.
      const first = sideEl.querySelector('button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), summary, a[href]');
      const target = first || sideEl;
      try { target.focus({ preventScroll: true }); } catch (e) { try { target.focus(); } catch (e2) {} }
      if (first && first.scrollIntoView) { try { first.scrollIntoView({ block: "nearest" }); } catch (e3) {} }
    } else if (!opens && btn && (focusWasInside || focusInAnySide || focusWasSplitter || active === document.body)) {
      try { btn.focus({ preventScroll: true }); } catch (e) {}
    }
  } else if (!opens && btn && (focusWasInside || focusWasSplitter)) {
    try { btn.focus({ preventScroll: true }); } catch (e) {}
  }
}

function onShellResize() {
  if (!SUS) return;
  const narrow = SUS.isNarrow(window.innerWidth);
  if (narrow !== LAST_NARROW) {
    LAST_NARROW = narrow;
    if (narrow) NARROW_OPEN = null;
  }
  if (!narrow) {
    const lay = document.querySelector(".layout");
    if (lay) {
      for (const side of ["left", "right"]) {
        const key = side === "left" ? "--left-w" : "--right-w";
        const cur = lay.style.getPropertyValue(key);
        if (cur) lay.style.setProperty(key, SUS.clampPanelWidth(side, parseFloat(cur), window.innerWidth) + "px");
      }
    }
  }
  applyPanels();
}

function initSplitters() {
  for (const side of ["left", "right"]) {
    const sp = $(side === "left" ? "splitLeft" : "splitRight");
    const el = document.querySelector(".side." + side);
    if (!sp || !el || !SUS) continue;
    const key = side === "left" ? "--left-w" : "--right-w";
    const storeKey = side === "left" ? "mbscada.leftW" : "mbscada.rightW";
    const defW = side === "left" ? SUS.DEFAULT_LEFT : SUS.DEFAULT_RIGHT;
    const save = () => {
      try { localStorage.setItem(storeKey, String(Math.round(el.getBoundingClientRect().width))); } catch (e) {}
    };
    const setW = (w, persist) => {
      const lay = document.querySelector(".layout");
      if (!lay) return;
      const v = SUS.clampPanelWidth(side, w, window.innerWidth);
      lay.style.setProperty(key, v + "px");
      if (persist) { try { localStorage.setItem(storeKey, String(v)); } catch (e) {} }
      updateSplitterAria(side);
    };
    sp.addEventListener("pointerdown", (ev) => {
      const lay = document.querySelector(".layout");
      if (!lay || SUS.isNarrow(window.innerWidth) || (ev.button != null && ev.button !== 0)) return;
      ev.preventDefault();
      sp.classList.add("dragging");
      try { sp.focus({ preventScroll: true }); } catch (e) {}
      try { if (sp.setPointerCapture) sp.setPointerCapture(ev.pointerId); } catch (e) {}
      const startX = ev.clientX;
      const startW = el.getBoundingClientRect().width;
      const move = (e) => {
        const raw = side === "left" ? startW + (e.clientX - startX) : startW - (e.clientX - startX);
        setW(raw, false);
      };
      const up = () => {
        document.removeEventListener("pointermove", move);
        document.removeEventListener("pointerup", up);
        document.removeEventListener("pointercancel", up);
        sp.classList.remove("dragging");
        save();
      };
      document.addEventListener("pointermove", move);
      document.addEventListener("pointerup", up);
      document.addEventListener("pointercancel", up);
    });
    sp.addEventListener("dblclick", () => { if (!SUS.isNarrow(window.innerWidth)) setW(defW, true); });
    sp.addEventListener("keydown", (ev) => {
      if (SUS.isNarrow(window.innerWidth)) return;
      if (ev.ctrlKey || ev.metaKey || ev.altKey) return;
      const cur = el.getBoundingClientRect().width;
      const r = SUS.splitterKey(side, ev.key, cur, { viewportW: window.innerWidth, shift: ev.shiftKey });
      if (!r || !r.handled) return;
      ev.preventDefault();
      ev.stopPropagation();
      setW(r.width, r.persist);
    });
  }
}

function setUiScale(s, persist) {
  if (!SUS) return;
  UI_SCALE = SUS.clampScale(s);
  const sel = $("uiScaleSel");
  if (sel) {
    const v = String(UI_SCALE);
    if (sel.value !== v) sel.value = v;
  }
  if (persist !== false) {
    try { localStorage.setItem("mbscada.uiScale", String(UI_SCALE)); } catch (e) {}
  }
  if (hasTauri && invoke) {
    try {
      const p = invoke("set_ui_zoom", { scale: UI_SCALE });
      if (p && p.catch) p.catch(() => {});
    } catch (e) { /* мок/без команды — остаётся только метка */ }
  }
  // WebView zoom меняет CSS-viewport и шлёт resize; подстрахуемся для мока.
  setTimeout(onShellResize, 60);
}

function stepUiScale(dir) {
  if (!SUS) return;
  setUiScale(SUS.stepScale(UI_SCALE, dir));
  footer(SUS.scaleLabel(UI_SCALE));
}

function initUiShell() {
  if (!SUS) return;
  try { UI_SCALE = SUS.parseScale(localStorage.getItem("mbscada.uiScale"), 1.0); } catch (e) { UI_SCALE = 1.0; }
  const sel = $("uiScaleSel");
  if (sel) {
    sel.value = String(UI_SCALE);
    if (sel.selectedIndex < 0) { UI_SCALE = 1.0; sel.value = "1"; }
    sel.onchange = () => setUiScale(SUS.parseScale(sel.value, 1.0));
  }
  const bl = $("btnPanelLeft"), br = $("btnPanelRight");
  if (bl) bl.onclick = () => togglePanel("left");
  if (br) br.onclick = () => togglePanel("right");
  try {
    const lo = localStorage.getItem("mbscada.leftOpen");
    const ro = localStorage.getItem("mbscada.rightOpen");
    if (lo != null) PANEL_PREF.left = lo !== "0";
    if (ro != null) PANEL_PREF.right = ro !== "0";
  } catch (e) {}
  applyShellLabels();
  LAST_NARROW = SUS.isNarrow(window.innerWidth);
  if (LAST_NARROW) NARROW_OPEN = null;
  document.querySelectorAll(".layout > .side").forEach((el) => {
    el.tabIndex = -1;
    if (!el.id) el.id = el.classList.contains("left") ? "sideLeft" : "sideRight";
  });
  paintPanelWidths();
  initSplitters();
  applyPanels();
  window.addEventListener("resize", onShellResize);
  setUiScale(UI_SCALE, false);
}

async function boot() {
  if (!Array.isArray(cfg.computed)) cfg.computed = [];
  if (!cfg.logfile) cfg.logfile = { enabled: false, path: "" };
  if (!cfg.archive) cfg.archive = { enabled: false, path: "", interval_s: 5, all_values: false };
  if (!Array.isArray(cfg.mimic)) cfg.mimic = [];
  watchCfg();
  slaveCfg();
  window.LANG = window.i18nLang();
  const ls = $("langSel");
  if (ls) {
    ls.value = window.LANG;
    ls.onchange = () => {
      window.LANG = ls.value;
      localStorage.setItem("mbscada.lang", ls.value);
      applyLangStatic();
      applyShellLabels();
      render();
      if ($("mapModal") && !$("mapModal").hidden) {
        const mc = $("mapClose");
        if (mc) mc.setAttribute("aria-label", t("map_close_title"));
        renderMapModal();
      }
    };
  }
  const thSel = $("themeSel");
  if (thSel) {
    thSel.value = document.documentElement.dataset.theme || "fluent";
    thSel.onchange = () => {
      document.documentElement.dataset.theme = thSel.value;
      try { localStorage.setItem("mbscada.theme", thSel.value); } catch (e) {}
    };
  }
  // Fluent-локали (.ftl) грузятся до первой подстановки строк
  try { await window.i18nLoad(); } catch (e) { console.warn("i18n load:", e); }
  applyLangStatic();
  showAppVersion();
  initUiShell();
  await refreshPorts();
  wireForms();
  wireMap();
  await loadUiState();
  watchLoadPos();
  tourWire();
  setInterval(refresh, 300);
  refresh();
  // Тихая проверка обновлений на старте: баннер — только если есть новая версия.
  setTimeout(() => updCheck(true), 2500);
  if (!hasTauri) {
    footer(t("no_tauri"), true);
  }
}

/** Настройки MQTT в проекте (дефолты при первом запуске). */
function mqttCfg() {
  if (!cfg.mqtt || typeof cfg.mqtt !== "object") cfg.mqtt = {};
  const g = cfg.mqtt;
  if (g.enabled == null) g.enabled = false;
  if (!g.host) g.host = "127.0.0.1";
  if (g.port == null) g.port = 1883;
  if (!g.client_id) g.client_id = "mbscada";
  if (!g.topic_prefix) g.topic_prefix = "mbscada";
  if (!g.mode) g.mode = "plain";
  if (!g.group_id) g.group_id = "mbSCADA";
  if (!g.edge_node_id) g.edge_node_id = "mbscada";
  if (g.device_id == null) g.device_id = "";
  return g;
}

/** Показать состояние публикатора в панели MQTT. */
function mqttRenderStatus(st) {
  const el = $("mqStatus");
  if (!el) return;
  if (!st || !st.enabled) {
    el.textContent = t("mq_off_hint");
    return;
  }
  const parts = [
    st.connected ? `● ${t("mq_connected")}` : `○ ${t("mq_disconnected")}`,
    `${t("mq_published")}: ${st.published}`,
  ];
  if (st.dropped) parts.push(`${t("mq_dropped")}: ${st.dropped}`);
  if (st.last_error) parts.push(st.last_error);
  el.textContent = parts.join(" · ");
}

// Restores persisted UI-driven state: CSV archive resume + logging fields +
// suggested file locations (app data dir).
async function loadUiState() {
  if (!hasTauri) return;
  try {
    const sp = await invoke("suggest_paths");
    const lp = $("logPath");
    if (lp && !cfg.logfile.path) lp.placeholder = sp.log;
    if (cfg.logfile.enabled && cfg.logfile.path) {
      $("logEnabled").checked = true;
      $("logPath").value = cfg.logfile.path;
    }
    const mq = mqttCfg();
    $("mqEnabled").checked = !!mq.enabled;
    $("mqHost").value = mq.host;
    $("mqPort").value = mq.port;
    $("mqPrefix").value = mq.topic_prefix;
    if ($("mqMode")) $("mqMode").value = mq.mode;
    if ($("mqGroup")) $("mqGroup").value = mq.group_id;
    if ($("mqEdge")) $("mqEdge").value = mq.edge_node_id;
    if ($("mqDevice")) $("mqDevice").value = mq.device_id;
    $("archAll").checked = !!cfg.archive.all_values;
    $("archPeriod").value = cfg.archive.interval_s || 5;
    if (csvEnabled()) {
      // resume the historian from the saved project file
      try {
        await invoke("csv_log", { path: cfg.archive.path, lines: [] });
        CSV.on = true; CSV.path = cfg.archive.path;
        csvBtnState();
        footer(t("csv_resumed") + CSV.path);
      } catch { /* file not available yet */ }
    }
  } catch { /* suggest_paths may be missing in old builds */ }
}

let ports = [];
async function refreshPorts() {
  if (!hasTauri) {
    ports = [{ name: "COM1", detail: "" }, { name: "COM3", detail: "" }];
  } else {
    try { ports = await invoke("list_serial_ports"); } catch { ports = []; }
  }
  const sel = $("cCom");
  if (!sel) return;
  const cur = sel.value;
  sel.innerHTML = ports.map((p) => `<option value="${p.name}">${p.name}${p.detail ? " — " + esc(p.detail) : ""}</option>`).join("") || `<option>COM1</option>`;
  if (cur) sel.value = cur;
  fillSlaveSerialPorts();
}

// Fill the slave panel's COM-port select from the shared port list.
// `rescan` forces a fresh probe of the OS ports (refresh button).
async function fillSlaveSerialPorts(rescan) {
  const sel = $("slSerPort");
  if (!sel) return;
  if (rescan || !ports.length) {
    if (hasTauri) {
      try { ports = await invoke("list_serial_ports"); } catch { ports = []; }
    } else {
      ports = [{ name: "COM1", detail: "" }, { name: "COM3", detail: "" }];
    }
  }
  const g = slaveCfg();
  const cur = g.serial.port || sel.value;
  sel.innerHTML = ports.map((p) => `<option value="${p.name}">${p.name}${p.detail ? " — " + esc(p.detail) : ""}</option>`).join("")
    || `<option value="">${esc(t("sl_ser_none"))}</option>`;
  // Автовыбор порта — источник истины селект, а не cfg: программная
  // установка value не порождает change, из-за этого с единственным COM
  // порт визуально выбран, а «Запустить» требовал его выбрать (отзыв v1.10).
  const pick = SlaveUtils.pickSerialPort(ports.map((p) => p.name), g.serial.port);
  if (pick) sel.value = pick;
  if (g.serial.port !== pick) { g.serial.port = pick; renderSlaveStatus(); }
  const warn = $("slSerWarn");
  if (warn) warn.hidden = ports.length > 0;
}

function connFromForm() {
  const kind = $("cKind").value;
  return {
    id: "c" + Date.now(),
    name: $("cName").value || "Conn",
    kind,
    host: $("cHost").value,
    port: Number($("cPort").value),
    serial: {
      port: $("cCom").value,
      baud: Number($("cBaud").value),
      data_bits: Number($("cData").value),
      parity: $("cParity").value,
      stop_bits: Number($("cStop").value),
    },
    timeout_ms: Number($("cTimeout").value),
    slave: Math.max(0, Math.min(247, Number($("cSlave").value) || 0)),
  };
}

function editConn(c) {
  editingConn = c;
  $("cName").value = c.name;
  $("cKind").value = c.kind || "tcp";
  kindFields();
  $("cHost").value = c.host || "127.0.0.1";
  $("cPort").value = c.port || 502;
  const s = c.serial || {};
  ensureOption("cCom", s.port);
  $("cCom").value = s.port || "";
  ensureOption("cBaud", s.baud != null ? String(s.baud) : "9600");
  $("cBaud").value = s.baud != null ? String(s.baud) : "9600";
  $("cParity").value = s.parity || "N";
  $("cData").value = s.data_bits != null ? String(s.data_bits) : "8";
  $("cStop").value = s.stop_bits != null ? String(s.stop_bits) : "1";
  $("cSlave").value = c.slave != null ? c.slave : 1;
  $("cTimeout").value = c.timeout_ms || 1000;
  $("detConn").open = true;
  $("btnConnSubmit").textContent = t("edit_conn");
  $("btnConnCancel").hidden = false;
}

function endConnEdit() {
  editingConn = null;
  $("btnConnSubmit").textContent = t("b_add_conn");
  $("btnConnCancel").hidden = true;
}

function resetConnForm() {
  $("cName").value = "Conn" + (cfg.connections.length + 1);
  $("cKind").value = "tcp";
  kindFields();
  $("cSlave").value = 1;
  $("cTimeout").value = 1000;
}

// Гарантирует наличие значения в select (напр. кастомный baud у импорта).
function ensureOption(selId, val) {
  if (val == null || val === "") return;
  const sel = $(selId);
  if (!sel) return;
  if (![...sel.options].some((o) => o.value === String(val))) {
    const o = document.createElement("option");
    o.value = String(val);
    o.textContent = String(val);
    sel.appendChild(o);
  }
}

// Показ/скрытие полей TCP/serial в зависимости от типа соединения.
function kindFields() {
  const k = $("cKind").value;
  $("tcpFields").hidden = !(k === "tcp" || k === "rtu_over_tcp" || k === "ascii_over_tcp");
  $("serFields").hidden = !(k === "rtu" || k === "ascii");
}

async function testConn() {
  if (!hasTauri) { footer("проверка доступна только в приложении", true); return; }
  try {
    const conn = connFromForm();
    const msg = await invoke("test_connection", { conn });
    footer("✓ " + msg);
  } catch (e) { footer("✗ " + e, true); }
}

// Тик не накладывается на предыдущий (аудит v1.24): медленный snapshot больше
// не копит очередь вызовов, а ошибки шагов не срывают рендер целиком.
let REFRESHING = false;
async function refresh() {
  if (REFRESHING) return;
  REFRESHING = true;
  try {
    if (!hasTauri) { render(); return; } // browser preview: empty, no fake data
    try {
      snap = await invoke("snapshot");
    } catch (e) {
      footer(t("err_prefix") + e, true);
      return;
    }
    // CSV-архив — вне пути рендера: диск не задерживает UI-тик.
    if (csvEnabled() && snap) {
      const pollsForCsv = snap.polls.length ? snap.polls : cfg.polls;
      csvMaybeAppend(pollsForCsv, snap.computed || []).catch(() => {});
    }
    try { render(); } catch (e) { console.error(e); footer(t("err_prefix") + e, true); }
    try { slaveTick(); } catch (e) { console.error(e); }
    try { tourTick(); } catch (e) { console.error(e); }
    try { mqttTick(); } catch (e) { console.error(e); }
    try { monPoll(); } catch (e) { console.error(e); }
  } finally {
    REFRESHING = false;
  }
}

/* ------------------------------------------------------------- rendering -- */
function render() {
  renderChips();
  renderConnList();
  renderPollList();
  renderRuleList();
  renderCalcList();
  renderGrid();
  renderStats();
  fillLogFilters();
  renderLog();
  updateAlarms();
  renderAlarms();
  renderWatch();
  fillSelectors();
  renderSchema();
  // Старт/Стоп отражают фактическое состояние движка.
  const running = !!(snap && snap.running);
  $("btnStart").disabled = running;
  $("btnStop").disabled = !running;
  // Guide the user to the next step — once per config change, не мешая
  // редактировать формы (раньше это срабатывало каждые 300 мс и закрывало
  // форму соединения у пользователя из-под рук).
  const dc = $("detConn"), dp = $("detPoll");
  if (dc && dp) {
    const key = cfg.connections.length + ":" + cfg.polls.length;
    if (key !== guideKey) {
      guideKey = key;
      if (!cfg.connections.length) { dc.open = true; }
      else if (!cfg.polls.length) { dp.open = true; if (!editingConn) dc.open = false; }
    }
  }
}

function renderChips() {
  const box = $("connChips");
  const views = snap && snap.connections.length
    ? snap.connections.map((c) => ({ name: c.name, describe: c.describe, online: c.stats.online, err: c.stats.last_error }))
    : cfg.connections.map((c) => ({ name: c.name, describe: describe(c), online: false, err: "" }));
  if (!sigChanged("chips", [window.LANG, views])) return;
  box.innerHTML = "";
  for (const v of views) {
    const el = document.createElement("div");
    el.className = "chip";
    const dot = v.online ? (v.err ? "err" : "on") : "";
    el.innerHTML = `<span class="dot ${dot}"></span>${esc(v.name)} <span class="sub">${esc(v.describe)}</span>`;
    box.appendChild(el);
  }
  if (!views.length) box.innerHTML = `<span class="empty">${esc(t("conns_none"))}</span>`;
}

function renderConnList() {
  const box = $("connList");
  if (!sigChanged("conns", [window.LANG, cfg.connections.map((c) => [c.id, c.name, describe(c), c.mbmap ? 1 : 0]), editingConn ? editingConn.id : null])) return;
  box.innerHTML = "";
  if (!cfg.connections.length) { box.innerHTML = `<div class="empty">${esc(t("add_conn_first"))}</div>`; return; }
  cfg.connections.forEach((c, i) => {
    const el = document.createElement("div");
    el.className = "item" + (editingConn === c ? " editing" : "");
    el.innerHTML = `<span class="grow"><b>${esc(c.name)}</b> <span class="sub">${esc(describe(c))}</span></span>`;
    // Карта mbmap (§9): сверить карту с устройством и паспорт устройства
    if (c.mbmap) {
      el.appendChild(miniBtn(esc(t("map_btn")), () => openMapModal(c), t("map_open_hint")));
      el.appendChild(miniBtn("✓", () => checkMapConn(c), t("checkmap_hint")));
      el.appendChild(miniBtn("ID", () => identifyConn(c), t("identify_hint")));
    }
    el.appendChild(miniBtn(ICO.edit, () => editConn(c)));
    el.appendChild(miniBtn(ICO.x, () => {
      if (editingConn === c) { endConnEdit(); resetConnForm(); }
      cfg.connections.splice(i, 1);
      apply();
    }));
    box.appendChild(el);
  });
}

function renderPollList() {
  const box = $("pollList");
  if (!sigChanged("polls", [window.LANG,
    cfg.polls.map((p) => [p.id, p.name, p.func, p.raw_start != null ? p.raw_start : p.start, p.qty, p.slave, p.fmt, p.scan_ms, p.conn_id, p.labels ? Object.keys(p.labels).length : 0]),
    editingPoll ? editingPoll.id : null])) return;
  box.innerHTML = "";
  if (!cfg.polls.length) { box.innerHTML = `<div class="empty">${esc(t("add_poll_first"))}</div>`; return; }
  cfg.polls.forEach((p, i) => {
    const el = document.createElement("div");
    el.className = "item" + (editingPoll === p ? " editing" : "");
    const bound = cfg.connections.some((c) => c.id === p.conn_id);
    const slave = p.slave ? `slave ${p.slave}` : t("slave_from_conn");
    el.innerHTML = `<span class="grow"><b>${esc(p.name)}</b> <span class="sub">${FUNC[p.func] || p.func} @${p.raw_start != null ? p.raw_start : p.start}×${p.qty} · ${slave} · ${FMTL[p.fmt] || p.fmt} · ${p.scan_ms}${t("ms")}${bound ? "" : ' · <span class="bad">' + esc(t("no_conn")) + "</span>"}</span></span>`;
    // Порядок опросов = порядок таблиц на вкладке (отзыв v1.13): ▲▼ здесь
    // и перетаскивание за шапку таблицы меняют одну и ту же cfg.polls.
    if (i > 0) el.appendChild(miniBtn("▲", () => movePoll(i, -1), t("poll_up")));
    if (i < cfg.polls.length - 1) el.appendChild(miniBtn("▼", () => movePoll(i, 1), t("poll_down")));
    el.appendChild(miniBtn(ICO.edit, () => editPoll(p)));
    el.appendChild(miniBtn(ICO.x, () => {
      if (editingPoll === p) { endPollEdit(); }
      cfg.polls.splice(i, 1);
      apply();
    }));
    box.appendChild(el);
  });
}

function renderRuleList() {
  const box = $("ruleList");
  // Enum labels of each rule's register also shape the list text, so they
  // are part of the signature (re-import of .mbmap / poll enums refreshes).
  if (!sigChanged("rules", [window.LANG,
    cfg.rules.map((r) => {
      const poll = findCfgPoll(r.poll);
      const esig = poll ? ruleEnumCtx(poll, (poll.start || 0) + r.offset * stepOf(poll.fmt)).sig : "";
      return [r.id, r.poll, r.offset, JSON.stringify(r.cond), r.fg, r.bg, r.blink, r.severity, r.message, r.text, esig];
    }),
    editingRule ? editingRule.id : null])) return;
  box.innerHTML = "";
  if (!cfg.rules.length) { box.innerHTML = `<div class="empty">${esc(t("no_rules"))}</div>`; return; }
  // Номер ветки внутри своего регистра: 1..32 (первая сработавшая выигрывает).
  const ord = {};
  cfg.rules.forEach((r) => {
    const k = `${r.poll}:${r.offset}`;
    ord[k] = (ord[k] || 0) + 1;
    r._ord = ord[k];
  });
  cfg.rules.forEach((r, i) => {
    const el = document.createElement("div");
    el.className = "item" + (editingRule === r ? " editing" : "");
    const sw = document.createElement("span");
    sw.className = "rswatch"; sw.style.background = r.bg || "transparent";
    el.appendChild(sw);
    const poll = findCfgPoll(r.poll);
    const addr = poll ? (poll.start || 0) + r.offset * stepOf(poll.fmt) : r.offset;
    const name = poll ? regLabel(poll, addr) : `poll ${r.poll}`;
    const eopts = poll ? ruleEnumCtx(poll, addr).options : [];
    el.insertAdjacentHTML("beforeend", `<span class="grow"><b>№${r._ord}/32 ${esc(name)}</b> <span class="sub">${condText(r.cond, bitLabelsOf(cfg, r.poll, r.offset), eopts)}${r.text ? " · «" + esc(r.text) + "»" : ""}${r.severity ? " · " + esc(r.severity) : ""}${r.blink ? " · " + t("blinking") : ""}</span></span>`);
    el.appendChild(miniBtn(ICO.edit, () => editRule(r)));
    el.appendChild(miniBtn(ICO.x, () => {
      if (editingRule === r) endRuleEdit();
      cfg.rules.splice(i, 1);
      apply();
    }));
    box.appendChild(el);
  });
}

function editRule(r) {
  editingRule = r;
  const poll = findCfgPoll(r.poll);
  const addr = poll ? (poll.start || 0) + r.offset * stepOf(poll.fmt) : r.offset;
  $("rReg").value = `${r.poll}:${addr}`;
  const c = r.cond || {};
  const kind = c.kind || "gt";
  $("rKind").value = kind;
  if (kind === "in_range" || kind === "outside_range") {
    $("rValue").value = c.lo;
    $("rValue2").value = c.hi;
  } else if (kind === "bit") {
    $("rValue").value = 0;
    $("rBitSel").value = String(c.n ?? 0);
    $("rBitState").value = c.set === false ? "0" : "1";
  } else {
    $("rValue").value = c.v;
    $("rValue2").value = 0;
  }
  $("rFg").value = r.fg || "#ffffff";
  $("rBg").value = r.bg || "#ef4444";
  $("rSeverity").value = r.severity || "";
  $("rMessage").value = r.message || r.name || "";
  $("rText").value = r.text || "";
  $("rBlink").checked = !!r.blink;
  $("btnRuleSubmit").textContent = t("edit_rule");
  $("btnRuleCancel").hidden = false;
  const det = $("btnRuleSubmit").closest("details");
  if (det) det.open = true;
  syncRuleBitsVis();
}

function endRuleEdit() {
  editingRule = null;
  $("btnRuleSubmit").textContent = t("b_add_rule");
  $("btnRuleCancel").hidden = true;
}

/* ------------------------------------------------- tables grid (live) ---- */
/* The grid updates in place: a full DOM rebuild happens only when the table
   structure changes (polls / fmt / row set / language); value cells are
   patched every tick. Stable <tr> nodes are what fixed the flaky
   double-clicks and the 300 ms lag. */
const GRID = { sig: null, cards: new Map(), comp: null };

function gridSig() {
  const computed = (snap && snap.computed) || [];
  const polls = snap && snap.polls.length ? snap.polls : cfg.polls;
  return JSON.stringify([
    window.LANG,
    JSON.stringify(cfg.bitNames || {}),
    computed.map((c) => c.name + "\u0001" + c.expr),
    polls.map((p) => [p.id, p.name, p.fmt, p.start, p.qty, p.func,
      (p.rows && p.rows.length ? p.rows : synthRows(p)).map((r) => r.addr)]),
  ]);
}

function dispModeOf(pollId, addr) {
  const key = pollId + ":" + addr;
  return (cfg.rowDisp && cfg.rowDisp[key]) ||
    (cfg.dispMode && cfg.dispMode[pollId]) || "dec";
}

function cycleRowDisp(pollId, addr) {
  if (!cfg.rowDisp) cfg.rowDisp = {};
  const key = pollId + ":" + addr;
  const cur = dispModeOf(pollId, addr);
  const next = cur === "dec" ? "hex" : cur === "hex" ? "bin" : "dec";
  if (next === "dec") delete cfg.rowDisp[key];
  else cfg.rowDisp[key] = next;
  updateGridTick(true);
}

// Value text for one row in the requested display mode (dec / hex / bin).
// hex/bin show the raw bits of the value's registers (independent of fmt).
function rowDispText(cfgP, r, mode) {
  if (mode === "hex") return regBitsText(r.regs, "hex");
  if (mode === "bin") return regBitsText(r.regs, "bin");
  // Подпись enum/sentinel (mbmap §4.1/§4.2): движок сверил raw с таблицей
  // и прислал tag — показываем её вместо числа (hex/bin форс-режим уважаем).
  if (r.tag != null && r.tag !== "") return r.tag;
  if (cfgP && (cfgP.func === 1 || cfgP.func === 2)) return r.display; // ON/OFF
  const s = (r.scaled != null) ? r.scaled : r.value;
  const fmt = cfgP && cfgP.fmt;
  if (fmt && (String(fmt).startsWith("f32") || fmt === "f64")) return String(Math.round(s * 1000) / 1000);
  return String(Math.round(s * 100) / 100);
}

function renderGrid() {
  const grid = $("grid");
  if (!grid) return;
  const sig = gridSig();
  if (sig !== GRID.sig) {
    GRID.sig = sig;
    GRID.cards.clear();
    buildGrid(grid);
    return;
  }
  updateGridTick(false);
}

function buildGrid(grid) {
  grid.innerHTML = "";
  // Плавающие таблицы мастера живут в #floatLayer: при перестройке (язык,
  // формат, набор строк) старые узлы убираем — иначе копились «сироты»
  // (аудит v1.24). Слейв-карточки (data-poll="slp…") и панель сканера — не трогаем.
  const flayer = document.getElementById("floatLayer");
  if (flayer) {
    for (const c of [...flayer.children]) {
      const dp = (c.dataset && c.dataset.poll) || "";
      if (c.classList.contains("card") && dp && !dp.startsWith("slp") && dp !== "scanres") c.remove();
    }
  }
  const computed = (snap && snap.computed) || [];
  if (computed.length) grid.appendChild(computedCard(computed));
  const polls = snap && snap.polls.length ? snap.polls : cfg.polls.map((p) => ({ ...p, rows: [], last_poll_ms: 0 }));
  if (!polls.length) {
    if (!computed.length) {
      grid.innerHTML = `<div class="empty-state">
        <div class="es-title">${esc(t("empty_title"))}</div>
        <div class="es-text">${esc(t("empty_text"))}</div>
        <div class="es-actions">
          <button type="button" class="primary" id="btnEmptyDemo">🚀 ${esc(t("tour_demo"))}</button>
          <button type="button" id="btnEmptyTour">${esc(t("empty_tour"))}</button>
        </div>
      </div>`;
      const ed = $("btnEmptyDemo"); if (ed) ed.onclick = () => demoProject();
      const et = $("btnEmptyTour"); if (et) et.onclick = () => tourStart(0);
    }
    return;
  }
  const cfgById = {};
  cfg.polls.forEach((q) => { cfgById[q.id] = q; });
  for (const p of polls) {
    const cfgP = cfgById[p.id] || p;
    const card = document.createElement("div");
    card.className = "card";
    card.dataset.poll = String(p.id);
    const head = document.createElement("div");
    head.className = "card-head";
    const cn = cfg.connections.find((c) => c.id === p.conn_id);
    const connTxt = cn ? esc(cn.name) : `<span class="bad">${esc(t("no_conn"))}</span>`;
    head.innerHTML = `<h2>${esc(p.name)}</h2>
      <span class="meta">${FUNC[p.func] || p.func} · @${p.start}×${p.qty} · ${p.slave ? "slave " + p.slave : esc(t("slave_from_conn"))} · ${p.scan_ms}${t("ms")} · ${FMTL[p.fmt] || p.fmt} · ${connTxt}</span>
      <span class="stat"></span>`;
    // Quick data-type switch (like Modbus Poll Number Type) — one click right
    // after the import; rows = qty / registers-per-value.
    const fs = document.createElement("select");
    fs.className = "fmtsel";
    fs.title = t("fmt_hint");
    fs.innerHTML = FMT_OPTS;
    fs.value = p.fmt;
    fs.onchange = () => { const cp = findCfgPoll(p.id); if (cp) { cp.fmt = fs.value; apply(); } };
    head.appendChild(fs);
    // Default display format for the poll's values (per-cell override: ПКМ).
    const ds = document.createElement("select");
    ds.className = "fmtsel";
    ds.title = t("disp_mode_title");
    ds.innerHTML = `<option value="dec">${t("disp_dec")}</option><option value="hex">${t("disp_hex")}</option><option value="bin">${t("disp_bin")}</option>`;
    ds.value = cfg.dispMode && cfg.dispMode[p.id] ? cfg.dispMode[p.id] : "dec";
    ds.onchange = () => {
      if (!cfg.dispMode) cfg.dispMode = {};
      if (ds.value === "dec") delete cfg.dispMode[p.id]; else cfg.dispMode[p.id] = ds.value;
      updateGridTick(true);
    };
    head.appendChild(ds);
    // Отстыковать таблицу в плавающее окно (отзыв v1.10).
    const fb = document.createElement("button");
    fb.className = "fmtsel floatbtn";
    fb.title = t("float_hint");
    fb.textContent = "\u25a6";
    fb.onclick = (e) => { e.stopPropagation(); floatToggle(p.id); };
    head.appendChild(fb);
    // Второй режим плавающей таблицы (отзыв v1.13): «поверх всего приложения» ↔
    // «в пределах вкладки». Кнопка видна только у отстыкованной таблицы.
    const fm = document.createElement("button");
    fm.className = "fmtsel floatmodebtn";
    fm.title = t("float_mode_hint");
    fm.textContent = "\u29c9";
    fm.hidden = true;
    fm.onclick = (e) => { e.stopPropagation(); floatModeToggle(p.id); };
    head.appendChild(fm);
    // Save as Modbus Poll (.mbp) — byte-preserving for imported tables.
    const mb = document.createElement("button");
    mb.className = "fmtsel";
    mb.textContent = ".mbp ↓";
    mb.title = t("mbp_hint");
    mb.onclick = () => saveMbp(p.id, p.name);
    head.appendChild(mb);
    // Карта mbmap: открыть описания регистров этого соединения.
    if (cn && cn.mbmap) {
      const mapBtn = document.createElement("button");
      mapBtn.type = "button";
      mapBtn.className = "fmtsel mapbtn";
      mapBtn.textContent = t("map_btn");
      mapBtn.title = t("map_open_hint");
      mapBtn.onclick = (e) => { e.stopPropagation(); openMapModal(cn); };
      head.appendChild(mapBtn);
    }
    card.appendChild(head);

    const table = document.createElement("table");
    table.className = "regtable";
    table.innerHTML = `<thead><tr><th>${t("th_addr")}</th><th>${t("th_name")}</th><th>${t("th_value")}</th><th>${t("th_trend")}</th><th>${t("th_unit")}</th><th>${t("th_quality")}</th><th>${t("th_alarm")}</th></tr></thead>`;
    const tb = document.createElement("tbody");
    const rows = (p.rows && p.rows.length) ? p.rows : synthRows(cfgP);
    // Карта mbmap соединения — один раз на карточку (не на каждый тик).
    const mapData = cn && MU ? MU.normalize(cn) : null;
    const mapRegs = mapData ? mapData.registers : null;
    const rowFunc = p.func != null ? p.func : cfgP.func;
    const rec = { stat: head.querySelector(".stat"), rows: new Map(), data: new Map(), cells: new Map() };
    for (const r of rows) {
      const rowKey = p.id + ":" + r.addr;
      const tr = document.createElement("tr");
      tr.className = "row" + (r.blink ? " blink" : "");
      tr.dataset.key = rowKey;
      tr.tabIndex = -1;            // фокусируемая строка: навигация стрелками (v1.14)
      tr._poll = p;
      tr._row = r;
      const mode = dispModeOf(p.id, r.addr);
      const alarm = r.alarm_level && r.alarm_level !== "ok" ? ICO.warn + " " + esc(r.alarm_msg || r.alarm_level) : "";
      // sentinel-строка — не измерение: без спарклайна (mbmap §4.2)
      const spark = r.tag ? "" : sparkline(p.id, r, String(r.scaled != null ? r.scaled : r.raw));
      const alCls = r.alarm_level && r.alarm_level !== "ok" ? "alv-" + r.alarm_level : "";
      tr.innerHTML = `<td class="mono">${r.disp_addr}</td><td><span class="nm">${esc(r.name)}</span></td>
        <td class="mono"><b>${esc(rowDispText(cfgP, r, mode))}</b></td><td>${spark}</td><td>${esc(r.unit)}</td>
        <td class="${r.quality}">${r.quality}</td><td class="${alCls}">${alarm}</td>`;
      // Описание регистра из mbmap: подсказка + кнопка «ⓘ» в ячейке имени.
      const doc = mapRegs ? MU.docByAddress(mapRegs, rowFunc, r.addr) : null;
      const docTip = doc ? [doc.description, doc.comment].filter(Boolean).join(" — ") : "";
      tr.title = docTip ? t("row_write_hint") + "\n" + docTip : t("row_write_hint");
      tr.onclick = () => writeRow(p, r);
      // Тренд: двойной клик по строке или клик по ячейке спарклайна.
      tr.children[3].title = t("trend_open_hint");
      tr.children[3].onclick = (ev) => { ev.stopPropagation(); openTrend(p, r); };
      tr.ondblclick = (ev) => { if (!ev.target.closest(".bitstrip")) openTrend(p, r); };
      // Подпись и цвет строки: двойной клик по имени — переименовать,
      // ПКМ по имени — имя + цвет (отзыв v1.10).
      tr.children[1].title = docTip ? t("row_edit_hint") + "\n" + docTip : t("row_edit_hint");
      tr.children[1].ondblclick = (ev) => { ev.stopPropagation(); rowRename(p, r); };
      tr.children[1].oncontextmenu = (ev) => { ev.preventDefault(); ev.stopPropagation(); rowMenuShow(ev, p, r); };
      if (doc) {
        const info = document.createElement("button");
        info.type = "button";
        info.className = "row-info";
        info.textContent = "\u24d8";
        info.title = t("row_info_hint") + (docTip ? "\n" + docTip : "");
        info.setAttribute("aria-label", tfmt("row_info_label", { name: r.name }));
        info.onclick = (ev) => { ev.stopPropagation(); openMapModal(cn, { doc: doc, pollId: p.id, addr: r.addr }); };
        info.ondblclick = (ev) => ev.stopPropagation();
        info.oncontextmenu = (ev) => ev.stopPropagation();
        info.onkeydown = (ev) => { if (ev.key === "Enter" || ev.key === " ") ev.stopPropagation(); };
        tr.children[1].appendChild(info);
      }
      // ПКМ по значению — цикл dec → hex → bin для этой ячейки.
      tr.children[2].title = t("disp_hint");
      tr.children[2].oncontextmenu = (ev) => { ev.preventDefault(); cycleRowDisp(p.id, r.addr); };
      // Подписанные биты WORD-строки: полоска чипов в ячейке имени; состояния
      // красятся каждый тик без перестройки DOM.
      const labels = bitLabelsOf(cfg, p.id, r.addr);
      let bitstrip = null;
      if (labels && isWordFmt(cfgP.fmt)) {
        bitstrip = document.createElement("div");
        bitstrip.className = "bitstrip";
        const ns = Object.keys(labels).map(Number).sort((a, b) => a - b);
        bitstrip.innerHTML = ns.map((n) => `<span class="bit" data-b="${n}">${esc(labels[n])}</span>`).join("");
        bitstrip.onclick = (ev) => ev.stopPropagation();      // клик по чипу — не запись в строку
        bitstrip.oncontextmenu = (ev) => ev.stopPropagation(); // и не цикл dec/hex/bin
        tr.children[1].appendChild(bitstrip);
      }
      rec.rows.set(rowKey, tr);
      rec.cells.set(rowKey, {
        val: tr.children[2].firstChild, name: tr.children[1],
        nm: tr.children[1].querySelector(".nm"), spark: tr.children[3],
        q: tr.children[5], al: tr.children[6], bits: bitstrip,
      });
      tb.appendChild(tr);
    }
    if (!rows.length) {
      const tr = document.createElement("tr");
      tr.innerHTML = `<td colspan="7" class="empty">${esc(t("no_data"))}</td>`;
      tb.appendChild(tr);
    }
    table.appendChild(tb);
    card.appendChild(table);
    grid.appendChild(card);
    rec.card = card;
    GRID.cards.set(p.id, rec);
    bindCardDrag(card, head, p.id);
    // Плавающая таблица (отзыв: «сделайте перемещаемыми»): состояние в
    // localStorage по workstation, как у окна параметров.
    if (FLOATS[p.id]) floatApply(p.id);
  }
  // Выделение строки (клавиатура) переживает перестройку таблицы.
  kbReapplySel();
}

/* ---- Перемещаемые таблицы: порядок (drag) и плавающие окна ---------------- */
const FLOATS = (() => {
  try { return JSON.parse(localStorage.getItem("mbscada.floats") || "{}"); } catch { return {}; }
})();

function floatSave() {
  try { localStorage.setItem("mbscada.floats", JSON.stringify(FLOATS)); } catch { /* нет storage */ }
}

/** Карточка/панель плавающего окна (v1.23): таблицы мастера (GRID),
    таблицы слейва (#slTables), панель результатов сканера. */
function floatCardOf(pid) {
  const m = GRID.cards.get(pid);
  if (m && m.card) return m.card;
  if (pid === "scanres") return $("scanResPanel");
  return document.querySelector(`#slTables .card[data-poll="${pid}"]`);
}

/** Перетаскивание плавающего окна за шапку (v1.23): позиция сохраняется в
    FLOATS и переживает перезапуск. Мастер, слейв и сканер — один код. */
function bindFloatDrag(card, pid, handle) {
  if (!handle || handle._floatDrag) return;
  handle._floatDrag = true;
  handle.addEventListener("pointerdown", (e) => {
    if (card.dataset.floated !== "1") return;
    if (e.target.closest("select, button, input, .bitstrip, table, summary")) return;
    e.preventDefault();
    try { handle.setPointerCapture(e.pointerId); } catch (err) { /* старые webview */ }
    const sx = e.clientX, sy = e.clientY;
    const x0 = card.offsetLeft, y0 = card.offsetTop;
    const move = (ev) => {
      const nx = x0 + (ev.clientX - sx), ny = y0 + (ev.clientY - sy);
      const w = card.offsetWidth || 480, hh = card.offsetHeight || 300;
      card.style.left = Math.min(Math.max(4, nx), Math.max(4, window.innerWidth - w - 8)) + "px";
      card.style.top = Math.min(Math.max(4, ny), Math.max(4, window.innerHeight - hh - 8)) + "px";
    };
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      FLOATS[pid] = { x: card.offsetLeft, y: card.offsetTop, mode: (FLOATS[pid] || {}).mode || "app" };
      floatSave();
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  });
}

function floatApply(pid) {
  const card = floatCardOf(pid);
  if (!card) return;
  const pos = FLOATS[pid] || { x: 100, y: 80, mode: "app" };
  const mode = pos.mode === "tab" ? "tab" : "app";
  card.classList.add("floated");
  card.classList.toggle("floated-tab", mode === "tab");
  // П. 4 (v0.2): «поверх всего приложения» — карточка живёт в отдельном
  // слое ВНЕ вкладок, поэтому display:none неактивной вкладки её больше
  // не прячет: таблица видна при любой вкладке, как и требует отзыв.
  const layer = $("floatLayer");
  if (layer && mode === "app" && card.parentElement !== layer) {
    layer.appendChild(card);
  }
  // Не вылезать за края: в режиме «вкладка» границы — сама вкладка, иначе окно.
  card.style.left = "0px";
  card.style.top = "0px";
  const w = card.offsetWidth || 480;
  const h = card.offsetHeight || 300;
  const hostW = mode === "tab" ? (card.offsetParent ? card.offsetParent.clientWidth : $("viewTables").clientWidth) : window.innerWidth;
  const hostH = mode === "tab" ? (card.offsetParent ? card.offsetParent.clientHeight : window.innerHeight) : window.innerHeight;
  card.style.left = Math.min(Math.max(4, pos.x), Math.max(4, hostW - w - 8)) + "px";
  card.style.top = Math.min(Math.max(4, pos.y), Math.max(4, hostH - h - 8)) + "px";
  card.style.right = "auto";
  card.dataset.floated = "1";
  const fb = card.querySelector(".floatbtn");
  if (fb) fb.textContent = "\u2756";
  const fm = card.querySelector(".floatmodebtn");
  if (fm) { fm.hidden = false; fm.textContent = mode === "tab" ? "\u2912" : "\u29c9"; }
  // Плавающее окно двигают за шапку; HTML5-drag порядка таблиц выключен.
  const hd = card.querySelector(".card-head") || card.querySelector("h3");
  if (hd && hd.tagName === "DIV") hd.draggable = false;
  bindFloatDrag(card, pid, hd);
}

/** Вернуть карточку в поток таблиц (по порядку pollsOrder) при выходе из
    «поверх всего» — общий код для открепления и смены режима. */
function rehomeCard(card, pid) {
  const grid = $("grid");
  if (!grid) return;
  const order = pollsOrder();
  const idx = order.findIndex((q) => q.id === pid);
  let ref = null;
  if (idx >= 0) {
    for (let i = idx + 1; i < order.length && !ref; i++) {
      const c = (GRID.cards.get(order[i].id) || {}).card;
      if (c && c.parentElement === grid && c.dataset.floated !== "1") ref = c;
    }
  }
  grid.insertBefore(card, ref);
}

/** Переключить режим плавающей таблицы: «поверх всего» ↔ «в пределах вкладки». */
function floatModeToggle(pid) {
  const cur = FLOATS[pid] || { x: 100, y: 80, mode: "app" };
  cur.mode = (cur.mode === "tab") ? "app" : "tab";
  FLOATS[pid] = cur;
  floatSave();
  const layer = $("floatLayer");
  const card = floatCardOf(pid);
  // Возврат во вкладку: мастер — в поток таблиц по порядку, слейв — в свой
  // блок таблиц, сканер — в свою колонку.
  if (cur.mode === "tab" && layer && card && card.parentElement === layer) {
    const kind = card.dataset.floatKind;
    if (kind === "slave") { const wrap = $("slTables"); if (wrap) wrap.appendChild(card); }
    else if (kind === "scanres") { const w = document.querySelector(".scan-wide-col"); if (w) w.appendChild(card); }
    else rehomeCard(card, pid);
  }
  floatApply(pid);
}

function floatToggle(pid) {
  const card = floatCardOf(pid);
  if (!card) return;
  if (card.dataset.floated === "1") {
    card.classList.remove("floated");
    card.classList.remove("floated-tab");
    const fm0 = card.querySelector(".floatmodebtn");
    if (fm0) fm0.hidden = true;
    card.style.left = card.style.top = card.style.right = "";
    card.dataset.floated = "";
    delete FLOATS[pid];
    floatSave();
    // вернуть на место: мастер — в поток таблиц по порядку, слейв —
    // перестроить карточку в своём блоке, сканер — в свою колонку.
    const kind = card.dataset.floatKind || "master";
    if (kind === "slave") { card.remove(); card._sig = null; slaveReadAndFill(); }
    else if (kind === "scanres") { const w = document.querySelector(".scan-wide-col"); if (w) w.appendChild(card); }
    else rehomeCard(card, pid);
    const hd0 = card.querySelector(".card-head");
    if (hd0) hd0.draggable = true;
    const fb = card.querySelector(".floatbtn");
    if (fb) fb.textContent = "\u2588";
  } else {
    card.dataset.floatKind = pid === "scanres" ? "scanres"
      : (card.closest("#slTables") ? "slave" : "master");
    FLOATS[pid] = { x: Math.round(window.innerWidth * 0.55), y: 90, mode: "app" };
    floatSave();
    floatApply(pid);
  }
}

/** Эффективный порядок опросов: из проекта, а без него — из снапшота движка. */
function pollsOrder() {
  return cfg.polls.length ? cfg.polls : (snap && snap.polls ? snap.polls : []);
}

/** Переставить опрос в cfg.polls (порядок = порядок таблиц). */
function movePoll(i, d) {
  const j = i + d;
  if (i < 0 || j < 0 || i >= cfg.polls.length || j >= cfg.polls.length) return;
  const [m] = cfg.polls.splice(i, 1);
  cfg.polls.splice(j, 0, m);
  apply();
}

function bindCardDrag(card, head, pid) {
  // Порядок таблиц: drag за шапку. На полях/кнопках drag выключаем.
  head.draggable = true;
  for (const el of head.querySelectorAll("select, button, input")) {
    el.addEventListener("mousedown", () => { head.draggable = false; });
    el.addEventListener("mouseup", () => { head.draggable = true; });
  }
  head.addEventListener("dragstart", (e) => {
    if (card.dataset.floated === "1") { e.preventDefault(); return; }
    e.dataTransfer.setData("text/plain", String(pid));
    e.dataTransfer.effectAllowed = "move";
    card.classList.add("dragging");
  });
  // Плавающее окно таскаем за заголовок (h2).
  const h2 = head.querySelector("h2");
  if (h2) {
    h2.style.cursor = "move";
    h2.addEventListener("mousedown", (e) => {
      if (card.dataset.floated !== "1") return;
      const sx = e.clientX - card.offsetLeft, sy = e.clientY - card.offsetTop;
      const move = (e2) => {
        const x = Math.max(4, e2.clientX - sx), y = Math.max(4, e2.clientY - sy);
        card.style.left = x + "px";
        card.style.top = y + "px";
        FLOATS[pid] = { ...(FLOATS[pid] || {}), x, y };
      };
      const up = () => {
        floatSave();
        document.removeEventListener("mousemove", move);
        document.removeEventListener("mouseup", up);
      };
      document.addEventListener("mousemove", move);
      document.addEventListener("mouseup", up);
      e.preventDefault();
    });
  }
  head.addEventListener("dragend", () => card.classList.remove("dragging"));
  card.addEventListener("dragover", (e) => {
    if (card.dataset.floated === "1") return;
    e.preventDefault();
    card.classList.add("droptarget");
  });
  card.addEventListener("dragleave", () => card.classList.remove("droptarget"));
  card.addEventListener("drop", (e) => {
    e.preventDefault();
    card.classList.remove("droptarget");
    const srcId = Number(e.dataTransfer.getData("text/plain"));
    if (!srcId || srcId === pid) return;
    const order = pollsOrder();
    const from = order.findIndex((q) => q.id === srcId);
    const to = order.findIndex((q) => q.id === pid);
    if (from < 0 || to < 0) return;
    if (cfg.polls.length) {
      // порядок храним в проекте; без открытого проекта переставляем только DOM
      const [moved] = cfg.polls.splice(from, 1);
      cfg.polls.splice(to, 0, moved);
      apply();
    } else {
      const gridEl = $("grid");
      const toCard = GRID.cards.get(pid).card;
      gridEl.insertBefore(GRID.cards.get(srcId).card, toCard);
    }
    footer(t("grid_reordered"));
  });
}

// Per-tick in-place update of every row cell (no DOM replacement at all).
function updateGridTick() {
  const hiddenView = $("viewTables").hidden;
  const cfgById = {};
  cfg.polls.forEach((q) => { cfgById[q.id] = q; });
  const polls = snap && snap.polls.length ? snap.polls : cfg.polls;
  for (const p of polls) {
    const rec = GRID.cards.get(p.id);
    if (!rec) { GRID.sig = null; renderGrid(); return; }
    const cfgP = cfgById[p.id] || p;
    const rows = (p.rows && p.rows.length) ? p.rows : synthRows(cfgP);
    for (const r of rows) {
      if (hiddenView) {
        // Вкладка таблиц скрыта: копим историю спарклайнов, но DOM/SVG не трогаем
        // (аудит v1.24: раньше каждые 300 мс шёл innerHTML-SVG на каждую строку).
        if (!r.tag) pushSpark(p.id, r, String(r.scaled != null ? r.scaled : r.raw));
        continue;
      }
      const rowKey = p.id + ":" + r.addr;
      const tr = rec.rows.get(rowKey);
      const cell = rec.cells.get(rowKey);
      if (!tr || !cell) { GRID.sig = null; renderGrid(); return; }
      if (tr._blink !== !!r.blink) { tr._blink = !!r.blink; tr.classList.toggle("blink", !!r.blink); }
      if (JUMP.key === rowKey && Date.now() < JUMP.until) {
        if (!tr.classList.contains("flashrow")) tr.classList.add("flashrow");
        if (!JUMP.scrolled) {
          JUMP.scrolled = true;
          setTimeout(() => tr.scrollIntoView({ block: "center", behavior: "smooth" }), 0);
        }
      } else if (tr.classList.contains("flashrow")) {
        tr.classList.remove("flashrow");
      }
      const rs = cfgP.rowStyles ? cfgP.rowStyles[String(r.addr)] : null;
      const fg = r.fg || (rs && rs.fg ? rs.fg : "");
      if (tr._fg !== fg) { tr._fg = fg; tr.style.color = fg; }
      const bg = r.bg || (rs && rs.bg ? rs.bg : "");
      if (tr._bg !== bg) { tr._bg = bg; tr.style.background = bg; }
      const dispTxt = rowDispText(cfgP, r, dispModeOf(p.id, r.addr));
      if (cell._disp !== dispTxt) { cell._disp = dispTxt; cell.val.textContent = dispTxt; }
      // Имя меняем ТОЛЬКО в .nm: полоска именованных бит — соседний узел в <td>
      // (раньше textContent= сносил .bitstrip каждые 300 мс — баг аудита v1.24).
      if (cell.nm && cell._name !== r.name) { cell._name = r.name; cell.nm.textContent = r.name; }
      const svg = sparklineSvgOnly(p.id, r);
      if (cell._spark !== svg) { cell._spark = svg; cell.spark.innerHTML = svg; }
      if (cell.bits) {
        const w = wordValueOf(r);
        const labels = bitLabelsOf(cfg, p.id, r.addr) || {};
        for (const sp of cell.bits.children) {
          const n = Number(sp.dataset.b);
          const on = bitOf(w, n);
          sp.classList.toggle("on", on);
          sp.title = (labels[n] || "") + " = " + (on ? "1" : "0");
        }
        cell.bits.title = bitsTitle(w, labels);
      }
      if (cell._q !== r.quality) { cell._q = r.quality; cell.q.textContent = r.quality; cell.q.className = r.quality; }
      const alTxt = r.alarm_level && r.alarm_level !== "ok" ? ICO.warn + " " + esc(r.alarm_msg || r.alarm_level) : "";
      if (cell._al !== alTxt) {
        cell._al = alTxt;
        cell.al.innerHTML = alTxt;
        cell.al.className = r.alarm_level && r.alarm_level !== "ok" ? "alv-" + r.alarm_level : "";
      }
    }
    if (rec.stat) {
      const stxt = p.last_poll_ms ? p.last_poll_ms.toFixed(1) + " " + t("ms") : "";
      if (rec._stat !== stxt) { rec._stat = stxt; rec.stat.textContent = stxt; }
    }
  }
  if (!hiddenView) {
    updateComputedTick();
    bitPanelTick();
  }
}

function sparklineSvgOnly(pollId, r) {
  if (r.tag) return ""; // sentinel (mbmap §4.2) — не измерение, в тренд не пишем
  const key = pushSpark(pollId, r, String(r.scaled != null ? r.scaled : r.raw));
  return sparkLineSvg(SPARK_HIST[key]);
}

function updateComputedTick() {
  const computed = (snap && snap.computed) || [];
  const cc = GRID.comp;
  if (!cc) return;
  for (const c of computed) {
    const ref = cc.rows.get(c.name);
    if (!ref) continue;
    ref.val.innerHTML = `${esc(c.display)}${c.ok ? "" : ' <span class="calc-err">' + ICO.warn + '</span>'}`;
    ref.expr.innerHTML = `${esc(c.expr)}${c.ok ? "" : " — " + esc(c.err)}`;
    ref.expr.className = "mono " + (c.ok ? "sub" : "calc-err");
    ref.tr.title = c.ok ? "" : (c.err || "");
  }
}

// Card with computed (virtual) tags: name / value / unit / expression.
function computedCard(computed) {
  const card = document.createElement("div");
  card.className = "card";
  const head = document.createElement("div");
  head.className = "card-head";
  head.innerHTML = `<h2>${esc(t("p_calc"))}</h2>
    <span class="meta">${esc(t("calc_card_meta"))}</span>`;
  card.appendChild(head);
  const table = document.createElement("table");
  table.className = "regtable";
  table.innerHTML = `<thead><tr><th>${t("th_name")}</th><th>${t("th_value")}</th><th>${t("th_unit")}</th><th>${t("f_expr")}</th></tr></thead>`;
  const tb = document.createElement("tbody");
  const rec = { rows: new Map() };
  for (const c of computed) {
    const tr = document.createElement("tr");
    tr.className = "calc-row";
    if (!c.ok) tr.title = c.err || "";
    tr.innerHTML = `<td><b>${esc(c.name)}</b></td>
      <td class="mono"><b>${esc(c.display)}</b>${c.ok ? "" : ' <span class="calc-err">' + ICO.warn + '</span>'}</td>
      <td>${esc(c.unit || "")}</td>
      <td class="mono ${c.ok ? "sub" : "calc-err"}">${esc(c.expr)}${c.ok ? "" : " — " + esc(c.err)}</td>`;
    rec.rows.set(c.name, { tr, val: tr.children[1], expr: tr.children[3] });
    tb.appendChild(tr);
  }
  table.appendChild(tb);
  card.appendChild(table);
  GRID.comp = rec;
  return card;
}

// Cheap signatures: skip DOM work when nothing visible changed.
const SIGS = {};
function sigChanged(key, val) {
  const s = JSON.stringify(val);
  if (SIGS[key] === s) return false;
  SIGS[key] = s;
  return true;
}

function renderStats() {
  const box = $("stats");
  const conns = snap ? snap.connections : [];
  // «N с назад» тикают посекундно — обновляем раз в секунду, не каждый тик.
  const secs = snap ? Math.floor(Number(snap.ts_ms) / 1000) : 0;
  if (!sigChanged("stats", [window.LANG, secs, conns, (snap ? snap.polls : []).map((p) => [p.id, p.stats, p.last_poll_ms])])) return;
  box.innerHTML = "";
  if (!conns.length) { box.innerHTML = `<div class="empty">—</div>`; return; }
  const ago = (ts) => ts ? tfmt("ago", { s: Math.max(0, Math.round((snap.ts_ms - ts) / 1000)) }) : "—";
  for (const c of conns) {
    const s = c.stats;
    box.insertAdjacentHTML("beforeend", `
      <div class="stat-line"><span>${esc(c.name)}</span><b class="${s.online ? "good" : "bad"}">${s.online ? "online" : "offline"}</b></div>
      <div class="stat-line"><span>TX / RX</span><b>${s.tx} / ${s.rx}</b></div>
      <div class="stat-line"><span>${t("err_timeouts")}</span><b>${s.errors} / ${s.timeouts}</b></div>
      <div class="stat-line"><span>${t("reconnects")}</span><b>${s.reconnects || 0}</b></div>
      <div class="stat-line"><span>${t("resp")}</span><b>${s.last_ms.toFixed(1)} / ${s.avg_ms.toFixed(1)}</b></div>
      <div class="stat-line"><span>${t("last_ok")}</span><b>${ago(s.last_ok_ts)}</b></div>
      ${s.last_error ? `<div class="stat-line"><span class="bad">${esc(s.last_error)}</span></div>` : ""}`);
    // Per-poll diagnostics (only polls of this connection)
    const polls = (snap ? snap.polls : []).filter((p) => p.conn_id === c.id);
    for (const p of polls) {
      const st = p.stats || { ok: 0, err: 0, last_ok_ts: 0 };
      box.insertAdjacentHTML("beforeend", `
        <div class="stat-line"><span class="sub">· ${esc(p.name)}</span>
          <b class="sub">ok ${st.ok} / err ${st.err} · ${p.last_poll_ms ? p.last_poll_ms.toFixed(1) + " " + t("ms") : "—"} · ${ago(st.last_ok_ts)}</b></div>`);
    }
  }
}

/** Списки значений для фильтров — из того, что реально есть в журнале. */
/** Селект-фильтр: перестраиваем <option> только по сигнатуре (аудит v1.24:
    раньше innerHTML писался каждый тик и закрывал открытый список выбора). */
function fillSelectOptions(sel, items, cur, label) {
  if (!sel) return;
  const sig = window.LANG + "|" + items.join(",") + "|" + (cur || "");
  if (sel.dataset.sig === sig) return;
  sel.dataset.sig = sig;
  sel.innerHTML = `<option value="">${esc(t("lf_all"))}</option>` +
    items.map((n) => `<option value="${n}">${esc(label(n))}</option>`).join("");
  sel.value = cur || "";
}

function fillLogFilters() {
  const log = snap ? snap.log : [];
  const funcs = SlaveUtils.uniqueLogValues(log, "func");
  const units = SlaveUtils.uniqueLogValues(log, "unit");
  fillSelectOptions($("logFunc"), funcs, LOGR.func, (n) => "FC" + n);
  fillSelectOptions($("logUnit"), units, LOGR.unit, (n) => "Slave " + n);
}

function renderLog() {
  const box = $("log");
  const log = (snap ? snap.log : []).filter((e) => SlaveUtils.logPass(e, LOGR.func, LOGR.unit));
  const ent = (e) => e.time + "\u0001" + e.dir + "\u0001" + e.text;
  const top = log.length ? ent(log[0]) : "";
  if (!LOGR.n) {
    box.innerHTML = "";
    for (const e of log.slice(0, 150)) appendLogLine(box, e);
    LOGR.n = Math.min(log.length, 150); LOGR.top = top;
    return;
  }
  if (log.length >= LOGR.n && top === LOGR.top) return; // ничего нового
  const knownIdx = log.slice(0, 80).findIndex((e) => ent(e) === LOGR.top);
  if (log.length < LOGR.n || knownIdx === -1) {
    // рестарт движка / слишком большой сдвиг — полная перерисовка
    box.innerHTML = "";
    for (const e of log.slice(0, 150)) appendLogLine(box, e);
    LOGR.n = Math.min(log.length, 150); LOGR.top = top;
    return;
  }
  // Дописываем только новые записи сверху (новые идут первыми).
  const frag = document.createDocumentFragment();
  for (const e of log.slice(0, knownIdx)) appendLogLine(frag, e);
  box.insertBefore(frag, box.firstChild);
  while (box.children.length > 150) box.removeChild(box.lastChild);
  LOGR.n = Math.min(log.length, 150); LOGR.top = top;
}

function appendLogLine(frag, e) {
  const el = document.createElement("div");
  el.className = "e " + (e.ok ? "" : "bad");
  const tag = e.func != null
    ? `<span class="ltag" title="код функции">FC${e.func}</span>${e.unit != null ? `<span class="ltag" title="slave ID">U${e.unit}</span>` : ""}`
    : "";
  el.innerHTML = `<span class="dir">${e.time}</span><span class="dir">${e.dir}</span>${tag} ${esc(e.text)}`;
  frag.appendChild(el);
}
const LOGR = { n: 0, top: "", func: "", unit: "" };

function bindLogFilters() {
  const apply = () => {
    LOGR.func = ($("logFunc") && $("logFunc").value) || "";
    LOGR.unit = ($("logUnit") && $("logUnit").value) || "";
    LOGR.n = 0;      // смена фильтра = полная перерисовка
    LOGR.top = "";
    renderLog();
  };
  const f = $("logFunc"), u = $("logUnit");
  if (f) f.onchange = apply;
  if (u) u.onchange = apply;
}

/** Тик MQTT-статуса: брокер может быть недоступен — не спамим ошибками. */
async function mqttTick() {
  if (!hasTauri) return;
  const g = cfg.mqtt;
  if (!g || !g.enabled) return;
  try {
    mqttRenderStatus(await invoke("mqtt_status"));
  } catch { /* старая сборка без команды */ }
}

function fillSelectors() {
  const conns = cfg.connections;
  const pConn = $("pConn");
  if (pConn.dataset.n !== String(conns.length)) {
    pConn.dataset.n = conns.length;
    pConn.innerHTML = conns.map((c) => `<option value="${c.id}">${esc(c.name)}</option>`).join("");
  }
  fillRegSelects();
  // Enum pickers in the rule form follow the selected register's .mbmap/poll
  // enum tables; signature-cached, so a tick with unchanged enums is cheap.
  syncRuleEnumUI();
  // Picker окна параметров: перестраиваем при изменении опросов/тэгов.
  const wp = $("watchPick");
  if (wp) {
    const wsig = cfg.polls.map((p) => `${p.id}:${p.start}:${p.qty}`).join("|") +
      "#" + (cfg.computed || []).map((c) => c.name).join(",");
    if (wp.dataset.sig !== wsig) { wp.dataset.sig = wsig; watchFillPicker(); }
  }
}

function stepOf(fmt) { return fmtRegs(fmt); }
function applyAddrMode(mode) {
  for (const p of cfg.polls) {
    const raw = (p.raw_start != null) ? p.raw_start : p.start;
    let start = raw;
    let notation = mode;
    if (mode === "4x" && raw >= 0x4000 && raw <= 0x4fff) start = raw - 0x4000;
    else if (mode === "4xxxx" && raw >= 40001 && raw <= 49999) start = raw - 40001;
    else if (mode === "base1") notation = "";
    p.start = start;
    p.raw_start = raw;
    p.notation = notation;
    p.base_one = (mode === "base1");
  }
}
function dispAddr(cp, addr) {
  const n = cp.notation || "";
  if (n === "4x") return "4x" + addr.toString(16).toUpperCase().padStart(4, "0");
  if (n === "3x") return "3x" + addr.toString(16).toUpperCase().padStart(4, "0");
  if (n === "1x") return "1x" + addr.toString(16).toUpperCase().padStart(4, "0");
  if (n === "4xxxx") return String(40001 + addr);
  if (n === "3xxxx") return String(30001 + addr);
  return String(cp.base_one ? addr + 1 : addr);
}
function findCfgPoll(id) { return cfg.polls.find((p) => p.id === id); }
function editPoll(p) {
  editingPoll = p;
  $("pName").value = p.name;
  $("pConn").value = p.conn_id;
  // П. 1 (v0.2): «свой Slave ID» — явный флажок вместо загадочного нуля:
  // выключено → опрос наследует адрес соединения (slave = 0).
  const own = p.slave > 0;
  $("pSlaveOwn").checked = own;
  $("pSlave").disabled = !own;
  $("pSlave").value = own ? p.slave : 1;
  $("pFunc").value = p.func;
  $("pStart").value = (p.raw_start != null) ? p.raw_start : p.start;
  $("pQty").value = p.qty;
  $("pScan").value = p.scan_ms;
  $("pFmt").value = p.fmt;
  $("pMult").value = p.mult;
  $("pDiv").value = p.div;
  $("pOffset").value = p.offset;
  $("pUnit").value = p.unit || "";
  $("pBase").checked = !!p.base_one;
  $("detPoll").open = true;
  $("btnPollSubmit").textContent = t("edit_poll");
  $("btnPollCancel").hidden = false;
}
function endPollEdit() {
  editingPoll = null;
  $("pSlaveOwn").checked = false;
  $("pSlave").disabled = true;
  $("pSlave").value = 1; // новый полл по умолчанию следует за соединением
  $("btnPollSubmit").textContent = t("b_add_poll");
  $("btnPollCancel").hidden = true;
}
function regLabel(p, addr) {
  return (p.labels && p.labels[String(addr)]) || `${p.name}[${addr}]`;
}
/** Варианты привязки: регистры каждого опроса, с ИМЕНЕМ ДИАПАЗОНА в строке
    (п. 2 отзыва v0.2, раунд 3: «в выпадающем списке будет имя диапазона»).
    Битовых строк в списке нет — бит выбирается в свойствах элемента. */
function regOptionsHTML() {
  const opts = [];
  for (const p of cfg.polls) {
    const step = stepOf(p.fmt);
    const n = Math.max(1, Math.floor((p.qty || 1) / step));
    for (let i = 0; i < n; i++) {
      const addr = (p.start || 0) + i * step;
      opts.push(`<option value="${p.id}:${addr}">${esc(p.name)} · ${addr} — ${esc(regLabel(p, addr))}</option>`);
    }
  }
  return opts.join("");
}
function fillRegSelects() {
  const sig = cfg.polls.map((p) => `${p.id}:${p.start}:${p.qty}`).join("|") +
    "#" + (cfg.computed || []).map((c) => c.name).join(",");
  const el = $("rReg");
  if (el && el.dataset.sig !== sig) {
    el.dataset.sig = sig;
    el.innerHTML = regOptionsHTML();
  }
  // Пикер виджетов дополнительно знает вычисляемые тэги (только чтение).
  const wsel = $("wReg");
  if (wsel && wsel.dataset.sig !== sig) {
    wsel.dataset.sig = sig;
    let html = regOptionsHTML();
    if ((cfg.computed || []).length) {
      html += `<optgroup label="${esc(t("watch_group_calc"))}">` +
        cfg.computed.map((c) => `<option value="calc:${esc(c.name)}">∑ ${esc(c.name)}</option>`).join("") +
        `</optgroup>`;
    }
    wsel.innerHTML = html;
  }
}

/* --------------------------------------------------------------- actions -- */
async function apply() {
  try { if (hasTauri) await invoke("apply_config", { cfg }); } catch (e) { footer(String(e), true); }
  render();
}

async function startPolling() {
  try { if (hasTauri) await invoke("start"); refresh(); } catch (e) { footer(String(e), true); }
}
async function stopPolling() {
  try { if (hasTauri) await invoke("stop"); refresh(); } catch (e) { footer(String(e), true); }
}

async function writeRow(poll, row) {
  if (!hasTauri) return;
  const cfgP = findCfgPoll(poll.id) || poll;
  const fmt = cfgP.fmt || "u16";
  if (Number(poll.func) === 4) { footer(t("wr_input_ro"), true); return; }
  const isBits = Number(poll.func) === 1 || Number(poll.func) === 2;
  const regs0 = row.regs && row.regs.length ? row.regs : [row.raw];
  // Текущее значение — в том виде, в котором его удобно ввести:
  // float/32-бит — инженерное значение, hex/bin — биты регистров.
  const cur = isBits ? (row.raw ? "1" : "0")
    : (fmt === "hex" || fmt === "hex16") ? regBitsText(regs0, "hex")
    : (fmt === "hex32") ? regBitsText(regs0, "hex")
    : (fmt === "bin" || fmt === "bin16") ? regBitsText(regs0, "bin")
    : (fmt === "ascii16") ? String.fromCharCode((row.raw >> 8) & 0xff, row.raw & 0xff)
    : String(row.scaled != null ? row.scaled : (row.value != null ? row.value : row.raw));
  // Подписи enum (mbmap §4.1): 16-битные форматы показывают список
  // «подпись (raw)» вместо ручного ввода значения.
  const enums = cfgP.enums || {};
  const enumKeys = Object.keys(enums);
  const enumOk = enumKeys.length > 0 && !isBits && is16Fmt(fmt);
  // Карта mbmap: описание/доступ/ед./пределы под заголовком окна записи.
  const wconn = cfg.connections.find((c) => c.id === (poll.conn_id != null ? poll.conn_id : cfgP.conn_id));
  const wdoc = MU && wconn && wconn.mbmap
    ? MU.docByAddress(wconn, poll.func != null ? poll.func : cfgP.func, row.addr)
    : null;
  openValueModal(
    tfmt("write_title", { func: FUNC[poll.func] || poll.func, addr: row.disp_addr, name: row.name, cur }) + " [" + (FMTL[fmt] || fmt) + "]",
    enumOk ? enumCurrentKey(enums, row, fmt) : cur,
    async (val) => {
      try {
        if (enumOk) {
          // ключ подписи — raw-значение: для swapped-порядка сворачиваем биты
          let reg = ((Number(val) % 65536) + 65536) % 65536;
          if (fmt === "u16_swapped" || fmt === "i16_swapped") {
            reg = ((reg & 0xff) << 8) | ((reg >> 8) & 0xff);
          }
          await invoke("write_value", { pollId: poll.id, addr: row.addr, value: reg });
          refresh();
          return;
        }
        if (isBits) {
          await invoke("write_value", { pollId: poll.id, addr: row.addr, value: Number(val) ? 1 : 0 });
        } else {
          // Пределы карты write_min/write_max (mbmap §4.5) — проверяем
          // инженерное значение до конвертации в raw (движок проверит ещё раз).
          const lim = limitHint(cfgP, val);
          if (lim) { footer(lim, true); return; }
          // regEncode пакует значение в регистры по fmt (float -> 2 регистра
          // с учётом порядка слов, i16 -> допкод, hex/bin — парсит префиксы).
          const regs = regEncode(val, fmt);
          if (regs.length === 1) await invoke("write_value", { pollId: poll.id, addr: row.addr, value: regs[0] });
          else await invoke("write_multi", { pollId: poll.id, addr: row.addr, values: regs });
        }
        refresh();
      } catch (e) { footer(String(e), true); }
    },
    null,
    enumOk ? enumKeys
      .sort((a, b) => Number(a) - Number(b))
      .map((k) => ({ v: k, label: `${enums[k]} (${k})` }))
    : null,
    wdoc ? mapDocSummaryHTML(wdoc) : ""
  );
}

function is16Fmt(fmt) {
  return fmt === "u16" || fmt === "i16" || fmt === "hex" || fmt === "bin"
    || fmt === "u16_swapped" || fmt === "i16_swapped";
}

/* Raw-значение строки с учётом порядка байтов формата — по нему ищется
   ключ enum-таблицы (движок сравнивает так же, см. format::raw_int). */
function enumRawOf(row, fmt) {
  const r = row.raw || 0;
  if (fmt === "u16_swapped" || fmt === "i16_swapped") {
    return ((r & 0xff) << 8) | ((r >> 8) & 0xff);
  }
  return r;
}

function enumCurrentKey(enums, row, fmt) {
  if (row.tag) {
    const hit = Object.keys(enums).find((k) => enums[k] === row.tag);
    if (hit != null) return hit;
  }
  let v = enumRawOf(row, fmt);
  if ((fmt === "i16" || fmt === "i16_swapped") && v >= 32768) v -= 65536;
  return String(v);
}

/* Проверка пределов записи карты (mbmap §4.5): значение вводится в
   инженерных единицах; hex/bin — это уже raw, их не ограничиваем. */
function limitHint(cfgP, val) {
  const min = cfgP.write_min, max = cfgP.write_max;
  if (min == null && max == null) return null;
  if (/^0x/i.test(val) || /^0b/i.test(val)) return null;
  const v = parseFloat(val);
  if (!Number.isFinite(v)) return null;
  if (min != null && v < min) return tfmt("wr_below_min", { v, min });
  if (max != null && v > max) return tfmt("wr_above_max", { v, max });
  return null;
}

function openValueModal(title, value, cb, okLabel, options, infoHTML) {
  const m = $("modal"), inp = $("modalInput"), okBtn = $("modalOk"), sel = $("modalSelect");
  const info = $("modalInfo");
  const prevOk = okBtn.textContent;
  if (okLabel) okBtn.textContent = okLabel;
  $("modalTitle").textContent = title;
  if (info) {
    info.innerHTML = infoHTML || "";
    info.hidden = !infoHTML;
  }
  const useSelect = Array.isArray(options) && options.length > 0;
  inp.hidden = useSelect;
  sel.hidden = !useSelect;
  if (useSelect) {
    sel.innerHTML = options.map((o) => `<option value="${esc(o.v)}">${esc(o.label)}</option>`).join("");
    sel.value = String(value);
  } else {
    inp.value = value;
  }
  kbOverlayOpen("modal");
  m.hidden = false;
  const active = useSelect ? sel : inp;
  setTimeout(() => { active.focus(); if (!useSelect) inp.select(); }, 0);
  const done = (okPressed) => {
    if (m.hidden) return;
    m.hidden = true;
    okBtn.textContent = prevOk;
    okBtn.onclick = null;
    $("modalCancel").onclick = null;
    inp.onkeydown = null;
    sel.onkeydown = null;
    if (info) { info.innerHTML = ""; info.hidden = true; }
    kbOverlayClose("modal");
    if (okPressed) cb(useSelect ? sel.value : inp.value);
  };
  okBtn.onclick = () => done(true);
  $("modalCancel").onclick = () => done(false);
  active.onkeydown = (e) => {
    if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); done(true); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); done(false); }
  };
}

/* ============================================ mbmap register-map browser -- */
const MAPV = { conn: null, focusDoc: null, focusDone: false, prevFocus: null, selKey: null, collapsed: null };

function mapAreaLabel(a) {
  const k = MAP_AREA_LABEL[a];
  return k ? t(k) : (a || "");
}

function mapAccessLabel(a) {
  const k = MAP_ACCESS_LABEL[a];
  return k ? t(k) : (a || "");
}

function mapDocKey(doc) {
  return (doc && doc.name || "") + "|" +
    (doc && doc.address != null ? doc.address : "") + "|" +
    (doc && doc.raw_address != null ? doc.raw_address : "");
}

function mapAddrText(doc) {
  if (!doc) return "";
  if (doc.raw_address != null && doc.address != null) {
    return tfmt("map_addr_raw_proto", { raw: doc.raw_address, proto: doc.address });
  }
  if (doc.address != null) return tfmt("map_addr_proto", { proto: doc.address });
  if (doc.raw_address != null) return tfmt("map_addr_raw", { raw: doc.raw_address });
  return "";
}

function mapWriteText(doc) {
  if (!doc) return "";
  if (doc.write_min != null && doc.write_max != null) {
    return tfmt("map_write_bounds", { min: doc.write_min, max: doc.write_max });
  }
  if (doc.write_min != null) return tfmt("map_write_min", { min: doc.write_min });
  if (doc.write_max != null) return tfmt("map_write_max", { max: doc.write_max });
  return "";
}

function mapMetaItem(label, value) {
  if (value == null || String(value) === "") return "";
  return `<div class="map-meta-item"><span class="map-k">${esc(label)}</span><span class="map-v">${esc(value)}</span></div>`;
}

// Compact passport header for the map modal and the report modal.
function mapMetaHTML(conn, compact) {
  const m = MU ? MU.normalize(conn) : null;
  if (!m) return "";
  // Паспорт: сначала производитель/модель, затем ОПИСАНИЕ и заметки (чтобы
  // они были видны даже в невысоком окне), технические поля — ниже.
  const head = [];
  const vm = [m.vendor, m.model].filter(Boolean).join(" ");
  if (vm) head.push(mapMetaItem(t("map_meta_vendor_model"), vm));
  if (m.models.length) head.push(mapMetaItem(t("map_meta_models"), m.models.join(", ")));
  const tail = [];
  if (m.revision != null) tail.push(mapMetaItem(t("map_meta_revision"), m.revision));
  if (m.revised) tail.push(mapMetaItem(t("map_meta_revised"), m.revised));
  if (m.firmware) tail.push(mapMetaItem(t("map_meta_firmware"), m.firmware));
  if (m.firmware_min || m.firmware_max) {
    tail.push(mapMetaItem(t("map_meta_firmware_range"),
      (m.firmware_min || "?") + "\u2026" + (m.firmware_max || "?")));
  }
  if (!compact && m.source) tail.push(mapMetaItem(t("map_meta_source"), m.source));
  if (!compact && m.vendor_website) tail.push(mapMetaItem(t("map_meta_website"), m.vendor_website));
  if (!compact && m.identify) {
    const id = m.identify;
    const fn = id.function != null ? id.function : "?";
    const n = Array.isArray(id.fields) ? id.fields.length : 0;
    tail.push(mapMetaItem(t("map_meta_identify"), tfmt("map_meta_identify_val", { func: fn, n })));
  }
  let html = "";
  if (head.length) html += `<div class="map-meta-grid">${head.join("")}</div>`;
  if (m.description) {
    html += `<div class="map-meta-desc"><span class="map-k">${esc(t("map_meta_desc"))}</span><div>${esc(m.description)}</div></div>`;
  }
  if (m.notes.length) {
    html += `<div class="map-notes-wrap"><span class="map-k">${esc(t("map_meta_notes"))}</span><ul class="map-notes">` +
      m.notes.map((n) => `<li>${esc(n)}</li>`).join("") + `</ul></div>`;
  }
  if (tail.length) html += `<div class="map-meta-grid">${tail.join("")}</div>`;
  if (!html) html = `<div class="empty">${esc(t("map_meta_none"))}</div>`;
  return html;
}

// Compact description/access/unit/limits block shown inside the write modal.
function mapDocSummaryHTML(doc) {
  if (!doc) return "";
  const chips = [];
  if (doc.access) {
    chips.push(`<span class="map-info-chip">${esc(t("map_field_access"))}: ${esc(mapAccessLabel(doc.access))}</span>`);
  }
  if (doc.unit) {
    chips.push(`<span class="map-info-chip">${esc(t("map_field_unit"))}: ${esc(doc.unit)}</span>`);
  }
  const wr = mapWriteText(doc);
  if (wr) chips.push(`<span class="map-info-chip">${esc(wr)}</span>`);
  else if (doc.access && doc.access.indexOf("W") >= 0) {
    chips.push(`<span class="map-info-chip">${esc(t("map_write_none"))}</span>`);
  }
  let h = "";
  if (chips.length) h += `<div class="map-info-chips">${chips.join("")}</div>`;
  if (doc.description) {
    h += `<div class="map-info-line"><span class="map-k">${esc(t("map_field_desc"))}</span> ${esc(doc.description)}</div>`;
  }
  if (doc.comment) {
    h += `<div class="map-info-line"><span class="map-k">${esc(t("map_field_comment"))}</span> ${esc(doc.comment)}</div>`;
  }
  return h;
}

function mapEnumKeys(labels) {
  const keys = labels ? Object.keys(labels) : [];
  return keys.sort((a, b) => {
    const na = Number(a), nb = Number(b);
    return Number.isFinite(na) && Number.isFinite(nb) ? na - nb : (a < b ? -1 : a > b ? 1 : 0);
  });
}

function mapPartHTML(p) {
  const meta = [];
  if (p.offset != null) meta.push(tfmt("map_part_offset", { off: p.offset }));
  if (p.bit != null) meta.push(tfmt("map_part_bit", { bit: p.bit }));
  if (p.bits != null) meta.push(tfmt("map_part_bits", { bits: p.bits }));
  if (p.length != null) meta.push(tfmt("map_part_len", { len: p.length }));
  if (p.type_name) meta.push(p.type_name);
  const en = MU.enumText(p.enum_labels);
  return `<li><b>${esc(p.name || t("map_unnamed"))}</b>` +
    (meta.length ? ` <span class="map-part-meta">${esc(meta.join(" \u00b7 "))}</span>` : "") +
    (p.description ? `<div class="map-part-desc">${esc(p.description)}</div>` : "") +
    (en ? `<div class="map-enum-line">${esc(t("map_field_enums"))}: ${esc(en)}</div>` : "") +
    `</li>`;
}

function mapDocHTML(doc) {
  const access = doc.access || "";
  const area = doc.area || (MU.AREA_BY_FUNC && doc.func != null ? MU.AREA_BY_FUNC[doc.func] : "") || "";
  let areaTxt = area ? mapAreaLabel(area) : "";
  if (!areaTxt && doc.func != null) areaTxt = "FC " + String(doc.func).padStart(2, "0");
  const dims = [];
  if (doc.length != null) dims.push(tfmt("map_part_len", { len: doc.length }));
  if (doc.bit != null) dims.push(tfmt("map_part_bit", { bit: doc.bit }));
  if (doc.bits != null) dims.push(tfmt("map_part_bits", { bits: doc.bits }));
  const typeTxt = [doc.type_name, dims.join(" \u00b7 ")].filter(Boolean).join(" \u00b7 ");
  const fwTxt = (doc.firmware_min || doc.firmware_max)
    ? (doc.firmware_min || "?") + "\u2026" + (doc.firmware_max || "?") : "";
  const skipped = doc.imported === false;
  const rows = [
    mapKv(t("map_field_addr"), mapAddrText(doc)),
    mapKv(t("map_field_type"), typeTxt),
    mapKv(t("map_field_access"), mapAccessLabel(access)),
    mapKv(t("map_field_unit"), doc.unit),
    mapKv(t("map_field_scale"), doc.scale != null ? String(doc.scale) : ""),
    mapKv(t("map_field_offset"), doc.offset != null ? String(doc.offset) : ""),
    mapKv(t("map_field_write"), mapWriteText(doc)),
    mapKv(t("map_field_role"), doc.role),
    mapKv(t("map_field_fw"), fwTxt),
    skipped ? mapKv(t("map_field_skip"), doc.skip_reason || t("map_skipped")) : "",
  ].filter(Boolean).join("");
  const desc = doc.description
    ? `<div class="map-doc-desc"><span class="map-k">${esc(t("map_field_desc"))}</span><div>${esc(doc.description)}</div></div>`
    : "";
  const comment = doc.comment
    ? `<div class="map-doc-comment"><span class="map-k">${esc(t("map_field_comment"))}</span><div>${esc(doc.comment)}</div></div>`
    : "";
  const parts = doc.parts && doc.parts.length
    ? `<div class="map-parts-wrap"><div class="map-subhead">${esc(t("map_field_parts"))} <span class="map-group-count">${doc.parts.length}</span></div><ul class="map-parts">${doc.parts.map(mapPartHTML).join("")}</ul></div>`
    : "";
  const enumKeys = mapEnumKeys(doc.enum_labels);
  const enums = enumKeys.length
    ? `<div class="map-enums-wrap"><div class="map-subhead">${esc(t("map_field_enums"))} <span class="map-group-count">${enumKeys.length}</span></div><ul class="map-enums">${enumKeys.map((k) => `<li><code>${esc(k)}</code> <span>${esc(doc.enum_labels[k])}</span></li>`).join("")}</ul></div>`
    : "";
  const label = (doc.name || t("map_unnamed")) + (doc.description ? " \u2014 " + doc.description : "");
  return `<article class="map-doc${skipped ? " is-skipped" : ""}" tabindex="0" role="group" aria-expanded="true" data-key="${esc(mapDocKey(doc))}" aria-label="${esc(label)}">
    <div class="map-doc-head">
      <b class="map-doc-name">${esc(doc.name || t("map_unnamed"))}</b>
      ${access ? `<span class="map-badge acc-${esc(access.toLowerCase())}" title="${esc(mapAccessLabel(access))}">${esc(access)}</span>` : ""}
      ${areaTxt ? `<span class="map-badge area">${esc(areaTxt)}</span>` : ""}
      ${skipped ? `<span class="map-badge skip">${esc(t("map_skipped"))}</span>` : ""}
    </div>
    <div class="map-doc-grid">${rows}</div>
    ${desc}${comment}${parts}${enums}
  </article>`;
}

function mapKv(label, value) {
  if (value == null || String(value) === "") return "";
  return `<div class="map-kv"><span class="map-k">${esc(label)}</span><span class="map-v">${esc(value)}</span></div>`;
}

function fillMapGroups(m) {
  const sel = $("mapGroup");
  if (!sel || !MU) return;
  const cur = sel.value;
  const groups = MU.groupDocs(m.registers).map((g) => g.group).filter(Boolean);
  sel.innerHTML = `<option value="">${esc(t("map_all"))}</option>` +
    groups.map((g) => `<option value="${esc(g)}">${esc(g)}</option>`).join("");
  sel.value = groups.indexOf(cur) >= 0 ? cur : "";
}

function renderMapModal() {
  if (!MAPV.conn || !MU) return;
  const m = MU.normalize(MAPV.conn);
  if (!m) return;
  const title = $("mapTitle");
  if (title) title.textContent = t("map_title") + " \u2014 " + (MAPV.conn.name || "");
  const meta = $("mapMeta");
  if (meta) meta.innerHTML = mapMetaHTML(MAPV.conn, false);
  const all = m.registers;
  const filters = {
    group: $("mapGroup") ? $("mapGroup").value : "",
    area: $("mapArea") ? $("mapArea").value : "",
    access: $("mapAccess") ? $("mapAccess").value : "",
  };
  const found = MU.searchDocs(all, $("mapSearch") ? $("mapSearch").value : "", filters);
  const skipped = all.filter((d) => d.imported === false).length;
  const count = $("mapCount");
  if (count) {
    count.textContent = tfmt("map_count", { shown: found.length, total: all.length }) +
      (skipped ? " \u00b7 " + tfmt("map_count_skip", { n: skipped }) : "");
  }
  const body = $("mapBody");
  if (!body) return;
  if (!all.length) {
    body.innerHTML = `<div class="map-empty">${esc(t("map_empty"))}</div>`;
    return;
  }
  if (!found.length) {
    body.innerHTML = `<div class="map-empty">${esc(t("map_no_results"))}</div>`;
    return;
  }
  const groups = MU.groupDocs(found);
  body.innerHTML = groups.map((g) =>
    `<section class="map-group"><h4 class="map-group-head"><span>${esc(g.group || t("map_ungrouped"))}</span><span class="map-group-count">${g.count}</span></h4>${g.docs.map(mapDocHTML).join("")}</section>`
  ).join("");
  // Keyboard state (selected card / collapsed details) survives search and
  // filter re-renders; on open both are reset.
  if (!MAPV.collapsed) MAPV.collapsed = new Set();
  for (const el of body.querySelectorAll(".map-doc")) {
    const key = el.dataset.key;
    const collapsed = MAPV.collapsed.has(key);
    el.classList.toggle("is-collapsed", collapsed);
    el.setAttribute("aria-expanded", collapsed ? "false" : "true");
    if (MAPV.selKey && key === MAPV.selKey) {
      el.classList.add("is-selected");
      el.setAttribute("aria-current", "true");
    } else {
      el.classList.remove("is-selected");
      el.removeAttribute("aria-current");
    }
  }
  if (MAPV.focusDoc && !MAPV.focusDone) {
    const key = mapDocKey(MAPV.focusDoc);
    const el = Array.from(body.querySelectorAll(".map-doc")).find((x) => x.dataset.key === key);
    if (el) {
      MAPV.focusDone = true;
      el.classList.add("map-doc-focus");
      try { el.scrollIntoView({ block: "center" }); } catch (e) { /* ignore */ }
      setTimeout(() => { try { el.focus({ preventScroll: true }); } catch (e) { /* ignore */ } }, 0);
    }
  }
}

function mapDocByKey(key) {
  if (!MAPV.conn || !MU || !key) return null;
  const m = MU.normalize(MAPV.conn);
  if (!m) return null;
  for (const d of (m.registers || [])) if (mapDocKey(d) === key) return d;
  return null;
}

const MAP_FUNC_AREA = { 1: "coil", 2: "discrete", 3: "holding", 4: "input" };

/** Найти живой опрос и строку таблицы, покрывающие регистр карты (для записи
    из браузера карты тем же окном, что и Enter по строке таблицы). */
function mapFindPollRow(doc) {
  if (!MAPV.conn || !doc) return null;
  const connId = MAPV.conn.id;
  const addr = doc.address != null ? Number(doc.address) : (doc.raw_address != null ? Number(doc.raw_address) : NaN);
  if (!isFinite(addr)) return null;
  const wantArea = doc.area || (doc.func != null ? (MAP_FUNC_AREA[Number(doc.func)] || "") : "");
  const polls = Array.isArray(cfg.polls) ? cfg.polls : [];
  for (const p of polls) {
    if (!p) continue;
    if (String(p.conn_id) !== String(connId)) continue;
    const pf = p.func != null ? Number(p.func) : NaN;
    if (doc.func != null && isFinite(pf) && Number(doc.func) !== pf) continue;
    if (wantArea && isFinite(pf) && MAP_FUNC_AREA[pf] && MAP_FUNC_AREA[pf] !== wantArea) continue;
    const start = Number(p.start != null ? p.start : p.raw_start);
    const qty = Number(p.qty || 0);
    if (!isFinite(start) || !(qty > 0)) continue;
    if (!(addr >= start && addr < start + qty)) continue;
    const rowEl = kbGridRows().find((tr) =>
      tr._poll && String(tr._poll.id) === String(p.id) &&
      tr._row && Number(tr._row.addr) === addr);
    if (rowEl && rowEl._row) return { poll: rowEl._poll, row: rowEl._row, tr: rowEl };
  }
  return null;
}

function mapAnnounce(text) {
  const st = $("mapStatus");
  if (st) st.textContent = String(text || "");
}

function mapPaintSelected(cardEl) {
  const body = $("mapBody");
  if (!body) return;
  for (const el of body.querySelectorAll(".map-doc")) {
    const on = el === cardEl;
    el.classList.toggle("is-selected", on);
    if (on) el.setAttribute("aria-current", "true");
    else el.removeAttribute("aria-current");
  }
}

/** Enter на карточке регистра: доступен для записи и есть живой опрос —
    открыть окно записи; иначе выбрать карточку и раскрыть её описание. */
function mapActivateCard(cardEl) {
  if (!cardEl) return;
  const key = cardEl.dataset.key;
  const doc = mapDocByKey(key);
  if (!doc) return;
  const access = String(doc.access || "").toUpperCase();
  if (access.indexOf("W") >= 0) {
    const hit = mapFindPollRow(doc);
    if (hit) {
      MAPV.selKey = key;
      if (MAPV.collapsed) MAPV.collapsed.delete(key);
      cardEl.classList.remove("is-collapsed");
      cardEl.setAttribute("aria-expanded", "true");
      mapPaintSelected(cardEl);
      mapAnnounce(doc.name || t("map_unnamed"));
      writeRow(hit.poll, hit.row);
      return;
    }
  }
  MAPV.selKey = key;
  if (MAPV.collapsed) MAPV.collapsed.delete(key);
  cardEl.classList.remove("is-collapsed");
  cardEl.setAttribute("aria-expanded", "true");
  mapPaintSelected(cardEl);
  try { cardEl.scrollIntoView({ block: "nearest" }); } catch (e) {}
  mapAnnounce((doc.name || t("map_unnamed")) +
    (doc.description ? " \u2014 " + doc.description : ""));
}

/** Space на карточке (или клик по её заголовку): свернуть/развернуть описание. */
function mapToggleCard(cardEl) {
  if (!cardEl) return;
  const key = cardEl.dataset.key;
  if (!MAPV.collapsed) MAPV.collapsed = new Set();
  const collapsed = !MAPV.collapsed.has(key);
  if (collapsed) MAPV.collapsed.add(key); else MAPV.collapsed.delete(key);
  cardEl.classList.toggle("is-collapsed", collapsed);
  cardEl.setAttribute("aria-expanded", collapsed ? "false" : "true");
  const doc = mapDocByKey(key);
  mapAnnounce(((doc && doc.name) || t("map_unnamed")) + " \u2014 " +
    t(collapsed ? "map_collapsed" : "map_expanded"));
}

function mapFocusables() {
  const modal = $("mapModal");
  const box = modal ? modal.querySelector(".map-box") : null;
  if (!box) return [];
  return Array.from(box.querySelectorAll(
    'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex="0"]'
  )).filter((el) => el.getClientRects().length > 0 && !el.closest("[hidden]"));
}

/** Клавиатура в окне карты: / — поиск, ↑↓ Home End — карточки,
    Enter — запись/выбор, Space — свернуть/развернуть, Tab — внутри окна,
    Esc не перехватываем (закрывает kbEsc и возвращает фокус открывшему). */
function mapKeyDown(ev) {
  if (!UK) return;
  const modal = $("mapModal");
  if (!modal || modal.hidden) return;
  const body = $("mapBody");
  const cards = body ? Array.from(body.querySelectorAll(".map-doc")) : [];
  const tgt = ev.target || {};
  const tag = String(tgt.tagName || "").toUpperCase();
  const field = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || tgt.isContentEditable === true;
  const fieldKind = field ? (tgt.id === "mapSearch" ? "search" : "filter") : null;
  const cardEl = tgt.closest ? tgt.closest(".map-doc") : null;
  const index = cardEl ? cards.indexOf(cardEl) : -1;
  if (ev.key === "Tab") {
    const els = mapFocusables();
    if (!els.length) return;
    const cur = els.indexOf(document.activeElement);
    let next;
    if (cur < 0) next = ev.shiftKey ? els.length - 1 : 0;
    else next = UK.tabWrap(ev.shiftKey, cur, els.length);
    if (next < 0) return;
    ev.preventDefault();
    try { els[next].focus({ preventScroll: true }); } catch (e) { try { els[next].focus(); } catch (e2) {} }
    return;
  }
  const res = UK.mapAction(ev, { count: cards.length, index, field, fieldKind, onCard: !!cardEl });
  if (!res || res.action === "pass") return;
  if (res.action === "empty") { ev.preventDefault(); return; }
  if (res.action === "search") {
    ev.preventDefault();
    const s = $("mapSearch");
    if (s) { s.focus(); if (s.select) s.select(); }
    return;
  }
  if (res.action === "card") {
    ev.preventDefault();
    const el = cards[res.index];
    if (el) {
      try { el.focus({ preventScroll: true }); el.scrollIntoView({ block: "nearest" }); }
      catch (e) { try { el.focus(); } catch (e2) {} }
    }
    return;
  }
  if (res.action === "activate") { ev.preventDefault(); mapActivateCard(cardEl); return; }
  if (res.action === "toggle") { ev.preventDefault(); mapToggleCard(cardEl); return; }
}

function openMapModal(conn, opts) {
  if (!MU) { footer(t("map_no_map"), true); return; }
  const m = MU.normalize(conn);
  if (!m) { footer(t("map_no_map"), true); return; }
  const modal = $("mapModal");
  if (!modal) return;
  MAPV.conn = conn;
  MAPV.focusDoc = opts && opts.doc ? opts.doc : null;
  MAPV.focusDone = false;
  MAPV.prevFocus = document.activeElement && document.activeElement !== document.body && document.activeElement.focus
    ? document.activeElement : null;
  MAPV.selKey = MAPV.focusDoc ? mapDocKey(MAPV.focusDoc) : null;
  MAPV.collapsed = new Set();
  kbOverlayOpen("mapModal", MAPV.prevFocus);
  fillMapGroups(m);
  const search = $("mapSearch");
  if (search) search.value = MAPV.focusDoc && MAPV.focusDoc.name ? MAPV.focusDoc.name : "";
  const area = $("mapArea"); if (area) area.value = "";
  const acc = $("mapAccess"); if (acc) acc.value = "";
  const grp = $("mapGroup"); if (grp) grp.value = "";
  const closeBtn = $("mapClose");
  if (closeBtn) closeBtn.setAttribute("aria-label", t("map_close_title"));
  renderMapModal();
  modal.hidden = false;
  document.documentElement.classList.add("map-open");
  if (!MAPV.focusDoc) {
    setTimeout(() => {
      const s = $("mapSearch");
      if (s) { s.focus(); if (s.select) s.select(); }
    }, 0);
  }
}

function closeMapModal() {
  const m = $("mapModal");
  if (!m || m.hidden) return;
  m.hidden = true;
  document.documentElement.classList.remove("map-open");
  MAPV.conn = null;
  MAPV.focusDoc = null;
  MAPV.focusDone = false;
  MAPV.prevFocus = null;
  MAPV.selKey = null;
  if (MAPV.collapsed) MAPV.collapsed.clear();
  kbOverlayClose("mapModal");
}

function wireMap() {
  const close = $("mapClose");
  if (close) {
    close.onclick = closeMapModal;
    close.setAttribute("aria-label", t("map_close_title"));
  }
  const ok = $("mapOk");
  if (ok) ok.onclick = closeMapModal;
  const modal = $("mapModal");
  if (modal) {
    modal.onclick = (e) => { if (e.target === modal) closeMapModal(); };
    modal.addEventListener("keydown", mapKeyDown);
  }
  const search = $("mapSearch");
  if (search) search.oninput = () => { MAPV.focusDone = true; renderMapModal(); };
  for (const id of ["mapGroup", "mapArea", "mapAccess"]) {
    const el = $(id);
    if (el) el.onchange = () => { MAPV.focusDone = true; renderMapModal(); };
  }
  const body = $("mapBody");
  if (body) body.addEventListener("click", (ev) => {
    const head = ev.target && ev.target.closest ? ev.target.closest(".map-doc-head") : null;
    if (!head) return;
    const card = head.closest(".map-doc");
    if (card) mapToggleCard(card);
  });
}

/* Отчёт «Проверить карту» / «Паспорт устройства» (mbmap §9). */
function showReport(title, rows, opts) {
  const m = $("reportModal"), body = $("reportBody");
  const mconn = opts && opts.conn ? opts.conn : null;
  $("reportTitle").textContent = title;
  const metaBox = $("reportMeta");
  if (metaBox) {
    const mh = mconn ? mapMetaHTML(mconn, true) : "";
    metaBox.innerHTML = mh ? `<div class="report-meta-title">${esc(t("rep_meta"))}</div>${mh}` : "";
    metaBox.hidden = !mh;
  }
  const CLS = { match: "ok", info: "info", mismatch: "bad", failed: "bad", unknown: "dim" };
  body.innerHTML = rows && rows.length
    ? `<table class="regtable report"><thead><tr><th>${esc(t("rep_outcome"))}</th><th>${esc(t("rep_name"))}</th><th>${esc(t("rep_expected"))}</th><th>${esc(t("rep_got"))}</th></tr></thead><tbody>`
      + rows.map((r) => {
        const doc = mconn ? reportDocForRow(mconn, r) : null;
        const dtext = doc ? [doc.description, doc.comment].filter(Boolean).join(" \u2014 ") : "";
        return `<tr class="${CLS[r.outcome] || "dim"}"><td>${esc(r.outcome)}</td>` +
          `<td>${esc(r.name)} <span class="sub">${esc(r.kind)} \u00b7 ${esc(r.at)}</span>` +
          (dtext ? `<div class="report-doc-desc">${esc(dtext)}</div>` : "") +
          `</td><td>${esc(r.expected)}</td><td class="mono">${esc(r.got)}</td></tr>`;
      }).join("")
      + "</tbody></table>"
    : `<div class="empty">${esc(t("rep_empty"))}</div>`;
  kbOverlayOpen("reportModal");
  m.hidden = false;
  const rc = $("reportClose");
  if (rc) setTimeout(() => { try { rc.focus({ preventScroll: true }); } catch (e) { /* ignore */ } }, 0);
}

// Report rows name a register by name and/or address; map them back to the
// register doc so the description shows up next to the check result.
function reportDocForRow(conn, r) {
  if (!MU || !conn || !conn.mbmap || !r) return null;
  if (r.name) {
    const byName = MU.docByName(conn, r.name);
    if (byName) return byName;
  }
  const at = String(r.at != null ? r.at : "");
  const num = at.match(/\d+/);
  if (num) {
    const a = Number(num[0]);
    if (Number.isFinite(a) && a >= 0 && a <= 65535) {
      const f = Number(r.func);
      if (f >= 1 && f <= 4) {
        const d = MU.docByAddress(conn, f, a);
        if (d) return d;
      }
      for (const ff of [3, 4, 1, 2]) {
        const d = MU.docByAddress(conn, ff, a);
        if (d) return d;
      }
    }
  }
  return null;
}

async function checkMapConn(c) {
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  footer(t("checkmap_running"));
  try {
    const polls = cfg.polls.filter((p) => p.conn_id === c.id);
    const res = await invoke("check_map", { conn: c, polls });
    showReport(t("checkmap_title") + " — " + c.name, res, { conn: c });
  } catch (e) { footer(String(e), true); }
}

async function identifyConn(c) {
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  try {
    const res = await invoke("identify_device", { conn: c });
    showReport(t("identify_title") + " — " + c.name, res, { conn: c });
  } catch (e) { footer(String(e), true); }
}

async function openDialog(opts) {
  const r = await invoke("plugin:dialog|open", { options: opts });
  return r == null ? null : (Array.isArray(r) ? r : [r]);
}

async function saveProject() {
  if (!hasTauri) return;
  try {
    const path = await invoke("plugin:dialog|save", {
      options: {
        title: t("save_dialog"),
        defaultPath: "project.mbscada.json",
        filters: [{ name: "mbSCADA project", extensions: ["json"] }],
      },
    });
    if (!path) { footer(t("save_cancelled")); return; }
    await invoke("save_project", { path, data: JSON.stringify(cfg, null, 2) });
    footer(t("saved") + path);
  } catch (e) { footer(String(e), true); }
}

async function loadProject() {
  if (!hasTauri) return;
  try {
    const sel = await openDialog({
      title: t("open_dialog"),
      multiple: false,
      filters: [{ name: "mbSCADA project", extensions: ["json"] }],
    });
    if (!sel || !sel.length) { footer(t("open_cancelled")); return; }
    cfg = JSON.parse(await invoke("load_project", { path: sel[0] }));
    // Old projects may lack the newer sections — normalize before use.
    if (!Array.isArray(cfg.computed)) cfg.computed = [];
    if (!cfg.logfile) cfg.logfile = { enabled: false, path: "" };
    if (!cfg.archive) cfg.archive = { enabled: false, path: "", interval_s: 5, all_values: false };
    if (!Array.isArray(cfg.mimic)) cfg.mimic = [];
    watchCfg();
    slaveCfg();
    await apply();
    footer(t("loaded") + sel[0]);
  } catch (e) { footer(String(e), true); }
}

async function importFiles() {
  if (!hasTauri) return;
  try {
    const sel = await openDialog({
      title: t("pick_files"),
      multiple: true,
      filters: [{ name: "Modbus Poll / mbmap", extensions: ["mbp", "mbw", "json", "mbmap"] }],
    });
    if (!sel || !sel.length) { footer(t("import_cancelled")); return; }
    await doImport(sel);
  } catch (e) { footer(String(e), true); }
}

async function importFolder() {
  if (!hasTauri) return;
  try {
    const sel = await openDialog({
      title: t("pick_folder"),
      directory: true,
      multiple: false,
    });
    if (!sel || !sel.length) { footer(t("import_cancelled")); return; }
    await doImport([sel[0]]);
  } catch (e) { footer(String(e), true); }
}

async function doImport(paths) {
  const res = await invoke("import_paths", { paths });

  // Соединения из файлов НЕ подхватываются: опросы привязываются к
  // соединениям, созданным пользователем. Сначала ищем совпадение по
  // host:port, иначе — первое существующее соединение, иначе — пусто
  // (опрос остаётся без связи, помечаем его в списке).
  // mbmap: res.connections несёт Connection.mbmap с registers/description —
  // привязываем карту к соединению проекта (а без соединений создаём его).
  const idMap = MU ? MU.bindImported(cfg, res) : {};
  (res.connections || []).forEach((c) => {
    const same = cfg.connections.find(
      (u) => (u.host || "") === (c.host || "") && (u.port || 0) === (c.port || 0)
    );
    if (idMap[c.id] === undefined) idMap[c.id] = same ? same.id : (cfg.connections[0] ? cfg.connections[0].id : "");
  });
  res.polls.forEach((p) => {
    if (idMap[p.conn_id] !== undefined) p.conn_id = idMap[p.conn_id];
    else if (cfg.connections.length) p.conn_id = cfg.connections[0].id;
    // Импортированные опросы следуют за соединением пользователя (slave = 0):
    // адрес из файла относится к той машине, где файл создан, а источник
    // истины здесь — Slave ID соединения, настроенный пользователем. Без
    // этой нормализации каждый импорт приколачивал опросы к unit из файла
    // (обычно 1), и смена Slave ID в коннекшене ни на что не влияла (v1.4.3).
    p.slave = 0;
  });

  let nid = cfg.polls.reduce((m, p) => Math.max(m, p.id || 0), 0) + 1;
  res.polls.forEach((p) => { p.id = nid++; });
  cfg.polls.push(...res.polls);
  // mbmap: именованные биты слов (§4.3 bit-поля, §4.10 parts) приходят
  // индексом в res.polls — переводим в имена битов уже с финальными id.
  (res.bit_names || []).forEach((b) => {
    const p = res.polls[b.poll];
    if (p) setBitLabel(cfg, p.id, b.addr, b.bit, b.name);
  });

  await apply();
  const ok = res.reports.filter((r) => r.ok).length;
  const bad = res.reports.filter((r) => !r.ok);
  const unbound = res.polls.filter((p) => !p.conn_id).length;
  let msg = tfmt("imp_summary", { n: res.reports.length, ok, bad: bad.length, p: res.polls.length });
  if (unbound) msg += tfmt("imp_unbound", { n: unbound });
  // mbmap: registers the table cannot show are left out and named in the report.
  const notes = res.reports.filter((r) => r.ok && r.kind === "mbmap" && r.message);
  if (notes.length) {
    msg += tfmt("imp_notes", { n: notes.length });
    console.warn("mbmap:", notes.map((r) => r.path + ": " + r.message));
  }
  footer(msg, unbound > 0 || notes.length > 0);
  if (bad.length) console.warn("не импортировано:", bad);
  console.log("import reports", res.reports);
}

/* ---------------------------------------------------------------- forms -- */
async function exportEvidence() {
  if (!hasTauri) { footer(t("csv_only_tauri"), true); return; }
  try {
    const path = await invoke("evidence_export", { path: null });
    footer(t("ev_export_done", { path }));
  } catch (e) {
    footer(t("ev_export_err", { err: String(e) }), true);
  }
}

function wireForms() {
  const bev = $("btnEvidence");
  if (bev) bev.onclick = exportEvidence;
  $("btnStart").onclick = startPolling;
  $("btnStop").onclick = stopPolling;
  $("btnSave").onclick = saveProject;
  $("btnLoad").onclick = loadProject;
  const bc = $("csvBtn");
  if (bc) bc.onclick = csvToggle;
  $("btnImportFiles").onclick = importFiles;
  $("btnImportFolder").onclick = importFolder;
  const bp = $("btnPorts");
  if (bp) bp.onclick = refreshPorts;
  const bt = $("btnTestConn");
  if (bt) bt.onclick = testConn;

  // Панель аварий: звук, квитирование, история, вкладки.
  const bs = $("btnAlarmSound");
  if (bs) {
    bs.innerHTML = AL.sound ? ICO.sound : ICO.mute;
    bs.onclick = () => {
      AL.sound = !AL.sound;
      localStorage.setItem("mbscada.alSound", AL.sound ? "1" : "0");
      bs.innerHTML = AL.sound ? ICO.sound : ICO.mute;
      if (AL.sound) beep();
    };
  }
  const ba = $("btnAckAll");
  if (ba) ba.onclick = () => { for (const a of Object.values(AL.active)) a.ack = true; renderAlarms(); };
  const bc2 = $("btnAlarmClear");
  if (bc2) bc2.onclick = () => { AL.hist = []; renderAlarms(); };
  document.querySelectorAll(".atab").forEach((t) => {
    t.onclick = () => {
      document.querySelectorAll(".atab").forEach((x) => x.classList.remove("active"));
      t.classList.add("active");
      AL.tab = t.dataset.at;
      const act = $("alarmActive"), hist = $("alarmHist");
      if (act) act.hidden = AL.tab !== "active";
      if (hist) hist.hidden = AL.tab !== "hist";
    };
  });

  // Окно просматриваемых параметров: открыть/закрыть, сброс min/max,
  // добавить выбранный параметр, пауза перерисовки под курсором.
  const bw = $("btnWatch");
  if (bw) bw.onclick = () => watchToggle();
  const wc = $("watchClose");
  if (wc) wc.onclick = () => watchToggle(false);
  const wr = $("watchReset");
  if (wr) wr.onclick = () => { WATCH.stats = {}; renderWatch(); };
  const wa = $("watchAdd");
  if (wa) wa.onclick = watchAdd;
  const wl = $("watchList");
  if (wl) {
    wl.addEventListener("mouseenter", () => { WATCH.hover = true; });
    wl.addEventListener("mouseleave", () => { WATCH.hover = false; });
  }
  const wd = $("watchDrag");
  if (wd) wd.addEventListener("mousedown", (ev) => {
    if (ev.target.tagName === "BUTTON") return;
    const r = $("watchwin").getBoundingClientRect();
    WATCH.pos = { x: r.left, y: r.top };
    wdrag = { sx: ev.clientX, sy: ev.clientY, ox: r.left, oy: r.top };
    ev.preventDefault();
  });

  const am = $("addrMode");
  if (am) am.onchange = () => { applyAddrMode(am.value); apply(); };

  // Slave-симулятор: старт/стоп + сохранение настроек в проекте.
  const sbs = $("slBtnStart");
  if (sbs) sbs.onclick = slaveStart;
  slaveWireUnits();
  // П. 8 (раунд 2): формы списков «Соединения слейва» и «Опросы слейва».
  const scf = $("slConnForm");
  if (scf) scf.onsubmit = (e) => {
    e.preventDefault();
    const conns = slaveConnsCfg();
    const g = slaveCfg();
    const data = {
      name: $("slConnName").value.trim() || "Слейв",
      kind: $("slRtu").value,
      port: Math.max(1, Math.min(65535, Number($("slPort").value) || 10502)),
      serial: {
        port: $("slSerPort").value,
        baud: Number($("slSerBaud").value) || 9600,
        parity: $("slSerParity").value,
        data: Number($("slSerData").value) || 8,
        stop: Number($("slSerStop").value) || 1,
      },
    };
    if (slConnEditing) {
      Object.assign(slConnEditing, data);
      g.activeConn = slConnEditing.id;
      slConnEditing = null;
    } else {
      const c = { id: "slc" + Date.now().toString(36), ...data };
      g.conns = conns.concat([c]);
      g.activeConn = c.id;
    }
    slaveConnsCfg();
    renderSlaveConns();
    endSlConnEdit();
    slaveSyncForm();
    if (SLV.running) footer(t("sl_need_restart"));
  };
  const scc = $("slConnCancel");
  if (scc) scc.onclick = () => { endSlConnEdit(); slaveSyncForm(); };
  const spf = $("slPollForm");
  if (spf) spf.onsubmit = (e) => {
    e.preventDefault();
    const g = slaveCfg();
    const errEl = $("slPollErr");
    const err = (m) => { if (errEl) { errEl.textContent = m || ""; errEl.hidden = !m; } };
    fillSlavePollUnitSelect();
    const cfgs = slaveUnitsCfg();
    const unit = Number($("slPollUnit").value);
    const u = cfgs.find((c) => c.unit === unit);
    if (!u) { err(t("sl_poll_err_unit")); return; }
    const polls = slavePollsCfg();
    const defName = t("sl_range_def") + " " + (polls.length + 1);
    const data = {
      name: $("slPollName").value.trim() || defName,
      unit,
      area: $("slPollArea").value,
      start: Math.max(0, Math.min(65535, Number($("slPollStart").value) || 0)),
      qty: Math.max(1, Math.min(65536, Number($("slPollQty").value) || 16)),
      fmt: $("slPollFmt").value || "u16",
      writable: $("slPollRW").checked,
      label: ($("slPollLabel") ? $("slPollLabel").value.trim() : ""),
    };
    if (data.start + data.qty > u.size) { err(tfmt("sl_poll_err_bounds", { max: u.size - 1 })); return; }
    const ov = polls.find((p) => p !== slPollEditing && Number(p.unit) === unit && p.area === data.area &&
      data.start < p.start + p.qty && p.start < data.start + data.qty);
    if (ov) { err(tfmt("sl_poll_err_overlap", { name: ov.name })); return; }
    err("");
    g.pollsDeleted = false;
    if (slPollEditing) Object.assign(slPollEditing, data);
    else g.polls = polls.concat([{ id: "slp" + Date.now().toString(36), ...data }]);
    slPollEditing = null;
    slavePollsCfg();
    renderSlavePolls();
    renderSlaveUnits();
    fillSlavePollUnitSelect(unit);
    $("slPollName").value = "";
    $("slPollStart").value = String(data.start + data.qty);
    const cb = $("slPollCancel");
    if (cb) cb.hidden = true;
    slaveReadAndFill();
    renderSlaveDirty();
    const nm = $("slPollName"); if (nm) nm.focus();
  };
  // Пресеты диапазонов (v1.24): заполняют форму одним кликом — как «задание
  // регистров» в Modbus Poll, только быстрее.
  const prr = $("slPresets");
  if (prr) prr.querySelectorAll("button[data-pre]").forEach((b) => {
    b.onclick = () => {
      const set = {
        coils: ["coils", 0, 16, "u16"],
        discrete: ["discrete", 0, 16, "u16"],
        input: ["input", 0, 32, "u16"],
        holding: ["holding", 0, 32, "u16"],
        f32: ["holding", 0, 8, "f32_cdab"],
      }[b.dataset.pre];
      if (!set) return;
      $("slPollArea").value = set[0];
      $("slPollStart").value = set[1];
      $("slPollQty").value = set[2];
      $("slPollFmt").value = set[3];
      $("detSlPoll").open = true;
      const nm = $("slPollName");
      if (nm) nm.focus();
    };
  });
  const spc = $("slPollCancel");
  if (spc) spc.onclick = () => {
    slPollEditing = null;
    $("detSlPoll").open = false;
    const cb = $("slPollCancel");
    if (cb) cb.hidden = true;
  };
  const srt = $("slRtu");
  if (srt) srt.onchange = () => {
    const bar = $("slSerialBar");
    if (bar) bar.hidden = srt.value !== "serial";
    if (srt.value === "serial") fillSlaveSerialPorts();
    renderSlaveStatus();
  };
  const pso = $("pSlaveOwn");
  if (pso) pso.onchange = (e) => { const ps = $("pSlave"); if (ps) ps.disabled = !e.target.checked; };
  bindLogFilters();
  bindSlaveLogFilters();
  bindMonitor();
  bindScanner();
  bindKeyboard();
  const sfmt = $("slPollFmt");
  if (sfmt && !sfmt.options.length) sfmt.innerHTML = FMT_OPTS;
  renderSlaveUnits();
  renderSlaveConns();
  renderSlavePolls();
  fillSlaveUnitSelect();
  const sbp = $("slBtnStop");
  if (sbp) sbp.onclick = slaveStop;
  const slaveFields = [
    ["slUnits", "units", null], ["slAreaSize", "areaSize", Number],
    ["slEditUnit", "editUnit", Number],
    ["slArea", "area", null], ["slAddr", "addr", Number], ["slQty", "qty", Number],
    ["slFmt", "fmt", null], ["slGen", "gen", null],
    ["slGenAmp", "genAmp", Number], ["slGenBase", "genBase", Number], ["slGenPeriod", "genPeriod", Number],
  ];
  for (const [id, key, cast] of slaveFields) {
    const el = $(id);
    if (!el) continue;
    el.onchange = () => {
      const g = slaveCfg();
      g[key] = cast ? cast(el.value) : el.value;
      // Транспортные параметры применяются только перезапуском: не молчим,
      // а подсказываем это, когда slave уже слушает линию.
      if (SLV.running && ["port", "unit", "units", "areaSize", "mode"].includes(key)) {
        footer(t("sl_restart_hint"));
      }
      if (["area", "addr", "qty", "fmt"].includes(key)) {
        for (const c of ($("slTables") ? $("slTables").children : [])) c._sig = null;
        if (SLV.running) slaveRefreshNow();
      }
    };
  }
  const slaveSerialFields = [
    ["slSerPort", "port", null], ["slSerBaud", "baud", Number],
    ["slSerParity", "parity", null], ["slSerData", "data", Number], ["slSerStop", "stop", Number],
  ];
  for (const [id, key, cast] of slaveSerialFields) {
    const el = $(id);
    if (!el) continue;
    el.onchange = () => {
      // Параметры линии пишутся в АКТИВНОЕ соединение слейва (п. 8).
      const c = slaveActiveConn();
      c.serial[key] = cast ? cast(el.value) : el.value;
      if (SLV.running) footer(t("sl_restart_hint"));
      // Выбор COM-порта сразу снимает/обновляет подсказку у кнопки запуска.
      if (key === "port") renderSlaveStatus();
    };
  }
  const srf = $("slSerRefresh");
  if (srf) srf.onclick = () => fillSlaveSerialPorts(true);

  document.querySelectorAll(".tab").forEach((t) => {
    t.onclick = () => {
      document.querySelectorAll(".tab").forEach((x) => { x.classList.remove("active"); x.setAttribute("aria-selected", "false"); });
      t.classList.add("active");
      t.setAttribute("aria-selected", "true");
      const v = t.dataset.view;
      document.body.classList.toggle("tab-tables", v === "tables");
      document.body.classList.toggle("tab-schema", v === "schema");
      document.body.classList.toggle("tab-slave", v === "slave");
      document.body.classList.toggle("tab-monitor", v === "monitor");
      document.body.classList.toggle("tab-scan", v === "scan");
      // Рельса «Slave: соединение» — DOM держим скрытым вне вкладки слейва.
      const scp = $("slaveConnPanel");
      if (scp) scp.hidden = v !== "slave";
      // Панель «Опросы слейва» (v1.24): раньше оставалась hidden навсегда —
      // пользователь вообще не видел список опросов слейва.
      const spp = $("slavePollPanel");
      if (spp) spp.hidden = v !== "slave";
      $("viewTables").hidden = v !== "tables";
      $("viewSchema").hidden = v !== "schema";
      if ($("viewScan")) {
        $("viewScan").hidden = v !== "scan";
        if (v === "scan") scanRefreshConn();
      }
      if ($("viewSlave")) $("viewSlave").hidden = v !== "slave";
      if ($("viewMonitor")) {
        const pinned = $("monPin") && $("monPin").classList.contains("on");
        $("viewMonitor").hidden = !(v === "monitor" || pinned);
        $("viewMonitor").classList.toggle("pinned", pinned && v !== "monitor");
        if (pinned) monApplyRect();
        if (v === "monitor" || pinned) monPoll();
      }
      if (v === "schema") renderSchema();
      if (v === "slave") { slaveSyncForm(); renderSlaveStatus(); slaveRefreshNow(); }
    };
  });
  const addBtn = $("wAdd");
  if (addBtn) addBtn.onclick = addWidget;

  $("cKind").onchange = kindFields;

  $("btnConnCancel").onclick = () => { endConnEdit(); resetConnForm(); };
  $("btnPollCancel").onclick = () => { endPollEdit(); };
  $("btnRuleCancel").onclick = () => { endRuleEdit(); };

  // Вычисляемые тэги: добавление/правка/удаление.
  $("calcForm").onsubmit = (e) => {
    e.preventDefault();
    const item = calcFromForm();
    if (!item.name) { footer(t("calc_need_name"), true); return; }
    if (!item.expr) { footer(t("calc_need_expr"), true); return; }
    if (cfg.computed.length >= 64) { footer(t("calc_limit"), true); return; }
    if (editingCalc) {
      Object.assign(editingCalc, item);
      endCalcEdit();
    } else {
      cfg.computed.push(item);
    }
    apply();
  };
  $("btnCalcCancel").onclick = endCalcEdit;

  // Журнал (движок пишет события в файл) и настройки CSV-архива.
  const le = $("logEnabled"), lp = $("logPath");
  if (le) le.onchange = async () => {
    cfg.logfile.enabled = le.checked;
    if (le.checked && !cfg.logfile.path) {
      try { const sp = await invoke("suggest_paths"); cfg.logfile.path = sp.log; } catch { /* без подсказки */ }
    }
    lp.value = cfg.logfile.path || "";
    await apply();
    footer(le.checked ? tfmt("log_on", { path: cfg.logfile.path }) : t("log_off"));
  };
  if (lp) lp.onchange = () => { cfg.logfile.path = lp.value.trim(); apply(); };
  // MQTT-публикатор: настройки применяются перезапуском опроса.
  const me = $("mqEnabled"), mh = $("mqHost"), mp = $("mqPort"), mx = $("mqPrefix");
  if (me) me.onchange = async () => {
    const g = mqttCfg();
    g.enabled = me.checked;
    await apply();
    footer(me.checked ? t("mq_on") : t("mq_off"));
  };
  if (mh) mh.onchange = () => { mqttCfg().host = mh.value.trim() || "127.0.0.1"; apply(); };
  if (mp) mp.onchange = () => {
    const g = mqttCfg();
    g.port = Math.max(1, Math.min(65535, Number(mp.value) || 1883));
    mp.value = g.port;
    apply();
  };
  if (mx) mx.onchange = () => { mqttCfg().topic_prefix = mx.value.trim() || "mbscada"; apply(); };
  const mm = $("mqMode"), mg = $("mqGroup"), med = $("mqEdge"), mdv = $("mqDevice");
  if (mm) mm.onchange = () => { mqttCfg().mode = mm.value; apply(); };
  if (mg) mg.onchange = () => { mqttCfg().group_id = mg.value.trim() || "mbSCADA"; apply(); };
  if (med) med.onchange = () => { mqttCfg().edge_node_id = med.value.trim() || "mbscada"; apply(); };
  if (mdv) mdv.onchange = () => { mqttCfg().device_id = mdv.value.trim(); apply(); };
  // SunSpec-пресет: опросы на первое соединение / демо-образ в симулятор.
  const ssArgs = () => ({
    base: Math.max(0, Math.min(65535, Number($("ssBase").value) || 40000)),
    commonLen: Number($("ssCommonLen").value) || 65,
    inverter: Number($("ssInverter").value) || 103,
    mpptModules: Math.max(0, Math.min(16, Number($("ssMppt").value) || 0)),
  });
  const ssAdd = $("ssAddPolls"), ssSim = $("ssLoadSim");
  if (ssAdd) ssAdd.onclick = async () => {
    if (!cfg.connections.length) { footer(t("ss_no_conn"), true); return; }
    try {
      const firstId = cfg.polls.reduce((m, p) => Math.max(m, p.id || 0), 0) + 1;
      const polls = await invoke("sunspec_polls", {
        ...ssArgs(), connId: cfg.connections[0].id, firstId,
      });
      cfg.polls.push(...polls);
      await apply();
      footer(tfmt("ss_added", { n: String(polls.length) }));
    } catch (e) { footer(String(e), true); }
  };
  if (ssSim) ssSim.onclick = async () => {
    try {
      const g = slaveCfg();
      const image = await invoke("sunspec_sim_image", { ...ssArgs(), slave: Number(g.editUnit) || 1 });
      // Пишем непрерывными кусками в holding редактируемого устройства.
      let run = [];
      const flush = async () => {
        if (!run.length) return;
        await invoke("slave_write", {
          unit: Number(g.editUnit) || 1, area: "holding",
          start: run[0][0], values: run.map((x) => x[1]),
        });
        run = [];
      };
      for (const pair of image) {
        if (run.length && pair[0] !== run[run.length - 1][0] + 1) await flush();
        run.push(pair);
      }
      await flush();
      footer(t("ss_sim_loaded"));
      if (typeof slaveRefreshNow === "function") slaveRefreshNow();
    } catch (e) { footer(String(e), true); }
  };

  const aa = $("archAll"), ap = $("archPeriod");
  if (aa) aa.onchange = () => { cfg.archive.all_values = aa.checked; apply(); };
  if (ap) ap.onchange = () => { cfg.archive.interval_s = Math.max(1, Number(ap.value) || 5); ap.value = cfg.archive.interval_s; apply(); };

  // Смена соединения в форме опроса — по умолчанию полл следует за адресом
  // соединения (0), поэтому смена Slave ID в коннекшене подхватывается
  // опросами автоматически; конкретный адрес вводится вручную (1–247).
  $("pConn").onchange = () => {
    if ($("pSlaveOwn") && !$("pSlaveOwn").checked) {
      $("pSlave").value = 1;
      $("pSlave").disabled = true;
    }
  };

  $("connForm").onsubmit = (e) => {
    e.preventDefault();
    const c = connFromForm();
    c.name = $("cName").value || c.name;
    if (editingConn) {
      // id не меняем — на него ссылаются опросы.
      const oldSlave = editingConn.slave;
      c.id = editingConn.id;
      Object.assign(editingConn, c);
      // Поллы, чей Slave ID просто повторял прежний адрес соединения,
      // переводим в режим «следовать за соединением» (0): смена адреса
      // в коннекшене отныне подхватывается опросами автоматически.
      if (oldSlave != null && oldSlave !== c.slave) {
        for (const p of cfg.polls) {
          if (p.conn_id === c.id && p.slave === oldSlave) p.slave = 0;
        }
      }
      // Опросы, чей Slave ID просто повторяет НОВЫЙ адрес соединения,
      // тоже переводим в режим «следовать» — пересохранение коннекшена с
      // любым адресом заново привязывает его опросы (v1.4.3).
      if (c.slave !== 0) {
        for (const p of cfg.polls) {
          if (p.conn_id === c.id && p.slave === c.slave) p.slave = 0;
        }
      }
      endConnEdit();
      resetConnForm();
    } else {
      cfg.connections.push(c);
    }
    apply();
  };

  $("pollForm").onsubmit = (e) => {
    e.preventDefault();
    const own = $("pSlaveOwn") && $("pSlaveOwn").checked;
    const vals = {
      name: $("pName").value || "Poll",
      conn_id: $("pConn").value,
      // П. 1: флажок «свой Slave ID» — явный; без него опрос наследует
      // адрес соединения (0), и смена адреса подхватывается автоматически.
      slave: own ? Math.max(1, Math.min(247, Number($("pSlave").value) || 1)) : 0,
      func: Number($("pFunc").value),
      start: Number($("pStart").value),
      raw_start: Number($("pStart").value),
      qty: Number($("pQty").value),
      scan_ms: Number($("pScan").value),
      fmt: $("pFmt").value,
      mult: Number($("pMult").value),
      div: Number($("pDiv").value),
      offset: Number($("pOffset").value),
      unit: $("pUnit").value,
      base_one: $("pBase").checked,
      notation: "raw",
    };
    if (editingPoll) {
      Object.assign(editingPoll, vals);
      endPollEdit();
    } else {
      cfg.polls.push(Object.assign({ id: Date.now() % 100000, enabled: true, labels: {}, alarms: {} }, vals));
    }
    apply();
  };

  $("ruleForm").onsubmit = (e) => {
    e.preventDefault();
    const [pid, addr] = ($("rReg").value || "").split(":").map(Number);
    const poll = findCfgPoll(pid);
    if (!poll) { footer(t("pick_reg_first"), true); return; }
    const offset = Math.round((addr - (poll.start || 0)) / stepOf(poll.fmt));
    const kind = $("rKind").value;
    const v = Number($("rValue").value);
    let cond;
    if (kind === "in_range" || kind === "outside_range") cond = { kind, lo: v, hi: Number($("rValue2").value) };
    else if (kind === "bit") cond = { kind, n: Number($("rBitSel").value), set: $("rBitState").value === "1" };
    else if (kind === "always") cond = { kind };
    else cond = { kind, v };
    const sev = $("rSeverity").value;
    const t = $("rText").value.trim();
    const item = {
      name: $("rMessage").value || kind,
      poll: pid, offset,
      cond, fg: $("rFg").value, bg: $("rBg").value, blink: $("rBlink").checked,
      severity: sev || null, message: $("rMessage").value || null,
      text: t || null,
    };
    if (editingRule) {
      // Правку ветки можно перенести и на другой регистр — просто берём
      // значения из формы; id и порядок сохраняются.
      Object.assign(editingRule, item);
      endRuleEdit();
    } else {
      // Up to 32 value-dependent branches per register (Modbus Poll allows 2
      // colour rules per window; we extend this to 32 branches per row).
      const used = cfg.rules.filter((r) => r.poll === pid && r.offset === offset).length;
      if (used >= 32) { footer(t("limit32"), true); return; }
      cfg.rules.push(Object.assign({ id: Date.now() % 100000 }, item));
    }
    apply();
  };

  $("rKind").onchange = () => syncRuleBitsVis();
  $("rReg").onchange = () => syncRuleBitsVis();
  const bbtn = $("btnBitBatch");
  if (bbtn) bbtn.onclick = () => batchBitRules();
  const ebtn = $("btnEnumBatch");
  if (ebtn) ebtn.onclick = () => batchEnumRules();
  const rEnum = $("rEnum"), rEnum2 = $("rEnum2");
  if (rEnum) rEnum.onchange = () => {
    if (rEnum.value !== "") $("rValue").value = rEnum.value;
    syncEnumSelection();
  };
  if (rEnum2) rEnum2.onchange = () => {
    if (rEnum2.value !== "") $("rValue2").value = rEnum2.value;
    syncEnumSelection();
  };
  const rv = $("rValue"), rv2 = $("rValue2");
  if (rv) rv.oninput = () => syncEnumSelection();
  if (rv2) rv2.oninput = () => syncEnumSelection();
  syncRuleBitsVis();
}

/* --------------------------------------------- word bits (named bits) ---- */
/* 16-битные WORD-регистры получают именованные биты: метки живут в
   cfg.bitNames["poll:addr"], состояния — живые из опроса. Панель заодно
   ускоряет заводку правил: префилл ветки по биту и батч по всем подписанным
   битам (лимит 32 ветки на регистр сохраняется). */
const BITPANEL = { sig: null, rows: new Map() };

function isWordFmt(fmt) { return fmt === "u16" || fmt === "i16"; }

function ruleSelTarget() {
  const [pid, addr] = ($("rReg").value || "0:0").split(":").map(Number);
  const poll = findCfgPoll(pid);
  if (!poll) return null;
  return { pid, addr, poll, offset: Math.round((addr - (poll.start || 0)) / stepOf(poll.fmt)) };
}

function syncRuleBitsVis() {
  const isBit = $("rKind").value === "bit";
  $("rBitWrap").hidden = !isBit;
  $("rValue2Wrap").hidden = isBit;
  const tgt = ruleSelTarget();
  const show = !!(tgt && isWordFmt(tgt.poll.fmt));
  $("bitPanel").hidden = !show;
  if (show) { fillBitSelect(tgt); refreshBitPanel(); }
  syncRuleEnumUI(tgt);
}

function fillBitSelect(tgt) {
  const sel = $("rBitSel");
  const labels = bitLabelsOf(cfg, tgt.pid, tgt.addr) || {};
  const sig = tgt.pid + ":" + tgt.addr + "|" + JSON.stringify(labels);
  if (sel.dataset.sig === sig) return;
  sel.dataset.sig = sig;
  const cur = sel.value;
  let html = "";
  for (let n = 15; n >= 0; n--) {
    html += `<option value="${n}">бит ${n}${labels[n] ? " — " + esc(labels[n]) : ""}</option>`;
  }
  sel.innerHTML = html;
  sel.value = [...sel.options].some((o) => o.value === cur) ? cur : "0";
}

function refreshBitPanel() {
  const tgt = ruleSelTarget();
  if (!tgt || !isWordFmt(tgt.poll.fmt)) return;
  const labels = bitLabelsOf(cfg, tgt.pid, tgt.addr) || {};
  const sig = tgt.pid + ":" + tgt.addr + "|" + window.LANG + "|" + JSON.stringify(labels);
  if (sig === BITPANEL.sig) { bitPanelTick(); return; }
  BITPANEL.sig = sig;
  BITPANEL.rows.clear();
  const box = $("bitPanelRows");
  box.innerHTML = "";
  for (let n = 15; n >= 0; n--) {
    const row = document.createElement("div");
    row.className = "bprow";
    row.innerHTML = `<span class="bpn mono">${n}</span><span class="bpdot off"></span>` +
      `<input class="bpname" type="text" value="${esc(labels[n] || "")}" placeholder="бит ${n}" />` +
      `<button type="button" class="mini bpb" title="${esc(t("bits_rule_set"))}">▸1</button>` +
      `<button type="button" class="mini bpb" title="${esc(t("bits_rule_unset"))}">▸0</button>`;
    const inp = row.querySelector(".bpname");
    inp.onchange = () => {
      setBitLabel(cfg, tgt.pid, tgt.addr, n, inp.value);
      BITPANEL.sig = null;           // новое имя — перерисовать панель и селектор
      syncRuleBitsVis();
      renderRuleList();
      updateGridTick(true);
    };
    const btns = row.querySelectorAll(".bpb");
    btns[0].onclick = () => bitRulePrefill(n, true);
    btns[1].onclick = () => bitRulePrefill(n, false);
    BITPANEL.rows.set(n, { dot: row.querySelector(".bpdot") });
    box.appendChild(row);
  }
  bitPanelTick();
}

/* Живая часть панели: только точки состояния, DOM не перестраивается. */
function bitPanelTick() {
  if ($("bitPanel").hidden) return;
  const tgt = ruleSelTarget();
  if (!tgt) return;
  const m = liveMap();
  const w = wordValueOf(m[tgt.pid + ":" + tgt.addr]);
  for (const [n, ref] of BITPANEL.rows) {
    ref.dot.className = "bpdot " + (bitOf(w, n) ? "on" : "off");
  }
}

function bitRulePrefill(n, set) {
  const tgt = ruleSelTarget();
  if (!tgt) return;
  $("rKind").value = "bit";
  syncRuleBitsVis();
  $("rBitSel").value = String(n);
  $("rBitState").value = set ? "1" : "0";
  const labels = bitLabelsOf(cfg, tgt.pid, tgt.addr) || {};
  if (labels[n]) $("rMessage").value = labels[n];
  footer(t("bits_prefill") + n + (set ? " ▸1" : " ▸0"));
}

/* Батч: по правилу на каждый подписанный бит (установлен, warning, янтарный).
   Уже существующее правило по этому биту не дублируется; лимит 32 ветки. */
function batchBitRules() {
  const tgt = ruleSelTarget();
  if (!tgt) return;
  const labels = bitLabelsOf(cfg, tgt.pid, tgt.addr) || {};
  const ns = Object.keys(labels).map(Number).sort((a, b) => a - b);
  if (!ns.length) { footer(t("bits_no_labels"), true); return; }
  let made = 0;
  for (const n of ns) {
    const onTarget = cfg.rules.filter((r) => r.poll === tgt.pid && r.offset === tgt.offset);
    if (onTarget.length >= 32) { footer(t("limit32"), true); break; }
    if (onTarget.some((r) => r.cond && r.cond.kind === "bit" && r.cond.n === n)) continue;
    cfg.rules.push({
      id: (Date.now() % 100000) + made,
      name: labels[n], poll: tgt.pid, offset: tgt.offset,
      cond: { kind: "bit", n, set: true },
      fg: "#ffffff", bg: "#f59e0b", blink: false,
      severity: "warning", message: labels[n], text: null,
    });
    made++;
  }
  footer(t("bits_batch_done") + made);
  renderRuleList();
  apply();
}

/* ------------------------------------------ enum labels in rules (v1.31) -- */
/* Правило хранит raw-число (первый физический u16 регистра), а подписи берутся
   из poll.enums и enum_labels карты соединения (.mbmap). Конверсия ключа в raw
   и батч-план — в enum-rules.js; здесь поиск карты, кэш и синхронизация формы.
   Селекты показываются только для eq/ne/in_range/outside_range: сравнения
   порядка и биты остаются числовыми. */
const ENUMDOC = new WeakMap();
const RULEENUM = { cache: new Map() };
const ENUMPANEL = { sig: null };

function enumDocFor(conn, func, addr) {
  if (!conn || !conn.mbmap || !MU || typeof MU.docByAddress !== "function") return null;
  const mb = conn.mbmap;
  const regs = mb.registers;
  let ent = ENUMDOC.get(mb);
  if (!ent || ent.regs !== regs) {
    ent = { regs: regs, byKey: new Map() };
    ENUMDOC.set(mb, ent);
  }
  const key = (func != null ? func : "") + ":" + addr;
  if (ent.byKey.has(key)) return ent.byKey.get(key);
  const doc = MU.docByAddress(conn, func, addr);
  ent.byKey.set(key, doc);
  return doc;
}

/// Enum options of a config poll row: { options: [{key, raw, label}], sig }.
/// Cached per target; sig covers format, poll.enums and the map doc labels.
function ruleEnumCtx(poll, addr) {
  if (!poll || !window.EnumRules) return { options: [], sig: "" };
  const fmt = poll.fmt || "u16";
  if (!EnumRules.is16Fmt(fmt)) return { options: [], sig: "fmt:" + fmt };
  const conn = cfg.connections.find((c) => c.id === poll.conn_id);
  const doc = conn && conn.mbmap ? enumDocFor(conn, poll.func, addr) : null;
  const docId = doc ? (doc.name || "") + "|" + (doc.address != null ? doc.address : "") : "";
  const sig = fmt + "|" + JSON.stringify(poll.enums || {}) + "|" + docId + "|" +
    (doc ? JSON.stringify(doc.enum_labels || {}) : "");
  const key = poll.id + ":" + addr;
  const hit = RULEENUM.cache.get(key);
  if (hit && hit.sig === sig) return hit;
  const options = EnumRules.enumOptions(poll, doc);
  const ent = { options: options, sig: sig };
  RULEENUM.cache.set(key, ent);
  return ent;
}

function fillEnumSelect(sel, options, sig) {
  if (!sel) return;
  const fullSig = sig + "|" + window.LANG + "|" + t("enum_manual");
  if (sel.dataset.sig === fullSig) return;
  sel.dataset.sig = fullSig;
  let html = `<option value="">${esc(t("enum_manual"))}</option>`;
  for (const o of options) html += `<option value="${o.raw}">${esc(o.label)} (${o.raw})</option>`;
  sel.innerHTML = html;
}

function enumSelSync(sel, input) {
  if (!sel || !input) return;
  const s = input.value;
  let val = "";
  if (s !== "" && s != null) {
    const n = Number(s);
    if (Number.isFinite(n) && [...sel.options].some((o) => o.value !== "" && Number(o.value) === n)) {
      val = String(n);
    }
  }
  sel.value = val;
}

function syncEnumSelection() {
  enumSelSync($("rEnum"), $("rValue"));
  enumSelSync($("rEnum2"), $("rValue2"));
}

function renderEnumPanel(ctx) {
  const box = $("enumPanelRows");
  if (!box) return;
  const sig = ctx.sig + "|" + window.LANG;
  if (ENUMPANEL.sig === sig) return;
  ENUMPANEL.sig = sig;
  box.innerHTML = ctx.options.map((o) =>
    `<button type="button" class="bprow enrow" data-raw="${o.raw}" title="${esc(t("enum_row_title"))}">` +
    `<span class="bpn mono">${o.raw}</span><span class="ep-label">${esc(o.label)}</span></button>`
  ).join("");
  for (const b of box.querySelectorAll(".enrow")) {
    b.onclick = (ev) => {
      const raw = b.dataset.raw;
      const kind = $("rKind").value;
      const range = kind === "in_range" || kind === "outside_range";
      if (ev.shiftKey && range) $("rValue2").value = raw;
      else $("rValue").value = raw;
      syncEnumSelection();
    };
  }
}

function syncRuleEnumUI(tgt) {
  const wrap = $("rEnumWrap"), wrap2 = $("rEnum2Wrap");
  if (!wrap || !wrap2) return;
  if (tgt === undefined) tgt = ruleSelTarget();
  const kind = $("rKind").value;
  const ctx = tgt ? ruleEnumCtx(tgt.poll, tgt.addr) : { options: [], sig: "" };
  const opts = ctx.options;
  const show = !!(opts.length && window.EnumRules && EnumRules.isEnumKind(kind));
  const range = kind === "in_range" || kind === "outside_range";
  wrap.hidden = !show;
  wrap2.hidden = !(show && range);
  const panel = $("enumPanel");
  if (panel) panel.hidden = !show;
  if (!show) return;
  fillEnumSelect($("rEnum"), opts, ctx.sig);
  fillEnumSelect($("rEnum2"), opts, ctx.sig);
  const cnt = $("enumCount");
  if (cnt) cnt.textContent = "(" + opts.length + ")";
  renderEnumPanel(ctx);
  syncEnumSelection();
}

/// Батч: по eq-ветке на каждое значение enum этого регистра; цвета/уровень/
/// мигание — из текущей формы; уже существующие eq-значения пропускаются,
/// лимит 32 ветки на регистр соблюдается (см. EnumRules.batchPlan).
function batchEnumRules() {
  const tgt = ruleSelTarget();
  if (!tgt || !window.EnumRules) return;
  const options = ruleEnumCtx(tgt.poll, tgt.addr).options;
  if (!options.length) { footer(t("enum_batch_none"), true); return; }
  const onTarget = cfg.rules.filter((r) => r.poll === tgt.pid && r.offset === tgt.offset);
  const remaining = Math.max(0, 32 - onTarget.length);
  const plan = EnumRules.batchPlan(options, onTarget.map((r) => r.cond), remaining);
  const base = Date.now() % 100000;
  const fg = $("rFg").value, bg = $("rBg").value;
  const sev = $("rSeverity").value || null;
  const blink = $("rBlink").checked;
  plan.branches.forEach((b, i) => {
    cfg.rules.push({
      id: (base + i) % 100000,
      name: b.label, poll: tgt.pid, offset: tgt.offset, cond: b.cond,
      fg: fg, bg: bg, blink: blink, severity: sev,
      message: b.label, text: b.label,
    });
  });
  const parts = [tfmt("enum_batch_done", { n: plan.branches.length })];
  if (plan.skipped) parts.push(tfmt("enum_batch_skipped", { n: plan.skipped }));
  if (plan.limited) parts.push(tfmt("enum_batch_limited", { n: plan.limited }));
  const msg = parts.join(" · ");
  if (plan.branches.length) {
    footer(msg);
    renderRuleList();
    apply();
  } else {
    footer(msg, plan.limited > 0);
  }
}

/* ------------------------------------------------------ slave simulator -- */
/* The app answers as a Modbus device (mb-sim on a TCP port), so the master
   side (the tables) and the slave side are both local. The register grid
   edits the slave's data model live; the auto-generator animates it. */
const SLV = { running: false, addr: "", unit: 1, units: [], editUnit: 1, rtu: false, mode: "", clients: 0, gridSig: null, err: "", sig: null };

function slaveCfg() {
  if (!cfg.slave || typeof cfg.slave !== "object") cfg.slave = {};
  const g = cfg.slave;
  if (g.port == null) g.port = 10502;
  if (g.unit == null) g.unit = 1;
  // Несколько slave-устройств: строка "1,2,3" (v1.9, отзыв пользователей).
  if (g.units == null || g.units === "") g.units = String(g.unit);
  if (g.areaSize == null) g.areaSize = 65536;
  if (g.editUnit == null) g.editUnit = g.unit;
  if (g.rtu == null) g.rtu = false;
  // v1.4: transport mode — migrated from the legacy rtu bool
  if (!g.mode) g.mode = g.rtu ? "rtutcp" : "tcp";
  if (!g.serial || typeof g.serial !== "object") g.serial = {};
  if (!g.serial.port) g.serial.port = "";
  if (g.serial.baud == null) g.serial.baud = 9600;
  if (!g.serial.parity) g.serial.parity = "E";
  if (g.serial.data == null) g.serial.data = 8;
  if (g.serial.stop == null) g.serial.stop = 1;
  if (!g.area) g.area = "holding";
  if (g.addr == null) g.addr = 0;
  if (g.qty == null) g.qty = 16;
  if (!g.fmt) g.fmt = "u16";
  if (!g.gen) g.gen = "none";
  if (g.genAmp == null) g.genAmp = 100;
  if (g.genBase == null) g.genBase = 0;
  if (g.genPeriod == null) g.genPeriod = 10;
  return g;
}

/** Устройства на шине (отзыв v1.13): список {unit, size, delay, mode} в cfg.slave.
 *  Мигрирует из старого поля units ("1,2,3") + areaSize. */
function nextFreeUnitSlot(usedSet) {
  for (let i = 1; i <= 247; i++) if (!usedSet.has(i)) return i;
  return null;
}

/** Устройства на шине: список {unit, size, delay, mode, exc?, ranges[]}.
 *  Мигрирует из старого поля units ("1,2,3") + areaSize. НЕ удаляет строки при
 *  дублях ID (раньше slaveUnitsCfg() молча выбрасывала вторую строку вместе с
 *  настройками — правка ID на занятый теряла устройство); дубли разводятся на
 *  свободные ID функцией ниже. Нормализуем НА МЕСТЕ: объекты не пересоздаём. */
function slaveUnitsCfg() {
  const g = slaveCfg();
  if (!Array.isArray(g.unitsCfg) || !g.unitsCfg.length) {
    const ids = (typeof SlaveUtils !== "undefined" && SlaveUtils.parseSlaveUnits)
      ? SlaveUtils.parseSlaveUnits(g.units, g.unit)
      : [Number(g.unit) || 1];
    const sz = (typeof SlaveUtils !== "undefined" && SlaveUtils.clampAreaSize)
      ? SlaveUtils.clampAreaSize(g.areaSize, 65536) : 65536;
    g.unitsCfg = ids.map((u) => ({ unit: u, size: sz, delay: 0, mode: "ok", ranges: [] }));
  }
  for (const c of g.unitsCfg) {
    const u = Number(c.unit);
    c.unit = Number.isFinite(u) ? Math.max(0, Math.min(247, Math.trunc(u))) : 1;
    const sz = Number(c.size);
    c.size = Number.isFinite(sz) ? Math.max(1, Math.min(65536, Math.trunc(sz))) : 65536;
    const dl = Number(c.delay);
    c.delay = Number.isFinite(dl) ? Math.max(0, Math.min(60000, Math.trunc(dl))) : 0;
    c.mode = c.mode === "silent" || c.mode === "exc" ? c.mode : "ok";
    if (c.mode === "exc") c.exc = 2; else delete c.exc;
    c.ranges = Array.isArray(c.ranges) ? c.ranges : [];
  }
  // Дубли ID (из старых проектов) разводим на свободные ID, не теряя строки.
  const used = new Set();
  for (const c of g.unitsCfg) {
    if (used.has(c.unit)) {
      const free = nextFreeUnitSlot(used);
      if (free != null) c.unit = free;
    }
    used.add(c.unit);
  }
  if (g.unitsCfg.length > 247) g.unitsCfg.length = 247;
  g.units = g.unitsCfg.map((c) => c.unit).join(",");
  g.unit = g.unitsCfg.length ? g.unitsCfg[0].unit : 1;
  if (!g.unitsCfg.some((c) => c.unit === Number(g.editUnit))) g.editUnit = g.unit;
  return g.unitsCfg;
}

/** Сообщение панели «Устройства на шине» (#slUnitMsg, aria-live). */
function slUnitMsg(text, isErr) {
  const el = $("slUnitMsg");
  if (!el) return;
  if (el._tm) { clearTimeout(el._tm); el._tm = 0; }
  el.textContent = text || "";
  el.className = "sl-msg" + (isErr ? " bad" : " good");
  el.hidden = !text;
  if (text && !isErr) el._tm = setTimeout(() => { el.hidden = true; }, 6000);
}

/** Опросы конкретного устройства. */
function unitPolls(unit) {
  return slavePollsCfg().filter((p) => Number(p.unit) === Number(unit));
}

function slAutoPollOn() {
  const cb = $("slUnitAutoPoll");
  return !cb || cb.checked;
}

/** Опрос по умолчанию для нового устройства (03 Holding 0×16 RW), если включён чекбокс. */
function makeUnitDefaultPoll(c) {
  const g = slaveCfg();
  const qty = Math.min(16, Math.max(1, Number(c.size) || 16));
  const p = {
    id: "slp" + Date.now().toString(36) + Math.random().toString(36).slice(2, 5),
    name: `${t("sl_range_def")} ${c.unit}`, unit: c.unit, area: "holding",
    start: 0, qty, writable: true, fmt: "u16",
  };
  g.polls = slavePollsCfg().concat([p]);
  g.pollsDeleted = false;
}

/** Сводная подпись текущей конфигурации slave — сравнивается с SLV.sig
    (что реально запущено), чтобы показать «изменения не применены». */
function slaveRunSig() {
  try {
    slaveSyncRanges();
    const g = slaveCfg();
    const conn = slaveActiveConn();
    const sz = (typeof SlaveUtils !== "undefined" && SlaveUtils.clampAreaSize)
      ? SlaveUtils.clampAreaSize(g.areaSize, 65536) : 65536;
    const cfgs = slaveUnitsCfg().map((c) => [c.unit, c.size, c.delay, c.mode, c.mode === "exc" ? 2 : 0,
      (c.ranges || []).map((r) => [r.area, r.start, r.qty, !!r.writable])]);
    return JSON.stringify([conn.kind, conn.port, conn.serial, g.area, g.addr, g.qty, cfgs, sz]);
  } catch (e) { return String(e); }
}

/** Баннер «изменения не применены» + кнопка «Применить» (перезапуск slave). */
function renderSlaveDirty() {
  const d = $("slDirty"), b = $("slBtnApply");
  if (!d && !b) return;
  const dirty = !!(SLV.running && SLV.sig && slaveRunSig() !== SLV.sig);
  if (d) d.hidden = !dirty;
  if (b) b.hidden = !dirty;
}

/** Выбор slave ID в форме опроса — только из устройств на шине (без сирот). */
function fillSlavePollUnitSelect(forceUnit) {
  const sel = $("slPollUnit");
  if (!sel) return;
  const cfgs = slaveUnitsCfg();
  const polls = slavePollsCfg();
  const units = new Set(cfgs.map((c) => c.unit));
  for (const p of polls) units.add(Number(p.unit));
  const sorted = [...units].sort((a, b) => a - b);
  const cur = forceUnit != null ? String(forceUnit) : (sel.value || String(slaveCfg().editUnit != null ? slaveCfg().editUnit : (sorted[0] ?? 1)));
  const opts = sorted.map((u) => {
    const k = polls.filter((p) => Number(p.unit) === u).length;
    const orphan = !cfgs.some((c) => c.unit === u) ? " ⚠" : "";
    return `<option value="${u}">ID ${u} · ${k}${orphan}</option>`;
  }).join("");
  const sig = window.LANG + "|" + opts;
  if (sel._sig !== sig) { sel.innerHTML = opts; sel._sig = sig; }
  if ([...sel.options].some((o) => o.value === cur)) sel.value = cur;
  else if (sel.options.length) sel.selectedIndex = 0;
}

/** Таблица «Устройства на шине»: ID, Ошибки, Задержка, Опросов, Размер, действия.
    Полная перерисовка — только структурные изменения (добавить/удалить/дубль/
    новая ID); правки полей идут через делегированный change и tbody не рвут. */
function renderSlaveUnits() {
  const tb = $("slUnitRows");
  if (!tb) return;
  const cfgs = slaveUnitsCfg();
  tb.innerHTML = "";
  for (const c of cfgs) {
    const tr = document.createElement("tr");
    tr.dataset.unit = String(c.unit);
    const k = unitPolls(c.unit).length;
    const pollsCell = k > 0
      ? `<button type="button" class="mini u-polls" title="${esc(t("sl_unit_polls_add"))}" aria-label="${esc(t("sl_unit_polls_add"))}">${k} ▸</button>`
      : `<span class="sub" title="${esc(t("sl_unit_polls_zero_title"))}">${esc(t("sl_unit_polls_zero"))}</span>`;
    tr.innerHTML = `
      <td><input class="u-id" type="number" min="0" max="247" step="1" value="${c.unit}" aria-label="${esc(t("sl_col_id"))}" /></td>
      <td><select class="u-mode" aria-label="${esc(t("sl_col_mode"))}">
          <option value="ok"${c.mode === "ok" ? " selected" : ""}>${esc(t("sl_mode_ok"))}</option>
          <option value="silent"${c.mode === "silent" ? " selected" : ""}>${esc(t("sl_mode_silent"))}</option>
          <option value="exc"${c.mode === "exc" ? " selected" : ""}>${esc(t("sl_mode_exc"))}</option>
        </select></td>
      <td><input class="u-delay" type="number" min="0" max="60000" step="1" value="${c.delay}" aria-label="${esc(t("sl_col_delay"))}" /></td>
      <td class="u-pl">${pollsCell}</td>
      <td><input class="u-size" type="number" min="1" max="65536" step="1" value="${c.size}" aria-label="${esc(t("sl_col_size"))}" /></td>
      <td class="u-act">
        <button type="button" class="mini u-dup" title="${esc(t("sl_unit_dup"))}" aria-label="${esc(t("sl_unit_dup"))}">⧉</button>
        <button type="button" class="mini u-del" title="${esc(t("w_del"))}" aria-label="${esc(t("w_del"))}">${ICO.x}</button>
      </td>`;
    tb.appendChild(tr);
  }
  slaveWireUnits();
  renderSlaveDirty();
}

/** Делегированные обработчики панели устройств (один раз на #slUnitRows). */
function slaveWireUnits() {
  const tb = $("slUnitRows");
  if (!tb) return;
  if (!tb._wired) {
    tb._wired = true;
    tb.addEventListener("change", onSlUnitChange);
    tb.addEventListener("click", onSlUnitClick);
    tb.addEventListener("keydown", onSlUnitKey);
  }
  const add = $("slUnitAdd");
  if (add && !add._wired) { add._wired = true; add.onclick = () => slaveUnitAdd(); }
  const rg = $("slUnitRangeAdd");
  if (rg && !rg._wired) { rg._wired = true; rg.onclick = () => slaveUnitsAddRange(); }
  const inp = $("slUnitRange");
  if (inp && !inp._wired) {
    inp._wired = true;
    inp.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") { ev.preventDefault(); slaveUnitsAddRange(); }
    });
  }
  const ap = $("slBtnApply");
  if (ap && !ap._wired) { ap._wired = true; ap.onclick = () => slaveStart(); }
  const tpl = $("slUnitTpl");
  if (tpl && !tpl._wired) {
    tpl._wired = true;
    try {
      const v = localStorage.getItem("mbscada.slUnitTpl");
      if (v && ["ok", "silent", "exc", "slow"].includes(v)) tpl.value = v;
    } catch { /* ignore */ }
    tpl.onchange = () => { try { localStorage.setItem("mbscada.slUnitTpl", tpl.value); } catch { /* ignore */ } };
  }
}

function onSlUnitChange(ev) {
  const el = ev.target;
  if (!el || !el.closest) return;
  const tr = el.closest("tr[data-unit]");
  if (!tr) return;
  const unitNow = Number(tr.dataset.unit);
  const cfgs = slaveUnitsCfg();
  const c = cfgs.find((x) => x.unit === unitNow);
  if (!c) return;
  const mark = (bad) => {
    el.setAttribute("aria-invalid", bad ? "true" : "false");
    if (bad) el.classList.add("in-invalid"); else el.classList.remove("in-invalid");
  };
  if (el.classList.contains("u-id")) {
    const v = SlaveUtils.validateUnitField("unit", el.value, cfgs, c);
    if (!v.ok) {
      mark(true);
      if (v.code === "dup") slUnitMsg(tfmt("sl_unit_err_dup", { n: v.n }), true);
      else if (v.code === "range") slUnitMsg(tfmt("sl_unit_err_range", { lo: v.lo, hi: v.hi }), true);
      else slUnitMsg(t("sl_unit_err_nan"), true);
      el.value = String(c.unit); // вернуть валидное значение — строка не теряется
      return;
    }
    mark(false);
    if (v.value === c.unit) { el.value = String(c.unit); return; }
    const from = c.unit;
    const g = slaveCfg();
    const moved = SlaveUtils.renameUnitRefs(slavePollsCfg(), from, v.value);
    if (Number(g.editUnit) === from) g.editUnit = v.value;
    c.unit = v.value;
    cfgs.sort((a, b) => a.unit - b.unit);
    slaveUnitsCfg();
    renderSlaveUnits(); renderSlavePolls(); fillSlaveUnitSelect(); fillSlavePollUnitSelect();
    slaveReadAndFill();
    if (moved) slUnitMsg(tfmt("sl_unit_renamed", { n: moved }), false);
    renderSlaveDirty();
    const ntr = $("slUnitRows") && $("slUnitRows").querySelector(`tr[data-unit="${v.value}"] .u-id`);
    if (ntr) ntr.focus();
    return;
  }
  if (el.classList.contains("u-size")) {
    const v = SlaveUtils.validateUnitField("size", el.value, cfgs, c);
    if (!v.ok) { mark(true); slUnitMsg(tfmt("sl_unit_err_range", { lo: v.lo, hi: v.hi }), true); el.value = String(c.size); return; }
    mark(false); c.size = v.value; renderSlaveDirty(); return;
  }
  if (el.classList.contains("u-delay")) {
    const v = SlaveUtils.validateUnitField("delay", el.value, cfgs, c);
    if (!v.ok) { mark(true); slUnitMsg(tfmt("sl_unit_err_range", { lo: v.lo, hi: v.hi }), true); el.value = String(c.delay); return; }
    mark(false); c.delay = v.value; renderSlaveDirty(); return;
  }
  if (el.classList.contains("u-mode")) {
    c.mode = el.value === "silent" || el.value === "exc" ? el.value : "ok";
    if (c.mode === "exc") c.exc = 2; else delete c.exc;
    el.value = c.mode;
    renderSlaveDirty();
  }
}

function onSlUnitKey(ev) {
  const el = ev.target;
  if (!el || !el.matches || !el.matches("input,select")) return;
  if (ev.key !== "Escape") return;
  const tr = el.closest && el.closest("tr[data-unit]");
  if (!tr) return;
  const c = slaveUnitsCfg().find((x) => x.unit === Number(tr.dataset.unit));
  if (!c) return;
  if (el.classList.contains("u-id")) el.value = String(c.unit);
  else if (el.classList.contains("u-size")) el.value = String(c.size);
  else if (el.classList.contains("u-delay")) el.value = String(c.delay);
  else if (el.classList.contains("u-mode")) el.value = c.mode;
  el.classList.remove("in-invalid");
  el.setAttribute("aria-invalid", "false");
  ev.preventDefault();
  ev.stopPropagation();
}

function onSlUnitClick(ev) {
  const btn = ev.target && ev.target.closest ? ev.target.closest("button") : null;
  if (!btn) return;
  const tr = btn.closest("tr[data-unit]");
  if (!tr) return;
  const unit = Number(tr.dataset.unit);
  const cfgs = slaveUnitsCfg();
  const c = cfgs.find((x) => x.unit === unit);
  if (!c) return;
  if (btn.classList.contains("u-polls")) {
    fillSlavePollUnitSelect(unit);
    const det = $("detSlPoll");
    if (det) det.open = true;
    const sel = $("slPollUnit");
    if (sel) sel.value = String(unit);
    const nm = $("slPollName");
    if (nm) { nm.focus(); if (nm.select) nm.select(); }
    return;
  }
  if (btn.classList.contains("u-dup")) { duplicateSlaveUnit(c); return; }
  if (btn.classList.contains("u-del")) {
    const k = unitPolls(unit).length;
    if (cfgs.length <= 1) { slUnitMsg(t("sl_units_need"), true); return; }
    if (k === 0) { deleteSlaveUnit(c, 0); return; }
    const cell = btn.closest("td.u-act");
    if (!cell) return;
    cell.innerHTML = `<span class="u-confirm">${esc(tfmt("sl_unit_del_confirm", { n: unit, k }))}</span>
      <button type="button" class="mini danger u-del-yes">${esc(t("sl_unit_del_yes"))}</button>
      <button type="button" class="mini u-del-no">${esc(t("sl_unit_del_no"))}</button>`;
    const yes = cell.querySelector(".u-del-yes");
    if (yes) yes.focus();
    return;
  }
  if (btn.classList.contains("u-del-yes")) { deleteSlaveUnit(c, unitPolls(unit).length); return; }
  if (btn.classList.contains("u-del-no")) { renderSlaveUnits(); return; }
}

function deleteSlaveUnit(c, k) {
  const g = slaveCfg();
  const cfgs = slaveUnitsCfg();
  if (cfgs.length <= 1) { slUnitMsg(t("sl_units_need"), true); renderSlaveUnits(); return; }
  const unit = c.unit;
  g.unitsCfg = cfgs.filter((x) => x !== c);
  const removed = SlaveUtils.removeUnitRefs(slavePollsCfg(), unit);
  slaveUnitsCfg();
  renderSlaveUnits(); renderSlavePolls(); fillSlaveUnitSelect(); fillSlavePollUnitSelect();
  slaveReadAndFill();
  slUnitMsg(tfmt("sl_unit_deleted", { n: unit, k: removed }), false);
  renderSlaveDirty();
}

function duplicateSlaveUnit(c) {
  const g = slaveCfg();
  const cfgs = slaveUnitsCfg();
  if (cfgs.length >= 64) { slUnitMsg(t("sl_too_many"), true); return; }
  const used = cfgs.map((x) => x.unit);
  let id = (c.unit + 1 <= 247 && !used.includes(c.unit + 1)) ? c.unit + 1 : nextFreeUnitSlot(new Set(used));
  if (id == null) { slUnitMsg(t("sl_too_many"), true); return; }
  const copy = { unit: id, size: c.size, delay: c.delay, mode: c.mode, ranges: [] };
  if (c.mode === "exc") copy.exc = 2;
  cfgs.push(copy);
  const src = unitPolls(c.unit);
  if (src.length) {
    const clones = src.map((p) => {
      const cp = JSON.parse(JSON.stringify(p));
      cp.id = "slp" + Date.now().toString(36) + Math.random().toString(36).slice(2, 5);
      cp.name = p.name + " " + t("sl_copy");
      cp.unit = id;
      return cp;
    });
    g.polls = slavePollsCfg().concat(clones);
    g.pollsDeleted = false;
  }
  slaveUnitsCfg();
  cfgs.sort((a, b) => a.unit - b.unit);
  renderSlaveUnits(); renderSlavePolls(); fillSlaveUnitSelect(); fillSlavePollUnitSelect();
  slaveReadAndFill();
  slUnitMsg(tfmt("sl_unit_dup_done", { n: id }), false);
  renderSlaveDirty();
  const ntr = $("slUnitRows") && $("slUnitRows").querySelector(`tr[data-unit="${id}"] .u-id`);
  if (ntr) ntr.focus();
}

/** Добавить устройство (первый свободный ID) по выбранному шаблону; размер
    наследуется у последнего устройства; фокус — в ID новой строки. */
function slaveUnitAdd() {
  const g = slaveCfg();
  const cfgs = slaveUnitsCfg();
  if (cfgs.length >= 64) { slUnitMsg(t("sl_too_many"), true); return; }
  const id = SlaveUtils.nextFreeUnitId(cfgs.map((x) => x.unit));
  if (id == null) { slUnitMsg(t("sl_too_many"), true); return; }
  const tplKey = ($("slUnitTpl") && $("slUnitTpl").value) || "ok";
  const tpl = SlaveUtils.unitTemplate(tplKey);
  const last = cfgs[cfgs.length - 1];
  const sz = last ? last.size : ((typeof SlaveUtils !== "undefined" && SlaveUtils.clampAreaSize)
    ? SlaveUtils.clampAreaSize(g.areaSize, 65536) : 65536);
  const c = { unit: id, size: sz, delay: tpl.delay || 0, mode: tpl.mode || "ok", ranges: [] };
  if (c.mode === "exc") c.exc = 2;
  cfgs.push(c);
  if (slAutoPollOn()) makeUnitDefaultPoll(c);
  cfgs.sort((a, b) => a.unit - b.unit);
  slaveUnitsCfg();
  renderSlaveUnits(); renderSlavePolls(); fillSlaveUnitSelect(); fillSlavePollUnitSelect();
  slaveReadAndFill();
  slUnitMsg(tfmt("sl_unit_added", { n: cfgs.length }), false);
  renderSlaveDirty();
  const tr = $("slUnitRows") && $("slUnitRows").querySelector(`tr[data-unit="${id}"]`);
  if (tr) {
    try { tr.scrollIntoView({ block: "nearest" }); } catch { /* ignore */ }
    const inp = tr.querySelector(".u-id");
    if (inp) { inp.focus(); if (inp.select) inp.select(); }
  }
}

/** Массовое добавление: «1-8, 10» в #slUnitRange с шаблоном и (опц.) опросом. */
function slaveUnitsAddRange() {
  const inp = $("slUnitRange");
  if (!inp) return;
  const rawTxt = String(inp.value || "");
  const r = SlaveUtils.parseUnitSpec(rawTxt);
  if (!r.ids.length) {
    slUnitMsg(tfmt("sl_unit_range_bad", { text: rawTxt.trim() || "—" }), true);
    if (inp.focus) inp.focus();
    return;
  }
  const g = slaveCfg();
  const cfgs = slaveUnitsCfg();
  const used = new Set(cfgs.map((x) => x.unit));
  const tplKey = ($("slUnitTpl") && $("slUnitTpl").value) || "ok";
  const tpl = SlaveUtils.unitTemplate(tplKey);
  const last = cfgs[cfgs.length - 1];
  const sz = last ? last.size : ((typeof SlaveUtils !== "undefined" && SlaveUtils.clampAreaSize)
    ? SlaveUtils.clampAreaSize(g.areaSize, 65536) : 65536);
  const skipped = [];
  let added = 0, limitHit = false;
  for (const u of r.ids) {
    if (used.has(u)) { skipped.push(u); continue; }
    if (cfgs.length >= 64) { limitHit = true; break; }
    const c = { unit: u, size: sz, delay: tpl.delay || 0, mode: tpl.mode || "ok", ranges: [] };
    if (c.mode === "exc") c.exc = 2;
    cfgs.push(c);
    used.add(u);
    added++;
    if (slAutoPollOn()) makeUnitDefaultPoll(c);
  }
  cfgs.sort((a, b) => a.unit - b.unit);
  slaveUnitsCfg();
  renderSlaveUnits(); renderSlavePolls(); fillSlaveUnitSelect(); fillSlavePollUnitSelect();
  slaveReadAndFill();
  inp.value = "";
  let m = tfmt("sl_unit_range_added", { n: added });
  if (skipped.length) m += " · " + tfmt("sl_unit_range_busy", { ids: skipped.join(", ") });
  if (limitHit) m += " · " + tfmt("sl_unit_range_limit", { n: 64 });
  slUnitMsg(m, r.bad.length > 0 && added === 0);
  if (added) renderSlaveDirty();
  if (added && inp.focus) inp.focus();
}

/* ---- «Опросы слейв» (п. 8): диапазоны регистров на устройство ---------- */
const SL_AREAS = [
  { v: "holding", label: "03 Holding (RW/RO)" },
  { v: "input", label: "04 Input (RO)" },
  { v: "coils", label: "01 Coils (RW/RO)" },
  { v: "discrete", label: "02 Discrete (RO)" },
];
// Короткие метки для таблиц и списков опросов слейва — как FUNC мастера.
const SL_FUNC = { holding: "03 Holding", input: "04 Input", coils: "01 Coils", discrete: "02 Discrete" };

/* ---- П. 8 (раунд 2): слейв управляется КАК МАСТЕР ------------------------
   Список именованных СОЕДИНЕНИЙ слейва (транспорт + порт/линия) и список
   именованных «ОПРОСОВ СЛЕЙВА» (диапазонов регистров с RW/RO). Активное
   соединение запускается Стартом во вкладке; диапазоны группируются по ID
   и уходят в банк. ---------------------------------------------------------- */
let slConnEditing = null;
let slPollEditing = null;

function slaveConnsCfg() {
  const g = slaveCfg();
  if (!Array.isArray(g.conns) || !g.conns.length) {
    // Миграция одиночных настроек v1.19 в список соединений.
    g.conns = [{
      id: "slc1",
      name: "Слейв 1",
      kind: g.mode === "serial" ? "serial" : (g.mode === "rtutcp" ? "rtutcp" : "tcp"),
      port: Number(g.port) || 10502,
      serial: { port: g.serial.port, baud: g.serial.baud, parity: g.serial.parity, data: g.serial.data, stop: g.serial.stop },
    }];
  }
  for (const c of g.conns) {
    c.id = String(c.id || ("slc" + Math.random().toString(36).slice(2, 8)));
    if (!c.name) c.name = "Слейв";
    c.kind = c.kind === "serial" || c.kind === "rtutcp" ? c.kind : "tcp";
    c.port = Math.max(1, Math.min(65535, Number(c.port) || 10502));
    if (!c.serial || typeof c.serial !== "object") c.serial = {};
    if (!c.serial.port) c.serial.port = "";
    if (!c.serial.baud) c.serial.baud = 9600;
    if (!c.serial.parity) c.serial.parity = "E";
    if (!c.serial.data) c.serial.data = 8;
    if (!c.serial.stop) c.serial.stop = 1;
  }
  if (!g.activeConn || !g.conns.some((c) => c.id === g.activeConn)) g.activeConn = g.conns[0].id;
  return g.conns;
}

function slaveActiveConn() {
  const conns = slaveConnsCfg();
  return conns.find((c) => c.id === slaveCfg().activeConn) || conns[0];
}

function slavePollsCfg() {
  const g = slaveCfg();
  if (!Array.isArray(g.polls)) g.polls = [];
  // Миграция плоских ranges устройств (v1.19) в именованные опросы слейва.
  if (!g.polls.length) {
    const flat = slaveUnitsCfg().flatMap((c) => (c.ranges || []).map((r) => ({ unit: c.unit, ...r })));
    if (flat.length) {
      g.polls = flat.map((p, i) => ({
        id: "slp" + (i + 1),
        name: `${t("sl_range_def")} ${i + 1}`,
        unit: p.unit,
        area: p.area || "holding",
        start: Math.max(0, Number(p.start) || 0),
        qty: Math.max(1, Number(p.qty) || 16),
        writable: !!p.writable,
      }));
    }
  }
  // Дефолтный опрос (v1.23): таблица слейва видна сразу, как у мастера с
  // демо-опросом «Реактор». Явное «удалить все» уважается флажком pollsDeleted.
  if (!g.polls.length && !g.pollsDeleted) {
    g.polls = [{ id: "slp1", name: t("sl_range_def"), unit: Number(g.unit) || 1,
      area: "holding", start: 0, qty: 16, writable: true, fmt: "u16" }];
  }
  for (const p of g.polls) {
    p.id = String(p.id || ("slp" + Math.random().toString(36).slice(2, 8)));
    if (!p.name) p.name = t("sl_range_def");
    p.unit = Math.max(0, Math.min(247, Number(p.unit) || 1));
    p.area = SL_AREAS.some((a) => a.v === p.area) ? p.area : "holding";
    p.start = Math.max(0, Math.min(65535, Number(p.start) || 0));
    p.qty = Math.max(1, Math.min(65536, Number(p.qty) || 16));
    p.writable = !!p.writable;
    if (!p.fmt || !FMTL[p.fmt]) p.fmt = "u16";
  }
  return g.polls;
}

/** Диапазоны юнита = его опросы слейва; единый источник — список опросов. */
function slaveSyncRanges() {
  const polls = slavePollsCfg();
  for (const c of slaveUnitsCfg()) {
    c.ranges = polls
      .filter((p) => Number(p.unit) === c.unit)
      .map((p) => ({ area: p.area, start: p.start, qty: p.qty, writable: !!p.writable }));
  }
}

function slConnDescribe(c) {
  if (c.kind === "serial") {
    const s = c.serial;
    return `Serial ${s.port || "—"} · ${s.baud} ${s.parity} ${s.data}${s.stop}`;
  }
  return `${c.kind === "rtutcp" ? "RTU/TCP" : "TCP"} :${c.port}`;
}

function renderSlaveConns() {
  const box = $("slConnList");
  if (!box) return;
  const conns = slaveConnsCfg();
  const g = slaveCfg();
  box.innerHTML = "";
  for (const c of conns) {
    const el = document.createElement("div");
    el.className = "item" + (c.id === g.activeConn ? " editing" : "");
    el.innerHTML = `<span class="grow"><b>${esc(c.name)}</b> <span class="sub">${esc(slConnDescribe(c))}</span></span>`;
    el.appendChild(miniBtn(ICO.edit, (ev) => {
      ev.stopPropagation();
      slConnEditing = c;
      $("slConnName").value = c.name;
      $("slRtu").value = c.kind;
      $("slPort").value = c.port;
      const bar = $("slSerialBar");
      if (bar) bar.hidden = c.kind !== "serial";
      const ser = c.serial;
      const smap = { slSerPort: "port", slSerBaud: "baud", slSerParity: "parity", slSerData: "data", slSerStop: "stop" };
      for (const [id, key] of Object.entries(smap)) {
        const e = $(id);
        if (e && ser[key] !== undefined && ser[key] !== "") e.value = String(ser[key]);
      }
      if (c.kind === "serial") fillSlaveSerialPorts();
      $("detSlConn").open = true;
      const cb = $("slConnCancel");
      if (cb) cb.hidden = false;
    }));
    el.appendChild(miniBtn(ICO.x, (ev) => {
      ev.stopPropagation();
      if (conns.length <= 1) { footer(t("sl_conn_last"), true); return; }
      g.conns = conns.filter((x) => x !== c);
      if (g.activeConn === c.id) g.activeConn = g.conns[0].id;
      slaveConnsCfg();
      renderSlaveConns();
      if (SLV.running) footer(t("sl_need_restart"));
    }));
    el.onclick = (ev) => {
      if (ev.target.closest("button")) return;
      g.activeConn = c.id;
      renderSlaveConns();
      if (SLV.running) footer(t("sl_need_restart"));
    };
    box.appendChild(el);
  }
}

function renderSlavePolls() {
  const box = $("slPollList");
  if (!box) return;
  const polls = slavePollsCfg();
  // Как список опросов мастера (renderPollList): имя + подстрока
  // «функция @адрес×кол-во · ID · формат · RW», ▲▼ меняют порядок
  // (= порядок таблиц в центре), правка и удаление.
  if (!sigChanged("slpolls", [window.LANG,
    polls.map((p) => [p.id, p.name, p.unit, p.area, p.start, p.qty, p.fmt, p.writable, p.label || ""]),
    slPollEditing ? slPollEditing.id : null])) return;
  box.innerHTML = "";
  for (const p of polls) {
    const i = polls.indexOf(p);
    const el = document.createElement("div");
    el.className = "item" + (slPollEditing === p ? " editing" : "");
    const rw = p.area === "input" || p.area === "discrete" ? "RO" : (p.writable ? "RW" : "RO");
    el.innerHTML = `<span class="grow"><b>${esc(p.name)}</b> <span class="sub">${esc(SL_FUNC[p.area] || p.area)} @${p.start}×${p.qty} · ID ${p.unit} · ${FMTL[p.fmt] || p.fmt} · ${rw}</span></span>`;
    if (i > 0) el.appendChild(miniBtn("▲", () => moveSlavePoll(i, -1), t("poll_up")));
    if (i < polls.length - 1) el.appendChild(miniBtn("▼", () => moveSlavePoll(i, 1), t("poll_down")));
    // Дублировать (v1.24): быстрое «задание регистров» на основе существующего.
    el.appendChild(miniBtn("\u29c9", (ev) => {
      ev.stopPropagation();
      const g = slaveCfg();
      const cp = JSON.parse(JSON.stringify(p));
      cp.id = "slp" + Date.now().toString(36);
      cp.name = p.name + " " + t("sl_copy");
      g.polls.splice(i + 1, 0, cp);
      g.pollsDeleted = false;
      slavePollsCfg();
      renderSlavePolls();
      slaveReadAndFill();
      if (SLV.running) footer(t("sl_need_restart"));
    }, t("poll_dup")));
    el.appendChild(miniBtn(ICO.edit, (ev) => {
      ev.stopPropagation();
      slPollEditing = p;
      $("slPollName").value = p.name;
      $("slPollUnit").value = p.unit;
      $("slPollArea").value = p.area;
      $("slPollStart").value = p.start;
      $("slPollQty").value = p.qty;
      $("slPollFmt").value = p.fmt || "u16";
      $("slPollRW").checked = p.writable;
      const lb = $("slPollLabel");
      if (lb) lb.value = p.label || "";
      $("detSlPoll").open = true;
      const cb = $("slPollCancel");
      if (cb) cb.hidden = false;
    }));
    el.appendChild(miniBtn(ICO.x, (ev) => {
      ev.stopPropagation();
      const g = slaveCfg();
      g.polls = polls.filter((x) => x !== p);
      if (!g.polls.length) g.pollsDeleted = true;
      if (slPollEditing === p) endSlPollEdit();
      slavePollsCfg();
      renderSlavePolls();
      slaveReadAndFill();
      if (SLV.running) footer(t("sl_need_restart"));
    }));
    box.appendChild(el);
  }
  if (!polls.length) {
    box.innerHTML = `<div class="empty">${esc(t("sl_polls_empty"))}</div>`;
  }
}

/** Порядок опросов слейва = порядок таблиц в центре (как movePoll). */
function moveSlavePoll(i, dir) {
  const polls = slavePollsCfg();
  const j = i + dir;
  if (j < 0 || j >= polls.length) return;
  [polls[i], polls[j]] = [polls[j], polls[i]];
  renderSlavePolls();
  const wrap = $("slTables");
  if (wrap) for (const c of [...wrap.children]) c._sig = null;
  slaveReadAndFill();
  if (SLV.running) footer(t("sl_need_restart"));
}

function endSlPollEdit() {
  slPollEditing = null;
  const cb = $("slPollCancel");
  if (cb) cb.hidden = true;
}

function endSlConnEdit() {
  slConnEditing = null;
  const c = slaveActiveConn();
  $("slConnName").value = c.name;
  $("detSlConn").open = false;
  const cb = $("slConnCancel");
  if (cb) cb.hidden = true;
}

function slaveSyncForm() {
  const g = slaveCfg();
  const c = slaveActiveConn();
  const set = (id, v) => { const e = $(id); if (e) e.value = String(v); };
  // Соединение слейва — из АКТИВНОГО элемента списка (п. 8: как у мастера).
  set("slPort", c.port);
  set("slRtu", c.kind);
  set("slUnits", g.units);
  set("slAreaSize", g.areaSize);
  set("slEditUnit", g.editUnit);
  set("slArea", g.area);
  set("slAddr", g.addr);
  set("slQty", g.qty);
  set("slFmt", g.fmt);
  set("slGen", g.gen);
  set("slGenAmp", g.genAmp);
  set("slGenBase", g.genBase);
  set("slGenPeriod", g.genPeriod);
  const ser = c.serial;
  const smap = { slSerPort: "port", slSerBaud: "baud", slSerParity: "parity", slSerData: "data", slSerStop: "stop" };
  for (const [id, key] of Object.entries(smap)) {
    const el = $(id);
    if (el && ser[key] !== undefined && ser[key] !== "") el.value = String(ser[key]);
  }
  const bar = $("slSerialBar");
  if (bar) bar.hidden = c.kind !== "serial";
  if (c.kind === "serial") fillSlaveSerialPorts();
  renderSlaveUnits();
  renderSlaveConns();
  renderSlavePolls();
  fillSlavePollUnitSelect();
  renderSlaveDirty();
}

/** Селект «какое устройство правим» — из запущенного банка. */
function fillSlaveUnitSelect() {
  const sel = $("slEditUnit");
  if (!sel) return;
  const cfgIds = (typeof slaveUnitsCfg === "function") ? slaveUnitsCfg().map((c) => c.unit) : [];
  const units = SLV.units && SLV.units.length ? SLV.units : (cfgIds.length ? cfgIds : [SLV.unit || 1]);
  const cur = String(Number(slaveCfg().editUnit) || units[0]);
  sel.innerHTML = units.map((u) => `<option value="${u}">Slave ${u}</option>`).join("");
  sel.value = units.includes(Number(cur)) ? cur : String(units[0]);
  slaveCfg().editUnit = Number(sel.value);
}

function slaveModeLabel() {
  if (SLV.mode === "serial") return "Serial RTU";
  if (SLV.mode === "rtutcp") return "RTU/TCP";
  if (SLV.mode === "tcp") return "TCP";
  return SLV.rtu ? "RTU/TCP" : "TCP";
}

function renderSlaveStatus() {
  const el = $("slStatus");
  if (el) {
    if (SLV.err) {
      // Ошибка старта висит рядом с кнопкой, пока пользователь не изменит
      // настройки и не нажмёт «Запустить» ещё раз — футер для этого не годится
      // (мимо него легко пролистнуть, v1.4.3 UX).
      el.innerHTML = `<b class="bad">✗ ${esc(t("sl_start_fail"))}: ${esc(SLV.err)}</b>`;
    } else if (SLV.running) {
      const us = SLV.units && SLV.units.length > 1 ? `${t("sl_units_label")} ${SLV.units.join(", ")}` : `Slave ${SLV.unit}`;
      el.innerHTML = `<b class="good">✓ ${esc(SLV.addr)}</b> · ${esc(us)} · ${slaveModeLabel()}${SLV.mode === "serial" ? "" : ` · ${esc(t("sl_clients"))}: ${SLV.clients}`}`;
    } else {
      const c = slaveActiveConn();
      const pick = c.kind === "serial" && !c.serial.port
        ? ` · <span class="warn">${esc(t("sl_ser_pick"))}</span>` : "";
      el.innerHTML = `<span class="sub">${esc(t("sl_off_hint"))}</span>${pick}`;
    }
  }
  const b1 = $("slBtnStart"), b2 = $("slBtnStop");
  if (b1) b1.disabled = SLV.running;
  if (b2) b2.disabled = !SLV.running;
  renderSlaveDirty();
}

async function slaveStart() {
  if (!hasTauri) { footer(t("sl_need_app"), true); return; }
  const g = slaveCfg();
  const conn = slaveActiveConn();
  // Диапазоны юнитов = их «опросы слейва» (единый источник — список).
  slaveSyncRanges();
  try {
    // Устройства на шине (v1.13): у каждого свой ID, диапазон и error simulator.
    const cfgs = slaveUnitsCfg();
    const args = {
      port: conn.kind === "serial" ? 10502 : conn.port,
      unit: cfgs[0].unit,
      units: cfgs.map((c) => c.unit),
      unitCfg: cfgs.map((c) => ({
        unit: c.unit,
        size: c.size,
        delayMs: c.delay,
        silent: c.mode === "silent",
        exc: c.mode === "exc" ? 2 : null,
        ranges: (c.ranges || []).map((r) => ({
          area: r.area,
          start: Math.max(0, Math.min(65535, Number(r.start) || 0)),
          qty: Math.max(1, Math.min(65536, Number(r.qty) || 1)),
          writable: !!r.writable,
        })),
      })),
      mode: conn.kind === "serial" ? "serial" : conn.kind,
      serial: null,
    };
    const sz = SlaveUtils.clampAreaSize(g.areaSize, 65536);
    args.sizes = { coils: sz, discrete: sz, holding: sz, input: sz };
    if (args.mode === "serial") {
      if (!conn.serial.port) { footer(t("sl_ser_pick"), true); return; }
      args.serial = {
        port: conn.serial.port,
        baud: Number(conn.serial.baud) || 9600,
        parity: conn.serial.parity || "E",
        dataBits: Number(conn.serial.data) || 8,
        stopBits: Number(conn.serial.stop) || 1,
      };
    }
    const st = await invoke("slave_start", args);
    SLV.err = "";
    SLV.running = st.running; SLV.addr = st.addr; SLV.unit = st.unit;
    SLV.units = Array.isArray(st.units) && st.units.length ? st.units : args.units;
    SLV.editUnit = SLV.units.includes(Number(g.editUnit)) ? Number(g.editUnit) : SLV.units[0];
    SLV.rtu = st.rtu; SLV.mode = st.mode; SLV.clients = st.clients;
    SLV.sig = slaveRunSig();
    fillSlaveUnitSelect();
    fillSlavePollUnitSelect();
    for (const c of ($("slTables") ? $("slTables").children : [])) c._sig = null;
    renderSlaveStatus();
    footer(t("sl_started") + st.addr);
    slaveReadAndFill();
  } catch (e) {
    // Ошибка старта — прямо в статусной строке слейв-панели, а не только в
    // футере: пользователь должен видеть её там, где нажимал кнопку.
    SLV.err = String(e);
    renderSlaveStatus();
    footer(t("sl_start_fail") + ": " + String(e), true);
  }
}

async function slaveStop() {
  if (!hasTauri) { footer(t("sl_need_app"), true); return; }
  try { await invoke("slave_stop"); } catch { /* уже остановлен */ }
  SLV.running = false; SLV.clients = 0; SLV.err = ""; SLV.sig = null;
  renderSlaveStatus();
  footer(t("sl_stopped"));
}

// Called from the refresh tick: status + generator + (on the tab) the grid.
async function slaveTick() {
  if (!hasTauri) return;
  const view = $("viewSlave");
  const vis = view && !view.hidden;
  if (!vis && !SLV.running) return;
  if (SLV.busy) return; // тик не накладывается на предыдущий (аудит v1.24)
  SLV.busy = true;
  try {
    const st = await invoke("slave_status");
    SLV.running = st.running; SLV.addr = st.addr; SLV.unit = st.unit;
    if (Array.isArray(st.units) && st.units.join() !== SLV.units.join()) {
      SLV.units = st.units;
      fillSlaveUnitSelect();
    }
    SLV.rtu = st.rtu; SLV.mode = st.mode; SLV.clients = st.clients;
    // Автогенерация нужна всегда, пока симулятор запущен (демо-проект уходит на
    // вкладку «Схема» — без неё значения замирали). При gen="none" slaveGen()
    // выходит сразу и ничего не шлёт, так что скрытая вкладка ничего не стоит.
    if (SLV.running) { SLV.err = ""; slaveGen(); }
    if (vis || document.querySelector('#floatLayer .card[data-poll^="slp"][data-floated="1"]')) { renderSlaveStatus(); await slaveReadAndFill(); }
  } catch { /* приложение закрывается */ }
  finally { SLV.busy = false; }
}

async function slaveRefreshNow() {
  if (!hasTauri) return;
  try {
    const st = await invoke("slave_status");
    SLV.running = st.running; SLV.addr = st.addr; SLV.unit = st.unit;
    if (Array.isArray(st.units) && st.units.join() !== SLV.units.join()) {
      SLV.units = st.units;
      fillSlaveUnitSelect();
      for (const c of ($("slTables") ? $("slTables").children : [])) c._sig = null;
    }
    SLV.rtu = st.rtu; SLV.mode = st.mode; SLV.clients = st.clients;
    if (SLV.running) SLV.err = "";
    renderSlaveStatus();
    await slaveReadAndFill();
    await slaveLogPoll();
  } catch (e) { footer(String(e), true); }
}

/* ---- Монитор обмена slave-симулятора (raw-кадры, v1.10) ------------------ */
const SLLOG = { n: 0, top: "", func: "", unit: "" };

function slaveLogKey(e) {
  return e.ts_ms + "\u0001" + e.dir + "\u0001" + (e.func ?? "") + "\u0001" + (e.unit ?? "") + "\u0001" + e.text;
}

async function slaveLogPoll() {
  if (!hasTauri) return;
  let entries = [];
  try { entries = await invoke("slave_log"); } catch { return; }
  fillSlaveLogFilters(entries);
  renderSlaveLog(entries);
}

/** Списки значений фильтров монитора — из того, что реально в буфере. */
function fillSlaveLogFilters(entries) {
  const funcs = [...new Set(entries.map((e) => e.func).filter((x) => x != null))].sort((a, b) => a - b);
  const units = [...new Set(entries.map((e) => e.unit).filter((x) => x != null))].sort((a, b) => a - b);
  fillSelectOptions($("slLogFunc"), funcs, SLLOG.func, (n) => "FC" + n);
  fillSelectOptions($("slLogUnit"), units, SLLOG.unit, (n) => "Slave " + n);
}

function renderSlaveLog(entries) {
  const box = $("slLog");
  if (!box) return;
  const log = entries.filter((e) => SlaveUtils.logPass(e, SLLOG.func, SLLOG.unit));
  const ent = (e) => slaveLogKey(e);
  const top = log.length ? ent(log[0]) : "";
  if (!SLLOG.n || log.length < SLLOG.n || log.slice(0, 80).findIndex((e) => ent(e) === SLLOG.top) === -1) {
    box.innerHTML = "";
    for (const e of log.slice(0, 200)) appendSlaveLogLine(box, e);
    SLLOG.n = Math.min(log.length, 200); SLLOG.top = top;
    return;
  }
  const knownIdx = log.slice(0, 80).findIndex((e) => ent(e) === SLLOG.top);
  const frag = document.createDocumentFragment();
  for (const e of log.slice(0, knownIdx)) appendSlaveLogLine(frag, e);
  box.insertBefore(frag, box.firstChild);
  while (box.children.length > 200) box.removeChild(box.lastChild);
  SLLOG.n = Math.min(log.length, 200); SLLOG.top = top;
}

function appendSlaveLogLine(frag, e) {
  const el = document.createElement("div");
  el.className = "e " + (e.ok ? "" : "bad");
  const tag = e.func != null
    ? `<span class="ltag" title="код функции">FC${e.func}</span>${e.unit != null ? `<span class="ltag" title="slave ID">U${e.unit}</span>` : ""}` : "";
  const time = new Date(e.ts_ms).toLocaleTimeString();
  el.innerHTML = `<span class="dir">${time}</span><span class="dir">${e.dir}</span>${tag} ${esc(e.text)}`;
  frag.appendChild(el);
}

function bindSlaveLogFilters() {
  const apply = () => {
    SLLOG.func = ($("slLogFunc") && $("slLogFunc").value) || "";
    SLLOG.unit = ($("slLogUnit") && $("slLogUnit").value) || "";
    SLLOG.n = 0; SLLOG.top = "";
    if (hasTauri) slaveLogPoll();
  };
  const f = $("slLogFunc"), u = $("slLogUnit");
  if (f) f.onchange = apply;
  if (u) u.onchange = apply;
}

// Автогенерация значений (синус/пила/шум) в выбранной области — мастеры
// (внешние и сам мастер этого приложения) видят «живое устройство».
function slaveGen() {
  const g = slaveCfg();
  if (g.gen === "none" || !SLV.running) return;
  const qty = Math.max(1, Math.min(200, Number(g.qty) || 16));
  const start = Math.max(0, Math.min(65535, Number(g.addr) || 0));
  const isBits = g.area === "coils" || g.area === "discrete";
  const amp = Number(g.genAmp) || 0;
  const base = Number(g.genBase) || 0;
  const period = Math.max(1, Number(g.genPeriod) || 10);
  const t = Date.now() / 1000;
  const vals = [];
  for (let i = 0; i < qty; i++) {
    let v;
    if (g.gen === "sine") v = base + amp * Math.sin((t / period) * 2 * Math.PI + i * 0.35);
    else if (g.gen === "ramp") v = base + ((t % period) / period) * amp;
    else v = base + Math.random() * amp;
    vals.push(isBits
      ? (amp > 0 && (v - base) / amp > 0.5 ? 1 : 0)
      : Math.max(0, Math.min(65535, Math.round(v))));
  }
  invoke("slave_write", { unit: Number(g.editUnit) || SLV.editUnit, area: g.area, start, values: vals }).catch(() => {});
}

/** Таблицы опросов слейва — ДУБЛЬ вкладки мастера (buildGrid): карточка на
    каждый «опрос слейва», шапка с селектами формата и вида отображения,
    таблица 7 колонок (Адрес/Имя/Значение/Тренд/Ед./Качество/Авария),
    RW-строки пишутся прямо из таблицы (slave_write), ПКМ по значению —
    цикл dec→hex→bin, двойной клик по имени — переименование, чипсы
    именованных битов — как у мастера (cfg.bitNames["slp…:адрес"]). */
function slaveValueText(p, slice, mode) {
  if (!slice || !slice.length) return "—";
  if (mode === "hex") return regBitsText(slice, "hex");
  if (mode === "bin") return regBitsText(slice, "bin");
  const v = regDecode(slice, p.fmt || "u16")[0];
  return Number.isFinite(v) ? String(Math.round(v * 10000) / 10000) : "—";
}

function slaveDispModeOf(pid, addr) {
  const key = pid + ":" + addr;
  return (cfg.slaveRowDisp && cfg.slaveRowDisp[key]) ||
    (cfg.slave && cfg.slave.dispMode && cfg.slave.dispMode[pid]) || "dec";
}

function cycleSlaveRowDisp(pid, addr) {
  if (!cfg.slaveRowDisp) cfg.slaveRowDisp = {};
  const key = pid + ":" + addr;
  const cur = slaveDispModeOf(pid, addr);
  const next = cur === "dec" ? "hex" : cur === "hex" ? "bin" : "dec";
  if (next === "dec") delete cfg.slaveRowDisp[key];
  else cfg.slaveRowDisp[key] = next;
  slaveReadAndFill();
}

async function slaveReadAndFill() {
  const g = slaveCfg();
  const wrap = $("slTables");
  if (!wrap) return;
  const polls = slavePollsCfg();
  // Пока slave не запущен — показываем все опросы конфига (превью, значения
  // «—», качество off); запущен — только те, чьи юниты реально в банке.
  const bankUnits = (SLV.running && SLV.units && SLV.units.length)
    ? SLV.units.map(Number)
    : null;
  const want = bankUnits
    ? polls.filter((p) => bankUnits.includes(Number(p.unit)))
    : polls.slice();
  for (const el of [...wrap.children]) {
    const id = el.dataset.poll;
    if (!id || !want.some((p) => String(p.id) === id)) el.remove();
  }
  if (!want.length) {
    if (!wrap.querySelector(".empty")) {
      const d = document.createElement("div");
      d.className = "empty";
      d.textContent = t("sl_polls_center");
      wrap.appendChild(d);
    }
    return;
  }
  const empty = wrap.querySelector(".empty");
  if (empty) empty.remove();
  await Promise.all(want.map(async (p) => {
    const sig = [p.id, p.unit, p.area, p.start, p.qty, p.fmt, p.writable,
      p.labels ? Object.keys(p.labels).length : 0,
      (cfg.bitNames && Object.keys(cfg.bitNames).filter((k) => k.startsWith(p.id + ":")).length) || 0,
      window.LANG].join("|");
    let card = wrap.querySelector(`.card[data-poll="${p.id}"]`);
    if (!card) {
      card = slavePollCard(p);
      wrap.appendChild(card);
    }
    if (card._sig !== sig) {
      card._sig = sig;
      slaveBuildGrid(card, p);
    }
    let regs = null;
    if (SLV.running) {
      try {
        regs = await invoke("slave_read", { unit: p.unit, area: p.area, start: p.start, qty: Math.max(1, Math.min(2000, p.qty)) });
      } catch { /* slave остановили посреди тика */ }
    }
    slaveFillGrid(card, p, regs);
  }));
}

function slavePollCard(p) {
  const card = document.createElement("div");
  card.className = "card";
  card.dataset.poll = String(p.id);
  const head = document.createElement("div");
  head.className = "card-head";
  const rw = p.area === "input" || p.area === "discrete" ? "RO" : (p.writable ? "RW" : "RO");
  head.innerHTML = `<h2>${esc(p.name)}</h2>
    <span class="meta">${esc(SL_FUNC[p.area] || p.area)} · @${p.start}×${p.qty} · ID ${p.unit} · ${FMTL[p.fmt] || p.fmt} · ${rw}</span>
    <span class="stat"></span>`;
  // Формат значений опроса — тот же селект, что у мастера (uint16/int16/…/f64).
  const fs = document.createElement("select");
  fs.className = "fmtsel";
  fs.title = t("fmt_hint");
  fs.innerHTML = FMT_OPTS;
  fs.value = p.fmt || "u16";
  fs.onchange = () => {
    p.fmt = fs.value;
    renderSlavePolls();
    const wrap = $("slTables");
    if (wrap) for (const c of [...wrap.children]) c._sig = null;
    slaveReadAndFill();
  };
  head.appendChild(fs);
  // Вид отображения dec/hex/bin — на опрос, как у мастера; ПКМ по ячейке
  // значения переключает вид отдельной строки.
  const ds = document.createElement("select");
  ds.className = "fmtsel";
  ds.title = t("disp_mode_title");
  ds.innerHTML = `<option value="dec">${t("disp_dec")}</option><option value="hex">${t("disp_hex")}</option><option value="bin">${t("disp_bin")}</option>`;
  ds.value = (cfg.slave && cfg.slave.dispMode && cfg.slave.dispMode[p.id]) || "dec";
  ds.onchange = () => {
    slaveCfg();
    if (!cfg.slave.dispMode) cfg.slave.dispMode = {};
    if (ds.value === "dec") delete cfg.slave.dispMode[p.id]; else cfg.slave.dispMode[p.id] = ds.value;
    slaveReadAndFill();
  };
  head.appendChild(ds);
  // Открепить таблицу слейва в плавающее окно — как у мастера (v1.23).
  const fb = document.createElement("button");
  fb.className = "fmtsel floatbtn";
  fb.title = t("float_hint");
  fb.textContent = "\u25a6";
  fb.onclick = (e) => { e.stopPropagation(); floatToggle(p.id); };
  head.appendChild(fb);
  // Режим плавающей таблицы: «поверх всего приложения» ↔ «в пределах вкладки».
  const fm = document.createElement("button");
  fm.className = "fmtsel floatmodebtn";
  fm.title = t("float_mode_hint");
  fm.textContent = "\u29c9";
  fm.hidden = true;
  fm.onclick = (e) => { e.stopPropagation(); floatModeToggle(p.id); };
  head.appendChild(fm);
  card.appendChild(head);
  const table = document.createElement("table");
  table.className = "regtable";
  table.innerHTML = `<thead><tr><th>${t("th_addr")}</th><th>${t("th_name")}</th><th>${t("th_value")}</th><th>${t("th_trend")}</th><th>${t("th_unit")}</th><th>${t("th_quality")}</th><th>${t("th_alarm")}</th></tr></thead>`;
  const body = document.createElement("tbody");
  table.appendChild(body);
  card.appendChild(table);
  return card;
}

/** Строки карточки: как buildGrid мастера. RW (03 Holding / 01 Coils с
    флажком) — клик по строке открывает модал записи; RO — только значения. */
function slaveBuildGrid(card, p) {
  const isBits = p.area === "coils" || p.area === "discrete";
  const step = isBits ? 1 : fmtRegs(p.fmt);
  const writable = (p.area === "holding" || p.area === "coils") && !!p.writable;
  const nRows = Math.max(1, Math.ceil(p.qty / step));
  const body = card.querySelector("tbody");
  body.innerHTML = "";
  const rec = { rows: new Map(), cells: new Map(), bits: new Map(), prev: new Map() };
  for (let i = 0; i < nRows; i++) {
    const addr = p.start + i * step;
    const key = p.id + ":" + addr;
    const tr = document.createElement("tr");
    tr.className = "row";
    tr.dataset.key = key;
    tr.innerHTML = `<td class="mono">${addr}</td><td>${esc(regLabel(p, addr))}</td>
      <td class="mono"><b>—</b></td><td></td><td></td>
      <td class="off">off</td><td></td>`;
    const nameTd = tr.children[1], valTd = tr.children[2];
    // Чипсы именованных битов WORD-строки — как у мастера.
    const labels = isBits || step !== 1 ? null : bitLabelsOf(cfg, p.id, addr);
    if (labels) {
      const strip = document.createElement("div");
      strip.className = "bitstrip";
      const ns = Object.keys(labels).map(Number).sort((a, b) => a - b);
      strip.innerHTML = ns.map((n) => `<span class="bit" data-b="${n}">${esc(labels[n])}</span>`).join("");
      strip.onclick = (ev) => ev.stopPropagation();
      strip.oncontextmenu = (ev) => ev.stopPropagation();
      nameTd.appendChild(strip);
      rec.bits.set(key, strip);
    }
    if (writable) {
      tr.title = t("row_write_hint");
      tr.onclick = () => slaveWriteRow(p, addr, isBits, tr._cur || "0");
    } else {
      tr.title = t("wr_input_ro");
    }
    nameTd.title = t("row_edit_hint");
    nameTd.ondblclick = (ev) => { ev.stopPropagation(); slaveRowRename(p, addr); };
    valTd.title = t("disp_hint");
    valTd.oncontextmenu = (ev) => { ev.preventDefault(); ev.stopPropagation(); cycleSlaveRowDisp(p.id, addr); };
    rec.rows.set(key, tr);
    rec.cells.set(key, { val: tr.children[2].firstChild, q: tr.children[5], spark: tr.children[3], u: tr.children[4] });
    body.appendChild(tr);
  }
  card._rec = rec;
}

function slaveFillGrid(card, p, regs) {
  const isBits = p.area === "coils" || p.area === "discrete";
  const step = isBits ? 1 : fmtRegs(p.fmt);
  const nRows = Math.max(1, Math.ceil(p.qty / step));
  const rec = card._rec;
  const stat = card.querySelector(".stat");
  if (stat) stat.textContent = SLV.running ? "▶" : "■";
  if (!rec) return;
  for (let i = 0; i < nRows; i++) {
    const addr = p.start + i * step;
    const key = p.id + ":" + addr;
    const cell = rec.cells.get(key);
    if (!cell) return;
    const slice = regs ? regs.slice(i * step, (i + 1) * step) : [];
    const mode = slaveDispModeOf(p.id, addr);
    const dec = regs ? slaveValueText(p, slice, "dec") : "—";
    cell.val.textContent = regs ? slaveValueText(p, slice, mode) : "—";
    const q = regs ? "good" : "off";
    cell.q.className = q;
    cell.q.textContent = q;
    if (cell.u) cell.u.textContent = p.label || "";
    // Тренд (спарклайн) и мигание строки при изменении — как у мастера (v1.23).
    const vNum = regs ? parseFloat(dec) : NaN;
    const changed = Number.isFinite(vNum) && rec.prev.has(key) && rec.prev.get(key) !== vNum;
    if (Number.isFinite(vNum)) rec.prev.set(key, vNum);
    if (cell.spark) {
      if (regs && Number.isFinite(vNum)) {
        sparkPushVal(key, vNum, changed ? Date.now() : null);
        cell.spark.innerHTML = sparkLineSvg(SPARK_HIST[key]);
      } else cell.spark.innerHTML = "";
    }
    if (changed) {
      const tr0 = rec.rows.get(key);
      if (tr0) {
        tr0.classList.add("blink");
        clearTimeout(tr0._bt);
        tr0._bt = setTimeout(() => tr0.classList.remove("blink"), 1100);
      }
    }
    // Текущее значение для модала записи — в удобном виде (как у мастера).
    const tr = rec.rows.get(key);
    if (tr) {
      tr._cur = regs
        ? ((p.fmt === "hex" || p.fmt === "hex32") ? regBitsText(slice, "hex")
          : p.fmt === "bin" || p.fmt === "bin16" ? regBitsText(slice, "bin")
          : dec)
        : (isBits ? "0" : "0");
    }
    const strip = rec.bits.get(key);
    if (strip) {
      const raw = Number(slice[0]) || 0;
      for (const chip of strip.children) {
        chip.classList.toggle("on", !!((raw >> Number(chip.dataset.b)) & 1));
      }
    }
  }
}

/** Запись из таблицы слейва — тот же модал, что writeRow мастера; значения
    кодируются форматом опроса (u32/f32 пишут 2 регистра). */
async function slaveWriteRow(p, addr, isBits, cur) {
  if (!hasTauri) return;
  if (!(p.area === "holding" || p.area === "coils") || !p.writable) return;
  openValueModal(
    tfmt("write_title", { func: SL_FUNC[p.area] || p.area, addr, name: regLabel(p, addr), cur })
      + " [" + (FMTL[p.fmt] || p.fmt) + "]",
    cur,
    async (val) => {
      try {
        const values = isBits ? [Number(val) ? 1 : 0] : regEncode(val, p.fmt);
        await invoke("slave_write", { unit: p.unit, area: p.area, start: addr, values });
        slaveReadAndFill();
      } catch (e) { footer(String(e), true); }
    });
}

/** Переименование строки (двойной клик по имени) — подпись в labels опроса. */
function slaveRowRename(p, addr) {
  openValueModal(`${p.name} @${addr} — ${t("row_edit_hint")}`, regLabel(p, addr), (val) => {
    const name = String(val || "").trim();
    if (!p.labels) p.labels = {};
    if (name && name !== `${p.name}[${addr}]`) p.labels[String(addr)] = name;
    else delete p.labels[String(addr)];
    if (p.labels && !Object.keys(p.labels).length) delete p.labels;
    renderSlavePolls();
    slaveReadAndFill();
  });
}

/* --------------------------------------------------------------- helpers -- */
function synthRows(cp) {
  const f = cp.fmt || "u16";
  const step = fmtRegs(f);
  const n = Math.max(1, Math.floor((cp.qty || 1) / step));
  const labels = cp.labels || {};
  const out = [];
  for (let i = 0; i < n; i++) {
    const addr = (cp.start || 0) + i * step;
    out.push({
      addr, disp_addr: dispAddr(cp, addr),
      name: labels[String(addr)] || `${cp.name}[${addr}]`,
      display: "—", unit: cp.unit || "", quality: "off",
      alarm_level: "ok", alarm_msg: "", fg: null, bg: null, blink: false,
    });
  }
  return out;
}

function describe(c) {
  const sl = ` slave ${c.slave != null ? c.slave : 1}`;
  if (c.kind === "tcp") return "TCP " + c.host + ":" + c.port + sl;
  if (c.kind === "rtu_over_tcp") return "RTU/TCP " + c.host + ":" + c.port + sl;
  if (c.kind === "ascii_over_tcp") return "ASCII/TCP " + c.host + ":" + c.port + sl;
  if (c.kind === "rtu") return `Serial ${c.serial.port} ${c.serial.baud} ${c.serial.parity}${c.serial.data_bits}${c.serial.stop_bits}${sl}`;
  if (c.kind === "ascii") return `ASCII ${c.serial.port}${sl}`;
  return (KINDL[c.kind] || c.kind) + sl;
}
function condText(c, labels, enums) {
  // Enum labels (v1.31): eq/ne/ranges read as «= Running (2)» when the
  // register has an enum table; numeric fallback otherwise (see enum-rules.js).
  if (window.EnumRules && c && c.kind !== "bit" && c.kind !== "always") {
    const withEnum = EnumRules.formatCond(c, enums || []);
    if (withEnum != null) return withEnum;
  }
  switch (c.kind) {
    case "gt": return `> ${c.v}`; case "ge": return `≥ ${c.v}`; case "lt": return `< ${c.v}`; case "le": return `≤ ${c.v}`;
    case "eq": return `= ${c.v}`; case "ne": return `≠ ${c.v}`;
    case "in_range": return `${c.lo}..${c.hi}`; case "outside_range": return `вне ${c.lo}..${c.hi}`;
    case "bit": return bitCondText(c.n, c.set !== false, labels, t("bits_set"), t("bits_unset"));
    case "always": return t("c_always");
    default: return c.kind;
  }
}
function miniBtn(html, fn, title, label) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "mini";
  b.innerHTML = html;
  b.onclick = fn;
  let ttl = title || "";
  if (!ttl && typeof html === "string") {
    // Иконочные кнопки списков (без текста) — доступное имя из иконки.
    if (html.includes("i-edit")) ttl = t("act_edit");
    else if (html.includes("i-x")) ttl = t("act_delete");
    else if (html.includes("i-plus")) ttl = t("act_add");
  }
  if (ttl) { b.title = ttl; b.setAttribute("aria-label", label || ttl); }
  return b;
}
function esc(s) { return String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }
function footer(text, bad) { const b = $("errbar"); b.className = "errbar" + (bad ? " bad" : ""); b.textContent = text; }

/* ------------------------------------------------------------- schema ---- */
let drag = null;

// Карта строк по ключу «poll:addr» — строим один раз на снапшот (аудит v1.24:
// раньше пересобиралась на каждый виджет каждый тик).
function liveMap() {
  if (liveMap._snap === snap && liveMap._m) return liveMap._m;
  const m = {};
  if (snap) for (const p of snap.polls) for (const row of (p.rows || [])) m[`${p.id}:${row.addr}`] = row;
  liveMap._snap = snap;
  liveMap._m = m;
  return m;
}

function addWidget() {
  const val = $("wReg").value;
  if (!val) { footer(t("no_widgets"), true); return; }
  cfg.mimic = cfg.mimic || [];
  const n = cfg.mimic.length;
  const item = {
    id: Date.now(),
    type: $("wType").value,
    x: 30 + (n % 6) * 150,
    y: 30 + Math.floor(n / 6) * 110,
  };
  if (val.startsWith("calc:")) {
    // Виджет на вычисляемом тэге: значение считает движок (только чтение).
    item.calc = val.slice(5);
    item.label = item.calc;
  } else {
    const [pid, addr] = val.split(":").map(Number);
    const poll = findCfgPoll(pid);
    item.poll = pid;
    item.addr = addr;
    item.label = poll ? regLabel(poll, addr) : String(addr);
    // П. 2: для битовых элементов сразу подсказываем, где выбрать бит.
    if (item.type === "lamp" || item.type === "state" || item.type === "button") {
      const labels = bitLabelsOf(cfg, pid, addr);
      if (labels && Object.keys(labels).length) footer(t("w-bit-hint"));
    }
  }
  // Настраиваемые дефолты по типу — всё правится двойным кликом.
  if (item.type === "gauge") { item.min = 0; item.max = 100; item.unit = ""; }
  if (item.type === "bar") { item.min = 0; item.max = 100; }
  if (item.type === "button") { item.onVal = 1; item.offVal = 0; item.btnLabel = ""; }
  if (item.type === "trend") { item.min = null; item.max = null; } // автоось
  if (item.type === "slider") { item.min = 0; item.max = 1000; item.step = 1; }
  cfg.mimic.push(item);
  renderSchema();
}

/* Mimic updates in place too: widgets rebuild only when cfg.mimic changes
   (add/delete/configure), live values patch every tick — перестроение рвёт
   перетаскивание и двойные клики. */
const SC = { sig: null, els: new Map() };

function schemaSig() { return JSON.stringify([window.LANG, cfg.mimic]); }

function renderSchema() {
  const canvas = $("canvas");
  if (!canvas || drag) return;
  const s = schemaSig();
  if (s !== SC.sig) {
    SC.sig = s;
    SC.els.clear();
    canvas.innerHTML = "";
    for (const w of (cfg.mimic || [])) buildWidget(canvas, w);
    return;
  }
  updateSchemaTick();
}

function buildWidget(canvas, w) {
  const el = document.createElement("div");
  el.className = "widget";
  el.style.left = w.x + "px";
  el.style.top = w.y + "px";
  const name = w.label || `${w.type} ${w.addr}`;
  const refs = { el, type: w.type };
  if (w.type === "lamp") {
    el.innerHTML = `<div class="lamp"></div><div class="wlabel">${esc(name)}</div>`;
    refs.lamp = el.querySelector(".lamp");
  } else if (w.type === "value") {
    el.innerHTML = `<div class="wval"></div><div class="wlabel">${esc(name)}</div>`;
    refs.val = el.querySelector(".wval");
  } else if (w.type === "bar") {
    el.innerHTML = `<div class="wlabel"></div><div class="bar"><i></i></div>`;
    refs.lab = el.querySelector(".wlabel");
    refs.bar = el.querySelector(".bar i");
  } else if (w.type === "gauge") {
    el.innerHTML = `<div class="ggauge"></div><div class="wlabel">${esc(name)}${w.unit ? " · " + esc(w.unit) : ""}</div>`;
    refs.gauge = el.querySelector(".ggauge");
  } else if (w.type === "button") {
    el.classList.add("wbutton");
    el.innerHTML = `<div class="mbtn"></div><div class="wlabel">${esc(name)}</div>`;
    refs.btn = el.querySelector(".mbtn");
    el.onclick = (ev) => { if (!ev.target.classList.contains("wdel")) buttonWrite(w); };
  } else if (w.type === "trend") {
    el.classList.add("wtrend");
    el.innerHTML = `<div class="wlabel"></div><div class="trendbox"></div>`;
    refs.lab = el.querySelector(".wlabel");
    refs.trend = el.querySelector(".trendbox");
  } else if (w.type === "state") {
    el.classList.add("wstate");
    el.innerHTML = `<div class="wstate-val">—</div><div class="wlabel">${esc(name)}</div>`;
    refs.state = el.querySelector(".wstate-val");
  } else if (w.type === "input") {
    // Поле ручного ввода значения (отзыв v1.13): ввели число + Enter → запись
    // в регистр. Текущее значение — в placeholder, цвет — от правила.
    el.classList.add("winputbox");
    el.innerHTML = `<div class="wlabel">${esc(name)}</div>` +
      `<input type="text" class="winput" inputmode="numeric" placeholder="${esc(t("w_input_ph"))}" title="${esc(t("w_dbl_hint"))}" />`;
    refs.inp = el.querySelector(".winput");
    refs.inp.onmousedown = (ev) => ev.stopPropagation(); // поле не тащит виджет
    refs.inp.onkeydown = (ev) => {
      ev.stopPropagation();
      if (ev.key === "Enter") { inputWrite(w, refs.inp.value); refs.inp.value = ""; refs.inp.blur(); }
      if (ev.key === "Escape") { refs.inp.value = ""; refs.inp.blur(); }
    };
    refs.inp.onchange = () => { if (refs.inp.value.trim() !== "") { inputWrite(w, refs.inp.value); refs.inp.value = ""; } };
  } else if (w.type === "slider") {
    el.classList.add("wslider");
    el.innerHTML = `<div class="wlabel">${esc(name)}</div><input type="range" class="rslider" /><div class="slval mono">—</div>`;
    refs.slider = el.querySelector(".rslider");
    refs.slval = el.querySelector(".slval");
    const lo = Number.isFinite(w.min) ? w.min : 0;
    const hi = Number.isFinite(w.max) ? w.max : 1000;
    refs.slider.min = lo;
    refs.slider.max = hi;
    refs.slider.step = Math.max(Number(w.step) || 1, 1);
    // Значение берём из oninput (во время перетаскивания), а не на смене —
    // тик перерисовки мог бы успеть сбросить ползунок из-под пользователя.
    refs.slPend = null;
    refs.slTouch = 0;
    refs.slider.oninput = () => {
      refs.slPend = Number(refs.slider.value);
      refs.slval.textContent = refs.slider.value;
      refs.slTouch = Date.now();
    };
    let wdeb = null;
    refs.slider.onchange = () => {
      clearTimeout(wdeb);
      wdeb = setTimeout(() => sliderWrite(w, refs.slPend != null ? refs.slPend : Number(refs.slider.value)), 250);
    };
    // Ползунок тянем мышью, а не виджет; клик по слайдеру не тащит элемент.
    refs.slider.onmousedown = (ev) => ev.stopPropagation();
  } else {
    el.innerHTML = `<div class="wlabel">${esc(name)}</div>`;
  }
  const del = document.createElement("div");
  del.className = "wdel";
  del.innerHTML = ICO.x;
  del.onclick = (ev) => {
    ev.stopPropagation();
    cfg.mimic = cfg.mimic.filter((x) => x.id !== w.id);
    renderSchema();
  };
  el.appendChild(del);
  el.ondblclick = () => openWidgetModal(w);
  el.title = t("w_click_hint");
  // Настройки — двойной клик И правая кнопка мыши (отзыв v1.13: «не каждый
  // догадается про двойной клик»).
  el.oncontextmenu = (ev) => { ev.preventDefault(); openWidgetModal(w); };
  el.onmousedown = (ev) => startDrag(ev, w, el);
  canvas.appendChild(el);
  SC.els.set(w.id, refs);
}

// Источник виджета, единый «row-like» вид: строка снапшота регистра или
// вычисляемый тэг. Правила (32 ветки на регистр) уже применены движком:
// row.name несёт текст сработавшей ветки, fg/bg/blink — её стиль.
function widgetRow(w) {
  if (w.calc) {
    const c = ((snap && snap.computed) || []).find((x) => x.name === w.calc);
    if (!c) return null;
    return {
      name: w.label || w.calc, display: c.display, unit: c.unit || "",
      raw: null, value: c.value, alarm_level: c.ok ? "ok" : "bad",
      alarm_msg: c.err || "", fg: null, bg: null, blink: false,
      quality: c.ok ? "good" : "bad",
    };
  }
  return liveMap()[`${w.poll}:${w.addr}`] || null;
}

// Цвет виджета: сначала цвет сработавшей ветки правила (fg/bg), затем
// уровень аварии — как в таблице, только на схеме.
function ruleColorOf(row) {
  if (!row) return { color: null, blink: false, fg: null, bg: null };
  let color = row.bg || row.fg || null;
  if (!color) {
    const lvl = row.alarm_level;
    color = (lvl === "hihi" || lvl === "hi" || lvl === "bad") ? "#ef4444"
      : (lvl === "lolo" || lvl === "lo") ? "#3b82f6" : null;
  }
  return { color, blink: !!row.blink, fg: row.fg || null, bg: row.bg || null };
}

// Живые значения виджетов — без перестроения DOM.
function updateSchemaTick() {
  for (const w of (cfg.mimic || [])) {
    const refs = SC.els.get(w.id);
    if (!refs) { SC.sig = null; renderSchema(); return; }
    const row = widgetRow(w);
    const name = w.label || `${w.type} ${w.addr}`;
    const st = ruleColorOf(row);
    refs.el.classList.toggle("blink", st.blink);
    if (st.bg || st.fg) refs.el.style.borderColor = st.bg || st.fg;
    else refs.el.style.borderColor = "";
    if (refs.type === "lamp") {
      // Лампа по биту регистра (отзыв v1.13): w.bit = 0..15 → горит, только если
      // этот бит равен 1. Без w.bit — прежнее «регистр ненулевой».
      const hasBit = w.bit != null && Number.isFinite(Number(w.bit));
      const on = row && (hasBit
        ? (((row.raw || 0) >> (Number(w.bit) & 15)) & 1) === 1
        : (row.raw || 0) > 0);
      const color = st.color || (on ? "#22c55e" : "#1f2937");
      refs.lamp.style.background = color;
      refs.lamp.style.boxShadow = `0 0 10px ${color}`;
    } else if (refs.type === "input") {
      // Поле ввода: в placeholder — живое значение (пока поле не редактируют).
      if (refs.inp && document.activeElement !== refs.inp) {
        refs.inp.placeholder = row ? `${row.display}${row.unit ? " " + row.unit : ""}` : t("w_input_ph");
      }
      refs.inp.style.borderColor = st.color || "";
    } else if (refs.type === "value") {
      refs.val.textContent = row ? `${row.display} ${row.unit || ""}` : "—";
      refs.val.style.color = st.fg || "";
    } else if (refs.type === "state") {
      // Текст состояния: движок кладёт текст сработавшей ветки правила в
      // row.name — показываем его; без ветки — живое значение. Красится
      // правилом (цвет ветки), как строка в таблице.
      const dyn = row && row.name && row.name !== name;
      const hasBitS = w.bit != null && Number.isFinite(Number(w.bit));
      const bitVal = row && hasBitS ? (((row.raw || 0) >> (Number(w.bit) & 15)) & 1) : null;
      refs.state.textContent = row
        ? (bitVal != null && !dyn ? String(bitVal) : (dyn ? row.name : `${row.display}${row.unit ? " " + row.unit : ""}`))
        : "—";
      refs.state.style.color = st.fg || "";
      refs.state.style.background = st.bg || "";
    } else if (refs.type === "bar") {
      const min = Number.isFinite(w.min) ? w.min : 0;
      const max = Number.isFinite(w.max) ? w.max : 100;
      const v = row ? Math.max(0, Math.min(100, ((Number(row.value) || 0) - min) / Math.max(max - min, 1e-9) * 100)) : 0;
      refs.lab.textContent = `${name} ${row ? row.display : "—"}`;
      refs.bar.style.width = v + "%";
      refs.bar.style.background = st.color || "";
    } else if (refs.type === "gauge") {
      const min = Number.isFinite(w.min) ? w.min : 0;
      const max = Number.isFinite(w.max) ? w.max : 100;
      const v = row ? (Number(row.value) || 0) : min;
      refs.gauge.innerHTML = gaugeSvg(v, min, max, row && row.alarm_level, st.color);
    } else if (refs.type === "trend") {
      const key = w.calc ? "calc:" + w.calc : `${w.poll}:${w.addr}`;
      const num = row ? parseFloat(row.display) : NaN;
      const h = sparkPushVal(key, num, st.blink);
      refs.trend.innerHTML = trendSvg(h, w, st.color);
      refs.lab.textContent = `${name} ${row ? row.display : "—"}`;
    } else if (refs.type === "slider") {
      // Не двигаем ползунок под рукой: пропускаем фокус и недавнее касание.
      if (row && document.activeElement !== refs.slider &&
          Date.now() - (refs.slTouch || 0) > 900) {
        const raw = (row.raw != null) ? row.raw : Math.round(Number(row.value) || 0);
        refs.slider.value = raw;
      }
      refs.slval.textContent = row ? row.display : "—";
    } else if (refs.type === "button") {
      const hasBitB = w.bit != null && Number.isFinite(Number(w.bit));
      const onV = w.onVal != null ? Number(w.onVal) : 1;
      // Кнопка по биту (отзыв v1.13): состояние — бит регистра, а не всё число.
      const on = row && (hasBitB
        ? (((row.raw || 0) >> (Number(w.bit) & 15)) & 1) === 1
        : (row.raw || 0) === onV);
      refs.btn.className = "mbtn" + (on ? " on" : "");
      refs.btn.textContent = w.btnLabel || (on ? t("w_on") : t("w_off"));
    }
  }
}

/* Большой тренд виджета: автоось (или фикс. min/max из настроек), текущее
   значение и вилки min/max за сессию. Цвет — от правила. */
function trendSvg(h, w, color) {
  const W = 200, H = 76;
  const v = h && h.vals.length ? h.vals : [];
  const lo = Number.isFinite(w.min) ? w.min : (h ? h.min : 0);
  const hi = Number.isFinite(w.max) ? w.max : (h ? h.max : 1);
  const span = Math.max(hi - lo, 1e-9);
  const pts = v.map((y, i) =>
    `${(i / Math.max(v.length - 1, 1) * (W - 6) + 3).toFixed(1)},${(H - 14 - ((y - lo) / span) * (H - 24)).toFixed(1)}`
  ).join(" ");
  const line = color || "var(--accent)";
  const last = v.length ? v[v.length - 1] : null;
  const txt = last == null ? "—" : String(Math.round(last * 100) / 100);
  const mm = h && Number.isFinite(h.min)
    ? `${Math.round(h.min * 100) / 100} … ${Math.round(h.max * 100) / 100}` : "";
  return `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">
    <line x1="0" y1="${H - 12}" x2="${W}" y2="${H - 12}" stroke="#1e293b"/>
    ${pts ? `<polyline points="${pts}" fill="none" stroke="${line}" stroke-width="1.6"/>` : ""}
    <text x="${W - 3}" y="11" text-anchor="end" class="ttxt">${esc(txt)}</text>
    <text x="${W - 3}" y="${H - 2}" text-anchor="end" class="ttxt sub">${esc(mm)}</text>
  </svg>`;
}

function gaugeSvg(v, min, max, level, ruleColor) {
  const span = Math.max(max - min, 1e-9);
  const t = Math.max(0, Math.min(1, ((Number(v) || 0) - min) / span));
  // Margins around the arc inside the viewBox so the colored stroke (with
  // round caps) never touches the widget border — see v1.1 overflow fix.
  const cx = 90, cy = 84, r = 60, sw = 12;
  const th = Math.PI * (1 - t);
  const x = cx + r * Math.cos(th), y = cy - r * Math.sin(th);
  // Полукруглая шкала: обзор дуги максимум 180°, поэтому large-arc всегда 0.
  // Флаг 1 при t > 0.5 заставляет SVG взять зеркальный центр — дуга уходит
  // вкруговую и вылезает за виджет (кривой гейдж на значениях выше середины).
  const large = 0;
  // Цвет заливки: сработавшая ветка правила важнее уровня аварии.
  const col = ruleColor || (level === "hihi" || level === "hi" ? "#ef4444"
    : level === "lolo" || level === "lo" ? "#3b82f6" : "#22d3ee");
  const txt = Number.isFinite(Number(v)) ? String(Math.round(Number(v) * 100) / 100) : "—";
  // Long values shrink instead of overflowing the widget.
  const fs = txt.length > 9 ? 11 : txt.length > 6 ? 13 : 15;
  return `<svg width="164" height="98" viewBox="0 0 180 106">
    <path d="M ${cx - r} ${cy} A ${r} ${r} 0 0 1 ${cx + r} ${cy}" fill="none" stroke="#1e293b" stroke-width="${sw}" stroke-linecap="round"/>
    ${t > 0.004 ? `<path d="M ${cx - r} ${cy} A ${r} ${r} 0 ${large} 1 ${x.toFixed(1)} ${y.toFixed(1)}" fill="none" stroke="${col}" stroke-width="${sw}" stroke-linecap="round"/>` : ""}
    <text x="90" y="100" text-anchor="middle" class="gtxt" style="font-size:${fs}px">${esc(txt)}</text>
  </svg>`;
}

async function buttonWrite(w) {
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  if (w.calc) { footer(t("wr_calc_ro"), true); return; }
  const row = liveMap()[w.poll + ":" + w.addr] || null;
  const onV = w.onVal != null ? Number(w.onVal) : 1;
  const offV = w.offVal != null ? Number(w.offVal) : 0;
  const cur = row ? (row.raw || 0) : null;
  // Кнопка по биту (отзыв v1.13): щёлкаем одним битом регистра (XOR маски).
  const hasBit = w.bit != null && Number.isFinite(Number(w.bit));
  const bitIdx = hasBit ? (Number(w.bit) & 15) : 0;
  const mask = hasBit ? (1 << bitIdx) : 0;
  // Тумблер: если сейчас «вкл» — пишем «выкл», и наоборот.
  const target = hasBit
    ? (((cur || 0) ^ mask) & 0xffff)
    : (cur === onV ? offV : onV);
  try {
    await invoke("write_value", { pollId: w.poll, addr: w.addr, value: target & 0xffff });
    footer(tfmt("wrote", { addr: w.addr, v: target }));
    refresh();
  } catch (e) { footer(String(e), true); }
}

// Ручной ввод значения виджетом «Поле ввода» (отзыв v1.13): число 0..65535 → запись
// в регистр. Экранирование/масштаб не применяются — пишется raw.
async function inputWrite(w, str) {
  if (w.calc) { footer(t("wr_calc_ro"), true); return; }
  const v = Number(String(str).trim().replace(",", "."));
  if (!Number.isFinite(v) || v < 0 || v > 65535) { footer(t("w_not_num"), true); return; }
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  try {
    await invoke("write_value", { pollId: w.poll, addr: w.addr, value: Math.round(v) & 0xffff });
    footer(tfmt("wrote", { addr: w.addr, v: Math.round(v) }));
    refresh();
  } catch (e) { footer(String(e), true); }
}

/* Двойной клик по элементу схемы — настройка: подпись, диапазоны, значения
   кнопки, шаг слайдера. Поля собираются по типу; сохраняется в cfg.mimic.
   Для регистровых виджетов — кнопка «Правило для регистра» прямо отсюда. */
function openWidgetModal(w) {
  const fields = [["label", t("w_label"), w.label || ""]];
  if (w.type === "bar" || w.type === "gauge" || w.type === "trend") {
    fields.push(["min", t("w_min"), w.min != null ? w.min : ""]);
    fields.push(["max", t("w_max"), w.max != null ? w.max : ""]);
  }
  // Бит регистра (отзыв v1.13): лампа/состояние реагируют на бит, кнопка пишет бит.
  if (w.type === "lamp" || w.type === "state" || w.type === "button") {
    fields.push(["bit", t("w_bit"), w.bit != null ? w.bit : ""]);
  }
  if (w.type === "gauge") fields.push(["unit", t("w_unit"), w.unit || ""]);
  if (w.type === "slider") {
    fields.push(["min", t("w_min"), w.min != null ? w.min : 0]);
    fields.push(["max", t("w_max"), w.max != null ? w.max : 1000]);
    fields.push(["step", t("w_step"), w.step != null ? w.step : 1]);
  }
  if (w.type === "button") {
    fields.push(["onVal", t("w_onval"), w.onVal != null ? w.onVal : 1]);
    fields.push(["offVal", t("w_offval"), w.offVal != null ? w.offVal : 0]);
    fields.push(["btnLabel", t("w_btnlabel"), w.btnLabel || ""]);
  }
  const box = $("wfields");
  box.innerHTML = fields.map(([id, lab, val]) =>
    `<label>${esc(lab)} <input id="wf_${id}" value="${esc(val)}" /></label>`).join("");
  // П. 2 (v0.2): выбор бита — выпадающим списком: сначала именованные биты
  // цели (из карты mbmap / правок пользователя), потом 0-15.
  const bitSel = $("wf_bit");
  if (bitSel) {
    const labels = bitLabelsOf(cfg, w.poll, w.addr) || {};
    const named = Object.keys(labels).map(Number).sort((a, b) => a - b);
    const opts = [{ v: "", l: t("w_bit_none") }];
    for (const n of named) opts.push({ v: String(n), l: `${n} — ${labels[n]}` });
    for (let n = 0; n <= 15; n++) {
      if (!named.includes(n)) opts.push({ v: String(n), l: String(n) });
    }
    bitSel.outerHTML = `<select id="wf_bit" class="wide">${opts
      .map((o) => `<option value="${o.v}"${o.v === String(w.bit ?? "") ? " selected" : ""}>${esc(o.l)}</option>`)
      .join("")}</select>`;
  }
  // Правила уже красят виджеты; отсюда они создаются в один клик.
  let rb = $("wRuleBtn");
  if (!rb) {
    rb = document.createElement("button");
    rb.id = "wRuleBtn";
    rb.type = "button";
    rb.className = "mini";
    rb.textContent = t("w_rule_btn");
    $("wmodal").querySelector(".modal-actions").prepend(rb);
  }
  rb.hidden = w.calc != null;
  rb.onclick = () => { kbCloseWmodal(false); openRuleFor(w.poll, w.addr); };
  kbOverlayOpen("wmodal");
  $("wmodal").hidden = false;
  const firstField = $("wf_label") || $("wmodal").querySelector("input, select, button");
  if (firstField) setTimeout(() => { try { firstField.focus({ preventScroll: true }); if (firstField.select) firstField.select(); } catch (e) { /* ignore */ } }, 0);
  $("wmodalOk").onclick = () => {
    for (const [id] of fields) {
      const raw = $("wf_" + id).value;
      // Пустое поле = авто (напр. автоось тренда), а не 0.
      if (id === "label" || id === "btnLabel" || id === "unit") w[id] = raw;
      else w[id] = raw === "" ? null : Number(raw);
    }
    kbCloseWmodal(true);
    renderSchema();
  };
  $("wmodalCancel").onclick = () => { kbCloseWmodal(true); };
  // Отчёт «Проверить карту» / «Паспорт устройства» и окно справки Esc закрывает
  // централизованно (kbEsc), фокус возвращается открывшему (bindKeyboard).
}

// Слайдер виджета пишет raw-регистр (диапазон настраивается в виджете).
async function sliderWrite(w, v) {
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  if (w.calc) { footer(t("wr_calc_ro"), true); return; }
  try {
    await invoke("write_value", { pollId: w.poll, addr: w.addr, value: Math.round(v) & 0xffff });
    footer(tfmt("wrote", { addr: w.addr, v }));
    refresh();
  } catch (e) { footer(String(e), true); }
}

/* Из SCADA в правила одним кликом: открывает форму ветки с выбранным
   регистром — правила на схеме заводятся без охоты за левой панелью. */
function openRuleFor(pollId, addr) {
  const det = [...document.querySelectorAll("details")]
    .find((d) => d.querySelector("#ruleForm"));
  if (det) det.open = true;
  const sel = $("rReg");
  const val = `${pollId}:${addr}`;
  if (sel && [...sel.options].some((o) => o.value === val)) sel.value = val;
  syncRuleBitsVis();
  if (det) det.scrollIntoView({ block: "nearest", behavior: "smooth" });
  footer(t("rule_prefill") + val);
}

function startDrag(ev, w, el) {
  if (ev.target.classList.contains("wdel")) return;
  document.querySelectorAll(".widget").forEach((x) => x.classList.remove("sel"));
  el.classList.add("sel");
  drag = { w, el, sx: ev.clientX, sy: ev.clientY, ox: w.x, oy: w.y };
  ev.preventDefault();
}
window.addEventListener("mousemove", (ev) => {
  if (wdrag) {
    WATCH.pos = {
      x: Math.max(0, Math.min(window.innerWidth - 90, wdrag.ox + ev.clientX - wdrag.sx)),
      y: Math.max(0, Math.min(window.innerHeight - 60, wdrag.oy + ev.clientY - wdrag.sy)),
    };
    watchPlace();
    return;
  }
  if (!drag) return;
  drag.w.x = Math.max(0, drag.ox + (ev.clientX - drag.sx));
  drag.w.y = Math.max(0, drag.oy + (ev.clientY - drag.sy));
  drag.el.style.left = drag.w.x + "px";
  drag.el.style.top = drag.w.y + "px";
});
window.addEventListener("mouseup", () => {
  if (wdrag) { wdrag = null; watchSavePos(); }
  drag = null;
});

/* ------------------------------------------------------------ tutorial -- */
/* Интерактивный тур по программе: реальный интерфейс, над ним тонкое
   затемнение, рамка-«вырез» вокруг целевого элемента и карточка шага.
   Шаги с условием adv() закрываются сами, как только пользователь сделал
   действие (добавил соединение/опрос/правило, запустил движок или slave);
   остальные — кнопками. Фон не блокируется: фоном можно работать. */
const TUT = { i: 0, active: false, el: null, steps: [], advBase: false, busy: false };

function tutSteps() {
  return [
    { sel: null, t: t("t_welcome_t"), b: t("t_welcome_b"), demo: true },
    { sel: "#detConn", tab: "tables", t: t("t_conn_t"), b: t("t_conn_b"), adv: () => cfg.connections.length > 0 },
    { sel: "#detPoll", tab: "tables", t: t("t_poll_t"), b: t("t_poll_b"), adv: () => cfg.polls.length > 0 },
    { sel: "#btnStart", t: t("t_start_t"), b: t("t_start_b"), adv: () => !!(snap && snap.running) },
    { sel: "#grid", tab: "tables", t: t("t_tables_t"), b: t("t_tables_b") },
    { sel: "#ruleForm", tab: "tables", t: t("t_rules_t"), b: t("t_rules_b"), adv: () => cfg.rules.length > 0 },
    { sel: "#viewSchema", tab: "schema", t: t("t_schema_t"), b: t("t_schema_b"), adv: () => (cfg.mimic || []).length > 0 },
    { sel: "#viewSlave", tab: "slave", t: t("t_slave_t"), b: t("t_slave_b"), adv: () => SLV.running },
    { sel: ".alarms", t: t("t_alarms_t"), b: t("t_alarms_b") },
    { sel: null, t: t("t_done_t"), b: t("t_done_b"), demo: true, final: true },
  ];
}

function tourStart(i = 0) {
  TUT.steps = tutSteps();
  TUT.active = true;
  TUT.i = Math.max(0, Math.min(i, TUT.steps.length - 1));
  $("tour").hidden = false;
  tourShow();
}

/** Открыть все <details> вокруг цели шага и подкрутить к ней (цель может
    лежать в свёрнутой секции — иначе вырез 0×0 и пользователь не видит, куда
    нажимать). */
function tourEnsureVisible(el) {
  if (!el) return;
  let p = el;
  while (p) {
    if (p.tagName === "DETAILS" && !p.open) p.open = true;
    p = p.parentElement;
  }
  try { el.scrollIntoView({ block: "nearest" }); } catch { /* ignore */ }
}

function tourEnd(done) {
  TUT.active = false;
  TUT.busy = false;
  $("tour").hidden = true;
  const hole = $("tourHole"); if (hole) hole.style.display = "none";
  const ov = $("tour"); if (ov) ov.classList.remove("tour-overlay--dim");
  if (done) { try { localStorage.setItem("mbscada.tourDone", "1"); } catch { /* ignore */ } }
  const bt = $("btnTour"); if (bt && bt.focus) bt.focus();
}

function tourShow() {
  const s = TUT.steps[TUT.i];
  if (!s) return;
  if (s.tab) switchTab(s.tab);
  TUT.el = s.sel ? document.querySelector(s.sel) : null;
  tourEnsureVisible(TUT.el);
  // Условие шага фиксируем на входе: авто-переход только на переходе false→true
  // (раньше «Назад» из шага 9 сразу выбрасывало вперёд, а на готовом проекте
  // тур сам пролетал шаги 2–8 за полторы секунды).
  TUT.advBase = s.adv ? !!s.adv() : false;
  $("tourStep").textContent = tfmt("t_step_of", { n: TUT.i + 1, m: TUT.steps.length });
  $("tourTitle").textContent = s.t;
  $("tourText").textContent = s.b;
  $("tourPrev").disabled = TUT.i === 0;
  $("tourNext").textContent = s.final ? t("t_finish") : t("tour_next");
  $("tourDemo").hidden = !s.demo;
  const al = $("tourAlready"); if (al) al.hidden = !TUT.advBase;
  tourPlace();
  const nx = $("tourNext");
  if (nx && nx.focus && document.activeElement !== nx) {
    try { nx.focus({ preventScroll: true }); } catch { nx.focus(); }
  }
}

function tourPlace() {
  if (!TUT.active) return;
  const hole = $("tourHole"), card = $("tourCard"), overlay = $("tour");
  const r = TUT.el && TUT.el.getBoundingClientRect();
  // Топбар и всё видимое в пределах окна — цель (раньше r.bottom > 40 отсекал
  // кнопку «Старт» в верхней панели: шаг шёл без выреза).
  const vis = !!(r && r.width > 0 && r.height > 0 &&
    r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth);
  if (overlay) overlay.classList.toggle("tour-overlay--dim", !vis);
  if (vis) {
    const pad = 6;
    hole.style.display = "block";
    hole.style.left = (r.left - pad) + "px";
    hole.style.top = (r.top - pad) + "px";
    hole.style.width = (r.width + pad * 2) + "px";
    hole.style.height = (r.height + pad * 2) + "px";
    // Карточка — рядом с целью: справа, затем слева, затем центр.
    const cw = 340, ch = card.offsetHeight || 160;
    let x = r.right + 16, y = r.top - 8;
    if (x + cw > window.innerWidth - 10) x = Math.max(10, r.left - cw - 16);
    if (x + cw > window.innerWidth - 10) x = Math.max(10, (window.innerWidth - cw) / 2);
    if (y + ch > window.innerHeight - 10) y = Math.max(10, window.innerHeight - ch - 12);
    if (y < 10) y = 10;
    card.style.left = x + "px";
    card.style.top = y + "px";
  } else {
    hole.style.display = "none";
    card.style.left = Math.max(10, (window.innerWidth - 340) / 2) + "px";
    card.style.top = "24vh";
  }
}

function tourNext() {
  if (TUT.busy) return;
  if (TUT.i >= TUT.steps.length - 1) { tourEnd(true); return; }
  TUT.i++;
  tourShow();
}

function tourPrev() {
  if (TUT.i > 0) { TUT.i--; tourShow(); }
}

// Тик из refresh(): перепозиционировать рамку и авто-пройти шаг только когда
// условие шага было ложно при входе и стало истинно (действие пользователя).
function tourTick() {
  if (!TUT.active || TUT.busy) return;
  tourPlace();
  const s = TUT.steps[TUT.i];
  if (s && s.adv && !TUT.advBase && s.adv()) tourNext();
}

/** Демо-проект собран: если тур открыт — показать финальный шаг (один раз). */
function tourAfterDemo() {
  if (!TUT.active) return;
  TUT.busy = false;
  const last = TUT.steps.length - 1;
  if (TUT.i < last) { TUT.i = last; tourShow(); }
}

function tourWire() {
  const bt = $("btnTour");
  if (bt) bt.onclick = () => tourStart(0);
  // Проверка обновлений (в баннере).
  const bu = $("btnUpdInstall");
  if (bu) bu.onclick = updInstall;
  const bl = $("btnUpdLater");
  if (bl) bl.onclick = () => { const b = $("updbanner"); if (b) b.hidden = true; };
  const td = $("tourDemo");
  if (td) td.onclick = () => demoProject({ fromTour: true });
  const tn = $("tourNext");
  if (tn) tn.onclick = tourNext;
  const tp = $("tourPrev");
  if (tp) tp.onclick = tourPrev;
  const ts = $("tourSkip");
  if (ts) ts.onclick = () => tourEnd(true);
  window.addEventListener("resize", tourPlace);
  window.addEventListener("mbscada:demo-done", tourAfterDemo);
}

function switchTab(v) {
  const tab = document.querySelector(`.tab[data-view="${v}"]`);
  if (tab) tab.click();
}

const DEMO = { busy: false };

/** Есть ли в проекте что терять (демо заменяет всё целиком). */
function projectDirty() {
  return !!(cfg.connections.length || cfg.polls.length || (cfg.rules || []).length ||
    (cfg.computed || []).length || (cfg.mimic || []).length);
}

/* Демо-проект (v1.26): спецификация — DemoSpec (demo-spec.js), один источник
   правды для мастера, правил, вычисляемого тэга, схемы и slave-симулятора.
   Мастер читает holding 0×8; slave отвечает диапазоном 0×8 RW (check_area в
   mb-sim требует, чтобы запрос целиком лёг в один диапазон, иначе exception
   02 на весь опрос); генератор синуса пишет 0..6, а SP (адрес 7) свободен под
   слайдер. Порядок: заглушить старое → заменить проект целиком → поднять
   slave → старт опроса → схема. Туром демо не управляет: по завершении шлём
   событие mbscada:demo-done, тур сам переходит на финальный шаг. */
async function demoProject(opts) {
  const fromTour = !!(opts && opts.fromTour);
  if (!hasTauri) { footer(t("no_tauri"), true); return; }
  if (DEMO.busy) return;
  if (typeof DemoSpec === "undefined") { footer("DemoSpec не загружен", true); return; }
  if (projectDirty() && !window.confirm(t("demo_confirm"))) return;
  DEMO.busy = true;
  const td = $("tourDemo"), ed = $("btnEmptyDemo");
  if (td) td.disabled = true;
  if (ed) ed.disabled = true;
  if (fromTour) TUT.busy = true;
  let ok = false;
  try {
    const D = DemoSpec.build(t);
    // 1) Останавливаем прежний движок и slave до замены конфигурации.
    try { await invoke("stop"); } catch { /* движок мог не работать */ }
    await slaveStop();
    // 2) Проект заменяется целиком: без хвостов прошлого проекта.
    cfg.connections = D.connections;
    cfg.polls = D.polls;
    cfg.rules = D.rules;
    cfg.computed = D.computed;
    cfg.mimic = D.mimic;
    cfg.dispMode = {}; cfg.rowDisp = {}; cfg.rowStyles = {}; cfg.bitNames = {};
    cfg.slave = D.slave;
    cfg.slaveRowDisp = {};
    try {
      if (typeof FLOATS !== "undefined" && FLOATS) {
        for (const k of Object.keys(FLOATS)) delete FLOATS[k];
      }
    } catch { /* ignore */ }
    snap = null;
    GRID.sig = null; SC.sig = null;
    slaveSyncForm();
    render();
    await apply();
    await slaveStart();
    if (!SLV.running) {
      footer(t("sl_start_fail") + (SLV.err ? ": " + SLV.err : ""), true);
      return;
    }
    await startPolling();
    switchTab("schema");
    await refresh();
    footer(t("demo_done"));
    ok = true;
  } catch (e) {
    footer(t("err_prefix") + e, true);
  } finally {
    DEMO.busy = false;
    if (td) td.disabled = false;
    if (ed) ed.disabled = false;
    if (fromTour) TUT.busy = false;
  }
  if (ok) window.dispatchEvent(new CustomEvent("mbscada:demo-done", { detail: { fromTour } }));
}

boot();


/* ==================== Тренд по архиву (модалка) ==================== */
// Клик по спарклайну или двойной клик по строке — история значения из
// on-disk архива движка: авто-прореживание до 600 точек, 3 диапазона,
// CSV-экспорт. Без Tauri/архива — подсказка вместо графика.

const trendSt = { poll: null, row: null, range: "1h", timer: null };

function trendRangeMs(key) {
  const r = (window.Trend ? window.Trend.TREND_RANGES : []).find((x) => x.key === key);
  return r ? r.ms : 3600000;
}

async function trendLoad() {
  const { poll, row, range } = trendSt;
  const now = Date.now();
  try {
    trendSt.samples = await invoke("archive_trend", {
      pollId: poll.id, addr: row.addr,
      fromMs: now - trendRangeMs(range), toMs: now, maxPoints: 600,
    });
  } catch (e) { trendSt.samples = []; trendFootNote(String(e)); }
  renderTrend();
}

function trendFootNote(msg) {
  const foot = document.getElementById("trendFoot");
  if (foot) foot.textContent = msg;
}

function renderTrend() {
  const T = window.Trend;
  const svg = document.getElementById("trendSvg");
  const title = document.getElementById("trendTitle");
  const foot = document.getElementById("trendFoot");
  if (!T || !svg) return;
  const { poll, row, samples } = trendSt;
  title.textContent = `${(row && row.name) || ""} — ${poll.addrLabel || ""}${row ? row.disp_addr : ""}`;
  const W = svg.clientWidth || 860, H = svg.clientHeight || 240;
  const range = T.valueRange(samples);
  const pts = T.toPoints(samples, W, H, range);
  if (!pts.length) {
    svg.innerHTML = `<text x="20" y="${H / 2}" class="axis">${t("trend_no_data")}</text>`;
    foot.textContent = t("trend_hint_archive");
    return;
  }
  const line = T.pathOf(pts);
  const area = line + ` L${pts[pts.length - 1][0]} ${H} L${pts[0][0]} ${H} Z`;
  // Оси: 4 подписи времени и min/max значения.
  const n = samples.length;
  const t0 = samples[0].ts_ms, t1 = samples[n - 1].ts_ms;
  const axisX = [0, 1 / 3, 2 / 3, 1].map((f) => {
    const x = (f * W).toFixed(0);
    const lab = T.timeLabel(t0 + f * (t1 - t0));
    const anchor = f === 0 ? "start" : f === 1 ? "end" : "middle";
    return `<text x="${x}" y="${H - 4}" class="axis" text-anchor="${anchor}">${lab}</text>`;
  }).join("");
  const axisY = [
    `<text x="6" y="12" class="axis">${T.fmtValue(range.max)}</text>`,
    `<text x="6" y="${H - 16}" class="axis">${T.fmtValue(range.min)}</text>`,
  ].join("");
  const gridY = [H * 0.25, H * 0.5, H * 0.75].map((y) =>
    `<line x1="0" y1="${y.toFixed(0)}" x2="${W}" y2="${y.toFixed(0)}" class="grid"/>`).join("");
  svg.innerHTML = `${gridY}<path d="${area}" class="area"/><path d="${line}" class="line"/>${axisX}${axisY}`;
  const st = T.stats(samples);
  if (st) {
    foot.innerHTML = `<span>${t("trend_n")} <b>${st.count}</b></span><span>min <b>${T.fmtValue(st.min)}</b></span>` +
      `<span>max <b>${T.fmtValue(st.max)}</b></span><span>avg <b>${T.fmtValue(st.avg)}</b></span>` +
      `<span>${t("trend_last")} <b>${T.fmtValue(st.last)}</b></span>`;
  }
}

function trendRangesUi() {
  const box = document.getElementById("trendRanges");
  if (!box || !window.Trend) return;
  box.innerHTML = "";
  for (const r of window.Trend.TREND_RANGES) {
    const b = document.createElement("button");
    b.className = "mini" + (r.key === trendSt.range ? " active" : "");
    // Подписи диапазонов — по текущему языку (раньше были всегда русскими; аудит v1.24).
    b.textContent = window.LANG === "ru" ? r.ru : r.en;
    b.onclick = () => { trendSt.range = r.key; trendRangesUi(); trendLoad(); };
    box.appendChild(b);
  }
}

async function trendExportCsv() {
  const { poll, range } = trendSt;
  if (!hasTauri) { footer(t("csv_only_tauri"), true); return; }
  try {
    const path = await invoke("plugin:dialog|save", {
      options: {
        title: t("trend_csv_dialog"),
        defaultPath: `trend-${poll.id}-${(trendSt.row.addr || 0)}.csv`,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      },
    });
    if (!path) { footer(t("csv_cancelled")); return; }
    const now = Date.now();
    const n = await invoke("archive_export", {
      path, pollId: poll.id, fromMs: now - trendRangeMs(range), toMs: now,
    });
    footer(tfmt("trend_csv_saved", { N: String(n) }));
  } catch (e) { footer(String(e), true); }
}

function trendClose() {
  if (trendSt.timer) { clearInterval(trendSt.timer); trendSt.timer = null; }
  const m = document.getElementById("trendModal");
  if (!m || m.hidden) return;
  m.hidden = true;
  kbOverlayClose("trendModal");
}

function openTrend(poll, row) {
  trendSt.poll = poll; trendSt.row = row; trendSt.samples = [];
  const m = document.getElementById("trendModal");
  if (!m) return;
  kbOverlayOpen("trendModal");
  m.hidden = false;
  const tc = document.getElementById("trendClose");
  if (tc && tc.focus) setTimeout(() => { try { tc.focus({ preventScroll: true }); } catch (e) { /* ignore */ } }, 0);
  trendRangesUi();
  renderTrend();
  if (hasTauri) {
    trendLoad();
    if (trendSt.timer) clearInterval(trendSt.timer);
    trendSt.timer = setInterval(trendLoad, 2000);
  } else {
    trendFootNote(t("trend_hint_archive"));
  }
}



/* ---- Подпись и цвет строки прямо в таблице (v1.10, отзыв) ---------------- */
// Двойной клик по имени — переименовать; ПКМ по имени — меню «имя + цвет».
// Данные живут в cfg.polls[].labels (имя, попадает и в .mbp) и
// cfg.polls[].rowStyles (цвет; правило из дерева сильнее статики).

const ROW_PALETTE = ["#334155", "#1d4ed8", "#047857", "#b45309", "#b91c1c",
  "#7c3aed", "#0891b2", "#4d7c0f", "#be185d", "#f59e0b"];

function rowRename(poll, row) {
  const cfgP = findCfgPoll(poll.id) || poll;
  const addr = String(row.addr);
  openValueModal(`${t("rm_rename")} ${cfgP.name} @${row.disp_addr || addr}`,
    (cfgP.labels && cfgP.labels[addr]) || "", (val) => {
      if (!cfgP.labels) cfgP.labels = {};
      if (val) cfgP.labels[addr] = val; else delete cfgP.labels[addr];
      apply();
      footer(val ? t("rm_renamed") : t("rm_name_reset"));
    });
}

function rowMenuShow(ev, poll, row) {
  const old = document.getElementById("rowMenu");
  if (old) {
    if (typeof old._kbClose === "function") old._kbClose(false);
    else old.remove();
  }
  const opener = (ev.target && ev.target.closest && ev.target.closest("tr")) ||
    (document.activeElement && document.activeElement !== document.body ? document.activeElement : null);
  const cfgP = findCfgPoll(poll.id) || poll;
  const addr = String(row.addr);
  const cur = (cfgP.rowStyles || {})[addr] || {};
  const menu = document.createElement("div");
  menu.id = "rowMenu";
  menu.className = "rowmenu";
  menu.innerHTML = `
    <div class="rm-t">${esc(cfgP.name)} · ${esc(row.disp_addr || addr)}</div>
    <label class="rm-l">${esc(t("rm_name"))}
      <input id="rmName" type="text" value="${esc((cfgP.labels && cfgP.labels[addr]) || "")}"
        placeholder="${esc(t("rm_name_ph"))}" /></label>
    <div class="rm-l">${esc(t("rm_bg"))}</div>
    <div class="rm-swatch">${ROW_PALETTE.map((c) =>
      `<button class="swatch" data-c="${c}" style="background:${c}" title="${c}"></button>`).join("")}
      <input id="rmBg" type="color" value="${cur.bg || "#334155"}" title="${esc(t("rm_bg_custom"))}" />
      <button class="swatch swatch-none" data-c="" title="${esc(t("rm_clear"))}">✕</button>
    </div>
    <div class="rm-actions">
      <button id="rmSave" class="mini primary">${esc(t("rm_save"))}</button>
      <button id="rmClose" class="mini">${esc(t("rm_cancel"))}</button>
    </div>`;
  document.body.appendChild(menu);
  const rect = menu.getBoundingClientRect();
  menu.style.left = Math.min(ev.clientX, window.innerWidth - rect.width - 8) + "px";
  menu.style.top = Math.min(ev.clientY, window.innerHeight - rect.height - 8) + "px";
  let bg = cur.bg || null;
  const swatches = menu.querySelectorAll(".swatch");
  const paintSel = () => swatches.forEach((s) => s.classList.toggle("sel", s.dataset.c === (bg || "")));
  paintSel();
  swatches.forEach((s) => s.onclick = () => {
    bg = s.dataset.c || null;
    if (!bg && s.classList.contains("swatch-none")) bg = null;
    paintSel();
    if (!bg) return;
    const colorInput = menu.querySelector("#rmBg");
    colorInput.value = bg;
  });
  menu.querySelector("#rmBg").oninput = (e2) => { bg = e2.target.value; paintSel(); };
  const close = (restore) => {
    if (!menu.isConnected) return;
    document.removeEventListener("click", onOut, true);
    menu.remove();
    if (restore === false) { if (KBO) KBO.close("rowMenu"); }
    else kbOverlayClose("rowMenu");
  };
  menu._kbClose = close;
  const onOut = (e2) => { if (!menu.contains(e2.target)) close(false); };
  kbOverlayOpen("rowMenu", opener);
  setTimeout(() => document.addEventListener("click", onOut, true), 0);
  menu.querySelector("#rmClose").onclick = () => close(true);
  menu.querySelector("#rmSave").onclick = () => {
    const name = menu.querySelector("#rmName").value.trim();
    if (!cfgP.labels) cfgP.labels = {};
    if (name) cfgP.labels[addr] = name; else delete cfgP.labels[addr];
    if (!cfgP.rowStyles) cfgP.rowStyles = {};
    if (bg) {
      cfgP.rowStyles[addr] = { bg, fg: SlaveUtils.autoFg(bg) };
    } else delete cfgP.rowStyles[addr];
    if (!Object.keys(cfgP.rowStyles).length) delete cfgP.rowStyles;
    close(true);
    apply();
    footer(name || bg ? t("rm_saved") : t("rm_cleared"));
  };
  menu.addEventListener("keydown", (e2) => {
    if (e2.key === "Escape") { e2.preventDefault(); e2.stopPropagation(); close(true); }
  });
  menu.querySelector("#rmName").focus();
}

function initTrendUi() {
  const close = document.getElementById("trendClose");
  const csv = document.getElementById("trendCsv");
  const modal = document.getElementById("trendModal");
  if (close) close.onclick = trendClose;
  if (csv) csv.onclick = trendExportCsv;
  if (modal) modal.onclick = (ev) => { if (ev.target === modal) trendClose(); };
  // Esc закрывает тренд централизованно в kbEsc (без второго document-слушателя).
  window.addEventListener("resize", () => { if (modal && !modal.hidden) renderTrend(); });
}

/* ---- Сканер устройств (п. 6): отдельная вкладка, как MODBUS Scanner:
       работает до запуска опросов (свой транспорт), RTU перебирает скорости,
       FC1-4 + FC17 Report Slave ID, повтор по таймауту, прогресс и стоп. --- */
const SCAN = { running: false, stop: false, t0: 0, timer: null };

function scanConnList() {
  return (cfg.connections || []).filter((c) => c && c.id != null);
}

function scanRefreshConn() {
  const sel = $("scanConn");
  const conns = scanConnList();
  sel.innerHTML = conns.length
    ? conns.map((c) => `<option value="${esc(String(c.id))}">${esc(describe(c))}</option>`).join("")
    : `<option value="">—</option>`;
  $("scanStatus").textContent = conns.length ? "" : t("scan_need_conn");
  $("scanRun").disabled = !conns.length;
}

async function scanFillPorts() {
  try {
    const ports = hasTauri ? await invoke("list_serial_ports") : [];
    const sel = $("scanPort");
    sel.innerHTML = (ports.length ? ports : [""]).map((p) => `<option>${esc(p)}</option>`).join("");
  } catch { /* нет Tauri — пусто */ }
}

/** Подставить параметры выбранного соединения в форму сканера. */
function scanApplyBase() {
  const c = scanConnList().find((x) => String(x.id) === String($("scanConn").value));
  if (!c) return;
  const rtu = c.kind === "rtu" || c.kind === "ascii";
  $("scanMode").value = rtu ? "rtu" : "tcp";
  scanModeUI();
  if (rtu) {
    const s = c.serial || {};
    if (s.port) $("scanPort").value = s.port;
    if (s.baud) [...$("scanBauds").querySelectorAll("input")].forEach((x) => { x.checked = Number(x.value) === Number(s.baud); });
    if (s.parity) $("scanParity").value = s.parity;
    if (s.data_bits) $("scanData").value = String(s.data_bits);
    if (s.stop_bits) $("scanStop").value = String(s.stop_bits);
  } else {
    if (c.host) $("scanHost").value = c.host;
    if (c.port) $("scanHostPort").value = c.port;
  }
}

function scanModeUI() {
  const rtu = $("scanMode").value === "rtu";
  $("scanSerialBox").hidden = !rtu;
  $("scanTcpBox").hidden = rtu;
}

/** Соединение-транспорт для запросов сканера: RTU — серийный со выбранной
    скоростью, TCP — из полей формы. id фиктивный: опрос создаётся на базе
    ВЫБРАННОГО соединения (см. scanAddPoll), не на этом временном. */
function scanBuildConn(baud, timeoutMs) {
  const rtu = $("scanMode").value === "rtu";
  const conns = scanConnList();
  const base = conns.find((c) => String(c.id) === String($("scanConn").value)) || conns[0];
  if (rtu) {
    const s = (base && base.serial) || {};
    return {
      id: "scan", name: "scan", kind: "rtu", host: "", port: 0, mbmap: null,
      serial: {
        port: $("scanPort").value || s.port || "COM1",
        baud: baud || s.baud || 9600,
        data_bits: Number($("scanData").value) || (s.data_bits || 8),
        parity: $("scanParity").value || s.parity || "N",
        stop_bits: Number($("scanStop").value) || (s.stop_bits || 1),
      },
      timeout_ms: timeoutMs,
      slave: 1,
    };
  }
  return {
    id: "scan", name: "scan", kind: "tcp",
    host: $("scanHost").value || "127.0.0.1",
    port: Number($("scanHostPort").value) || 502,
    serial: { port: "COM1", baud: 9600, data_bits: 8, parity: "N", stop_bits: 1 },
    timeout_ms: timeoutMs,
    slave: 1,
  };
}

function scanRow(base, h, func, start, qty, baud) {
  const row = document.createElement("div");
  row.className = "scan-row";
  row.innerHTML = `<span class="scan-id">Slave ${h.unit}</span>` +
    `<span class="scan-tag">FC0${func}</span>` +
    (h.exc ? `<span class="scan-tag">exception</span>` : "") +
    ($("scanMode").value === "rtu" ? `<span class="scan-tag">${baud} бод</span>` : "") +
    `<span class="grow"></span>` +
    `<span class="scan-ms">${Number(h.ms).toFixed(1)} ${t("ms")}</span>`;
  const b = document.createElement("button");
  b.className = "mini";
  b.textContent = t("scan_add_poll");
  b.onclick = () => scanAddPoll(base, h.unit, func, start, qty);
  row.appendChild(b);
  return row;
}

async function scanRun() {
  if (SCAN.running) return;
  if (!hasTauri) { footer(t("write_only_app"), true); return; }
  const conns = scanConnList();
  const base = conns.find((c) => String(c.id) === String($("scanConn").value)) || conns[0];
  if (!base) { $("scanStatus").textContent = t("scan_need_conn"); return; }
  const mode = $("scanMode").value;
  const bauds = mode === "rtu"
    ? [...$("scanBauds").querySelectorAll("input:checked")].map((x) => Number(x.value))
    : [0];
  if (!bauds.length) { $("scanStatus").textContent = t("scan_no_baud"); return; }
  const from = Math.max(1, Math.min(247, Number($("scanFrom").value) || 1));
  const to = Math.max(from, Math.min(247, Number($("scanTo").value) || from));
  const funcSel = String($("scanFunc").value || "3");
  // «Все функции»: FC1-4 подряд на каждый узел — как MODBUS Scanner (v1.23).
  const funcs = funcSel === "all" ? [1, 2, 3, 4] : [Number(funcSel) || 3];
  const start = Math.max(0, Math.min(65535, Number($("scanStart").value) || 0));
  const qty = Math.max(1, Number($("scanQty").value) || 1);
  const timeoutMs = Math.max(20, Math.min(5000, Number($("scanTimeout").value) || 150));
  const retries = Math.max(0, Math.min(3, Number($("scanRetries").value) || 0));
  const total = (to - from + 1) * bauds.length * funcs.length;
  let done = 0;
  let found = 0;
  const st = $("scanStatus");
  const list = $("scanList");
  SCAN.running = true;
  SCAN.stop = false;
  SCAN.t0 = Date.now();
  $("scanRun").disabled = true;
  list.innerHTML = "";
  clearInterval(SCAN.timer);
  SCAN.timer = setInterval(() => {
    const s = Math.floor((Date.now() - SCAN.t0) / 1000);
    $("scanElapsed").textContent = String(Math.floor(s / 60)).padStart(2, "0") + ":" + String(s % 60).padStart(2, "0");
  }, 500);
  try {
    for (const baud of bauds) {
      if (SCAN.stop) break;
      const conn = scanBuildConn(baud, timeoutMs);
      // Порции по 8 узлов: живой прогресс и отзывчивый «Стоп».
      for (let a = from; a <= to && !SCAN.stop; a += 8) {
        const b = Math.min(a + 7, to);
        st.textContent = `${t("scan_running")} ${mode === "rtu" ? baud + " бод · " : ""}${a}…${b}`;
        for (const fn of funcs) {
          if (SCAN.stop) break;
          let hits = [];
          try {
            hits = (await invoke("scan_units", { conn, from: a, to: b, func: fn, start, qty, timeoutMs, retries })) || [];
          } catch (e) {
            st.textContent = t("scan_err_prefix") + String(e);
          }
          for (const h of hits) {
            found++;
            list.appendChild(scanRow(base, h, fn, start, qty, baud));
          }
          done += b - a + 1;
          const pct = Math.round((done / total) * 100);
          $("scanProgBar").style.width = pct + "%";
          $("scanProgPct").textContent = pct + "%";
        }
      }
    }
  } finally {
    clearInterval(SCAN.timer);
    SCAN.running = false;
    $("scanRun").disabled = false;
    st.textContent = SCAN.stop
      ? tfmt("scan_stopped", { N: found })
      : (found ? tfmt("scan_found", { N: found }) : t("scan_none"));
  }
}

/** Создать опрос для найденного устройства (настройки — как в форме опроса). */
function scanAddPoll(conn, unitId, func, start, qty) {
  if (!Array.isArray(cfg.polls)) cfg.polls = [];
  const id = (cfg.polls.reduce((m, p) => Math.max(m, p.id || 0), 0) + 1) % 100000000;
  const q = func <= 2 ? Math.min(qty, 2000) : Math.min(qty, 125);
  cfg.polls.push({
    id,
    enabled: true,
    name: `Slave ${unitId}`,
    conn_id: conn.id,
    slave: unitId,
    func,
    start,
    raw_start: start,
    qty: q,
    scan_ms: 1000,
    fmt: "u16",
    mult: 1,
    div: 1,
    offset: 0,
    unit: "",
    base_one: false,
    notation: "raw",
    labels: {},
    alarms: {},
  });
  apply();
  footer(t("scan_added") + `: Slave ${unitId}`);
}

function bindScanner() {
  const r = $("scanRun");
  if (r) r.onclick = () => scanRun();
  const s = $("scanStopBtn");
  if (s) s.onclick = () => { SCAN.stop = true; };
  const c = $("scanClear");
  if (c) c.onclick = () => { $("scanList").innerHTML = ""; $("scanStatus").textContent = ""; $("scanProgBar").style.width = "0%"; $("scanProgPct").textContent = "0%"; };
  const m = $("scanMode");
  if (m) m.onchange = scanModeUI;
  const b = $("scanConn");
  if (b) b.onchange = scanApplyBase;
  const pr = $("scanPortRefresh");
  if (pr) pr.onclick = scanFillPorts;
  const sfb = $("scanFloatBtn");
  if (sfb) sfb.onclick = () => floatToggle("scanres");
  const cb = $("scanRefreshOnOpen");
}

/* ---- Клавиатура (v1.14 → v1.29.x): вкладки, опрос, аварии, таблицы, панели,
        карта регистров, масштаб; Esc закрывает верхний оверлей и возвращает
        фокус открывшему. Чистая логика — ui-keys.js (UK). ------------------- */
// Ctrl/⌘+1…5 — вкладки, F5 — старт/стоп опроса, Ctrl/⌘+S/O — сохранить/открыть,
// Ctrl/⌘+K — квитировать все аварии, Ctrl/⌘+= / − / 0 — масштаб,
// Alt+L / Alt+R — левая/правая панель, F1 / ? — справка. В «Таблицах»:
// ↑ ↓ PgUp PgDn Home End — строка, ← → — соседняя таблица, Enter — запись.
// В окне карты: / — поиск, ↑↓ Home End — карточки, Enter — запись/выбор,
// Space — свернуть/развернуть. Сплиттеры: ← → (±16, Shift ±64), Home, End.
const KB = { sel: null };
const KBO = UK ? UK.createOverlayStack() : {
  open() {}, close() { return null; }, top() { return null; },
  topOpen() { return null; }, has() { return false; }, ids() { return []; }, clear() {},
};

function kbOverlayOpen(id, opener) {
  const op = opener !== undefined ? opener
    : (document.activeElement && document.activeElement !== document.body ? document.activeElement : null);
  KBO.open(id, op && op.focus ? op : null);
}

function kbCanFocus(el) {
  if (!el || !el.focus || el.disabled) return false;
  if (document.documentElement && !document.documentElement.contains(el)) return false;
  try {
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) return false;
  } catch (e) { /* ignore */ }
  return true;
}

function kbFocusRestore(rec) {
  if (!rec || !rec.opener) return false;
  const p = rec.opener;
  const usable = kbCanFocus(p);
  if (UK && !UK.canRestoreFocus(p, usable)) return false;
  try { p.focus({ preventScroll: true }); } catch (e) {
    try { p.focus(); } catch (e2) { return false; }
  }
  return true;
}

/** Если открывшего элемента уже нет (например, запись из строки таблицы —
    фокус был на body), вернуть его на выбранную клавиатурой строку. */
function kbRestoreFallbackFocus() {
  const ae = document.activeElement;
  if (ae && ae !== document.body && ae !== document.documentElement) return;
  const sel = document.querySelector("tr.kb-sel");
  if (sel && sel.focus) { try { sel.focus({ preventScroll: true }); } catch (e) { /* ignore */ } }
}

function kbOverlayClose(id) {
  const rec = KBO.close(id);
  const restored = kbFocusRestore(rec);
  if (!restored) kbRestoreFallbackFocus();
  return rec;
}

function kbOverlayShown(id) {
  if (id === "rowMenu") return !!document.getElementById("rowMenu");
  const el = $(id);
  return !!(el && !el.hidden);
}

function kbModalOpen() {
  for (const id of ["rowMenu", "mapModal", "helpModal", "reportModal", "wmodal", "trendModal", "modal"]) {
    if (kbOverlayShown(id)) return true;
  }
  return false;
}

function kbCloseRowMenu(restore) {
  const menu = document.getElementById("rowMenu");
  if (!menu) return false;
  if (typeof menu._kbClose === "function") { menu._kbClose(restore !== false); return true; }
  menu.remove();
  if (restore === false) { if (KBO) KBO.close("rowMenu"); } else kbOverlayClose("rowMenu");
  return true;
}

function kbCloseHelp() {
  const m = $("helpModal");
  if (!m || m.hidden) return false;
  m.hidden = true;
  kbOverlayClose("helpModal");
  return true;
}

function kbCloseReport() {
  const m = $("reportModal");
  if (!m || m.hidden) return false;
  m.hidden = true;
  kbOverlayClose("reportModal");
  return true;
}

function kbCloseWmodal(restore) {
  const m = $("wmodal");
  if (!m || m.hidden) return false;
  m.hidden = true;
  if (restore === false) { if (KBO) KBO.close("wmodal"); } else kbOverlayClose("wmodal");
  return true;
}

function kbCloseOverlay(id) {
  if (id === "rowMenu") return kbCloseRowMenu(true);
  if (id === "mapModal") {
    if (!$("mapModal") || $("mapModal").hidden) return false;
    closeMapModal();
    return true;
  }
  if (id === "helpModal") return kbCloseHelp();
  if (id === "reportModal") return kbCloseReport();
  if (id === "wmodal") return kbCloseWmodal(true);
  if (id === "trendModal") {
    if (!$("trendModal") || $("trendModal").hidden) return false;
    trendClose();
    return true;
  }
  if (id === "modal") {
    const vm = $("modal");
    if (!vm || vm.hidden) return false;
    const c = $("modalCancel");
    if (c) c.click();
    if (!vm.hidden) { vm.hidden = true; kbOverlayClose("modal"); }
    return true;
  }
  return false;
}

/** Esc: закрыть самый верхний оверлей (стек открытия, иначе — порядок
    OVERLAY_ORDER), затем тур; фокус возвращается открывшему. true — закрыли. */
function kbEsc() {
  const top = KBO.topOpen(kbOverlayShown);
  if (top && kbCloseOverlay(top.id)) return true;
  const order = UK ? UK.OVERLAY_ORDER : ["rowMenu", "mapModal", "helpModal", "reportModal", "wmodal", "trendModal", "modal"];
  for (const id of order) {
    if (!kbOverlayShown(id)) continue;
    if (kbCloseOverlay(id)) return true;
  }
  if (TUT.active) { tourEnd(false); return true; }
  return false;
}

function helpOpen() {
  const m = $("helpModal");
  if (!m) return;
  if (!m.hidden) { const c = $("helpClose"); if (c && c.focus) c.focus(); return; }
  kbOverlayOpen("helpModal");
  m.hidden = false;
  const c = $("helpClose");
  if (c && c.focus) c.focus();
}

// Строки всех таблиц: мастер (в т.ч. откреплённые в #floatLayer) и slave.
// Раньше плавающие/слейв-таблицы выпадали из стрелочной навигации (аудит v1.24).
const KB_ROW_SEL = "#grid tr[data-key], #floatLayer tr[data-key], #slTables tr[data-key]";
const KB_CARD_SEL = "#grid .card, #floatLayer .card, #slTables .card";

function kbGridRows() {
  return Array.from(document.querySelectorAll(KB_ROW_SEL));
}

/** Вернуть класс выделения после перестройки таблицы. */
function kbReapplySel() {
  if (!KB.sel) return;
  for (const tr of kbGridRows()) {
    if (tr.dataset.key === KB.sel) { tr.classList.add("kb-sel"); return; }
  }
}

function kbSetSel(tr, scroll = true) {
  if (!tr || !tr.dataset || !tr.dataset.key) return;
  document.querySelectorAll("tr.kb-sel").forEach((x) => x.classList.remove("kb-sel"));
  tr.classList.add("kb-sel");
  KB.sel = tr.dataset.key;
  if (scroll) {
    try { tr.scrollIntoView({ block: "nearest" }); } catch { /* ignore */ }
  }
}

function kbGridNav(key) {
  const rows = kbGridRows();
  if (!rows.length) return false;
  const found = rows.findIndex((r) => r.dataset.key === KB.sel);
  const cur = found < 0 ? 0 : found;
  const tr = rows[cur];
  if (key === "Enter") {
    if (tr._poll && tr._row) writeRow(tr._poll, tr._row);
    return true;
  }
  // Ничего ещё не выбрано: ↓/Home/←/→ — первая строка, ↑/PgUp/End — последняя
  // (раньше первый ↓ сразу перескакивал на вторую строку).
  if (found < 0) {
    let start = null;
    if (key === "ArrowUp" || key === "PageUp" || key === "End") start = rows[rows.length - 1];
    else if (key === "ArrowDown" || key === "Home" || key === "ArrowLeft" || key === "ArrowRight") start = rows[0];
    else return false;
    kbSetSel(start);
    return true;
  }
  const card = tr.closest(".card");
  const cardRows = card ? Array.from(card.querySelectorAll("tr[data-key]")) : rows;
  const cards = Array.from(document.querySelectorAll(KB_CARD_SEL));
  const ci = cards.indexOf(card);
  let target = null;
  if (key === "ArrowDown") target = rows[Math.min(rows.length - 1, cur + 1)];
  else if (key === "ArrowUp") target = rows[Math.max(0, cur - 1)];
  else if (key === "PageDown") target = rows[Math.min(rows.length - 1, cur + 10)];
  else if (key === "PageUp") target = rows[Math.max(0, cur - 10)];
  else if (key === "Home") target = cardRows[0];
  else if (key === "End") target = cardRows[cardRows.length - 1];
  else if (key === "ArrowRight") {
    const c2 = cards[ci + 1];
    target = c2 ? c2.querySelector("tr[data-key]") : null;
  } else if (key === "ArrowLeft") {
    const c2 = cards[ci - 1];
    target = c2 ? c2.querySelector("tr[data-key]") : null;
  } else return false;
  if (!target) return true; // клавишу всё равно «съели» — на краю таблиц
  kbSetSel(target);
  return true;
}

function kbToggleEngine() {
  const running = !!(snap && snap.running);
  const b = running ? $("btnStop") : $("btnStart");
  if (b) b.click();
}

function kbGlobal(ev) {
  if (!UK) return;
  const tabEl = document.querySelector(".tab.active");
  const action = UK.globalAction(ev, {
    modalOpen: kbModalOpen(),
    tutorialActive: !!(typeof TUT !== "undefined" && TUT.active),
    activeView: tabEl ? tabEl.dataset.view : "tables",
  });
  if (!action) return;
  if (action === "esc") {
    if (kbEsc()) ev.preventDefault();
    return;
  }
  if (action === "save") { ev.preventDefault(); const b = $("btnSave"); if (b) b.click(); return; }
  if (action === "open") { ev.preventDefault(); const b = $("btnLoad"); if (b) b.click(); return; }
  if (action === "ack-all") { ev.preventDefault(); const b = $("btnAckAll"); if (b) b.click(); renderAlarms(); return; }
  if (action === "scale-in") { ev.preventDefault(); stepUiScale(1); return; }
  if (action === "scale-out") { ev.preventDefault(); stepUiScale(-1); return; }
  if (action === "scale-reset") { ev.preventDefault(); setUiScale(1.0); footer(t("scale_title")); return; }
  if (action.indexOf("tab:") === 0) {
    const tab = document.querySelector(`.tab[data-view="${action.slice(4)}"]`);
    if (tab) { ev.preventDefault(); tab.click(); }
    return;
  }
  if (action === "help") { ev.preventDefault(); helpOpen(); return; }
  if (action === "poll-toggle") { ev.preventDefault(); kbToggleEngine(); return; }
  if (action === "panel:left") { ev.preventDefault(); togglePanel("left"); return; }
  if (action === "panel:right") { ev.preventDefault(); togglePanel("right"); return; }
  if (action === "tour-next") { ev.preventDefault(); tourNext(); return; }
  if (action === "tour-prev") { ev.preventDefault(); tourPrev(); return; }
  if (action.indexOf("grid:") === 0) {
    if (kbGridNav(action.slice(5))) ev.preventDefault();
    return;
  }
}

function bindKeyboard() {
  document.addEventListener("keydown", kbGlobal);
  const bk = $("btnKeys");
  if (bk) bk.onclick = helpOpen;
  const hc = $("helpClose");
  if (hc) hc.onclick = () => kbCloseHelp();
  const hm = $("helpModal");
  if (hm) hm.addEventListener("mousedown", (e) => { if (e.target === hm) kbCloseHelp(); });
  const rc = $("reportClose");
  if (rc) rc.onclick = () => kbCloseReport();
  const rm = $("reportModal");
  if (rm) rm.addEventListener("click", (e) => { if (e.target === rm) kbCloseReport(); });
  const wm = $("wmodal");
  if (wm) wm.addEventListener("click", (e) => { if (e.target === wm) kbCloseWmodal(true); });
}

/* ---- Сырой монитор: всё, что летает по портам (отзыв v1.13) --------------- */
// Объединённая лента: журнал обмена мастера (движок) + кадры slave-симулятора.
// Фильтры: функция, устройство, начальный регистр, источник (мастер/slave).
// «Поверх всего» (monPin) — вкладка остаётся плавающей поверх остальных вкладок.
const MON = { n: 0, top: "", func: "", unit: "", addr: "", src: "" };

function monVisible() {
  const v = $("viewMonitor");
  return !!(v && !v.hidden);
}

async function monPoll() {
  if (!hasTauri || !monVisible()) return;
  let list = [];
  try { list = await invoke("raw_monitor"); } catch { return; }
  fillMonFilters(list);
  renderMon(list);
}

function fillMonFilters(list) {
  const funcs = [...new Set(list.map((e) => e.func).filter((x) => x != null))].sort((a, b) => a - b);
  const units = [...new Set(list.map((e) => e.unit).filter((x) => x != null))].sort((a, b) => a - b);
  fillSelectOptions($("monFunc"), funcs, MON.func, (n) => "FC" + n);
  fillSelectOptions($("monUnit"), units, MON.unit, (n) => "Slave " + n);
}

function monPass(e) {
  if (MON.src && e.src !== MON.src) return false;
  if (MON.func !== "" && String(e.func ?? "") !== MON.func) return false;
  if (MON.unit !== "" && String(e.unit ?? "") !== MON.unit) return false;
  if (MON.addr !== "" && String(e.addr ?? "") !== MON.addr) return false;
  return true;
}

function monKey(e) {
  return e.ts_ms + "|" + e.src + "|" + e.dir + "|" + (e.func ?? "") + "|" + (e.unit ?? "") + "|" + (e.addr ?? "") + "|" + e.text;
}

/** Локализованное описание действия по байтам кадра (п. 7: байты — первичны,
    но человек должен понимать, что произошло). Разбираем RTU и MBAP. */
function monFrameInfo(e) {
  if (!e.hex || e.func == null) return null;
  const b = e.hex.split(" ").map((x) => parseInt(x, 16));
  if (b.length < 8 || b.some((x) => Number.isNaN(x))) return null;
  // MBAP: [txn2][proto2==0x0000][len2][unit][pdu...]; RTU: [unit][pdu...][crc]
  const tcp = b[2] === 0 && b[3] === 0 && b.length >= 12;
  const i = tcp ? 6 : 0;
  const f = b[i + 1];
  if (f === 17 || f === 43) return t("mon_ident");
  if (f >= 1 && f <= 4) {
    if (e.dir === "TX") {
      const a = (b[i + 2] << 8) | b[i + 3];
      const q = (b[i + 4] << 8) | b[i + 5];
      return t("mon_read_req", { a, q });
    }
    const bc = b[i + 2];
    return t("mon_read_resp", { q: Math.round(bc / 2) });
  }
  if (f === 5 || f === 6) {
    const a = (b[i + 2] << 8) | b[i + 3];
    const v = (b[i + 4] << 8) | b[i + 5];
    return e.dir === "TX" ? t("mon_write_one", { a, v }) : t("mon_write_ok", { a });
  }
  if (f === 15 || f === 16) {
    const a = (b[i + 2] << 8) | b[i + 3];
    const q = (b[i + 4] << 8) | b[i + 5];
    return e.dir === "TX" ? t("mon_write_multi", { a, q }) : t("mon_write_ok", { a });
  }
  return null;
}

/** Известные ошибки движка — по-человечески на языке интерфейса. */
function monErrText(text) {
  const s = String(text || "");
  if (/timeout waiting for RTU response/i.test(s)) return t("err_timeout");
  if (/timed out|timeout/i.test(s)) return t("err_timeout");
  if (/связь восстановлена/.test(s)) return t("sys_reconnected");
  if (/связь потеряна|connection lost/i.test(s)) return t("sys_lost");
  if (/молчание \(error simulator\)/.test(s)) return t("sl_mode_silent");
  return s;
}

function monAppendEl(frag, e) {
  const el = document.createElement("div");
  el.className = "e" + (e.ok ? "" : " bad");
  const tag = (e.func != null ? `<span class="ltag">FC${e.func}</span>` : "") +
    (e.unit != null ? `<span class="ltag">U${e.unit}</span>` : "");
  const tm = new Date(e.ts_ms || Date.now()).toLocaleTimeString();
  const src = `<span class="ltag msrc">${e.src === "slave" ? esc(t("mon_slave")) : esc(t("mon_master"))}</span>`;
  // П. 7: байты — первичны; локализованное описание — рядом, чтобы монитор
  // читался человеком (и «нормальная локализация» вернулась на место).
  const desc = monFrameInfo(e) || (e.ok ? "" : esc(monErrText(e.text)));
  const hex = e.hex ? `<div class="monohex">${esc(e.hex)}</div>` : "";
  el.innerHTML = `<span class="dir">${tm}</span>${src}<span class="dir">${esc(e.dir)}</span>${tag} <span class="mdesc">${desc}</span>${hex}`;
  frag.appendChild(el);
}

function renderMon(list) {
  const box = $("monLog");
  if (!box) return;
  const items = list.filter(monPass);
  if (!items.length) {
    if (MON.n !== 0) {
      box.innerHTML = `<div class="empty">${esc(t("mon_empty"))}</div>`;
      MON.n = 0;
      MON.top = "";
    }
    return;
  }
  const top = monKey(items[0]);
  const rebuild = () => {
    box.innerHTML = "";
    const f = document.createDocumentFragment();
    for (const e of items.slice(0, 300)) monAppendEl(f, e);
    box.appendChild(f);
    MON.n = Math.min(items.length, 300);
    MON.top = top;
  };
  if (!MON.n) { rebuild(); return; }
  const known = items.slice(0, 120).findIndex((e) => monKey(e) === MON.top);
  if (items.length < MON.n || known === -1) { rebuild(); return; }
  if (known === 0) return;
  const f = document.createDocumentFragment();
  for (const e of items.slice(0, known)) monAppendEl(f, e);
  box.insertBefore(f, box.firstChild);
  while (box.children.length > 300) box.removeChild(box.lastChild);
  MON.n = Math.min(items.length, 300);
  MON.top = top;
}

const MON_RECT = (() => {
  try { return JSON.parse(localStorage.getItem("mbscada.monRect") || "null") || null; } catch { return null; }
})();

function monSaveRect(r) {
  try { localStorage.setItem("mbscada.monRect", JSON.stringify(r)); } catch { /* нет storage */ }
}

/** Закреплённый монитор: положение/размер из localStorage (п. 3 — окно
    таскается за бар и тянется за правый нижний угол). */
function monApplyRect() {
  const vm = $("viewMonitor");
  if (!vm) return;
  const r = MON_RECT || {};
  vm.style.left = (r.left != null ? r.left : 24) + "px";
  vm.style.top = (r.top != null ? r.top : 64) + "px";
  vm.style.width = (r.w != null ? r.w : Math.min(980, window.innerWidth - 48)) + "px";
  vm.style.height = (r.h != null ? r.h : Math.min(640, window.innerHeight - 96)) + "px";
}

function bindMonitor() {
  const pin = $("monPin");
  if (pin) pin.onclick = () => {
    const act = document.querySelector(".tab.active");
    const isMon = act && act.dataset.view === "monitor";
    const vm = $("viewMonitor");
    if (!vm) return;
    const on = !pin.classList.contains("on");
    pin.classList.toggle("on", on);
    vm.hidden = !(isMon || on);
    vm.classList.toggle("pinned", on && !isMon);
    if (on) monApplyRect();
    if (!vm.hidden) monPoll();
  };
  // Перетаскивание закреплённого окна за бар (п. 3): мимо селектов/кнопок.
  const bar = $("monBar");
  if (bar) {
    bar.addEventListener("mousedown", (e) => {
      const vm = $("viewMonitor");
      if (!vm || !vm.classList.contains("pinned")) return;
      if (e.target.closest("select, button, input, label")) return;
      e.preventDefault();
      const sx = e.clientX - vm.offsetLeft, sy = e.clientY - vm.offsetTop;
      const move = (ev) => {
        const r = { left: Math.max(0, ev.clientX - sx), top: Math.max(0, ev.clientY - sy), w: vm.offsetWidth, h: vm.offsetHeight };
        Object.assign(vm.style, { left: r.left + "px", top: r.top + "px" });
        MON_RECT = r;
      };
      const up = () => {
        document.removeEventListener("mousemove", move);
        document.removeEventListener("mouseup", up);
        monSaveRect(MON_RECT);
      };
      document.addEventListener("mousemove", move);
      document.addEventListener("mouseup", up);
    });
  }
  // Изменение размера за правый нижний угол.
  const rz = $("monResize");
  if (rz) {
    rz.addEventListener("mousedown", (e) => {
      const vm = $("viewMonitor");
      if (!vm || !vm.classList.contains("pinned")) return;
      e.preventDefault();
      e.stopPropagation();
      const sx = e.clientX, sy = e.clientY, w0 = vm.offsetWidth, h0 = vm.offsetHeight;
      const move = (ev) => {
        const r = { left: vm.offsetLeft, top: vm.offsetTop, w: Math.max(320, w0 + ev.clientX - sx), h: Math.max(200, h0 + ev.clientY - sy) };
        vm.style.width = r.w + "px";
        vm.style.height = r.h + "px";
        MON_RECT = r;
      };
      const up = () => {
        document.removeEventListener("mousemove", move);
        document.removeEventListener("mouseup", up);
        monSaveRect(MON_RECT);
      };
      document.addEventListener("mousemove", move);
      document.addEventListener("mouseup", up);
    });
  }
  const apply = () => {
    MON.func = ($("monFunc") && $("monFunc").value) || "";
    MON.unit = ($("monUnit") && $("monUnit").value) || "";
    MON.addr = ($("monAddr") && $("monAddr").value.trim()) || "";
    MON.src = ($("monSrc") && $("monSrc").value) || "";
    MON.n = 0;
    MON.top = "";
    monPoll();
  };
  for (const id of ["monFunc", "monUnit", "monSrc"]) {
    const el = $(id);
    if (el) el.onchange = apply;
  }
  const ad = $("monAddr");
  if (ad) ad.oninput = apply;
  const clr = $("monClear");
  if (clr) clr.onclick = () => {
    // Чистим и накопительную историю в бэкенде, иначе записи вернутся
    // следующим тиком (отзыв v1.13.1).
    if (hasTauri) invoke("mon_clear").catch(() => {});
    if ($("monLog")) $("monLog").innerHTML = "";
    MON.n = 0;
    MON.top = "";
  };
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", initTrendUi);
} else {
  initTrendUi();
}
