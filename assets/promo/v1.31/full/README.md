# mbSCADA — весь проект за 31 секунду (Bloodshot film, RU + EN)

Короткий explainer-ролик про **весь mbSCADA**, а не только дельту релизов: поле → движок → SCADA → пусконаладка → форматы → интеграции → платформа.

Сделан как **фильм на Bloodshot** (code-first киностудия на языке Blood): исходник — `scripts/promo/bloodshot/mbscada_full.blood` (RU) и `mbscada_full_en.blood` (EN), детерминированный рендер, без Python/PIL-рендерера.

## Файлы

| Файл | Что это |
|---|---|
| `mbscada_full_ru.gif` | RU-гифка: 1024×576, 12.5 fps (80 мс/кадр), 388 кадров, 31.04 с, 96 цветов, 3.7 МБ |
| `mbscada_full_en.gif` | EN-гифка: те же параметры, 3.6 МБ |
| `mbscada_full_ru.mp4` / `mbscada_full_en.mp4` | Мастер-копии: 1280×720, 20 fps, 620 кадров, 31.0 с, H.264 (~1.7 МБ) |
| `contact_full_ru.png` / `contact_full_en.png` | Контактные листы 3×3 (ключевые кадры) |

## Раскадровка (31.0 с, 7 сцен)

| # | Тайминг | Сцена | Что объясняется |
|---|---|---|---|
| 0 | 0.0–3.2 | Хук | mbSCADA = Modbus-мастер + SCADA + пусконаладка + интеграции в одном exe ~6 МБ; вертикальный пайплайн «ПОЛЕ → ДВИЖОК → РАБОЧЕЕ МЕСТО → НАРУЖУ»; 32 релиза / 325 тестов / 8 крейтов / 4 языка |
| 1 | 3.2–7.2 | Мастер | 5 транспортов (TCP, RTU over TCP, Serial RTU/RS-485, Serial ASCII, ASCII over TCP), 01–04 + запись 05/06/0F/10, 33 формата, масштабирование, от 20 мс; реальный экран таблиц |
| 2 | 7.2–11.2 | SCADA | перетаскиваемая мнемосхема (виджеты), до 32 ветвей правил на регистр, панель аварий ISA-18.2; реальный экран «Схема (SCADA)» |
| 3 | 11.2–15.2 | Пусконаладка | встроенный Modbus-slave (TCP/RTU-TCP/Serial), до 64 ID на шине, задержка/тишина/exception 02, сканер ID и скоростей, сырой монитор, генераторы; реальный экран slave с 3 устройствами на шине |
| 4 | 15.2–19.2 | Форматы | `.mbp/.mbw` байт-в-байт, `.mbmap v2` (17 новых форматов, биты, enum, описания, поиск), enum в правилах; реальный экран карты регистров + вложенный экран правил |
| 5 | 19.2–24.4 | Интеграции | анимированная схема: поле → mb-engine → OPC UA (`mb-opc`, :4840), MQTT 3.1.1 / Sparkplug B (`mb-mqtt`), Evidence JSON → `mb-mcp` (5 read-only tools, stdio) + пресеты SunSpec; пакеты бегут по ветвям |
| 6 | 24.4–28.2 | Под капотом | чистый Rust, 8 крейтов (mb-proto, mb-format, mb-engine, mb-sim, mb-mqtt, mb-opc, mb-mcp, mb-wasm), 225 Rust + 100 UI тестов = 325, Tauri 2 + ванильный JS, 4 языка, 2 темы, 80–200%, платформы, 33 ассета/minisign/CI |
| 7 | 28.2–31.0 | Финал | «Один exe. Всё под рукой», github.com/kostyk348/mbscada-rs, кнопка скачивания, статистика 32/325/8/4 |

## Как воспроизвести (Bloodshot)

Кинематографический исходник лежит в `scripts/promo/bloodshot/` (в этом репо) и требует установленного Bloodshot (как в `bloodshot-test/bloodshot`) и ассетов из `scripts/promo/bloodshot/assets/`, скопированных в `target/mbscada_explainer/` под именами `{ru,en}_{tables,schema,slave,map_mode,rules_batch}_card.png`.

```bash
# из корня клона anomalyco/bloodshot после setup
cp <mbscada-rs>/scripts/promo/bloodshot/mbscada_full*.blood src/examples/flagship/
mkdir -p target/mbscada_explainer && cp <mbscada-rs>/scripts/promo/bloodshot/assets/*.png target/mbscada_explainer/
unset MSYS_NO_PATHCONV MSYS2_ARG_CONV_EXCL && source target/win/env.sh
./scripts/bloodshot build mbscada_full
./target/mbscada_full.exe --lint --json          # clean: true, 620 frames
./target/mbscada_full.exe -o target/mbscada_full_ru.mp4
# EN: то же для mbscada_full_en
```

GIF пережимается из MP4:

```bash
ffmpeg -y -i target/mbscada_full_ru.mp4 -filter_complex \
 "[0:v]fps=12.5,scale=1024:576:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=96:stats_mode=diff[p];[s1][p]paletteuse=dither=none:diff_mode=rectangle" \
 -loop 0 target/mbscada_full_ru.gif
```

## Проверка

- **Bloodshot lint/verify:** RU и EN — `clean: true`, 620 кадров, 0 дефектов (motion/contrast/overflow/overlap/pad/clip/missing_scene_font). `peak_quads: 29`, `peak_strokes: 14` — далеко до лимитов 4096.
- **GIF:** RU 3,7 МБ / EN 3,6 МБ, 1024×576, 12.5 fps, 388 кадров, `loop=0`; средняя яркость контрольных кадров 15.9–24.5 (тёмных/пустых кадров нет).
- **Визуальный аудит:** кадры смотрели через vision; после правок бейджи вынесены под карточки, скриншоты кадрированы (карта регистров — ровно модальное окно 912×570), форма правил — кроп формы, ничего не обрезано.
- **Честно:** данные на скриншотах демонстрационные (ACME Тепло TCM-900, котельная); звука в ролике нет; GIF в реальном браузере/на Хабре не проверялся.
