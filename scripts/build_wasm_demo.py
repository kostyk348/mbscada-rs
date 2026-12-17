"""Собрать самодостаточную демо-страницу mbSCADA WASM: шаблон
apps/mb-wasm-demo/index.html + glue crates/mb-wasm/pkg/mb_wasm.js
+ base64 crates/mb-wasm/pkg/mb_wasm_bg.wasm в один HTML.

Пути вычисляются от корня репозитория (родителя этого скрипта), выход
задаётся --out (по умолчанию apps/mb-wasm-demo/mbSCADA-wasm-demo.html).
Используется и в release.yml (артефакт *_wasm.zip), и локально.
"""
import argparse
import base64
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
TEMPLATE = ROOT / "apps/mb-wasm-demo/index.html"
PKG = ROOT / "crates/mb-wasm/pkg"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(ROOT / "apps/mb-wasm-demo/mbSCADA-wasm-demo.html"))
    args = ap.parse_args()

    glue = (PKG / "mb_wasm.js").read_text(encoding="utf-8")
    wasm = (PKG / "mb_wasm_bg.wasm").read_bytes()
    b64 = base64.b64encode(wasm).decode("ascii")

    html = TEMPLATE.read_text(encoding="utf-8")
    assert "/*__GLUE__*/" in html and '"__WASM_B64__"' in html, "плейсхолдеры шаблона не найдены"
    html = html.replace("/*__GLUE__*/", glue)
    html = html.replace("__WASM_B64__", b64)

    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(html, encoding="utf-8")
    assert base64.b64decode(b64) == wasm, "base64 не совпадает с wasm"
    print(f"OK: {out} ({out.stat().st_size // 1024} KB, wasm {len(wasm) // 1024} KB)")


if __name__ == "__main__":
    main()
