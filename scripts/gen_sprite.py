#!/usr/bin/env python3
"""Собирает SVG-спрайт для apps/mbscada/ui/index.html из исходников иконок.

Источник: Tabler Icons (outline), версия 3.34.1, MIT — см.
apps/mbscada/ui/icons/LICENSE-TABLER.txt. Файлы лежат в
apps/mbscada/ui/icons/*.svg; скрипт оборачивает каждый в <symbol> с
системным id и заменяет блок между маркерами ICONS:BEGIN / ICONS:END в
index.html.

Зачем скрипт, а не правка руками: иконки — сторонний материал (Tabler),
спрайт — производный артефакт. Обновление набора = скачать новые .svg в
icons/ и перезапустить этот скрипт.

Запуск из корня репо: python3 scripts/gen_sprite.py
"""
from pathlib import Path
import re

REPO = Path(__file__).resolve().parent.parent
ICONS = REPO / "apps/mbscada/ui/icons"
HTML = REPO / "apps/mbscada/ui/index.html"

# tabler file name -> app id (used in <use href="#i-...">)
MAP = {
    "player-play": "i-play",
    "player-stop": "i-stop",
    "table": "i-table",
    "compass": "i-compass",
    "eye": "i-eye",
    "refresh": "i-refresh",
    "plug-connected": "i-plug",
    "folder-open": "i-folder",
    "file-plus": "i-import",
    "folder-plus": "i-import-folder",
    "device-floppy": "i-save",
    "plus": "i-plus",
    "pencil": "i-edit",
    "x": "i-x",
    "alert-triangle": "i-warn",
    "volume": "i-sound",
    "volume-off": "i-mute",
    "rotate": "i-reset",
}

BEGIN = "<!-- ICONS:BEGIN (Tabler outline 3.34.1, MIT — генерируется scripts/gen_sprite.py) -->"
END = "<!-- ICONS:END -->"


def symbol_for(name: str, sid: str) -> str:
    text = (ICONS / f"{name}.svg").read_text(encoding="utf-8")
    m = re.search(r"<svg[^>]*>(.*)</svg>", text, re.S)
    if not m:
        raise SystemExit(f"{name}.svg: не найден корень <svg>")
    inner = m.group(1).strip()
    return f'      <symbol id="{sid}" viewBox="0 0 24 24">\n        {inner}\n      </symbol>'


def main() -> None:
    html = HTML.read_text(encoding="utf-8")
    # <symbol> обязан жить внутри <svg>: вне svg парсер HTML приводит
    # viewBox к viewbox и игнорирует самозакрытые <path/> — иконки ломаются.
    block = (
        BEGIN
        + '\n    <svg xmlns="http://www.w3.org/2000/svg" style="display: none" aria-hidden="true">\n'
        + "\n".join(symbol_for(n, i) for n, i in MAP.items())
        + "\n    </svg>\n    "
        + END
    )
    if BEGIN not in html:
        raise SystemExit("маркеры ICONS:BEGIN/END не найдены в index.html")
    html = re.sub(re.escape(BEGIN) + r".*?" + re.escape(END), block, html, flags=re.S)
    HTML.write_text(html, encoding="utf-8")
    print(f"спрайт обновлён: {len(MAP)} иконок -> {HTML.relative_to(REPO)}")


if __name__ == "__main__":
    main()
