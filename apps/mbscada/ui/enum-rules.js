// mbSCADA: picking register enum labels in the rules panel.
// Pure helpers only: no DOM, no Tauri — testable with node --test
// (enum-rules.test.cjs) and used as a plain browser global (window.EnumRules)
// loaded after mbmap.js and before main.js.
//
// Why the mapping: a rule Cond is compared against the row's first physical
// u16 register (`raw` in engine build_rows), while enum keys are the value
// `format::raw_int` produces for the poll format:
//   u16 / hex / bin        -> raw
//   i16                    -> signed raw (key -1 is the register 0xffff)
//   u16_swapped / i16_swapped -> raw_int swaps the bytes of the register
// A rule always stores the physical u16, so enum key -> rule raw:
//   u16 / hex / bin / i16  -> key & 0xffff
//   u16_swapped / i16_swapped -> swap16(key & 0xffff)
"use strict";

(function (root, factory) {
  var api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  if (root) root.EnumRules = api;
})(typeof window !== "undefined" ? window
  : (typeof globalThis !== "undefined" ? globalThis : this), function () {
  var ENUM_FMTS = ["u16", "i16", "hex", "bin", "u16_swapped", "i16_swapped"];
  // Kinds where the operator compares for equality / a range: a label makes
  // sense there. Ordering comparisons (gt/ge/lt/le) stay numeric; bit/always
  // have no enum value.
  var ENUM_KINDS = ["eq", "ne", "in_range", "outside_range"];
  var MAX_BRANCHES = 32;

  function is16Fmt(fmt) {
    return ENUM_FMTS.indexOf(fmt) >= 0;
  }

  function isEnumKind(kind) {
    return ENUM_KINDS.indexOf(kind) >= 0;
  }

  function swap16(v) {
    v = v & 0xffff;
    return ((v & 0xff) << 8) | ((v >> 8) & 0xff);
  }

  /// Enum key (decimal string/number or 0x-hex string) -> integer, or null.
  function parseKey(k) {
    if (typeof k === "number") return Number.isFinite(k) ? Math.trunc(k) : null;
    if (k == null) return null;
    var s = String(k).trim();
    if (!s) return null;
    var m = /^([+-])?0[xX]([0-9a-fA-F]+)$/.exec(s);
    if (m) {
      var n = parseInt(m[2], 16);
      if (!Number.isFinite(n)) return null;
      return m[1] === "-" ? -n : n;
    }
    if (!/^[+-]?\d+$/.test(s)) return null;
    var d = Number(s);
    return Number.isFinite(d) ? d : null;
  }

  /// Physical u16 register value a rule must store to match this enum key.
  /// null when the format has no enum support or the key is not an integer.
  function ruleRawOf(fmt, key) {
    if (!is16Fmt(fmt)) return null;
    var n = parseKey(key);
    if (n == null) return null;
    var u = ((n % 65536) + 65536) % 65536;
    return (fmt === "u16_swapped" || fmt === "i16_swapped") ? swap16(u) : u;
  }

  function cleanLabel(v) {
    if (v == null) return "";
    return String(v).trim();
  }

  /// Enum options for one register: poll.enums (imported .mbmap) merged with
  /// the connection map doc's register enum_labels (base-register only —
  /// parts[].enum_labels are skipped). Deduped by mapped rule raw (poll.enums
  /// wins), sorted by raw. Unsupported formats yield [].
  function enumOptions(poll, doc) {
    if (!poll || typeof poll !== "object") return [];
    var fmt = poll.fmt || "u16";
    if (!is16Fmt(fmt)) return [];
    var out = [];
    var seen = {};
    function add(map) {
      if (!map || typeof map !== "object" || Array.isArray(map)) return;
      var keys = Object.keys(map);
      for (var i = 0; i < keys.length; i++) {
        var label = cleanLabel(map[keys[i]]);
        if (!label) continue;
        var n = parseKey(keys[i]);
        if (n == null) continue;
        var raw = ruleRawOf(fmt, n);
        if (raw == null || seen[raw]) continue;
        seen[raw] = true;
        out.push({ key: String(n), raw: raw, label: label });
      }
    }
    add(poll.enums);
    add(doc ? (doc.enum_labels != null ? doc.enum_labels : doc.enums) : null);
    out.sort(function (a, b) {
      if (a.raw !== b.raw) return a.raw - b.raw;
      return a.label < b.label ? -1 : a.label > b.label ? 1 : 0;
    });
    return out;
  }

  /// Option whose mapped rule raw equals `raw` (numeric compare), or null.
  function matchRaw(options, raw) {
    if (!Array.isArray(options) || raw == null || raw === "") return null;
    var v = Number(raw);
    if (!Number.isFinite(v)) return null;
    for (var i = 0; i < options.length; i++) {
      var o = options[i];
      if (o && Number(o.raw) === v) return o;
    }
    return null;
  }

  function labelOf(options, v) {
    var o = matchRaw(options, v);
    return o ? o.label : "";
  }

  function numText(v) {
    return v == null ? "" : String(v);
  }

  function rangeText(c, options) {
    var lo = c.lo, hi = c.hi;
    var num = numText(lo) + ".." + numText(hi);
    var a = labelOf(options, lo);
    var b = labelOf(options, hi);
    if (!a || !b) return num;
    return num + " (" + (a === b ? a : a + ".." + b) + ")";
  }

  /// Rule condition text with enum labels; numeric fallback when no option
  /// matches. Returns null for kinds it does not format (bit / always).
  function formatCond(c, options) {
    if (!c || typeof c !== "object") return null;
    switch (c.kind) {
      case "eq": {
        var a = labelOf(options, c.v);
        return a ? "= " + a + " (" + c.v + ")" : "= " + c.v;
      }
      case "ne": {
        var b = labelOf(options, c.v);
        return b ? "\u2260 " + b + " (" + c.v + ")" : "\u2260 " + c.v;
      }
      case "in_range":
        return rangeText(c, options);
      case "outside_range":
        // "вне" keeps the legacy numeric condText wording.
        return "вне " + rangeText(c, options);
      case "gt":
        return "> " + c.v;
      case "ge":
        return "\u2265 " + c.v;
      case "lt":
        return "< " + c.v;
      case "le":
        return "\u2264 " + c.v;
      default:
        return null;
    }
  }

  function formatCondText(c, options) {
    return formatCond(c, options);
  }

  /// Plan batch eq-branches for every enum option on one register.
  /// existingTargetConds: conditions of rules already on this register (eq ones
  /// are skipped); remainingSlots: free branches left under the 32 cap.
  /// Returns { branches: [{ cond: { kind: "eq", v: raw }, label }], skipped, limited }.
  function batchPlan(options, existingTargetConds, remainingSlots) {
    var opts = Array.isArray(options) ? options : [];
    var conds = Array.isArray(existingTargetConds) ? existingTargetConds : [];
    var taken = {};
    for (var i = 0; i < conds.length; i++) {
      var c = conds[i];
      if (c && c.kind === "eq" && c.v != null) {
        var tv = Number(c.v);
        if (Number.isFinite(tv)) taken[tv] = true;
      }
    }
    var slots = remainingSlots == null ? MAX_BRANCHES : Math.trunc(Number(remainingSlots));
    if (!Number.isFinite(slots) || slots < 0) slots = 0;
    if (slots > MAX_BRANCHES) slots = MAX_BRANCHES;
    var branches = [];
    var skipped = 0;
    var limited = 0;
    var seen = {};
    for (var j = 0; j < opts.length; j++) {
      var o = opts[j];
      if (!o || typeof o !== "object") continue;
      var raw = Number(o.raw);
      if (!Number.isFinite(raw)) continue;
      if (seen[raw]) continue;
      seen[raw] = true;
      if (taken[raw]) {
        skipped++;
        continue;
      }
      if (branches.length >= slots) {
        limited++;
        continue;
      }
      branches.push({
        cond: { kind: "eq", v: raw },
        label: cleanLabel(o.label),
      });
    }
    return { branches: branches, skipped: skipped, limited: limited };
  }

  return {
    ENUM_FMTS: ENUM_FMTS,
    ENUM_KINDS: ENUM_KINDS,
    MAX_BRANCHES: MAX_BRANCHES,
    is16Fmt: is16Fmt,
    isEnumKind: isEnumKind,
    swap16: swap16,
    parseKey: parseKey,
    ruleRawOf: ruleRawOf,
    enumOptions: enumOptions,
    matchRaw: matchRaw,
    formatCond: formatCond,
    formatCondText: formatCondText,
    batchPlan: batchPlan,
  };
});
