// mbSCADA: pure keyboard helpers — global shortcut resolution, register-map
// modal navigation, Tab wrap and the overlay/focus-return stack. No DOM, no
// Tauri: tested with node --test (ui-keys.test.cjs); in the browser exposed as
// window.UiKeys and loaded before main.js.
"use strict";

(function (root, factory) {
  var api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  if (root) root.UiKeys = api;
})(typeof window !== "undefined" ? window
  : (typeof globalThis !== "undefined" ? globalThis : this), function () {
  // Fallback Esc priority for overlays that were not registered on the stack
  // (should not happen once main.js opens/closes everything through it).
  var OVERLAY_ORDER = ["rowMenu", "mapModal", "helpModal", "reportModal", "wmodal", "trendModal", "modal"];
  var TABS = { "1": "tables", "2": "schema", "3": "slave", "4": "monitor", "5": "scan" };
  var GRID_KEYS = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown", "Enter"];
  var MAP_NAV_KEYS = ["ArrowDown", "ArrowUp", "Home", "End"];

  function isFieldTarget(tgt) {
    if (!tgt) return false;
    var tag = String(tgt.tagName || "").toUpperCase();
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || tgt.isContentEditable === true;
  }

  function isMapNavKey(key) {
    return MAP_NAV_KEYS.indexOf(key) >= 0;
  }

  /**
   * Map a keydown to a global action name (or null).
   * ctx: { modalOpen, tutorialActive, activeView }.
   * Behavior:
   *  - Esc is always reported so the caller can close the topmost overlay.
   *  - Any other shortcut is ignored while a modal and/or the map browser is open.
   *  - INPUT/TEXTAREA/SELECT/contenteditable keep typing: only Ctrl/Cmd
   *    combinations (and function keys F1/F5) work there.
   *  - Ctrl and Meta (Cmd) are treated as the same primary modifier; Alt+letter
   *    is used only without other modifiers and never inside a field.
   */
  function globalAction(ev, ctx) {
    ev = ev || {};
    ctx = ctx || {};
    var key = ev.key || "";
    if (key === "Escape") return "esc";
    if (ctx.modalOpen) return null;
    var tgt = ev.target || {};
    var field = isFieldTarget(tgt);
    var primary = (ev.ctrlKey === true || ev.metaKey === true) && !ev.altKey;
    if (primary) {
      var k = String(key).toLowerCase();
      var code = ev.code || "";
      if (k === "s") return "save";
      if (k === "o") return "open";
      if (k === "k") return "ack-all";
      if (k === "=" || k === "+" || code === "NumpadAdd") return "scale-in";
      if (k === "-" || k === "_" || code === "NumpadSubtract") return "scale-out";
      if (k === "0" || code === "Numpad0") return "scale-reset";
      if (TABS[key]) return "tab:" + TABS[key];
      return null;
    }
    if (ev.altKey && !ev.ctrlKey && !ev.metaKey && !ev.shiftKey && !field) {
      var c = ev.code || "";
      var lk = String(key).toLowerCase();
      if (c === "KeyL" || lk === "l") return "panel:left";
      if (c === "KeyR" || lk === "r") return "panel:right";
      return null;
    }
    if (key === "F1" || (key === "?" && !field)) return "help";
    if (key === "F5") return "poll-toggle";
    if (ctx.tutorialActive && !field && !ev.altKey && !ev.ctrlKey && !ev.metaKey) {
      if (key === "ArrowRight") return "tour-next";
      if (key === "ArrowLeft") return "tour-prev";
    }
    if (field) return null;
    // Карточка аварии сама обрабатывает Enter/Space (переход к строке /
    // квитирование), а её стрелки не должны двигать выбранную строку таблицы.
    if (tgt.closest && tgt.closest(".al-item")) return null;
    // A button/link inside a table row keeps its native Enter/Space activation.
    if ((key === "Enter" || key === " ") && tgt.closest && tgt.closest("button, a, [role='button']")) return null;
    if (ctx.activeView === "tables" && GRID_KEYS.indexOf(key) >= 0) return "grid:" + key;
    return null;
  }

  /**
   * Move through the visible register cards in the map browser.
   * Returns { handled, index, moved, empty }. With an empty list only the key
   * is reported as handled (so arrows do not scroll the page behind the modal).
   */
  function mapNav(key, index, count) {
    var n = Math.max(0, Number(count) || 0);
    var i = Number(index);
    if (!isFinite(i) || i < 0) i = -1;
    if (!isMapNavKey(key)) {
      if (n === 0) return { handled: false, index: -1, moved: false, empty: true };
      if (i >= n) i = n - 1;
      return { handled: false, index: i, moved: false, empty: false };
    }
    if (n === 0) return { handled: true, index: -1, moved: false, empty: true };
    if (i >= n) i = n - 1;
    var next;
    if (key === "ArrowDown") next = i < 0 ? 0 : Math.min(n - 1, i + 1);
    else if (key === "ArrowUp") next = i < 0 ? n - 1 : Math.max(0, i - 1);
    else if (key === "Home") next = 0;
    else next = n - 1; // End
    return { handled: true, index: next, moved: next !== index, empty: false };
  }

  /**
   * Resolve a keydown inside the map browser modal.
   * ctx: { count, index, field, fieldKind: "search"|"filter"|null, onCard }.
   * Returns { action: "pass"|"search"|"card"|"activate"|"toggle"|"empty", index? }.
   * Escape stays "pass" so the global handler closes the topmost overlay.
   */
  function mapAction(ev, ctx) {
    ev = ev || {};
    ctx = ctx || {};
    var key = ev.key || "";
    if (key === "Escape" || key === "Tab") return { action: "pass" };
    if (ctx.field) {
      if (ctx.fieldKind === "search" && ctx.count > 0) {
        if (key === "ArrowDown") return { action: "card", index: 0 };
        if (key === "ArrowUp") return { action: "card", index: ctx.count - 1 };
      }
      return { action: "pass" };
    }
    if (key === "/" || (key === "Slash" && ev.code === "Slash")) return { action: "search" };
    if (ctx.onCard) {
      if (key === "Enter") return { action: "activate" };
      if (key === " " || key === "Spacebar") return { action: "toggle" };
    }
    if (isMapNavKey(key)) {
      var nav = mapNav(key, ctx.onCard ? ctx.index : -1, ctx.count);
      if (nav.empty) return { action: "empty" };
      return { action: "card", index: nav.index };
    }
    return { action: "pass" };
  }

  /** Next Tab index inside a modal; wraps at both ends. -1 when nothing to focus. */
  function tabWrap(shift, index, count) {
    var n = Number(count) || 0;
    var i = Number(index);
    if (n <= 0 || !isFinite(i) || i < 0) return -1;
    if (i >= n) i = n - 1;
    if (shift) return i === 0 ? n - 1 : i - 1;
    return i === n - 1 ? 0 : i + 1;
  }

  /** Overlay stack: remembers the opener of each open overlay (last = topmost). */
  function createOverlayStack() {
    var items = [];
    function indexOf(id) {
      for (var i = items.length - 1; i >= 0; i--) {
        if (items[i].id === id) return i;
      }
      return -1;
    }
    return {
      open: function (id, opener) {
        var i = indexOf(id);
        if (i >= 0) items.splice(i, 1);
        var rec = { id: id, opener: opener || null };
        items.push(rec);
        return rec;
      },
      close: function (id) {
        var i = indexOf(id);
        if (i < 0) return null;
        return items.splice(i, 1)[0];
      },
      top: function () {
        return items.length ? items[items.length - 1] : null;
      },
      topOpen: function (isOpen) {
        for (var i = items.length - 1; i >= 0; i--) {
          if (isOpen(items[i].id)) return items[i];
        }
        return null;
      },
      has: function (id) { return indexOf(id) >= 0; },
      ids: function () { return items.map(function (x) { return x.id; }); },
      clear: function () { items = []; },
    };
  }

  /** Whether an overlay opener can take focus back. */
  function canRestoreFocus(opener, usable) {
    if (!opener || typeof opener.focus !== "function") return false;
    if (usable === false) return false;
    if (opener.disabled === true) return false;
    return true;
  }

  return {
    OVERLAY_ORDER: OVERLAY_ORDER,
    TABS: TABS,
    GRID_KEYS: GRID_KEYS,
    MAP_NAV_KEYS: MAP_NAV_KEYS,
    isFieldTarget: isFieldTarget,
    isMapNavKey: isMapNavKey,
    globalAction: globalAction,
    mapNav: mapNav,
    mapAction: mapAction,
    tabWrap: tabWrap,
    createOverlayStack: createOverlayStack,
    canRestoreFocus: canRestoreFocus,
  };
});
