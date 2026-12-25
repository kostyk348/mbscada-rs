// mbSCADA: pure helpers for UI scale and resizable/collapsible side panels.
// No DOM, no Tauri: testable with node --test (ui-shell.test.cjs); in the
// browser exposed as window.UiShell, loaded before main.js.
"use strict";

(function (root, factory) {
  var api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  if (root) root.UiShell = api;
})(typeof window !== "undefined" ? window
  : (typeof globalThis !== "undefined" ? globalThis : this), function () {
  var SCALES = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
  var MIN_SCALE = 0.8;
  var MAX_SCALE = 2.0;
  var DEFAULT_LEFT = 320;
  var DEFAULT_RIGHT = 292;
  var MIN_PANEL = 220;
  var MAX_PANEL = 460;
  // How much room the center content always keeps when both panels are open.
  var MIN_CENTER = 420;
  // Keyboard resize steps for the splitters (arrows; Shift = large step).
  var SPLIT_STEP = 16;
  var SPLIT_STEP_LARGE = 64;

  function clampScale(v) {
    var n = Number(v);
    if (!isFinite(n) || n <= 0) return 1.0;
    if (n < MIN_SCALE) return MIN_SCALE;
    if (n > MAX_SCALE) return MAX_SCALE;
    // snap to 1% so stored values never accumulate floating-point noise
    return Math.round(n * 100) / 100;
  }

  // Next/previous preset from the current (possibly off-grid) scale.
  function stepScale(cur, dir) {
    var c = clampScale(cur);
    var d = Number(dir) < 0 ? -1 : 1;
    if (d > 0) {
      for (var i = 0; i < SCALES.length; i++) {
        if (SCALES[i] > c + 0.0001) return SCALES[i];
      }
      return MAX_SCALE;
    }
    for (var j = SCALES.length - 1; j >= 0; j--) {
      if (SCALES[j] < c - 0.0001) return SCALES[j];
    }
    return MIN_SCALE;
  }

  function scaleLabel(s) {
    return Math.round(clampScale(s) * 100) + "%";
  }

  function parseScale(v, fallback) {
    if (v == null || v === "") return fallback == null ? 1.0 : clampScale(fallback);
    var n = Number(String(v).replace("%", ""));
    if (!isFinite(n)) return fallback == null ? 1.0 : clampScale(fallback);
    if (n > 10) n = n / 100; // "125" -> 1.25
    return clampScale(n);
  }

  // Widest a panel may get while the opposite panel and the center keep room.
  function panelMaxWidth(side, viewportW) {
    var vw = Number(viewportW);
    if (!isFinite(vw) || vw <= 0) vw = 1360;
    var other = side === "left" ? DEFAULT_RIGHT : DEFAULT_LEFT;
    var maxByCenter = vw - other - MIN_CENTER;
    return Math.min(MAX_PANEL, Math.max(MIN_PANEL, maxByCenter));
  }

  // Clamp a panel width so the opposite panel + the center table keep room.
  function clampPanelWidth(side, width, viewportW) {
    var hi = panelMaxWidth(side, viewportW);
    var w = Number(width);
    if (!isFinite(w)) w = side === "left" ? DEFAULT_LEFT : DEFAULT_RIGHT;
    if (w < MIN_PANEL) w = MIN_PANEL;
    if (w > hi) w = hi;
    return Math.round(w);
  }

  function splitterRange(side, viewportW) {
    return {
      min: MIN_PANEL,
      max: panelMaxWidth(side, viewportW),
      def: side === "left" ? DEFAULT_LEFT : DEFAULT_RIGHT,
    };
  }

  /**
   * Keyboard action for a panel splitter.
   * Left/Right resize by SPLIT_STEP (Shift = SPLIT_STEP_LARGE), Home resets to
   * the default width, End jumps to the maximum allowed width. Returns
   * { handled, width, persist, reset }; width is always clamped to the viewport.
   */
  function splitterKey(side, key, cur, opts) {
    opts = opts || {};
    var vw = opts.viewportW == null ? 1360 : opts.viewportW;
    var w = Number(cur);
    if (!isFinite(w) || w <= 0) w = side === "left" ? DEFAULT_LEFT : DEFAULT_RIGHT;
    var sign;
    if (key === "ArrowLeft" || key === "ArrowRight") {
      // Left panel: → widens, ← narrows. Right panel: ← widens, → narrows.
      sign = (side === "left" ? 1 : -1) * (key === "ArrowRight" ? 1 : -1);
      var step = opts.shift ? SPLIT_STEP_LARGE : SPLIT_STEP;
      return { handled: true, width: clampPanelWidth(side, w + sign * step, vw), persist: true, reset: false };
    }
    if (key === "Home") {
      return {
        handled: true,
        width: clampPanelWidth(side, side === "left" ? DEFAULT_LEFT : DEFAULT_RIGHT, vw),
        persist: true,
        reset: true,
      };
    }
    if (key === "End") {
      return { handled: true, width: panelMaxWidth(side, vw), persist: true, reset: false };
    }
    return { handled: false, width: Math.round(w), persist: false, reset: false };
  }

  function parsePanelWidth(side, raw, viewportW) {
    var n = Number(String(raw == null ? "" : raw).replace(/px$/, ""));
    if (!isFinite(n) || n <= 0) n = side === "left" ? DEFAULT_LEFT : DEFAULT_RIGHT;
    return clampPanelWidth(side, n, viewportW);
  }

  function isNarrow(viewportW) {
    var vw = Number(viewportW);
    return isFinite(vw) && vw > 0 && vw < 980;
  }

  return {
    SCALES: SCALES,
    MIN_SCALE: MIN_SCALE,
    MAX_SCALE: MAX_SCALE,
    DEFAULT_LEFT: DEFAULT_LEFT,
    DEFAULT_RIGHT: DEFAULT_RIGHT,
    MIN_PANEL: MIN_PANEL,
    MAX_PANEL: MAX_PANEL,
    MIN_CENTER: MIN_CENTER,
    SPLIT_STEP: SPLIT_STEP,
    SPLIT_STEP_LARGE: SPLIT_STEP_LARGE,
    clampScale: clampScale,
    stepScale: stepScale,
    scaleLabel: scaleLabel,
    parseScale: parseScale,
    panelMaxWidth: panelMaxWidth,
    clampPanelWidth: clampPanelWidth,
    splitterRange: splitterRange,
    splitterKey: splitterKey,
    parsePanelWidth: parsePanelWidth,
    isNarrow: isNarrow,
  };
});
