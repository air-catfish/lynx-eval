//! Встроенные самопроверки: сверка движка с известной математикой покера.
//!
//! Проверки не зависят от языка: результат — набор «фактов» (метка, получено,
//! ожидалось), а текст подставляется при показе. Поэтому переключение языка
//! в TUI перерисовывает уже готовые результаты.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use lynx_eval::{
    Card, EvalError, HandCategory, HandValue, Range, RangeError, Suit, best_five,
    equity_range_vs_range, equity_range_vs_range_mc, equity_vs_hand, equity_vs_hand_mc,
    equity_vs_range, equity_vs_range_mc, evaluate,
};

use crate::i18n::{self, K, Lang};
use crate::numfmt::group;

/// Колбэк прогресса `0.0..=1.0`.
pub type Progress<'a> = &'a mut dyn FnMut(f32);

/// Подпись факта: переводимый ключ или нейтральный технический текст.
#[derive(Debug, Clone, PartialEq)]
pub enum Label {
    /// Переводимая подпись.
    Key(K),
    /// Технический текст (`AsAh vs KsKd`), не переводится.
    Text(String),
}

/// Один проверенный факт.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    /// Что проверялось.
    pub label: Label,
    /// Что получилось.
    pub got: String,
    /// Что ожидалось (если есть точное значение).
    pub expected: Option<String>,
    /// Прошёл ли факт.
    pub ok: bool,
}

impl Fact {
    fn count(label: Label, got: u64, expected: u64) -> Self {
        Self {
            label,
            got: group(got),
            expected: Some(group(expected)),
            ok: got == expected,
        }
    }

    fn flag(label: Label, ok: bool, got: impl Into<String>) -> Self {
        Self {
            label,
            got: got.into(),
            expected: None,
            ok,
        }
    }

    fn text(label: &str, ok: bool, got: impl Into<String>, expected: Option<String>) -> Self {
        Self {
            label: Label::Text(label.to_string()),
            got: got.into(),
            expected,
            ok,
        }
    }
}

/// Результат одной проверки.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckResult {
    /// Все факты прошли.
    pub passed: bool,
    /// Факты.
    pub facts: Vec<Fact>,
    /// Время выполнения.
    pub elapsed: Duration,
}

/// Описание проверки.
pub struct Def {
    /// Стабильный идентификатор.
    pub id: &'static str,
    /// Название.
    pub name: K,
    /// Описание.
    pub desc: K,
    /// Только в полном прогоне (`--full`).
    pub full_only: bool,
    run: fn(Progress) -> Vec<Fact>,
}

/// Все проверки в порядке запуска.
pub static DEFS: &[Def] = &[
    Def {
        id: "hand-order",
        name: K::ChkHandOrder,
        desc: K::DescHandOrder,
        full_only: false,
        run: hand_order,
    },
    Def {
        id: "five-card",
        name: K::ChkFiveCard,
        desc: K::DescFiveCard,
        full_only: false,
        run: five_card,
    },
    Def {
        id: "matchups",
        name: K::ChkMatchups,
        desc: K::DescMatchups,
        full_only: false,
        run: matchups,
    },
    Def {
        id: "invariants",
        name: K::ChkInvariants,
        desc: K::DescInvariants,
        full_only: false,
        run: invariants,
    },
    Def {
        id: "exact-vs-mc",
        name: K::ChkExactMc,
        desc: K::DescExactMc,
        full_only: false,
        run: exact_vs_mc,
    },
    Def {
        id: "determinism",
        name: K::ChkDeterminism,
        desc: K::DescDeterminism,
        full_only: false,
        run: determinism,
    },
    Def {
        id: "ranges",
        name: K::ChkRanges,
        desc: K::DescRanges,
        full_only: false,
        run: ranges,
    },
    Def {
        id: "errors",
        name: K::ChkErrors,
        desc: K::DescErrors,
        full_only: false,
        run: errors,
    },
    Def {
        id: "seven-card",
        name: K::ChkSevenCard,
        desc: K::DescSevenCard,
        full_only: true,
        run: seven_card,
    },
];

/// Проверки для быстрого или полного прогона.
pub fn selected(full: bool) -> Vec<&'static Def> {
    DEFS.iter().filter(|d| full || !d.full_only).collect()
}

/// Запустить одну проверку. Паника библиотеки превращается в проваленный факт.
pub fn run(def: &Def, progress: Progress) -> CheckResult {
    let start = Instant::now();
    let facts = catch_unwind(AssertUnwindSafe(|| (def.run)(progress)))
        .unwrap_or_else(|_| vec![Fact::text("panic", false, "panic", Some("no panic".into()))]);
    CheckResult {
        passed: facts.iter().all(|f| f.ok),
        facts,
        elapsed: start.elapsed(),
    }
}

/// Текст подписи факта.
pub fn label_text(lang: Lang, label: &Label) -> String {
    match label {
        Label::Key(key) => i18n::t(lang, *key).to_string(),
        Label::Text(text) => text.clone(),
    }
}

/// Строка факта: `подпись: получено` (+ `(ожидалось …)` для проваленных).
pub fn render_fact(lang: Lang, fact: &Fact) -> String {
    let label = label_text(lang, &fact.label);
    match (&fact.expected, fact.ok) {
        (Some(expected), false) => format!(
            "{label}: {} ({} {expected})",
            fact.got,
            i18n::t(lang, K::Expected)
        ),
        _ => format!("{label}: {}", fact.got),
    }
}

// ----------------------------------------------------------------------------
// Вспомогательное
// ----------------------------------------------------------------------------

fn card(text: &str) -> Card {
    text.parse().expect("valid card literal")
}

fn cards(text: &str) -> Vec<Card> {
    text.split_whitespace().map(card).collect()
}

fn pair(text: &str) -> [Card; 2] {
    let v = cards(text);
    [v[0], v[1]]
}

fn deck() -> Vec<Card> {
    (0..52u8)
        .map(|i| Card::from_index(i).expect("index below 52"))
        .collect()
}

fn range(text: &str) -> Range {
    Range::parse(text).expect("valid range literal")
}

struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const CATEGORIES: [HandCategory; 9] = [
    HandCategory::HighCard,
    HandCategory::Pair,
    HandCategory::TwoPair,
    HandCategory::ThreeOfAKind,
    HandCategory::Straight,
    HandCategory::Flush,
    HandCategory::FullHouse,
    HandCategory::FourOfAKind,
    HandCategory::StraightFlush,
];

// ----------------------------------------------------------------------------
// 1. Лестница рук
// ----------------------------------------------------------------------------

fn hand_order(_: Progress) -> Vec<Fact> {
    const LADDER: [&str; 19] = [
        "7h 5d 4c 3s 2h", // семёрка-хай
        "Ah Kd 9c 5s 3d", // туз-хай
        "2h 2d 5c 4s 3c", // пара двоек
        "Ah Ad 5c 4s 3d", // пара тузов
        "2h 2d 3c 3s 4d", // две пары
        "Ah Ad Kc Ks 2d", // две пары старшие
        "2h 2d 2c 5s 4d", // сет
        "Ah 2d 3c 4s 5d", // колесо
        "2h 3d 4c 5s 6d", // стрит до шестёрки
        "Th Jd Qc Ks Ad", // бродвей
        "2h 5h 7h 9h Jh", // флеш
        "Ah Kh Qh Jh 9h", // старший флеш
        "2h 2d 2c 3s 3d", // фулл-хаус
        "Ah Ad Ac Ks Kd", // старший фулл-хаус
        "2h 2d 2c 2s 3d", // каре
        "Ah Ad Ac As Kd", // каре тузов
        "Ah 2h 3h 4h 5h", // стрит-флеш (колесо)
        "2h 3h 4h 5h 6h", // стрит-флеш до шестёрки
        "Th Jh Qh Kh Ah", // роял-флеш
    ];
    const TIES: [(&str, &str); 5] = [
        ("Ah Kd 9c 5s 3d", "Ac Kh 9d 5c 3s"),
        ("2h 2d 5c 4s 3c", "2s 2c 5h 4d 3d"),
        ("Ah Ad Kc Ks 2d", "As Ac Kh Kd 2c"),
        ("Th Jd Qc Ks Ad", "Tc Jh Qd Kc As"),
        ("Ah Kd Qc Js Th 2c 3d", "As Kh Qd Jc Td 2d 3c"),
    ];

    let values: Vec<Option<HandValue>> = LADDER
        .iter()
        .map(|hand| evaluate(&cards(hand)).ok())
        .collect();
    let mut increasing = 0u64;
    for w in values.windows(2) {
        if let (Some(a), Some(b)) = (w[0], w[1])
            && a < b
        {
            increasing += 1;
        }
    }
    let mut ties_ok = 0u64;
    for (a, b) in TIES {
        if let (Ok(x), Ok(y)) = (evaluate(&cards(a)), evaluate(&cards(b)))
            && x == y
        {
            ties_ok += 1;
        }
    }
    // Лучшая пятёрка из семи должна давать ту же силу, что и все семь.
    let seven = cards("Ah Kd Qc Js Th 2c 2d");
    let best_ok = match (evaluate(&seven), best_five(&seven)) {
        (Ok(all), Ok(five)) => evaluate(&five) == Ok(all),
        _ => false,
    };
    vec![
        Fact::count(
            Label::Key(K::LblStrictlyIncreasing),
            increasing,
            (LADDER.len() - 1) as u64,
        ),
        Fact::count(Label::Key(K::LblTiesEqual), ties_ok, TIES.len() as u64),
        Fact::flag(
            Label::Text("best_five(7) == evaluate(7)".into()),
            best_ok,
            if best_ok { "ok" } else { "mismatch" },
        ),
    ]
}

// ----------------------------------------------------------------------------
// 2. Все пятикарточные руки
// ----------------------------------------------------------------------------

fn five_card(progress: Progress) -> Vec<Fact> {
    // Классика: частоты по категориям и число различных сил.
    const FREQ: [u64; 9] = [
        1_302_540, 1_098_240, 123_552, 54_912, 10_200, 5_108, 3_744, 624, 40,
    ];
    const CLASSES: [u64; 9] = [1_277, 2_860, 858, 858, 10, 1_277, 156, 156, 10];
    let all = deck();
    let mut freq = [0u64; 9];
    let mut seen: HashSet<HandValue> = HashSet::with_capacity(8192);
    let mut errors = 0u64;
    for a in 0..48 {
        for b in a + 1..49 {
            for c in b + 1..50 {
                for d in c + 1..51 {
                    for e in d + 1..52 {
                        match evaluate(&[all[a], all[b], all[c], all[d], all[e]]) {
                            Ok(value) => {
                                freq[value.category() as usize] += 1;
                                seen.insert(value);
                            }
                            Err(_) => errors += 1,
                        }
                    }
                }
            }
        }
        progress(a as f32 / 48.0);
    }
    let mut classes = [0u64; 9];
    for value in &seen {
        classes[value.category() as usize] += 1;
    }
    let mut facts = vec![
        Fact::count(Label::Key(K::LblHands), freq.iter().sum(), 2_598_960),
        Fact::count(Label::Key(K::LblClasses), seen.len() as u64, 7_462),
    ];
    if errors > 0 {
        facts.push(Fact::text(
            "evaluate errors",
            false,
            errors.to_string(),
            Some("0".into()),
        ));
    }
    for (i, category) in CATEGORIES.iter().enumerate() {
        let ok = freq[i] == FREQ[i] && classes[i] == CLASSES[i];
        facts.push(Fact {
            label: Label::Key(i18n::category_key(*category)),
            got: format!("{} / {}", group(freq[i]), group(classes[i])),
            expected: Some(format!("{} / {}", group(FREQ[i]), group(CLASSES[i]))),
            ok,
        });
    }
    facts
}

// ----------------------------------------------------------------------------
// 3. Эталонные матчапы
// ----------------------------------------------------------------------------

fn matchups(_: Progress) -> Vec<Fact> {
    // Точный префлоп-перебор; значения подтверждены независимым Монте-Карло.
    const CASES: [(&str, &str, f64); 3] = [
        ("As Ah", "Ks Kd", 0.8195),
        ("As Ks", "Qh Qd", 0.4621),
        ("Jh Ts", "9c 9d", 0.4572),
    ];
    CASES
        .iter()
        .map(|(h, v, expected)| {
            let name = format!("{} vs {}", h.replace(' ', ""), v.replace(' ', ""));
            match equity_vs_hand(pair(h), pair(v), &[], &[]) {
                Ok(e) => {
                    let got = e.hero_equity();
                    Fact::text(
                        &name,
                        (got - expected).abs() < 0.000_51 && e.exact && e.samples == 1_712_304,
                        format!("{:.2} %", got * 100.0),
                        Some(format!("{:.2} %", expected * 100.0)),
                    )
                }
                Err(error) => Fact::text(&name, false, format!("{error:?}"), None),
            }
        })
        .collect()
}

// ----------------------------------------------------------------------------
// 4. Симметрия и независимость от мастей
// ----------------------------------------------------------------------------

fn rotate_suit(c: Card) -> Card {
    let suit = match c.suit() {
        Suit::Clubs => Suit::Diamonds,
        Suit::Diamonds => Suit::Hearts,
        Suit::Hearts => Suit::Spades,
        Suit::Spades => Suit::Clubs,
    };
    Card::new(c.rank(), suit)
}

fn invariants(_: Progress) -> Vec<Fact> {
    const CASES: usize = 240;
    let all = deck();
    let mut rng = Xorshift(0x1234_5678_9ABC_DEF1);
    let mut violations = 0u64;
    for case in 0..CASES {
        // Берём без повторов 4 карты руки + 3 или 4 карты борда.
        let board_len = if case % 2 == 0 { 3 } else { 4 };
        let mut pool = all.clone();
        let mut picked = Vec::with_capacity(4 + board_len);
        for _ in 0..4 + board_len {
            let i = rng.below(pool.len());
            picked.push(pool.swap_remove(i));
        }
        let hero = [picked[0], picked[1]];
        let villain = [picked[2], picked[3]];
        let board = &picked[4..];
        let Ok(forward) = equity_vs_hand(hero, villain, board, &[]) else {
            violations += 1;
            continue;
        };
        let Ok(backward) = equity_vs_hand(villain, hero, board, &[]) else {
            violations += 1;
            continue;
        };
        let sum_ok = (forward.wins + forward.losses + forward.ties - 1.0).abs() < 1e-9;
        let mirror_ok = (forward.wins - backward.losses).abs() < 1e-12
            && (forward.losses - backward.wins).abs() < 1e-12
            && (forward.ties - backward.ties).abs() < 1e-12;
        let rotated_board: Vec<Card> = board.iter().copied().map(rotate_suit).collect();
        let rotated = equity_vs_hand(
            hero.map(rotate_suit),
            villain.map(rotate_suit),
            &rotated_board,
            &[],
        );
        let suits_ok = matches!(rotated, Ok(r)
            if (r.wins - forward.wins).abs() < 1e-12
            && (r.losses - forward.losses).abs() < 1e-12
            && (r.ties - forward.ties).abs() < 1e-12);
        if !(sum_ok && mirror_ok && suits_ok) {
            violations += 1;
        }
    }
    vec![
        Fact::flag(Label::Key(K::LblCases), true, CASES.to_string()),
        Fact::count(Label::Key(K::LblViolations), violations, 0),
    ]
}

// ----------------------------------------------------------------------------
// 5. Точный расчёт против Монте-Карло
// ----------------------------------------------------------------------------

fn exact_vs_mc(_: Progress) -> Vec<Fact> {
    const TOLERANCE_PP: f64 = 0.6;
    const SAMPLES: u32 = 200_000;
    let flop = cards("2c 7d 9h");
    let mut facts = Vec::new();
    let mut push = |name: &str, exact: Result<f64, EvalError>, mc: Result<f64, EvalError>| {
        let fact = match (exact, mc) {
            (Ok(a), Ok(b)) => {
                let diff = (a - b).abs() * 100.0;
                Fact::text(
                    name,
                    diff < TOLERANCE_PP,
                    format!("Δ {diff:.3} pp ({:.2} % / {:.2} %)", a * 100.0, b * 100.0),
                    Some(format!("Δ < {TOLERANCE_PP} pp")),
                )
            }
            (a, b) => Fact::text(name, false, format!("{a:?} / {b:?}"), None),
        };
        facts.push(fact);
    };
    push(
        "AhKh vs QsQd, 2c7d9h",
        equity_vs_hand(pair("Ah Kh"), pair("Qs Qd"), &flop, &[]).map(|e| e.hero_equity()),
        equity_vs_hand_mc(pair("Ah Kh"), pair("Qs Qd"), &flop, &[], SAMPLES, 1)
            .map(|e| e.hero_equity()),
    );
    let villain = range("TT+, AQs+, AKo");
    let board = cards("Jh 7c 2d");
    push(
        "AsKd vs TT+, AQs+, AKo, Jh7c2d",
        equity_vs_range(pair("As Kd"), &board, &villain, &[]).map(|e| e.hero_equity()),
        equity_vs_range_mc(pair("As Kd"), &board, &villain, &[], SAMPLES, 1)
            .map(|e| e.hero_equity()),
    );
    let a = range("QQ+, AKs");
    let b = range("JJ, TT, 99, AQs+");
    push(
        "QQ+, AKs vs JJ-99, AQs+, 2c7d9h",
        equity_range_vs_range(&a, &b, &flop, &[]).map(|e| e.hero_equity),
        equity_range_vs_range_mc(&a, &b, &flop, &[], SAMPLES, 1).map(|e| e.hero_equity),
    );
    facts
}

// ----------------------------------------------------------------------------
// 6. Воспроизводимость Монте-Карло
// ----------------------------------------------------------------------------

fn determinism(_: Progress) -> Vec<Fact> {
    let a = range("QQ+, AKs");
    let b = range("JJ, TT, AQs+");
    let flop = cards("2c 7d 9h");
    let run =
        |seed| equity_range_vs_range_mc(&a, &b, &flop, &[], 50_000, seed).map(|e| e.hero_equity);
    let (x, y, z) = (run(42), run(42), run(43));
    let show = |p: &Result<f64, EvalError>| match p {
        Ok(v) => format!("{v:.6}"),
        Err(e) => format!("{e:?}"),
    };
    vec![
        Fact::flag(
            Label::Key(K::LblSameSeed),
            x == y && x.is_ok(),
            format!("{} = {}", show(&x), show(&y)),
        ),
        Fact::flag(
            Label::Key(K::LblOtherSeed),
            x != z && z.is_ok(),
            format!("{} ≠ {}", show(&x), show(&z)),
        ),
    ]
}

// ----------------------------------------------------------------------------
// 7. Диапазоны
// ----------------------------------------------------------------------------

fn ranges(_: Progress) -> Vec<Fact> {
    let mut facts = Vec::new();
    for (text, dead, expected) in [
        ("QQ+, AKs", "", 22u64),
        ("22+, A2s+, KQo:0.8", "", 138),
        ("AA", "As", 3),
    ] {
        let got = u64::from(range(text).combo_count(&cards(dead)));
        let label = if dead.is_empty() {
            text.to_string()
        } else {
            format!("{text}, dead {dead}")
        };
        facts.push(Fact::text(
            &label,
            got == expected,
            group(got),
            Some(group(expected)),
        ));
    }

    // Диапазон из единственного комбо равен «руке против руки». Три мёртвые карты
    // оставляют у AKs единственное комбо AhKh, две — у QQ единственное QhQs;
    // эквити заведомо нетривиальное (не 0 и не 100 %).
    let dead = cards("As Kd Ac Qc Qd");
    let board = cards("2d 7h 9s");
    let single = equity_range_vs_range(&range("AKs"), &range("QQ"), &board, &dead);
    let hands = equity_vs_hand(pair("Ah Kh"), pair("Qh Qs"), &board, &dead);
    let name = "single-combo ranges == hand vs hand";
    match (single, hands) {
        (Ok(r), Ok(h)) => {
            facts.push(Fact::text(
                name,
                (r.hero_equity - h.hero_equity()).abs() < 1e-12
                    && r.hero_combos == 1
                    && r.villain_combos == 1,
                format!("{:.4} %", r.hero_equity * 100.0),
                Some(format!("{:.4} %", h.hero_equity() * 100.0)),
            ));
            facts.push(Fact::text(
                "…and the scenario is non-trivial",
                r.hero_equity > 0.05 && r.hero_equity < 0.95,
                format!("{:.2} %", r.hero_equity * 100.0),
                Some("5 % … 95 %".into()),
            ));
        }
        (r, h) => facts.push(Fact::text(name, false, format!("{r:?} / {h:?}"), None)),
    }

    // Симметрия диапазонов.
    let a = range("QQ+, AKs");
    let b = range("JJ, TT, AQs+");
    let flop = cards("2c 7d 9h");
    facts.push(
        match (
            equity_range_vs_range(&a, &b, &flop, &[]),
            equity_range_vs_range(&b, &a, &flop, &[]),
        ) {
            (Ok(x), Ok(y)) => Fact::text(
                "range vs range symmetry",
                (x.hero_equity + y.hero_equity - 1.0).abs() < 1e-9,
                format!(
                    "{:.4} % + {:.4} %",
                    x.hero_equity * 100.0,
                    y.hero_equity * 100.0
                ),
                Some("100 %".into()),
            ),
            (x, y) => Fact::text(
                "range vs range symmetry",
                false,
                format!("{x:?} / {y:?}"),
                None,
            ),
        },
    );

    // Строгие веса: без `%` — только доля 0..=1.
    for bad in ["AA:1.5", "AA:150%", "AA:50"] {
        let result = Range::parse(bad);
        facts.push(Fact::text(
            bad,
            matches!(result, Err(RangeError::BadWeight(_))),
            if result.is_err() {
                "BadWeight"
            } else {
                "accepted"
            },
            Some("BadWeight".into()),
        ));
    }
    let same = match (Range::parse("AA:50%"), Range::parse("AA:0.5")) {
        (Ok(p), Ok(f)) => p.matrix() == f.matrix(),
        _ => false,
    };
    facts.push(Fact::flag(
        Label::Text("AA:50% == AA:0.5".into()),
        same,
        if same { "ok" } else { "mismatch" },
    ));
    facts
}

// ----------------------------------------------------------------------------
// 8. Ошибки вместо паник
// ----------------------------------------------------------------------------

fn errors(_: Progress) -> Vec<Fact> {
    fn expect(
        name: &str,
        got: Result<impl std::fmt::Debug, EvalError>,
        want: fn(&EvalError) -> bool,
        want_name: &str,
    ) -> Fact {
        match got {
            Err(e) => Fact::text(name, want(&e), format!("{e:?}"), Some(want_name.into())),
            Ok(v) => Fact::text(name, false, format!("Ok({v:?})"), Some(want_name.into())),
        }
    }
    let hero = pair("As Ah");
    let villain = pair("Ks Kd");
    let flop = cards("2c 7d 9h");
    let dead_aces = cards("Ac Ad Ah");
    let mut facts = vec![
        expect(
            "evaluate: duplicate card",
            evaluate(&cards("As As Kd Qc Jh")),
            |e| matches!(e, EvalError::DuplicateCard(_)),
            "DuplicateCard",
        ),
        expect(
            "evaluate: 4 cards",
            evaluate(&cards("As Kd Qc Jh")),
            |e| matches!(e, EvalError::NotEnoughCards),
            "NotEnoughCards",
        ),
        expect(
            "evaluate: 8 cards",
            evaluate(&cards("As Kd Qc Jh Th 2c 3d 4s")),
            |e| matches!(e, EvalError::TooManyCards),
            "TooManyCards",
        ),
        expect(
            "board of 2 cards",
            equity_vs_hand(hero, villain, &cards("2c 7d"), &[]),
            |e| matches!(e, EvalError::BadBoard { cards: 2 }),
            "BadBoard",
        ),
        expect(
            "hero and villain share a card",
            equity_vs_hand(hero, pair("As Kd"), &[], &[]),
            |e| matches!(e, EvalError::DuplicateCard(_)),
            "DuplicateCard",
        ),
        expect(
            "Monte-Carlo with 0 samples",
            equity_vs_hand_mc(hero, villain, &flop, &[], 0, 1),
            |e| matches!(e, EvalError::EmptySamples),
            "EmptySamples",
        ),
        expect(
            "exact preflop hand vs range",
            equity_vs_range(hero, &[], &range("22+"), &[]),
            |e| matches!(e, EvalError::ExactTooLarge),
            "ExactTooLarge",
        ),
        expect(
            "fully blocked range",
            equity_vs_range(pair("Ks Kd"), &flop, &range("AA"), &dead_aces),
            |e| matches!(e, EvalError::EmptyRange),
            "EmptyRange",
        ),
    ];
    for (name, bad) in [("Range::parse(\"\")", ""), ("Range::parse(\"XYZ\")", "XYZ")] {
        let result = Range::parse(bad);
        facts.push(Fact::text(
            name,
            result.is_err(),
            if result.is_err() { "Err" } else { "Ok" },
            Some("Err".into()),
        ));
    }
    for bad in ["1c", "Ax", "A"] {
        let result: Result<Card, _> = bad.parse();
        facts.push(Fact::text(
            &format!("Card::parse({bad:?})"),
            result.is_err(),
            if result.is_err() { "Err" } else { "Ok" },
            Some("Err".into()),
        ));
    }
    facts
}

// ----------------------------------------------------------------------------
// 9. Все семикарточные руки (только --full)
// ----------------------------------------------------------------------------

fn seven_card(progress: Progress) -> Vec<Fact> {
    // Классическая таблица частот лучшей пятёрки из семи карт (включая роял-флеш).
    const FREQ: [u64; 9] = [
        23_294_460, 58_627_800, 31_433_400, 6_461_620, 6_180_020, 4_047_644, 3_473_184, 224_848,
        41_584,
    ];
    let all = deck();
    let mut freq = [0u64; 9];
    let mut errors = 0u64;
    for a in 0..46 {
        for b in a + 1..47 {
            for c in b + 1..48 {
                for d in c + 1..49 {
                    for e in d + 1..50 {
                        for f in e + 1..51 {
                            for g in f + 1..52 {
                                let hand = [all[a], all[b], all[c], all[d], all[e], all[f], all[g]];
                                match evaluate(&hand) {
                                    Ok(value) => freq[value.category() as usize] += 1,
                                    Err(_) => errors += 1,
                                }
                            }
                        }
                    }
                }
            }
        }
        progress(a as f32 / 46.0);
    }
    let mut facts = vec![Fact::count(
        Label::Key(K::LblHands),
        freq.iter().sum(),
        133_784_560,
    )];
    if errors > 0 {
        facts.push(Fact::text(
            "evaluate errors",
            false,
            errors.to_string(),
            Some("0".into()),
        ));
    }
    for (i, category) in CATEGORIES.iter().enumerate() {
        facts.push(Fact::count(
            Label::Key(i18n::category_key(*category)),
            freq[i],
            FREQ[i],
        ));
    }
    facts
}

// ----------------------------------------------------------------------------
// Бенч
// ----------------------------------------------------------------------------

/// Результат быстрых замеров.
pub struct Bench {
    /// Наносекунд на `evaluate` для 7 карт.
    pub eval_ns: f64,
    /// Префлоп-перебор «рука против руки».
    pub preflop_exact: Duration,
    /// Монте-Карло «диапазон против диапазона», 200k.
    pub range_mc: Duration,
}

/// Быстрые замеры скорости.
pub fn bench() -> Bench {
    let mut rng = Xorshift(0xC0FF_EE00_D15E_A5E5);
    let all = deck();
    let hands: Vec<[Card; 7]> = (0..4096)
        .map(|_| {
            let mut pool = all.clone();
            let mut h = [all[0]; 7];
            for slot in h.iter_mut() {
                *slot = pool.swap_remove(rng.below(pool.len()));
            }
            h
        })
        .collect();
    let rounds = 500usize;
    let start = Instant::now();
    let mut sink = 0u64;
    for _ in 0..rounds {
        for hand in &hands {
            if let Ok(v) = evaluate(hand) {
                sink = sink.wrapping_add(u64::from(v.category() as u8));
            }
        }
    }
    let eval_ns = start.elapsed().as_nanos() as f64 / (rounds * hands.len()) as f64;
    std::hint::black_box(sink);

    let start = Instant::now();
    let _ = equity_vs_hand(pair("As Ah"), pair("Ks Kd"), &[], &[]);
    let preflop_exact = start.elapsed();

    let a = range("22+, A2s+, K9s+, QTs+, JTs, ATo+, KQo");
    let b = range("55+, A8s+, KTs+, QJs, AJo+");
    let start = Instant::now();
    let _ = equity_range_vs_range_mc(&a, &b, &[], &[], 200_000, 1);
    let range_mc = start.elapsed();
    Bench {
        eval_ns,
        preflop_exact,
        range_mc,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(_: f32) {}

    #[test]
    fn every_quick_check_passes_on_the_real_engine() {
        for def in selected(false) {
            let result = run(def, &mut quiet);
            let failed: Vec<_> = result.facts.iter().filter(|f| !f.ok).collect();
            assert!(result.passed, "{}: {failed:#?}", def.id);
            assert!(!result.facts.is_empty(), "{} produced no facts", def.id);
        }
    }

    #[test]
    fn ids_are_unique_and_full_only_is_excluded_from_quick() {
        let mut ids: Vec<_> = DEFS.iter().map(|d| d.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), DEFS.len());
        assert!(selected(false).iter().all(|d| !d.full_only));
        assert_eq!(selected(true).len(), DEFS.len());
    }

    #[test]
    fn a_broken_expectation_is_reported_as_a_failure_not_hidden() {
        // Проверка фактов сама должна ловить расхождение.
        let fact = Fact::count(Label::Key(K::LblHands), 5, 6);
        assert!(!fact.ok);
        assert_eq!(fact.expected.as_deref(), Some("6"));
    }

    #[test]
    fn panic_inside_a_check_becomes_a_failed_fact() {
        fn boom(_: Progress) -> Vec<Fact> {
            panic!("simulated engine bug");
        }
        let def = Def {
            id: "boom",
            name: K::ChkErrors,
            desc: K::DescErrors,
            full_only: false,
            run: boom,
        };
        let result = run(&def, &mut quiet);
        assert!(!result.passed);
    }
}
