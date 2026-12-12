# lynx — terminal UI and CLI for lynx-eval / терминальный интерфейс и CLI для lynx-eval

[English](#english) · [Русский](#русский)

---

## English

A small terminal app on top of the `lynx-eval` library: an equity calculator, a live
13×13 range grid, and **built-in self-checks** that anyone can run to verify the engine
against known poker mathematics. The interface is available in English and Russian.

> This is a **separate crate** on purpose. `lynx-eval` stays dependency-free, `unsafe`-free
> and WebAssembly-friendly (MSRV 1.85); the UI pulls in `ratatui` (MSRV 1.88).

### Run

```bash
cd lynx-cli
cargo run --release            # interactive TUI (in a terminal)
cargo run --release -- help    # all commands
cargo install --path .         # installs the `lynx` binary
```

Always use `--release` for real work: exact enumeration is ~50× slower in debug builds.

### Commands

```bash
lynx                                   # TUI
lynx equity AsAh KsKd                  # hand vs hand, exact preflop (≈0.1 s)
lynx equity AsKs "QQ+, AKo" --board "2c 7d 9h"
lynx equity "QQ+, AKs" "JJ, TT, AQs+" --board "2c 7d 9h" --dead Kc
lynx equity "QQ+, AKs" "JJ, TT" --mc --samples 500000 --seed 7
lynx eval As Ks Qs Js Ts 2c 3d        # evaluate 5–7 cards
lynx check                             # 8 quick self-checks (~1 s)
lynx check --full                      # + every 7-card hand, 133 784 560 (~5 s)
lynx check --list                      # ids and descriptions
lynx check ranges errors -v            # run chosen checks, show all facts
lynx bench                             # speed
lynx --lang ru check                   # Russian output (also from LANG / LC_ALL)
```

Exit codes: `0` ok, `1` a check failed, `2` bad input — so `lynx check` can gate CI.

### TUI keys

| Key | Action |
|---|---|
| `F1` `F2` `F3` / `PgUp` `PgDn` | Equity / Range / Checks tabs |
| `Tab` `Shift-Tab` | next / previous field (Equity) |
| `Enter` | calculate |
| `Ctrl-U` | clear the field |
| `r` / `f` | run quick / full checks (Checks tab) |
| `F4` or `Ctrl-L` | switch language EN ⇄ RU (results are not recomputed) |
| `Esc` / `Ctrl-C` | quit |

The Range tab redraws the 13×13 grid as you type: pairs on the diagonal, suited above,
offsuit below; **green** = full weight, **yellow** ≥ 50 %, **blue** < 50 %.

### What the self-checks prove

| id | Check |
|---|---|
| `hand-order` | a fixed ladder high card → royal flush is strictly increasing; suit-only differences tie |
| `five-card` | all 2 598 960 five-card hands: classic category frequencies and exactly **7 462** distinct strengths |
| `matchups` | exact preflop enumeration of reference matchups (AA vs KK = 81.95 %, …) |
| `invariants` | hero↔villain swap mirrors the result; relabelling suits changes nothing; outcomes sum to 100 % |
| `exact-vs-mc` | 200k-sample Monte-Carlo lands within 0.6 pp of the exact answer (hand, range, range-vs-range) |
| `determinism` | same seed → identical result; different seed → different |
| `ranges` | combo counts, blockers, single-combo range = hand-vs-hand, symmetry, strict weight parsing |
| `errors` | invalid input returns errors, never panics |
| `seven-card` (`--full`) | all 133 784 560 seven-card hands against the classic Hold'em frequency table |

A check can only fail if the engine disagrees with mathematics, not with itself: the
reference numbers are combinatorial facts, not copies of the engine's own output.

### Notation notes

Ranges use the library's strict notation: `QQ+, AKs, KQo:0.8, AA:50%`. A weight without
`%` is a fraction `0..1`. `AK` (without `s`/`o`), dash ranges (`77-22`) and specific combos
(`AhKh` inside a range) are not supported by the library; a bare two-card input like `AsAh`
is treated as a hand.

---

## Русский

Небольшое терминальное приложение поверх библиотеки `lynx-eval`: калькулятор эквити,
живая сетка диапазона 13×13 и **встроенные самопроверки**, которые любой может запустить,
чтобы сверить движок с известной математикой покера. Интерфейс на английском и русском.

> Это **отдельный крейт** намеренно. `lynx-eval` остаётся без зависимостей, без `unsafe`
> и пригодным для WebAssembly (MSRV 1.85); интерфейс тянет `ratatui` (MSRV 1.88).

### Запуск

```bash
cd lynx-cli
cargo run --release            # интерактивный TUI (в терминале)
cargo run --release -- help    # все команды
cargo install --path .         # установит бинарник `lynx`
```

Для реальной работы всегда `--release`: точный перебор в debug-сборке примерно в 50 раз медленнее.

### Команды

```bash
lynx                                   # TUI
lynx equity AsAh KsKd                  # рука против руки, точный префлоп (≈0,1 с)
lynx equity AsKs "QQ+, AKo" --board "2c 7d 9h"
lynx equity "QQ+, AKs" "JJ, TT, AQs+" --board "2c 7d 9h" --dead Kc
lynx equity "QQ+, AKs" "JJ, TT" --mc --samples 500000 --seed 7
lynx eval As Ks Qs Js Ts 2c 3d        # оценить 5–7 карт
lynx check                             # 8 быстрых самопроверок (~1 с)
lynx check --full                      # + все 7-карточные руки, 133 784 560 (~5 с)
lynx check --list                      # id и описания
lynx check ranges errors -v            # выбранные проверки, все факты
lynx bench                             # скорость
lynx --lang ru check                   # вывод по-русски (также из LANG / LC_ALL)
```

Коды выхода: `0` — ок, `1` — проверка провалена, `2` — неверный ввод; `lynx check` годится как шаг CI.

### Клавиши TUI

| Клавиша | Действие |
|---|---|
| `F1` `F2` `F3` / `PgUp` `PgDn` | вкладки Эквити / Диапазон / Проверки |
| `Tab` `Shift-Tab` | следующее / предыдущее поле (Эквити) |
| `Enter` | посчитать |
| `Ctrl-U` | очистить поле |
| `r` / `f` | быстрый / полный прогон проверок (вкладка «Проверки») |
| `F4` или `Ctrl-L` | язык EN ⇄ RU (результаты не пересчитываются) |
| `Esc` / `Ctrl-C` | выход |

Вкладка «Диапазон» перерисовывает сетку 13×13 по мере набора: пары на диагонали, suited
выше, offsuit ниже; **зелёный** — полный вес, **жёлтый** ≥ 50 %, **синий** < 50 %.

### Что доказывают самопроверки

| id | Проверка |
|---|---|
| `hand-order` | фиксированная лестница «старшая карта → роял-флеш» строго возрастает; разница только в мастях — ничья |
| `five-card` | все 2 598 960 пятикарточных рук: классические частоты категорий и ровно **7 462** различных силы |
| `matchups` | точный префлоп-перебор эталонных матчапов (AA против KK = 81,95 %, …) |
| `invariants` | обмен героя и оппонента зеркалит результат; переименование мастей ничего не меняет; исходы дают 100 % |
| `exact-vs-mc` | Монте-Карло на 200k сэмплов в пределах 0,6 п.п. от точного ответа (рука, диапазон, диапазон против диапазона) |
| `determinism` | один seed → тот же результат; другой seed → иной |
| `ranges` | число комбо, блокеры, диапазон из одного комбо = «рука против руки», симметрия, строгий разбор весов |
| `errors` | неверный ввод даёт ошибки, а не паники |
| `seven-card` (`--full`) | все 133 784 560 семикарточных рук против классической таблицы частот холдема |

Проверка может провалиться, только если движок расходится с математикой, а не с самим собой:
эталонные числа — комбинаторные факты, а не копия вывода движка.

### Замечания по нотации

Диапазоны — в строгой нотации библиотеки: `QQ+, AKs, KQo:0.8, AA:50%`. Вес без `%` — доля
`0..1`. `AK` (без `s`/`o`), диапазоны через дефис (`77-22`) и конкретные комбо (`AhKh` внутри
диапазона) библиотека не поддерживает; голый ввод из двух карт вроде `AsAh` считается рукой.
