//! Локализация EN/RU.
//!
//! Все строки живут в одной таблице `ключ => (en, ru)`: компилятор не даст
//! добавить ключ без обоих переводов. Ошибки библиотеки (`EvalError`,
//! `RangeError`, `CardError`) переводятся здесь же по вариантам, а не берутся
//! из их `Display` (он у библиотеки русский).

use lynx_eval::{CardError, EvalError, HandCategory, RangeError};

/// Язык интерфейса.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// English.
    En,
    /// Русский.
    Ru,
}

impl Lang {
    /// Переключить язык.
    pub fn toggle(self) -> Self {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::En,
        }
    }

    /// Двухбуквенный код.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
        }
    }

    /// Разобрать `en`/`ru` (и длинные имена), регистр не важен.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "en" | "eng" | "english" => Some(Lang::En),
            "ru" | "rus" | "russian" | "русский" => Some(Lang::Ru),
            _ => None,
        }
    }

    /// Язык по переменным окружения (`LC_ALL`, `LC_MESSAGES`, `LANG`); по умолчанию английский.
    pub fn detect() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(var) {
                if value.is_empty() {
                    continue;
                }
                return if value.to_ascii_lowercase().starts_with("ru") {
                    Lang::Ru
                } else {
                    Lang::En
                };
            }
        }
        Lang::En
    }
}

macro_rules! messages {
    ($( $key:ident => ($en:expr, $ru:expr) ),* $(,)?) => {
        /// Ключ сообщения.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum K { $( $key ),* }

        impl K {
            /// Все ключи (для тестов полноты).
            #[allow(dead_code)]
            pub const ALL: &'static [K] = &[ $( K::$key ),* ];
        }

        /// Текст по ключу на выбранном языке.
        pub fn t(lang: Lang, key: K) -> &'static str {
            match key {
                $( K::$key => match lang { Lang::En => $en, Lang::Ru => $ru } ),*
            }
        }
    };
}

messages! {
    // --- общее ---
    AppTitle => ("lynx — poker equity & self-checks", "lynx — покерное эквити и самопроверки"),
    TabEquity => ("Equity", "Эквити"),
    TabRange => ("Range", "Диапазон"),
    TabChecks => ("Checks", "Проверки"),
    Hero => ("Hero", "Герой"),
    Villain => ("Villain", "Оппонент"),
    Board => ("Board", "Борд"),
    Dead => ("Dead cards", "Мёртвые карты"),
    Equity => ("Equity", "Эквити"),
    HeroWins => ("Hero wins", "Герой выигрывает"),
    Split => ("Split", "Сплит"),
    VillainWins => ("Villain wins", "Оппонент выигрывает"),
    Method => ("Method", "Метод"),
    MethodExact => ("exact (every board)", "точный (все борды)"),
    MethodMc => ("Monte-Carlo", "Монте-Карло"),
    BoardsWord => ("boards", "бордов"),
    Combos => ("Combos", "Комбо"),
    Time => ("Time", "Время"),
    Computing => ("Computing…", "Считаю…"),
    PressEnter => ("Press Enter to calculate", "Нажмите Enter, чтобы посчитать"),
    ErrorWord => ("Error", "Ошибка"),
    FieldHint => (
        "Hand: AsAh   Range: QQ+, AKs, KQo:0.8   Board: 2c 7d 9h",
        "Рука: AsAh   Диапазон: QQ+, AKs, KQo:0.8   Борд: 2c 7d 9h"
    ),
    HelpEquity => (
        "Tab/Shift-Tab field · Enter calculate · F1-F3 / PgUp,PgDn tabs · F4 language · Esc quit",
        "Tab/Shift-Tab поле · Enter посчитать · F1-F3 / PgUp,PgDn вкладки · F4 язык · Esc выход"
    ),
    HelpRange => (
        "type a range · F1-F3 / PgUp,PgDn tabs · F4 language · Esc quit",
        "введите диапазон · F1-F3 / PgUp,PgDn вкладки · F4 язык · Esc выход"
    ),
    HelpChecks => (
        "r quick run · f full run (slow) · ↑/↓ select · F1-F3 / PgUp,PgDn tabs · F4 language · Esc quit",
        "r быстрый прогон · f полный (долго) · ↑/↓ выбор · F1-F3 / PgUp,PgDn вкладки · F4 язык · Esc выход"
    ),
    // --- вкладка «Диапазон» ---
    RangeInput => ("Range", "Диапазон"),
    RangeCombosLine => ("Combos", "Комбо"),
    RangeShare => ("Share of all 1326 starting hands", "Доля от всех 1326 стартовых рук"),
    LegendFull => ("full", "полный"),
    LegendPartial => ("≥ 50 %", "≥ 50 %"),
    LegendLow => ("< 50 %", "< 50 %"),
    LegendEmpty => ("not in range", "нет в диапазоне"),
    // --- вкладка «Проверки» ---
    StatusPending => ("not run", "не запускалась"),
    StatusRunning => ("running…", "выполняется…"),
    StatusPassed => ("passed", "пройдена"),
    StatusFailed => ("FAILED", "ПРОВАЛЕНА"),
    FullOnlyTag => ("full", "полный"),
    ChecksHint => (
        "Press r to verify the engine against known poker mathematics.",
        "Нажмите r, чтобы сверить движок с известной математикой покера."
    ),
    Expected => ("expected", "ожидалось"),
    // --- проверки: названия ---
    ChkHandOrder => ("Hand ranking ladder", "Лестница старшинства рук"),
    ChkFiveCard => ("All 2 598 960 five-card hands", "Все 2 598 960 пятикарточных рук"),
    ChkSevenCard => ("All 133 784 560 seven-card hands", "Все 133 784 560 семикарточных рук"),
    ChkMatchups => ("Reference preflop matchups", "Эталонные префлоп-матчапы"),
    ChkInvariants => ("Symmetry and suit invariance", "Симметрия и независимость от мастей"),
    ChkExactMc => ("Exact vs Monte-Carlo agree", "Точный расчёт и Монте-Карло согласуются"),
    ChkDeterminism => ("Monte-Carlo is reproducible", "Монте-Карло воспроизводим"),
    ChkRanges => ("Range notation and consistency", "Нотация диапазонов и согласованность"),
    ChkErrors => ("Invalid input returns errors", "Неверный ввод даёт ошибки"),
    // --- проверки: описания ---
    DescHandOrder => (
        "A fixed ladder from high card up to a royal flush must be strictly increasing; suits never break ties.",
        "Фиксированная лестница от старшей карты до роял-флеша должна строго возрастать; масти ничьи не ломают."
    ),
    DescFiveCard => (
        "Counts every 5-card hand by category and counts distinct strengths. Known truth: 7 462 classes and the classic frequency table.",
        "Считает все 5-карточные руки по категориям и различные силы. Известная истина: 7 462 класса и классическая таблица частот."
    ),
    DescSevenCard => (
        "Counts every 7-card hand by best category and compares with the known Hold'em frequency table. Takes seconds in release builds.",
        "Считает все 7-карточные руки по лучшей комбинации и сверяет с известной таблицей частот холдема. Секунды в release-сборке."
    ),
    DescMatchups => (
        "Exact preflop enumeration of well-known matchups (about 1.7 million boards each).",
        "Точный префлоп-перебор известных матчапов (около 1,7 млн бордов каждый)."
    ),
    DescInvariants => (
        "Swapping hero and villain mirrors the result; relabelling suits changes nothing; outcomes sum to 100 %.",
        "Обмен героя и оппонента зеркалит результат; переименование мастей ничего не меняет; исходы дают 100 %."
    ),
    DescExactMc => (
        "A 200 000-sample Monte-Carlo run must land within 0.6 pp of the exact answer (hand, range and range-vs-range).",
        "Монте-Карло на 200 000 сэмплов должен попасть в 0,6 п.п. от точного ответа (рука, диапазон, диапазон против диапазона)."
    ),
    DescDeterminism => (
        "The same seed gives a bit-identical result, a different seed gives a different one.",
        "Один seed даёт побитово тот же результат, другой seed — другой."
    ),
    DescRanges => (
        "Combo counts, blockers, single-combo range equals hand-vs-hand, range-vs-range symmetry, strict weight parsing.",
        "Число комбо, блокеры, диапазон из одного комбо равен «рука против руки», симметрия диапазонов, строгий разбор весов."
    ),
    DescErrors => (
        "Duplicate cards, wrong board size, too few/many cards, zero samples and blocked ranges are errors, never panics.",
        "Дубли карт, неверный борд, мало/много карт, ноль сэмплов и заблокированный диапазон — ошибки, а не паники."
    ),
    // --- проверки: подписи фактов ---
    LblHands => ("hands", "рук"),
    LblClasses => ("distinct strength classes", "различных классов силы"),
    LblCases => ("cases", "случаев"),
    LblViolations => ("violations", "нарушений"),
    LblStrictlyIncreasing => ("steps strictly increasing", "шагов со строгим возрастанием"),
    LblTiesEqual => ("suit-only differences tie", "разница только в мастях — ничья"),
    LblSameSeed => ("same seed → identical", "тот же seed → идентично"),
    LblOtherSeed => ("other seed → different", "другой seed → иначе"),
    // --- категории рук ---
    CatHighCard => ("High card", "Старшая карта"),
    CatPair => ("Pair", "Пара"),
    CatTwoPair => ("Two pair", "Две пары"),
    CatTrips => ("Three of a kind", "Сет"),
    CatStraight => ("Straight", "Стрит"),
    CatFlush => ("Flush", "Флеш"),
    CatFullHouse => ("Full house", "Фулл-хаус"),
    CatQuads => ("Four of a kind", "Каре"),
    CatStraightFlush => ("Straight flush", "Стрит-флеш"),
    // --- CLI ---
    CliBestFive => ("Best five", "Лучшая пятёрка"),
    CliCategory => ("Hand", "Комбинация"),
    CliChecksSummary => ("Result", "Итог"),
    CliAllPassed => ("all checks passed", "все проверки пройдены"),
    CliSomeFailed => ("SOME CHECKS FAILED", "ЕСТЬ ПРОВАЛЕННЫЕ ПРОВЕРКИ"),
    CliFullHint => (
        "Tip: `lynx check --full` also enumerates every 7-card hand (a few seconds, use a release build).",
        "Подсказка: `lynx check --full` дополнительно перебирает все 7-карточные руки (несколько секунд, нужна release-сборка)."
    ),
    CliBenchEval => ("evaluate, 7 cards", "evaluate, 7 карт"),
    CliBenchExact => ("preflop exact, hand vs hand", "префлоп точно, рука против руки"),
    CliBenchMc => ("range vs range, Monte-Carlo 200k", "диапазон против диапазона, Монте-Карло 200k"),
    CliBenchPerHand => ("ns per hand", "нс на руку"),
    CliUnknownCommand => ("unknown command", "неизвестная команда"),
    CliUnknownOption => ("unknown option", "неизвестная опция"),
    CliUnknownCheck => ("unknown check", "неизвестная проверка"),
    CliAvailableChecks => ("available checks", "доступные проверки"),
    CliMissingArgs => ("missing arguments, see `lynx help`", "не хватает аргументов, см. `lynx help`"),
    CliBadNumber => ("not a number", "не число"),
    CliNoTty => (
        "the terminal UI needs an interactive terminal; try `lynx help`",
        "для TUI нужен интерактивный терминал; попробуйте `lynx help`"
    ),
    FallbackMc => (
        "exact enumeration is too large for this request, using Monte-Carlo",
        "точный перебор слишком велик для этого запроса, использую Монте-Карло"
    ),
}

/// Название категории руки.
pub fn category(lang: Lang, category: HandCategory) -> &'static str {
    t(
        lang,
        match category {
            HandCategory::HighCard => K::CatHighCard,
            HandCategory::Pair => K::CatPair,
            HandCategory::TwoPair => K::CatTwoPair,
            HandCategory::ThreeOfAKind => K::CatTrips,
            HandCategory::Straight => K::CatStraight,
            HandCategory::Flush => K::CatFlush,
            HandCategory::FullHouse => K::CatFullHouse,
            HandCategory::FourOfAKind => K::CatQuads,
            HandCategory::StraightFlush => K::CatStraightFlush,
        },
    )
}

/// Ключ названия категории (для подписей фактов проверок).
pub fn category_key(category: HandCategory) -> K {
    match category {
        HandCategory::HighCard => K::CatHighCard,
        HandCategory::Pair => K::CatPair,
        HandCategory::TwoPair => K::CatTwoPair,
        HandCategory::ThreeOfAKind => K::CatTrips,
        HandCategory::Straight => K::CatStraight,
        HandCategory::Flush => K::CatFlush,
        HandCategory::FullHouse => K::CatFullHouse,
        HandCategory::FourOfAKind => K::CatQuads,
        HandCategory::StraightFlush => K::CatStraightFlush,
    }
}

/// Текст ошибки расчёта.
pub fn eval_error(lang: Lang, error: &EvalError) -> String {
    match (lang, error) {
        (Lang::En, EvalError::NotEnoughCards) => "need 5 to 7 cards".into(),
        (Lang::Ru, EvalError::NotEnoughCards) => "нужно от 5 до 7 карт".into(),
        (Lang::En, EvalError::TooManyCards) => "at most 7 cards are allowed".into(),
        (Lang::Ru, EvalError::TooManyCards) => "допустимо не больше 7 карт".into(),
        (Lang::En, EvalError::DuplicateCard(card)) => format!("card {card} appears twice"),
        (Lang::Ru, EvalError::DuplicateCard(card)) => format!("карта {card} встретилась дважды"),
        (Lang::En, EvalError::BadBoard { cards }) => {
            format!("the board must be empty or 3, 4 or 5 cards, got {cards}")
        }
        (Lang::Ru, EvalError::BadBoard { cards }) => {
            format!("борд должен быть пустым или из 3, 4, 5 карт, получено {cards}")
        }
        (Lang::En, EvalError::NotEnoughRemainingCards) => {
            "not enough cards left in the deck to complete the board".into()
        }
        (Lang::Ru, EvalError::NotEnoughRemainingCards) => "в колоде не хватает карт на борд".into(),
        (Lang::En, EvalError::EmptySamples) => "the number of samples must be positive".into(),
        (Lang::Ru, EvalError::EmptySamples) => "число сэмплов должно быть больше нуля".into(),
        (Lang::En, EvalError::EmptyRange) => "the range is empty or fully blocked".into(),
        (Lang::Ru, EvalError::EmptyRange) => "диапазон пуст или заблокирован".into(),
        (Lang::En, EvalError::ExactTooLarge) => "exact enumeration is too large here".into(),
        (Lang::Ru, EvalError::ExactTooLarge) => "точный перебор здесь слишком велик".into(),
        (Lang::En, EvalError::SamplingFailed) => {
            "could not pick a compatible pair of combos: the ranges overlap almost completely"
                .into()
        }
        (Lang::Ru, EvalError::SamplingFailed) => {
            "не удалось выбрать совместимую пару комбо: диапазоны почти полностью пересекаются"
                .into()
        }
    }
}

/// Текст ошибки диапазона.
pub fn range_error(lang: Lang, error: &RangeError) -> String {
    match (lang, error) {
        (Lang::En, RangeError::BadClass(class)) => format!("unknown range class: {class:?}"),
        (Lang::Ru, RangeError::BadClass(class)) => {
            format!("неизвестный класс диапазона: {class:?}")
        }
        (Lang::En, RangeError::BadWeight(weight)) => {
            format!("bad weight {weight:?}: use 0..1 or 0..100%")
        }
        (Lang::Ru, RangeError::BadWeight(weight)) => {
            format!("некорректный вес {weight:?}: используйте 0..1 или 0..100%")
        }
        (Lang::En, RangeError::Empty) => "empty range".into(),
        (Lang::Ru, RangeError::Empty) => "пустой диапазон".into(),
    }
}

/// Текст ошибки карты.
pub fn card_error(lang: Lang, error: &CardError) -> String {
    match (lang, error) {
        (Lang::En, CardError::BadLength) => "a card is two characters, e.g. As".into(),
        (Lang::Ru, CardError::BadLength) => "карта — два символа, например As".into(),
        (Lang::En, CardError::UnknownRank(c)) => format!("unknown rank: {c:?}"),
        (Lang::Ru, CardError::UnknownRank(c)) => format!("неизвестное достоинство: {c:?}"),
        (Lang::En, CardError::UnknownSuit(c)) => format!("unknown suit: {c:?}"),
        (Lang::Ru, CardError::UnknownSuit(c)) => format!("неизвестная масть: {c:?}"),
    }
}

/// Итог проверок: «пройдено N из M».
pub fn checks_summary(lang: Lang, passed: usize, total: usize) -> String {
    match lang {
        Lang::En => format!("{passed}/{total} passed"),
        Lang::Ru => format!("пройдено {passed} из {total}"),
    }
}

/// Полный текст справки.
pub fn help(lang: Lang) -> &'static str {
    match lang {
        Lang::En => HELP_EN,
        Lang::Ru => HELP_RU,
    }
}

const HELP_EN: &str = "\
lynx — poker equity calculator and self-checks (built on lynx-eval)

USAGE
  lynx [--lang en|ru] [COMMAND]

COMMANDS
  tui                         interactive terminal UI (default in a terminal)
  equity HERO VILLAIN         equity; HERO/VILLAIN are a hand (AsAh) or a range (\"QQ+, AKs\")
      --board \"2c 7d 9h\"      board: 3, 4 or 5 cards
      --dead  \"Kc\"            dead cards
      --mc                    force Monte-Carlo
      --samples N             Monte-Carlo samples (default 200000)
      --seed N                Monte-Carlo seed (default 1)
  eval CARDS...               evaluate 5-7 cards:  lynx eval As Ks Qs Js Ts 2c 3d
  check [ID...] [--full] [-v] verify the engine against known poker mathematics
  check --list                list checks and their ids
  bench                       quick speed measurements
  help                        this text

Language: --lang, otherwise LC_ALL / LC_MESSAGES / LANG (ru* → Russian), else English.
Exit codes: 0 ok, 1 a check failed, 2 bad input.
";

const HELP_RU: &str = "\
lynx — покерный калькулятор эквити и самопроверки (на базе lynx-eval)

ИСПОЛЬЗОВАНИЕ
  lynx [--lang en|ru] [КОМАНДА]

КОМАНДЫ
  tui                         интерактивный терминальный интерфейс (по умолчанию в терминале)
  equity ГЕРОЙ ОППОНЕНТ       эквити; ГЕРОЙ/ОППОНЕНТ — рука (AsAh) или диапазон (\"QQ+, AKs\")
      --board \"2c 7d 9h\"      борд: 3, 4 или 5 карт
      --dead  \"Kc\"            мёртвые карты
      --mc                    принудительно Монте-Карло
      --samples N             число сэмплов Монте-Карло (по умолчанию 200000)
      --seed N                seed Монте-Карло (по умолчанию 1)
  eval КАРТЫ...               оценить 5-7 карт:  lynx eval As Ks Qs Js Ts 2c 3d
  check [ID...] [--full] [-v] сверить движок с известной математикой покера
  check --list                список проверок и их id
  bench                       быстрые замеры скорости
  help                        эта справка

Язык: --lang, иначе LC_ALL / LC_MESSAGES / LANG (ru* → русский), иначе английский.
Коды выхода: 0 — ок, 1 — проверка провалена, 2 — неверный ввод.
";

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cyrillic(text: &str) -> bool {
        text.chars()
            .any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c) || c == 'ё' || c == 'Ё')
    }

    #[test]
    fn every_key_has_both_languages() {
        for &key in K::ALL {
            let en = t(Lang::En, key);
            let ru = t(Lang::Ru, key);
            assert!(!en.is_empty() && !ru.is_empty(), "{key:?} is empty");
            assert!(!has_cyrillic(en), "{key:?}: English text contains Cyrillic");
        }
    }

    #[test]
    fn russian_is_actually_translated() {
        // Допустимые исключения: одинаковые в обоих языках технические строки.
        let same_ok = [K::LegendPartial, K::LegendLow];
        for &key in K::ALL {
            if same_ok.contains(&key) {
                continue;
            }
            assert!(
                has_cyrillic(t(Lang::Ru, key)),
                "{key:?}: Russian text has no Cyrillic: {:?}",
                t(Lang::Ru, key)
            );
        }
    }

    #[test]
    fn help_texts_cover_the_same_commands() {
        for command in [
            "tui",
            "equity",
            "eval",
            "check",
            "bench",
            "help",
            "--board",
            "--dead",
            "--mc",
            "--samples",
            "--seed",
            "--full",
            "--list",
            "--lang",
        ] {
            assert!(HELP_EN.contains(command), "EN help misses {command}");
            assert!(HELP_RU.contains(command), "RU help misses {command}");
        }
    }

    #[test]
    fn language_parsing() {
        assert_eq!(Lang::parse("ru"), Some(Lang::Ru));
        assert_eq!(Lang::parse(" RU "), Some(Lang::Ru));
        assert_eq!(Lang::parse("English"), Some(Lang::En));
        assert_eq!(Lang::parse("de"), None);
        assert_eq!(Lang::En.toggle(), Lang::Ru);
        assert_eq!(Lang::Ru.toggle().toggle(), Lang::Ru);
    }
}
