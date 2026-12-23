// mbSCADA: pure helpers for the mbmap register map attached to a connection.
// No DOM, no Tauri, no network: testable with node --test (mbmap.test.cjs) and
// used as a plain browser global (window.MbmapUi) loaded before main.js.
//
// Contract (JSON snake_case, tolerates old saved projects with missing fields):
//   Connection.mbmap = {
//     vendor, model, models[], firmware_min, firmware_max, identify,
//     description, notes[], vendor_website, revision, revised, firmware,
//     source, registers: MbmapRegisterDoc[]
//   }
//   MbmapRegisterDoc = {
//     name, group, area (coil|discrete|holding|input), func (1..4),
//     address (protocol, 0-based), raw_address (file address), type_name,
//     access (R|W|RW), unit, scale, offset, length|null, bit|null, bits|null,
//     description, comment, parts: MbmapPartDoc[],
//     enum_labels: { rawString: label }, role, write_min|null, write_max|null,
//     firmware_min, firmware_max, imported: bool, skip_reason
//   }
//   MbmapPartDoc = {
//     name, offset|null, bit|null, bits|null, length|null, type_name,
//     description, enum_labels
//   }
"use strict";

(function (root, factory) {
  var api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  if (root) root.MbmapUi = api;
})(typeof window !== "undefined" ? window
  : (typeof globalThis !== "undefined" ? globalThis : this), function () {
  var AREA_BY_FUNC = { 1: "coil", 2: "discrete", 3: "holding", 4: "input" };
  var FUNC_BY_AREA = { coil: 1, discrete: 2, holding: 3, input: 4 };
  var AREAS = ["coil", "discrete", "holding", "input"];
  var ACCESS = ["R", "W", "RW"];

  function str(v) {
    return v == null ? "" : String(v);
  }

  function intOrNull(v) {
    if (v == null || v === "") return null;
    var n = Number(v);
    return Number.isFinite(n) ? Math.trunc(n) : null;
  }

  function numOrNull(v) {
    if (v == null || v === "") return null;
    var n = Number(v);
    return Number.isFinite(n) ? n : null;
  }

  function arr(v) {
    return Array.isArray(v) ? v : [];
  }

  function areaOf(v) {
    var a = str(v).toLowerCase().trim();
    return AREAS.indexOf(a) >= 0 ? a : "";
  }

  function funcOf(v) {
    var n = intOrNull(v);
    return n != null && n >= 1 && n <= 4 ? n : null;
  }

  function normalizeAreaFunc(area, func) {
    var a = areaOf(area);
    var f = funcOf(func);
    if (!a && f) a = AREA_BY_FUNC[f] || "";
    if (!f && a) f = FUNC_BY_AREA[a] || null;
    return { area: a, func: f };
  }

  function normalizeAccess(v) {
    var a = str(v).toUpperCase().trim();
    return ACCESS.indexOf(a) >= 0 ? a : "";
  }

  function normalizeEnumLabels(v) {
    var out = {};
    if (!v || typeof v !== "object" || Array.isArray(v)) return out;
    for (var k of Object.keys(v)) {
      if (v[k] == null) continue;
      var val = str(v[k]);
      if (val === "") continue;
      out[String(k)] = val;
    }
    return out;
  }

  function normalizePart(p) {
    if (!p || typeof p !== "object") {
      return {
        name: "", offset: null, bit: null, bits: null, length: null,
        type_name: "", description: "", enum_labels: {},
      };
    }
    return {
      name: str(p.name),
      offset: intOrNull(p.offset),
      bit: intOrNull(p.bit),
      bits: intOrNull(p.bits),
      length: intOrNull(p.length),
      type_name: str(p.type_name != null ? p.type_name : p.type),
      description: str(p.description != null ? p.description : p.desc),
      enum_labels: normalizeEnumLabels(p.enum_labels != null ? p.enum_labels : p.enums),
    };
  }

  function normalizeRegister(r) {
    if (!r || typeof r !== "object") r = {};
    var af = normalizeAreaFunc(r.area, r.func);
    var access = normalizeAccess(r.access);
    if (!access && r.access == null) access = "R"; // mbmap default
    var imported = r.imported !== false;
    return {
      name: str(r.name),
      group: str(r.group),
      area: af.area,
      func: af.func,
      address: intOrNull(r.address),
      raw_address: intOrNull(r.raw_address),
      type_name: str(r.type_name != null ? r.type_name : r.type),
      access: access,
      unit: str(r.unit),
      scale: numOrNull(r.scale),
      offset: numOrNull(r.offset),
      length: intOrNull(r.length),
      bit: intOrNull(r.bit),
      bits: intOrNull(r.bits),
      description: str(r.description != null ? r.description : r.desc),
      comment: str(r.comment),
      parts: arr(r.parts).map(normalizePart),
      enum_labels: normalizeEnumLabels(r.enum_labels != null ? r.enum_labels : r.enums),
      role: str(r.role),
      write_min: numOrNull(r.write_min),
      write_max: numOrNull(r.write_max),
      firmware_min: str(r.firmware_min),
      firmware_max: str(r.firmware_max),
      imported: imported,
      skip_reason: str(r.skip_reason),
    };
  }

  // Accepts either a Connection ({ mbmap: {...} }), a plain map object, or
  // null/undefined. Old connections without `mbmap` yield null (not an empty map).
  function sourceOf(x) {
    if (!x || typeof x !== "object" || Array.isArray(x)) return null;
    if (Object.prototype.hasOwnProperty.call(x, "mbmap")) {
      return x.mbmap && typeof x.mbmap === "object" && !Array.isArray(x.mbmap)
        ? x.mbmap : null;
    }
    var mapish = ["vendor", "model", "models", "registers", "revision", "revised",
      "firmware", "firmware_min", "firmware_max", "identify", "description",
      "notes", "source", "vendor_website"];
    for (var k of mapish) {
      if (Object.prototype.hasOwnProperty.call(x, k)) return x;
    }
    return null;
  }

  function normalize(x) {
    var src = sourceOf(x);
    if (!src) return null;
    var revision = numOrNull(src.revision);
    var regs = arr(src.registers).filter((r) => r && typeof r === "object");
    return {
      vendor: str(src.vendor),
      model: str(src.model),
      models: arr(src.models).map(str).filter((s) => s !== ""),
      firmware_min: str(src.firmware_min),
      firmware_max: str(src.firmware_max),
      identify: src.identify && typeof src.identify === "object" ? src.identify : null,
      description: str(src.description),
      notes: arr(src.notes).map(function (n) {
        if (n == null) return "";
        if (typeof n === "string") return n;
        if (typeof n === "object") return str(n.text != null ? n.text : (n.note != null ? n.note : ""));
        return String(n);
      }).filter((s) => s !== ""),
      vendor_website: str(src.vendor_website),
      revision: revision,
      revised: str(src.revised),
      firmware: str(src.firmware),
      source: str(src.source),
      registers: regs.map(normalizeRegister),
    };
  }

  function registersOf(x) {
    var m = normalize(x);
    return m ? m.registers : [];
  }

  function typeSpan(typeName) {
    var t = str(typeName).toLowerCase();
    if (t === "uint64" || t === "int64" || t === "float64" || t === "u64"
      || t === "i64" || t === "f64") return 4;
    if (t === "uint32" || t === "int32" || t === "float32" || t === "u32"
      || t === "i32" || t === "f32") return 2;
    return 1;
  }

  function docSpan(doc) {
    if (!doc) return 1;
    var span = 1;
    var len = intOrNull(doc.length);
    if (len != null && len > 1) span = Math.max(span, len);
    span = Math.max(span, typeSpan(doc.type_name));
    return span;
  }

  function docCovers(doc, func, addr) {
    if (!doc) return false;
    var a = intOrNull(addr);
    if (a == null) return false;
    var f = funcOf(func);
    if (f != null && doc.func != null && doc.func !== f) return false;
    if (f != null && doc.func == null && doc.area) {
      if ((AREA_BY_FUNC[f] || "") !== doc.area) return false;
    }
    var base = doc.address != null ? doc.address : doc.raw_address;
    if (base == null) return false;
    return a >= base && a < base + docSpan(doc);
  }

  // All docs covering a protocol address (bit fields can share one word).
  // `x` may be a connection/map (normalized here) or an already-normalized
  // register array (callers on hot paths pass map.registers once).
  function docsAt(x, func, addr) {
    var regs = Array.isArray(x) ? x : registersOf(x);
    var hits = regs.filter((d) => docCovers(d, func, addr));
    // imported docs first, original order otherwise
    hits.sort(function (a, b) {
      if (a.imported === b.imported) return 0;
      return a.imported ? -1 : 1;
    });
    return hits;
  }

  function docByAddress(x, func, addr) {
    var hits = docsAt(x, func, addr);
    return hits.length ? hits[0] : null;
  }

  function normSearch(s) {
    return str(s).toLowerCase().replace(/\u0451/g, "\u0435").trim();
  }

  function docByName(x, name) {
    var want = normSearch(name);
    if (!want) return null;
    var regs = registersOf(x);
    for (var d of regs) {
      if (normSearch(d.name) === want) return d;
    }
    return null;
  }

  function writeBounds(doc) {
    if (!doc) return "";
    if (doc.write_min == null && doc.write_max == null) return "";
    var lo = doc.write_min == null ? "-\u221e" : String(doc.write_min);
    var hi = doc.write_max == null ? "+\u221e" : String(doc.write_max);
    return lo + ".." + hi;
  }

  function addressText(doc) {
    if (!doc) return "";
    var proto = doc.address != null ? String(doc.address) : "\u2014";
    if (doc.raw_address != null) {
      return "raw " + doc.raw_address + " \u2192 proto " + proto;
    }
    return "addr " + proto;
  }

  function enumText(labels) {
    if (!labels) return "";
    var keys = Object.keys(labels);
    if (!keys.length) return "";
    keys.sort(function (a, b) {
      var na = Number(a), nb = Number(b);
      if (Number.isFinite(na) && Number.isFinite(nb)) return na - nb;
      return a < b ? -1 : a > b ? 1 : 0;
    });
    return keys.map(function (k) { return k + "=" + labels[k]; }).join(", ");
  }

  function partMetaText(p) {
    var bits = [];
    if (p.offset != null) bits.push("offset " + p.offset);
    if (p.bit != null) bits.push("bit " + p.bit);
    if (p.bits != null) bits.push("bits " + p.bits);
    if (p.length != null) bits.push("len " + p.length);
    if (p.type_name) bits.push(p.type_name);
    return bits.join(" ");
  }

  // Human-readable, locale-neutral text for tooltips and fallbacks. The modal
  // renders localized labels itself; this builder is for titles / accessible text.
  function docText(doc) {
    if (!doc || typeof doc !== "object") return "";
    var lines = [];
    if (doc.name) lines.push(doc.name);
    var where = [];
    if (doc.group) where.push(doc.group);
    if (doc.area) where.push(doc.area);
    if (doc.func != null) where.push("FC " + String(doc.func).padStart(2, "0"));
    if (doc.address != null || doc.raw_address != null) where.push(addressText(doc));
    if (where.length) lines.push(where.join(" \u00b7 "));
    var kind = [];
    if (doc.type_name) kind.push("type " + doc.type_name);
    if (doc.access) kind.push("access " + doc.access);
    if (doc.length != null) kind.push("len " + doc.length);
    if (doc.bit != null) kind.push("bit " + doc.bit);
    if (doc.bits != null) kind.push("bits " + doc.bits);
    if (kind.length) lines.push(kind.join(" \u00b7 "));
    var eng = [];
    if (doc.unit) eng.push("unit " + doc.unit);
    if (doc.scale != null) eng.push("scale " + doc.scale);
    if (doc.offset != null) eng.push("offset " + doc.offset);
    if (eng.length) lines.push(eng.join(" \u00b7 "));
    if (doc.write_min != null || doc.write_max != null) {
      lines.push("write " + writeBounds(doc));
    }
    if (doc.role) lines.push("role " + doc.role);
    if (doc.firmware_min || doc.firmware_max) {
      lines.push("firmware " + (doc.firmware_min || "?") + ".." + (doc.firmware_max || "?"));
    }
    if (doc.description) lines.push("desc: " + doc.description);
    if (doc.comment) lines.push("comment: " + doc.comment);
    if (doc.parts && doc.parts.length) {
      for (var p of doc.parts) {
        var pm = partMetaText(p);
        var part = "part " + (p.name || "?") + (pm ? " [" + pm + "]" : "");
        if (p.description) part += ": " + p.description;
        var pe = enumText(p.enum_labels);
        if (pe) part += " (enum " + pe + ")";
        lines.push(part);
      }
    }
    var en = enumText(doc.enum_labels);
    if (en) lines.push("enum: " + en);
    if (doc.imported === false) {
      lines.push("skipped" + (doc.skip_reason ? ": " + doc.skip_reason : ""));
    }
    return lines.join("\n");
  }

  function docShortText(doc) {
    if (!doc) return "";
    var out = [];
    if (doc.description) out.push(doc.description);
    if (doc.comment) out.push(doc.comment);
    if (!out.length) return doc.name || "";
    return out.join(" \u2014 ");
  }

  function escapeRe(s) {
    return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  }

  function docAddressStrings(doc) {
    var out = [];
    if (doc.address != null) {
      out.push(String(doc.address));
      out.push("0x" + Number(doc.address).toString(16));
      out.push("#" + doc.address);
    }
    if (doc.raw_address != null) {
      out.push(String(doc.raw_address));
      out.push("0x" + Number(doc.raw_address).toString(16));
    }
    if (doc.func != null) {
      out.push("fc" + doc.func);
      out.push("fc" + String(doc.func).padStart(2, "0"));
    }
    return out;
  }

  function docHaystack(doc) {
    var chunks = [
      doc.name, doc.description, doc.comment, doc.group, doc.area,
      doc.type_name, doc.access, doc.unit, doc.role, doc.skip_reason,
    ];
    chunks = chunks.concat(docAddressStrings(doc));
    if (doc.enum_labels) {
      for (var k of Object.keys(doc.enum_labels)) {
        chunks.push(k, doc.enum_labels[k]);
      }
    }
    for (var p of (doc.parts || [])) {
      chunks.push(p.name, p.description, p.type_name);
      if (p.enum_labels) {
        for (var pk of Object.keys(p.enum_labels)) {
          chunks.push(pk, p.enum_labels[pk]);
        }
      }
    }
    return normSearch(chunks.filter(Boolean).join(" \n "));
  }

  function passFilters(doc, filters) {
    var f = filters || {};
    var group = f.group == null ? "" : str(f.group).trim();
    if (group && group !== "all" && normSearch(doc.group) !== normSearch(group)) return false;
    var area = f.area == null ? "" : str(f.area).trim().toLowerCase();
    if (area && area !== "all" && doc.area !== area) return false;
    var access = f.access == null ? "" : str(f.access).trim().toUpperCase();
    if (access && access !== "ALL" && doc.access !== access) return false;
    return true;
  }

  function filterDocs(docs, filters) {
    var list = Array.isArray(docs) ? docs : registersOf(docs);
    return list.map(normalizeRegister).filter((d) => passFilters(d, filters));
  }

  // Case-insensitive search over name/description/comment/group/parts/address;
  // ё and е are equivalent. Multiple words must all match.
  function searchDocs(docs, query, filters) {
    var list = Array.isArray(docs) ? docs : registersOf(docs);
    var normalized = list.map(normalizeRegister);
    var q = normSearch(query);
    var tokens = q ? q.split(/\s+/).filter(Boolean) : [];
    return normalized.filter(function (d) {
      if (!passFilters(d, filters)) return false;
      if (!tokens.length) return true;
      var hay = docHaystack(d);
      for (var tok of tokens) {
        if (hay.indexOf(tok) < 0) return false;
      }
      return true;
    });
  }

  function groupDocs(docs) {
    var list = Array.isArray(docs) ? docs.map(normalizeRegister) : registersOf(docs);
    var map = new Map();
    for (var d of list) {
      var g = d.group || "";
      if (!map.has(g)) map.set(g, []);
      map.get(g).push(d);
    }
    var keys = Array.from(map.keys());
    keys.sort(function (a, b) {
      if (a === "" && b !== "") return 1;
      if (b === "" && a !== "") return -1;
      return a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" });
    });
    return keys.map(function (g) {
      var items = map.get(g);
      return { group: g, docs: items, count: items.length };
    });
  }

  function summarize(docs) {
    var list = Array.isArray(docs) ? docs.map(normalizeRegister) : registersOf(docs);
    var byArea = { coil: 0, discrete: 0, holding: 0, input: 0 };
    var byAccess = { R: 0, W: 0, RW: 0 };
    var skipped = 0;
    for (var d of list) {
      if (d.area && byArea[d.area] != null) byArea[d.area]++;
      if (d.access && byAccess[d.access] != null) byAccess[d.access]++;
      if (d.imported === false) skipped++;
    }
    var groups = groupDocs(list);
    return {
      total: list.length,
      imported: list.length - skipped,
      skipped: skipped,
      groups: groups.length,
      byArea: byArea,
      byAccess: byAccess,
    };
  }

  function metaSummary(x) {
    var m = normalize(x);
    if (!m) return null;
    var regs = m.registers;
    var skipped = regs.filter((d) => d.imported === false).length;
    return {
      vendor: m.vendor,
      model: m.model,
      models: m.models,
      revision: m.revision,
      revised: m.revised,
      firmware: m.firmware,
      firmware_min: m.firmware_min,
      firmware_max: m.firmware_max,
      source: m.source,
      description: m.description,
      notes: m.notes,
      vendor_website: m.vendor_website,
      identify: m.identify,
      registerCount: regs.length,
      skippedCount: skipped,
      importedCount: regs.length - skipped,
    };
  }

  function metaText(x) {
    var m = normalize(x);
    if (!m) return "";
    var lines = [];
    var head = [m.vendor, m.model].filter(Boolean).join(" ");
    if (head) lines.push(head);
    if (m.models && m.models.length) lines.push("models: " + m.models.join(", "));
    if (m.revision != null) lines.push("revision " + m.revision);
    if (m.revised) lines.push("revised " + m.revised);
    if (m.firmware) lines.push("firmware " + m.firmware);
    if (m.firmware_min || m.firmware_max) {
      lines.push("firmware " + (m.firmware_min || "?") + ".." + (m.firmware_max || "?"));
    }
    if (m.source) lines.push("source " + m.source);
    if (m.vendor_website) lines.push("web " + m.vendor_website);
    if (m.description) lines.push(m.description);
    for (var n of m.notes) lines.push("note: " + n);
    return lines.join("\n");
  }

  // Attach imported connections' maps to the user's project.  A `.mbmap`
  // import returns a Connection carrying MbmapMeta.registers (descriptions!),
  // but polls bind to user connections (host:port match, else first existing;
  // no connections at all → the imported connection itself is added so the
  // map and its descriptions exist in the project).  Different map models
  // never overwrite an existing map: they get a new connection instead.
  // Returns imported connection id → target project connection id.
  function bindImported(cfg, res) {
    var conns = Array.isArray(cfg.connections) ? cfg.connections : (cfg.connections = []);
    var out = {};
    var list = (res && res.connections) || [];
    for (var i = 0; i < list.length; i++) {
      var c = list[i];
      if (!c || typeof c !== "object") continue;
      var same = null;
      for (var j = 0; j < conns.length; j++) {
        var u = conns[j];
        if ((u.host || "") === (c.host || "") && Number(u.port || 0) === Number(c.port || 0)) { same = u; break; }
      }
      var target = same || conns[0] || null;
      var cm = normalize(c);
      var tm = target ? normalize(target.mbmap) : null;
      if (target && cm && tm && tm.model && cm.model && tm.model !== cm.model) target = null;
      if (target) {
        out[c.id] = target.id;
        if (cm) target.mbmap = JSON.parse(JSON.stringify(c.mbmap));
      } else {
        var nc = JSON.parse(JSON.stringify(c));
        var ids = {};
        for (var k = 0; k < conns.length; k++) ids[conns[k].id] = 1;
        var id = nc.id || ("c" + (conns.length + 1));
        if (ids[id]) {
          var n = 1;
          while (ids[id + "_" + n]) n++;
          id = id + "_" + n;
          nc.id = id;
        }
        conns.push(nc);
        if (nc.id != null) out[c.id] = nc.id;
      }
    }
    return out;
  }

  return {
    AREAS: AREAS,
    ACCESS: ACCESS,
    AREA_BY_FUNC: AREA_BY_FUNC,
    FUNC_BY_AREA: FUNC_BY_AREA,
    normalize: normalize,
    registersOf: registersOf,
    docSpan: docSpan,
    docsAt: docsAt,
    docByAddress: docByAddress,
    docByName: docByName,
    docText: docText,
    docTooltip: docText,
    docShortText: docShortText,
    addressText: addressText,
    writeBounds: writeBounds,
    enumText: enumText,
    partMetaText: partMetaText,
    normSearch: normSearch,
    filterDocs: filterDocs,
    searchDocs: searchDocs,
    groupDocs: groupDocs,
    summarize: summarize,
    metaSummary: metaSummary,
    metaText: metaText,
    bindImported: bindImported,
  };
});
