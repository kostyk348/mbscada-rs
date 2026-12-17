"""Миграция i18n.js → Project Fluent (одноразовый инструмент).

Читает словари ru/en/es/pt из apps/mbscada/ui/i18n.js и создаёт
apps/mbscada/ui/locales/{ru,en,es,pt}.ftl — источник для рантайма
FluentBundle (ui/vendor/fluent-bundle.js). После прогона .ftl становятся
каноническим источником строк, inline-словари из i18n.js удаляются.

Правила конверсии:
- id: snake_case → kebab-case (poll_up → poll-up);
- {x} с известными ключами → плейсхолдеры { $x }; $N → { $N };
- пример синтаксиса p{poll}:{addr} — литерал, скобки экранируются;
- остальные литеральные скобки ({}, {T2 jacket}) экранируются {'{'} / {'}'};
- значения с ведущими/хвостовыми пробелами или начинающиеся с «-»/«[»
  берутся в кавычки (FTL-литерал сохраняет пробелы);
- \\n внутри значения → многострочное FTL-сообщение с отступом.
"""
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = ROOT / "apps/mbscada/ui/i18n.js"
OUT = ROOT / "apps/mbscada/ui/locales"
LOCALES = ["ru", "en", "es", "pt"]
KNOWN = {"N", "v", "e", "s", "n", "m", "ok", "bad", "p", "path", "cur", "addr", "func", "name"}

src = SRC.read_text(encoding="utf-8")


def block_end(open_brace: int) -> int:
    depth, in_str, esc = 0, False, False
    for i in range(open_brace, len(src)):
        ch = src[i]
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
        else:
            if ch == '"':
                in_str = True
            elif ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return i
    raise SystemExit("словарь не закрыт")


def js_unescape(s: str) -> str:
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            nxt = s[i + 1]
            if nxt == "n":
                out.append("\n"); i += 2; continue
            if nxt == "t":
                out.append("\t"); i += 2; continue
            if nxt in ('"', "\\"):
                out.append(nxt); i += 2; continue
        out.append(c); i += 1
    return "".join(out)


def dict_of(locale: str) -> dict:
    open_idx = src.index(f"{locale}: {{")
    end = block_end(src.index("{", open_idx))
    body = src[open_idx:end + 1]
    out = {}
    for m in re.finditer(r'([A-Za-z0-9_]+):\s*"((?:[^"\\]|\\.)*)"', body):
        out[m.group(1)] = js_unescape(m.group(2))
    return out


def convert(fid: str, value: str) -> str:
    # 0) краевые пробелы значимы (склеиваются со следующим сообщением) —
    #    FTL обрезает края строки, поэтому выносим их в плейсхолдеры {" "}
    lead = len(value) - len(value.lstrip(" "))
    trail = len(value) - len(value.rstrip(" "))
    value = value.strip(" ")

    # 1) пример алиаса p{poll}:{addr} — литерал, прячем от подстановок
    sentinels = []

    def protect(m: re.Match) -> str:
        sentinels.append(m.group(0))
        return f"\x01{len(sentinels) - 1}\x01"

    value = re.sub(r"p\{[^}]+\}:\{[^}]+\}", protect, value)

    # 2) настоящие плейсхолдеры → маркеры \x02имя\x02
    value = value.replace("$N", "\x02N\x02")
    value = re.sub(
        r"\{([A-Za-z]+)\}",
        lambda m: f"\x02{m.group(1)}\x02" if m.group(1) in KNOWN else m.group(0),
        value,
    )

    # 3) экранируем все оставшиеся литеральные скобки одним проходом.
    #    ВАЖНО: @fluent/bundle 0.19 молча теряет сообщение на одинарных
    #    кавычках ({'{'}) и на пустом {} — работает только {"{"} / {"}"}.
    value = re.sub(r"[{}]", lambda m: '{"{"}' if m.group(0) == "{" else '{"}"}', value)

    # 4) маркеры → плейсхолдеры FTL, алиас → экранированный литерал
    value = re.sub(r"\x02([A-Za-z]+)\x02", lambda m: f"{{ ${m.group(1)} }}", value)
    for i, s in enumerate(sentinels):
        value = value.replace(
            f"\x01{i}\x01",
            re.sub(r"[{}]", lambda m: '{"{"}' if m.group(0) == "{" else '{"}"}', s),
        )

    pre = '{" "}' if lead else ""
    post = '{" "}' if trail else ""

    if "\n" in value:
        lines = value.split("\n")
        rest = "".join("\n    " + l for l in lines[1:])
        return f"{fid} = {pre}{lines[0]}{post}{rest}\n"
    return f"{fid} = {pre}{value}{post}\n"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    counts = {}
    for loc in LOCALES:
        d = dict_of(loc)
        chunks = [f"# mbSCADA UI — локаль {loc} (Project Fluent, FTL 1.0).\n"]
        for k in sorted(d):
            chunks.append(convert(k.replace("_", "-"), d[k]))
        path = OUT / f"{loc}.ftl"
        path.write_text("".join(chunks), encoding="utf-8")
        counts[loc] = len(d)
        print(f"{path.name}: {len(d)} сообщений, {path.stat().st_size // 1024} KB")
    assert len({counts[l] for l in LOCALES}) == 1, "число сообщений не сходится"


if __name__ == "__main__":
    main()
