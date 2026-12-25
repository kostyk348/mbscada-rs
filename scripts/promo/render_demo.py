#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Deterministic promo reel renderer for mbSCADA v1.5.2 -> v1.31.0.

Inputs: real UI screenshots captured from the v1.31.0 browser mock (see README
in the workspace). Outputs: MP4 (H.264) + stills; GIF is encoded from the MP4.

Usage:
  python render_demo.py --lang ru --stills
  python render_demo.py --lang ru --render --out-dir out
"""
from __future__ import annotations
import argparse, math, os, subprocess, sys
from functools import lru_cache
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H, FPS = 1280, 720, 20
CARD_X, CARD_Y, CW, CH = 456, 104, 768, 480
LEFT_X, LEFT_W = 56, 368

BG = (10, 14, 20)
CARD_BG = (15, 20, 28)
BORDER = (36, 48, 65)
TEXT = (242, 245, 249)
MUTED = (154, 165, 180)
FAINT = (108, 120, 136)
ACCENT = (78, 161, 255)
OK = (91, 214, 164)
ALARM = (255, 180, 84)
DIM = (28, 38, 52)
DARK_PILL = (20, 28, 40)

FONT_DIR = Path("C:/Windows/Fonts")
FONTS = {
    "reg": FONT_DIR / "segoeui.ttf",
    "semi": FONT_DIR / "seguisb.ttf",
    "bold": FONT_DIR / "segoeuib.ttf",
    "mono": FONT_DIR / "consola.ttf",
    "monob": FONT_DIR / "consolab.ttf",
}


@lru_cache(maxsize=64)
def font(kind: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS[kind]), size)


# --------------------------------------------------------------- timing utils
def clamp(v, a=0.0, b=1.0):
    return max(a, min(b, v))


def ease_out(x: float) -> float:
    x = clamp(x)
    return 1 - (1 - x) ** 3


def ease_in_out(x: float) -> float:
    x = clamp(x)
    return x * x * (3 - 2 * x)


def lerp(a, b, u):
    return a + (b - a) * u


def lerp_rect(a, b, u):
    return tuple(lerp(a[i], b[i], u) for i in range(4))


def smooth_rect(a, b, t, t0, t1, ease=ease_in_out):
    u = ease(clamp((t - t0) / max(t1 - t0, 1e-6)))
    return lerp_rect(a, b, u)


# --------------------------------------------------------------- scene table
# (name, duration seconds)
SCENES = [
    ("hook", 2.6),
    ("tables", 4.2),
    ("map", 4.8),
    ("rules", 5.4),
    ("evidence", 4.6),
    ("keys", 3.4),
    ("end", 3.0),
]
TOTAL = sum(d for _, d in SCENES)
STARTS = {}
_acc = 0.0
for _n, _d in SCENES:
    STARTS[_n] = _acc
    _acc += _d


def scene_at(t: float):
    for name, dur in SCENES:
        st = STARTS[name]
        if st <= t < st + dur or (name == "end" and t >= st):
            return name, t - st, dur
    return "hook", 0.0, SCENES[0][1]


# --------------------------------------------------------------- copy (RU/EN)
COPY = {
    "ru": {
        "hook": {
            "eyebrow": "mbSCADA · v1.5.2 → v1.31.0",
            "title": "32 релиза\nза полтора месяца",
            "sub": "OPC UA · MQTT · .mbmap · mb-mcp · enum-правила · клавиатура и масштаб",
            "chip": "Modbus/SCADA на Rust · один exe",
        },
        "tables": {
            "eyebrow": "01 / 05 · ТАБЛИЦЫ И АВАРИИ",
            "title": "Живые таблицы\nи все аварии сразу",
            "sub": "Панель аварий показывает все сработавшие пороги — по ISA-18.2",
            "chip": "v1.14 · v1.25 · v1.26",
        },
        "map": {
            "eyebrow": "02 / 05 · КАРТА РЕГИСТРОВ",
            "title": "Паспорт устройства\nи описания регистров",
            "sub": "Импорт .mbmap v2: описания, части, enum’ы, пропущенные регистры",
            "chip": "v1.15 · v1.18 · v1.28",
        },
        "rules": {
            "eyebrow": "03 / 05 · ПРАВИЛА ИЗ КАРТЫ",
            "title": "Enum-подписи —\nпрямо в правилах",
            "sub": "Выбираешь «Работа (2)» вместо числа; одна кнопка — ветки на все значения",
            "chip": "v1.31",
        },
        "evidence": {
            "eyebrow": "04 / 05 · УЛИКИ ДЛЯ AI-АГЕНТОВ",
            "title": "Пакет улик\nи MCP-сервер",
            "sub": "mbscada.evidence/v1 → 5 read-only инструментов mb-mcp; без сети и записи",
            "chip": "v1.27",
        },
        "keys": {
            "eyebrow": "05 / 05 · КЛАВИАТУРА И МАСШТАБ",
            "title": "Всё управляется\nс клавиатуры",
            "sub": "F1 — все сочетания по контекстам; масштаб 80–200 % и панели — Alt+L/R",
            "chip": "v1.29 · v1.30",
        },
        "end": {
            "tagline": "Modbus/SCADA на Rust · один exe · clean-room",
            "url": "github.com/kostyk348/mbscada-rs",
            "stats": "v1.31.0 · 8 крейтов · 225 Rust + 100 UI тестов",
            "chips": ["Windows", "Linux", "macOS", "MITPA-1.3"],
        },
        "rule_msg": "ветки по значениям карты: добавлено 3 · уже есть ветки для значений: 1",
        "rules_head": "ВЕТКИ ПО ВСЕМ ЗНАЧЕНИЯМ КАРТЫ",
        "rules_head_a": "ENUM В ФОРМЕ ПРАВИЛА",
        "rule_callouts": [("Регистр", "Режим контура"), ("Подпись значения", "Работа (2)"), ("Значения карты", "4 значения")],
        "branches": ["= Работа (2)", "= Отключён (0)", "= Авария (1)", "= Ручной (3)"],
        "branch_swatches": ["#16a34a", "#16a34a", "#16a34a", "#16a34a"],
        "key_chips": ["F1 / ?", "Ctrl + 1…5", "Alt + L / R", "Ctrl + = / − / 0"],
        "term_title": "mb-mcp · stdio · read-only",
        "term_lines": [
            "$ mb-mcp --state ev.json",
            "tools/list",
            "  → modbus_devices",
            "  → modbus_snapshot",
            "  → modbus_alarms",
            "  → modbus_exchange_log",
            "  → modbus_comm_stats",
            "devices: 5 ok, 6 ok",
            "         7 silent, 8 exception",
            "alarms:  1 · hihi · OVERHEAT",
        ],
        "kicker": "mbSCADA",
        "version": "v1.31.0",
    },
    "en": {
        "hook": {
            "eyebrow": "mbSCADA · v1.5.2 → v1.31.0",
            "title": "32 releases\nin six weeks",
            "sub": "OPC UA · MQTT · .mbmap · mb-mcp · enum rules · keyboard & scale",
            "chip": "Modbus/SCADA in Rust · one exe",
        },
        "tables": {
            "eyebrow": "01 / 05 · TABLES & ALARMS",
            "title": "Live tables\nand every alarm at once",
            "sub": "The alarm panel shows every active level — ISA-18.2 ergonomics",
            "chip": "v1.14 · v1.25 · v1.26",
        },
        "map": {
            "eyebrow": "02 / 05 · REGISTER MAP",
            "title": "Device passport\nand register docs",
            "sub": ".mbmap v2 import: descriptions, parts, enums, skipped registers",
            "chip": "v1.15 · v1.18 · v1.28",
        },
        "rules": {
            "eyebrow": "03 / 05 · RULES FROM THE MAP",
            "title": "Enum labels\nstraight in the rules",
            "sub": "Pick “Running (2)” instead of a number; one click branches every value",
            "chip": "v1.31",
        },
        "evidence": {
            "eyebrow": "04 / 05 · EVIDENCE FOR AI AGENTS",
            "title": "Evidence pack\nand MCP server",
            "sub": "mbscada.evidence/v1 → 5 read-only tools in mb-mcp; no network, no writes",
            "chip": "v1.27",
        },
        "keys": {
            "eyebrow": "05 / 05 · KEYBOARD & SCALE",
            "title": "Everything from\nthe keyboard",
            "sub": "F1 lists shortcuts by context; 80–200% scale and panels — Alt+L/R",
            "chip": "v1.29 · v1.30",
        },
        "end": {
            "tagline": "Modbus/SCADA in Rust · one exe · clean-room",
            "url": "github.com/kostyk348/mbscada-rs",
            "stats": "v1.31.0 · 8 crates · 225 Rust + 100 UI tests",
            "chips": ["Windows", "Linux", "macOS", "MITPA-1.3"],
        },
        "rule_msg": "enum branches added: 3 · already have branches: 1",
        "rules_head": "BRANCHES FOR EVERY MAP VALUE",
        "rules_head_a": "ENUM IN THE RULE FORM",
        "rule_callouts": [("Register", "Loop mode"), ("Value label", "Running (2)"), ("Map values", "4 values")],
        "branches": ["= Running (2)", "= Off (0)", "= Fault (1)", "= Manual (3)"],
        "branch_swatches": ["#16a34a", "#16a34a", "#16a34a", "#16a34a"],
        "key_chips": ["F1 / ?", "Ctrl + 1…5", "Alt + L / R", "Ctrl + = / − / 0"],
        "term_title": "mb-mcp · stdio · read-only",
        "term_lines": [
            "$ mb-mcp --state ev.json",
            "tools/list",
            "  → modbus_devices",
            "  → modbus_snapshot",
            "  → modbus_alarms",
            "  → modbus_exchange_log",
            "  → modbus_comm_stats",
            "devices: 5 ok, 6 ok",
            "         7 silent, 8 exception",
            "alarms:  1 · hihi · OVERHEAT",
        ],
        "kicker": "mbSCADA",
        "version": "v1.31.0",
    },
}


# --------------------------------------------------------------- drawing utils
def wrap_px(draw, text, fnt, max_w):
    out = []
    for paragraph in text.split("\n"):
        words = paragraph.split(" ")
        line = ""
        for w in words:
            cand = (line + " " + w).strip() if line else w
            if draw.textlength(cand, font=fnt) <= max_w or not line:
                line = cand
            else:
                out.append(line)
                line = w
        out.append(line)
    return out


def draw_par(draw, x, y, text, fnt, fill, max_w, line_h, max_lines=5):
    lines = wrap_px(draw, text, fnt, max_w)[:max_lines]
    for i, ln in enumerate(lines):
        draw.text((x, y + i * line_h), ln, font=fnt, fill=fill)
    return y + len(lines) * line_h


def draw_tracked(draw, x, y, text, fnt, fill, tracking=1.5):
    cx = x
    for ch in text:
        draw.text((cx, y), ch, font=fnt, fill=fill)
        cx += draw.textlength(ch, font=fnt) + tracking
    return cx


def rounded_mask(w, h, r):
    m = Image.new("L", (w, h), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, w - 1, h - 1), radius=r, fill=255)
    return m


def crop_view(src: Image.Image, crop, out_size, radius=0):
    x, y, w, h = crop
    sw, sh = src.size
    # clamp to source bounds (preserve aspect by shrinking w/h if needed)
    if w > sw:
        h *= sw / w
        w = sw
    if h > sh:
        w *= sh / h
        h = sh
    x = clamp(x, 0, max(0, sw - w))
    y = clamp(y, 0, max(0, sh - h))
    box = (int(round(x)), int(round(y)), int(round(x + w)), int(round(y + h)))
    out = src.crop(box).resize(out_size, Image.Resampling.LANCZOS)
    if radius:
        m = rounded_mask(out_size[0], out_size[1], radius)
        bg = Image.new("RGB", out_size, CARD_BG)
        bg.paste(out, (0, 0), m)
        return bg
    return out


def paste_card(canvas: Image.Image, card: Image.Image):
    mask = rounded_mask(CW, CH, 16)
    # soft shadow (flat offset is cheaper for GIF than blur)
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(sh).rounded_rectangle((CARD_X + 2, CARD_Y + 8, CARD_X + CW + 2, CARD_Y + CH + 8), radius=18, fill=(0, 0, 0, 110))
    canvas.alpha_composite(sh)
    canvas.paste(card, (CARD_X, CARD_Y), mask)
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle((CARD_X, CARD_Y, CARD_X + CW - 1, CARD_Y + CH - 1), radius=16, outline=BORDER, width=1)


def draw_cursor(ov: ImageDraw.ImageDraw, x, y, scale=1.0, click=0.0):
    s = 1.0 * scale
    pts = [(0, 0), (0, 23), (6, 17.5), (10.5, 27.5), (15, 25.5), (10.5, 16), (18.5, 16)]
    pts = [(x + px * s, y + py * s) for px, py in pts]
    # shadow
    sh = [(px + 2, py + 3) for px, py in pts]
    ov.polygon(sh, fill=(0, 0, 0, 120))
    ov.polygon(pts, fill=(250, 252, 255, 255))
    ov.line(pts + [pts[0]], fill=(10, 14, 20, 255), width=3, joint="curve")
    if 0 <= click <= 1:
        r = 6 + 30 * click
        a = int(170 * (1 - click))
        ov.ellipse((x - r, y - r, x + r, y + r), outline=(78, 161, 255, a), width=3)


def draw_highlight(ov: ImageDraw.ImageDraw, rect, pulse=0.5, label=None, color=ACCENT):
    x1, y1, x2, y2 = rect
    a = int(90 + 80 * pulse)
    ov.rounded_rectangle((x1, y1, x2, y2), radius=10, outline=(color[0], color[1], color[2], a), width=2)


def card_rect_to_screen(r):
    x1, y1, x2, y2 = r
    return (CARD_X + x1, CARD_Y + y1, CARD_X + x2, CARD_Y + y2)


def src_rect_to_card(r, crop):
    # map a source rect into card coords for a given crop
    cx, cy, cw, ch = crop
    x1, y1, x2, y2 = r
    sx = CW / cw
    sy = CH / ch
    return ((x1 - cx) * sx, (y1 - cy) * sy, (x2 - cx) * sx, (y2 - cy) * sy)


# --------------------------------------------------------------- card builders
def make_card(lang, name, lt, dur, imgs):
    """Build the 768x480 UI card for a feature scene at local time lt."""
    C = COPY[lang]
    card = Image.new("RGB", (CW, CH), CARD_BG)

    if name == "hook":
        u = ease_in_out(clamp(lt / dur))
        crop = lerp_rect((220, 0, 1280, 800), (244, 10, 1232, 770), u)
        return crop_view(imgs["tables"], crop, (CW, CH))

    if name == "tables":
        # wide view -> push into the right-hand alarms/diagnostics pane
        u = ease_in_out(clamp((lt - 0.15) / 1.35))
        crop = lerp_rect((240, 40, 1200, 750), (800, 60, 640, 400), u)
        return crop_view(imgs["tables"], crop, (CW, CH))

    if name == "map":
        u = ease_in_out(clamp((lt - 0.20) / 1.55))
        crop = lerp_rect((270, 0, 900, 562.5), (300, 310, 840, 525), u)
        base = crop_view(imgs["map"], crop, (CW, CH))
        # soft highlight around the enum/register card after push-in
        if lt > 1.35:
            ov = Image.new("RGBA", (CW, CH), (0, 0, 0, 0))
            ovd = ImageDraw.Draw(ov)
            # card source rect approx (315..1127, 476..668) -> use only enum/card region
            box = src_rect_to_card((318, 470, 1124, 672), crop)
            pulse = 0.5 + 0.5 * math.sin((lt - 1.35) * 4.2)
            draw_highlight(ovd, box, pulse)
            base = Image.alpha_composite(base.convert("RGBA"), ov).convert("RGB")
        return base

    if name == "rules":
        click_t = 2.15
        # A: real rule form (left panel only, no scrollbar/table noise)
        ca = Image.new("RGB", (CW, CH), (13, 18, 26))
        form_crop = (0, 172, 448, 538)
        ca.paste(crop_view(imgs["rules_single"], form_crop, (400, CH)), (0, 0))
        da = ImageDraw.Draw(ca)
        da.rectangle((400, 0, 402, CH), fill=(30, 42, 58))
        callouts = C["rule_callouts"]
        da.text((424, 42), C["rules_head_a"], font=font("monob", 13), fill=ACCENT)
        cy = 86
        for lab, val in callouts:
            da.rounded_rectangle((422, cy, CW - 18, cy + 84), radius=10, fill=(19, 27, 39), outline=(35, 50, 70), width=1)
            da.text((438, cy + 14), lab, font=font("mono", 13), fill=MUTED)
            da.text((438, cy + 42), val, font=font("semi", 22), fill=TEXT)
            cy += 102
        # highlight the batch button in A
        if lt < click_t:
            ov = Image.new("RGBA", (CW, CH), (0, 0, 0, 0))
            ovd = ImageDraw.Draw(ov)
            sc = 400 / 448
            br = ((232 * sc - 4, (546 - 172) / 538 * CH - 4,
                   450 * sc + 4, (578 - 172) / 538 * CH + 4))
            pulse = 0.5 + 0.5 * math.sin(max(0.0, lt - 0.5) * 4.0)
            draw_highlight(ovd, br, pulse)
            ca = Image.alpha_composite(ca.convert("RGBA"), ov).convert("RGB")
            return ca
        # B: batch result — enlarged real rule list + branch chips
        cb = Image.new("RGB", (CW, CH), (13, 18, 26))
        # rule list crop: source (0,42,470,215) -> width 768, scale 1.634, h=283
        lst = crop_view(imgs["rules_batch"], (0, 42, 470, 178), (CW, 291))
        cb.paste(lst, (0, 0))
        # separator accent
        d = ImageDraw.Draw(cb)
        d.rectangle((0, 291, CW, 294), fill=ACCENT)
        d.text((18, 306), C["rules_head"], font=font("monob", 14), fill=ACCENT)
        # four branch pills 2x2
        pills = C["branches"]
        sw = C["branch_swatches"]
        pw, ph = 358, 46
        for i, txt in enumerate(pills):
            col = i % 2
            row = i // 2
            px = 18 + col * (pw + 14)
            py = 334 + row * (ph + 12)
            d.rounded_rectangle((px, py, px + pw, py + ph), radius=9, fill=(22, 31, 44), outline=(38, 54, 74), width=1)
            d.rounded_rectangle((px + 12, py + 13, px + 32, py + 33), radius=5, fill=sw[i])
            d.text((px + 44, py + 10), txt, font=font("semi", 21), fill=TEXT)
        d.text((18, 452), C["rule_msg"], font=font("mono", 15), fill=(184, 196, 214))
        # fade from A to B
        if lt < click_t + 0.28:
            u = ease_out(clamp((lt - click_t) / 0.28))
            return Image.blend(ca, cb, u)
        return cb

    if name == "evidence":
        # left: real right-panel crop (diagnostics incl. Export evidence button)
        left = crop_view(imgs["evidence"], (1145, 295, 295, 354), (400, CH))
        card.paste(left, (0, 0))
        d = ImageDraw.Draw(card)
        # divider
        d.rectangle((400, 0, 402, CH), fill=(30, 42, 58))
        # right: terminal-like MCP card (honest text from docs)
        tx, ty = 422, 38
        d.rounded_rectangle((tx, ty, CW - 22, CH - 38), radius=12, fill=(8, 12, 18), outline=(32, 47, 66), width=1)
        d.text((tx + 18, ty + 14), C["term_title"], font=font("monob", 13), fill=ACCENT)
        d.line((tx + 18, ty + 38, CW - 40, ty + 38), fill=(26, 38, 54), width=1)
        y = ty + 52
        for i, ln in enumerate(C["term_lines"]):
            col = ACCENT if i == 0 else (TEXT if i in (1, 7, 8, 9) else (184, 196, 214))
            if i in (7, 8):
                col = OK
            if i == 9:
                col = ALARM
            if ln.startswith("$"):
                col = ACCENT
            d.text((tx + 18, y), ln, font=font("mono", 16), fill=col)
            y += 25
        # highlight the export button while it's clicked (first half)
        if lt < 1.25:
            ov = Image.new("RGBA", (CW, CH), (0, 0, 0, 0))
            ovd = ImageDraw.Draw(ov)
            # button in left crop: source (1162..1277, 322..341) -> card coords
            bx1 = (1162 - 1145) / 295 * 400
            bx2 = (1277 - 1145) / 295 * 400
            by1 = (322 - 295) / 354 * CH
            by2 = (341 - 295) / 354 * CH
            pulse = 0.5 + 0.5 * math.sin(lt * 5.0)
            draw_highlight(ovd, (bx1 - 4, by1 - 4, bx2 + 4, by2 + 4), pulse)
            card = Image.alpha_composite(card.convert("RGBA"), ov).convert("RGB")
        return card

    if name == "keys":
        # crop top of help modal: source (450..1010, 92..442) = 560x350 (1.6)
        top = crop_view(imgs["help"], (450, 92, 560, 350), (CW, CH))
        card.paste(top, (0, 0))
        # key-cap strip over the lower part
        strip = Image.new("RGBA", (CW, 52), (0, 0, 0, 0))
        sd = ImageDraw.Draw(strip)
        sd.rounded_rectangle((0, 0, CW, 52), radius=0, fill=(8, 12, 18, 242))
        sd.line((0, 0, CW, 0), fill=(38, 54, 74, 255), width=1)
        x = 14
        active = int(clamp(lt / 0.9) * 3.99)
        for i, k in enumerate(C["key_chips"]):
            f = font("monob", 14)
            tw = sd.textlength(k, font=f)
            wdt = tw + 22
            col = (22, 33, 48) if i != active else (32, 70, 112)
            sd.rounded_rectangle((x, 10, x + wdt, 42), radius=8, fill=col, outline=(64, 92, 126, 255) if i == active else (38, 54, 74, 255), width=1)
            sd.text((x + 11, 17), k, font=f, fill=TEXT if i != active else (255, 255, 255))
            x += wdt + 8
        card_rgba = card.convert("RGBA")
        card_rgba.alpha_composite(strip, (0, CH - 52))
        return card_rgba.convert("RGB")

    return card


# --------------------------------------------------------------- frame render
def render_frame(lang: str, t: float, imgs):
    C = COPY[lang]
    name, lt, dur = scene_at(t)
    frame = Image.new("RGBA", (W, H), BG + (255,))

    # subtle brand chrome: top hairline accent
    d = ImageDraw.Draw(frame)
    d.rectangle((0, 0, W, 3), fill=(22, 34, 50))

    if name == "end":
        # end card: centered wordmark, URL, chips
        cd = C["end"]
        appear = ease_out(clamp(lt / 0.45))
        rise = int((1 - appear) * 14)
        f_big = font("semi", 86)
        tw = d.textlength("mbSCADA", font=f_big)
        d.text(((W - tw) / 2, 170 + rise), "mbSCADA", font=f_big, fill=TEXT)
        # accent line
        d.rounded_rectangle((W / 2 - 42, 292 + rise, W / 2 + 42, 296 + rise), radius=2, fill=ACCENT)
        tag = cd["tagline"]
        ft = font("reg", 26)
        d.text(((W - d.textlength(tag, font=ft)) / 2, 318 + rise), tag, font=ft, fill=MUTED)
        url = cd["url"]
        fu = font("monob", 27)
        d.text(((W - d.textlength(url, font=fu)) / 2, 396 + rise), url, font=fu, fill=ACCENT)
        stats = cd["stats"]
        fs = font("mono", 17)
        d.text(((W - d.textlength(stats, font=fs)) / 2, 452 + rise), stats, font=fs, fill=FAINT)
        # chips
        chip_f = font("mono", 15)
        ws = [d.textlength(ch, font=chip_f) + 28 for ch in cd["chips"]]
        gap = 12
        total = sum(ws) + gap * (len(ws) - 1)
        x = (W - total) / 2
        for ch, wdt in zip(cd["chips"], ws):
            d.rounded_rectangle((x, 516 + rise, x + wdt, 552 + rise), radius=18, fill=DARK_PILL, outline=BORDER, width=1)
            d.text((x + 14, 524 + rise), ch, font=chip_f, fill=MUTED)
            x += wdt + gap
        # small footer
        d.text((W / 2 - d.textlength("mbSCADA · 1.31.0", font=font("mono", 13)) / 2, 676), "mbSCADA · 1.31.0", font=font("mono", 13), fill=(60, 74, 92))
        return frame.convert("RGB")

    # left text block (fade/slide in over 0.32 s)
    a = ease_out(clamp(lt / 0.34))
    rise = int((1 - a) * 12)
    tx = LEFT_X
    ty = 126 + rise
    dead = None
    # the animated card first (so we can mask text if needed)
    card = make_card(lang, name, lt, dur, imgs)
    paste_card(frame, card)
    d = ImageDraw.Draw(frame)

    # ==== left text ====
    if name in C:
        cps = C[name]
        eyebrow = cps["eyebrow"]
        draw_tracked(d, tx, ty, eyebrow, font("monob", 14), ACCENT, tracking=1.2)
        ty += 38
        lines = cps["title"].split("\n")
        title_f = font("semi", 40)
        for _sz in range(40, 27, -1):
            _f = font("semi", _sz)
            if max(d.textlength(ln, font=_f) for ln in lines) <= LEFT_W:
                title_f = _f
                break
        for ln in lines:
            d.text((tx, ty), ln, font=title_f, fill=TEXT)
            ty += 46
        ty += 16
        sub_f = font("reg", 22)
        ty = draw_par(d, tx, ty, cps["sub"], sub_f, (208, 216, 228), LEFT_W, 29, max_lines=5)
        ty += 18
        chip = cps["chip"]
        chip_f = font("mono", 14)
        cw_ = d.textlength(chip, font=chip_f) + 24
        d.rounded_rectangle((tx, ty, tx + cw_, ty + 30), radius=15, fill=(16, 24, 36), outline=(32, 49, 70), width=1)
        d.text((tx + 12, ty + 6), chip, font=chip_f, fill=(180, 208, 240))

    # ==== progress row (feature scenes) ====
    if name not in ("end",) and name in C:
        feat_order = ["tables", "map", "rules", "evidence", "keys"]
        idx = feat_order.index(name) if name != "hook" else -1
        seg_gap = 8
        total_w = W - 2 * 56
        seg_w = (total_w - seg_gap * 4) / 5
        py = 664
        for i in range(5):
            x0 = 56 + i * (seg_w + seg_gap)
            col = ACCENT if i == idx else ((44, 92, 138) if i < idx else (24, 34, 48)) if idx >= 0 else (24, 34, 48)
            d.rounded_rectangle((x0, py, x0 + seg_w, py + 5), radius=2.5, fill=col)
        lab = f"mbSCADA · 1.31.0"
        d.text((W - 56 - d.textlength(lab, font=font("mono", 12)), py + 15), lab, font=font("mono", 12), fill=(60, 74, 92))
        # scene counter
        if idx >= 0:
            cnt = f"{idx + 1:02d} / 05"
            d.text((56, py + 15), cnt, font=font("mono", 12), fill=(84, 100, 122))

    # ==== overlays: highlights, key pulses, cursor, ripples ====
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ovd = ImageDraw.Draw(ov)
    cursor = None
    click_u = None
    if name == "tables":
        # camera push-in only; no overlay over the UI text
        pass
    elif name == "map":
        # cursor glides to search/result card after zoom settles
        u = ease_in_out(clamp((lt - 1.30) / 1.05))
        cx = lerp(CARD_X + CW * 0.20, CARD_X + CW * 0.30, u)
        cy = lerp(CARD_Y + CH * 0.86, CARD_Y + CH * 0.42, u)
        click_u = clamp((lt - 2.42) / 0.35) if lt >= 2.42 else None
        cursor = (cx, cy)
        if lt > 2.9:
            # pulse around enum lines inside card (approx card coords)
            p = 0.5 + 0.5 * math.sin((lt - 2.9) * 4.0)
            br = card_rect_to_screen((150, 292, 540, 388))
            draw_highlight(ovd, br, p)
    elif name == "rules":
        # cursor to the batch button in subview A; click triggers switch
        if lt < 2.15:
            u = ease_in_out(clamp((lt - 0.70) / 0.85))
            cx = lerp(CARD_X + CW * 0.10, CARD_X + 297, u)
            cy = lerp(CARD_Y + CH * 0.86, CARD_Y + 342, u)
            click_u = clamp((lt - 2.05) / 0.30) if lt >= 2.05 else None
            cursor = (cx, cy)
        else:
            # after switch: highlight the new branches area
            p = 0.5 + 0.5 * math.sin((lt - 2.45) * 4.0)
            br = card_rect_to_screen((8, 88, 748, 282))
            draw_highlight(ovd, br, p)
            if lt < 2.75:
                u = ease_in_out(clamp((lt - 2.45) / 0.55))
                cx = lerp(CARD_X + CW * 0.38, CARD_X + CW * 0.62, u)
                cy = lerp(CARD_Y + CH * 0.70, CARD_Y + CH * 0.84, u)
                cursor = (cx, cy)
    elif name == "evidence":
        # cursor clicks Export evidence, then terminal card is already fading in
        u = ease_in_out(clamp((lt - 0.28) / 0.65))
        cx = lerp(CARD_X + CW * 0.62, CARD_X + 102, u)
        cy = lerp(CARD_Y + CH * 0.86, CARD_Y + 49, u)
        click_u = clamp((lt - 0.98) / 0.32) if lt >= 0.98 else None
        cursor = (cx, cy) if lt < 1.22 else None
    elif name == "keys":
        # no cursor; key chips already animate in render_card-like strip; add press ripple
        pass

    if cursor and 0.0 <= lt < dur - 0.05:
        # hide cursor near scene boundary for a cleaner cut
        fade = clamp((dur - lt) / 0.22)
        if fade > 0.05:
            draw_cursor(ovd, cursor[0], cursor[1], 1.0, click_u if click_u is not None else -1)
    frame = Image.alpha_composite(frame, ov).convert("RGB")
    return frame


# --------------------------------------------------------------- IO / main
def load_imgs(lang, frames: Path):
    names = {
        "tables": f"raw_{lang}_tables.png",
        "map": f"raw_{lang}_map_mode.png",
        "rules_single": f"raw_{lang}_rules_single.png",
        "rules_batch": f"raw_{lang}_rules_batch.png",
        "evidence": f"raw_{lang}_evidence.png",
        "help": f"raw_{lang}_help.png",
    }
    out = {}
    for k, fn in names.items():
        p = frames / fn
        if not p.exists():
            raise SystemExit(f"missing screenshot: {p}")
        out[k] = Image.open(p).convert("RGB")
    return out


def still_times():
    return [0.6, 1.8, 4.6, 8.8, 10.2, 12.8, 14.9, 19.2, 22.9, 26.5]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lang", choices=["ru", "en"], required=True)
    ap.add_argument("--frames-dir", default="frames")
    ap.add_argument("--out-dir", default="out")
    ap.add_argument("--stills", action="store_true")
    ap.add_argument("--render", action="store_true")
    ap.add_argument("--times", default="")
    args = ap.parse_args()
    frames = Path(args.frames_dir).resolve()
    out = Path(args.out_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    imgs = load_imgs(args.lang, frames)
    times = [float(x) for x in args.times.split(",")] if args.times else still_times()

    if args.stills or not args.render:
        for tt in times:
            im = render_frame(args.lang, tt, imgs)
            p = out / f"still_{args.lang}_{tt:.2f}.png"
            im.save(p)
            print(p)
    if args.render:
        mp4 = out / f"mbscada_v131_{args.lang}.mp4"
        n = int(round(TOTAL * FPS))
        cmd = [
            "ffmpeg", "-y", "-v", "error",
            "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
            "-c:v", "libx264", "-preset", "slow", "-crf", "20", "-pix_fmt", "yuv420p",
            "-movflags", "+faststart", str(mp4),
        ]
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
        key_times = {round(x * FPS): x for x in times}
        for f in range(n):
            t = f / FPS
            im = render_frame(args.lang, t, imgs)
            proc.stdin.write(im.tobytes())
            if f in key_times:
                im.save(out / f"still_{args.lang}_{key_times[f]:.2f}.png")
        proc.stdin.close()
        proc.wait()
        print("mp4:", mp4, "frames:", n, "duration:", TOTAL)
        for tt in times:
            print("still:", out / f"still_{args.lang}_{tt:.2f}.png")


if __name__ == "__main__":
    main()
