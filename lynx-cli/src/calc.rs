//! Единая точка расчёта эквити для CLI и TUI: выбирает точный перебор или
//! Монте-Карло и приводит три разных типа результата библиотеки к одному.

use std::time::{Duration, Instant};

use lynx_eval::{
    Card, EvalError, equity_range_vs_range, equity_range_vs_range_mc, equity_vs_hand,
    equity_vs_hand_mc, equity_vs_range, equity_vs_range_mc,
};

use crate::i18n::{self, K, Lang};
use crate::input::{self, InputError, Side};

/// Настройки расчёта.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Число сэмплов Монте-Карло.
    pub samples: u32,
    /// Seed Монте-Карло.
    pub seed: u64,
    /// Принудительно Монте-Карло.
    pub force_mc: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            samples: 200_000,
            seed: 1,
            force_mc: false,
        }
    }
}

/// Результат расчёта с точки зрения героя.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// Доля побед героя.
    pub hero_wins: f64,
    /// Доля сплитов.
    pub ties: f64,
    /// Доля побед оппонента.
    pub villain_wins: f64,
    /// Эквити героя (`wins + ties / 2`).
    pub hero_equity: f64,
    /// Эквити оппонента.
    pub villain_equity: f64,
    /// Число бордов (точный) или сэмплов (Монте-Карло).
    pub samples: u64,
    /// `true` — полный перебор.
    pub exact: bool,
    /// Комбо героя, если он диапазон.
    pub hero_combos: Option<u32>,
    /// Комбо оппонента, если он диапазон.
    pub villain_combos: Option<u32>,
    /// Точный расчёт был невозможен, посчитан Монте-Карло.
    pub fell_back_to_mc: bool,
    /// Затраченное время.
    pub elapsed: Duration,
}

impl Outcome {
    /// Приблизительная 95%-погрешность эквити героя в п.п. (только для Монте-Карло).
    pub fn margin_pp(&self) -> Option<f64> {
        if self.exact || self.samples == 0 {
            return None;
        }
        let p = self.hero_equity.clamp(0.0, 1.0);
        Some(1.96 * (p * (1.0 - p) / self.samples as f64).sqrt() * 100.0)
    }

    fn swapped(mut self) -> Self {
        std::mem::swap(&mut self.hero_wins, &mut self.villain_wins);
        std::mem::swap(&mut self.hero_equity, &mut self.villain_equity);
        std::mem::swap(&mut self.hero_combos, &mut self.villain_combos);
        self
    }
}

/// Поле ввода (для привязки ошибки к месту).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Герой.
    Hero,
    /// Оппонент.
    Villain,
    /// Борд.
    Board,
    /// Мёртвые карты.
    Dead,
}

impl Field {
    /// Название поля на выбранном языке.
    pub fn label(self, lang: Lang) -> &'static str {
        i18n::t(
            lang,
            match self {
                Field::Hero => K::Hero,
                Field::Villain => K::Villain,
                Field::Board => K::Board,
                Field::Dead => K::Dead,
            },
        )
    }
}

/// Ошибка расчёта по тексту.
#[derive(Debug, Clone, PartialEq)]
pub enum CalcError {
    /// Ошибка ввода в конкретном поле.
    Input(Field, InputError),
    /// Ошибка библиотеки.
    Eval(EvalError),
}

impl CalcError {
    /// Текст ошибки на выбранном языке.
    pub fn render(&self, lang: Lang) -> String {
        match self {
            CalcError::Input(field, error) => {
                format!("{}: {}", field.label(lang), error.render(lang))
            }
            CalcError::Eval(error) => i18n::eval_error(lang, error),
        }
    }
}

impl From<EvalError> for CalcError {
    fn from(error: EvalError) -> Self {
        CalcError::Eval(error)
    }
}

/// Расчёт по тексту полей: герой, оппонент, борд, мёртвые карты.
pub fn run_text(
    hero: &str,
    villain: &str,
    board: &str,
    dead: &str,
    options: Options,
) -> Result<Outcome, CalcError> {
    let hero = input::parse_side(hero).map_err(|e| CalcError::Input(Field::Hero, e))?;
    let villain = input::parse_side(villain).map_err(|e| CalcError::Input(Field::Villain, e))?;
    let board = input::parse_cards(board).map_err(|e| CalcError::Input(Field::Board, e))?;
    let dead = input::parse_cards(dead).map_err(|e| CalcError::Input(Field::Dead, e))?;
    Ok(compute(&hero, &villain, &board, &dead, options)?)
}

/// Эквити героя против оппонента для любой комбинации «рука/диапазон».
pub fn compute(
    hero: &Side,
    villain: &Side,
    board: &[Card],
    dead: &[Card],
    options: Options,
) -> Result<Outcome, EvalError> {
    let start = Instant::now();
    let mut outcome = match (hero, villain) {
        (Side::Hand(h), Side::Hand(v)) => {
            let e = if options.force_mc {
                equity_vs_hand_mc(*h, *v, board, dead, options.samples, options.seed)?
            } else {
                equity_vs_hand(*h, *v, board, dead)?
            };
            Outcome {
                hero_wins: e.wins,
                ties: e.ties,
                villain_wins: e.losses,
                hero_equity: e.hero_equity(),
                villain_equity: e.villain_equity(),
                samples: e.samples,
                exact: e.exact,
                hero_combos: None,
                villain_combos: None,
                fell_back_to_mc: false,
                elapsed: Duration::ZERO,
            }
        }
        (Side::Hand(h), Side::Range(r)) => hand_vs_range(*h, r, board, dead, options)?,
        (Side::Range(r), Side::Hand(v)) => hand_vs_range(*v, r, board, dead, options)?.swapped(),
        (Side::Range(a), Side::Range(b)) => {
            let mut fell_back = false;
            let exact = if options.force_mc {
                None
            } else {
                match equity_range_vs_range(a, b, board, dead) {
                    Ok(e) => Some(e),
                    Err(EvalError::ExactTooLarge) => {
                        fell_back = true;
                        None
                    }
                    Err(other) => return Err(other),
                }
            };
            let e = match exact {
                Some(e) => e,
                None => equity_range_vs_range_mc(a, b, board, dead, options.samples, options.seed)?,
            };
            Outcome {
                hero_wins: e.hero_wins,
                ties: e.ties,
                villain_wins: e.villain_wins,
                hero_equity: e.hero_equity,
                villain_equity: e.villain_equity,
                samples: e.samples,
                exact: e.exact,
                hero_combos: Some(e.hero_combos),
                villain_combos: Some(e.villain_combos),
                fell_back_to_mc: fell_back,
                elapsed: Duration::ZERO,
            }
        }
    };
    outcome.elapsed = start.elapsed();
    Ok(outcome)
}

/// Рука героя против диапазона. Результат — с точки зрения руки.
fn hand_vs_range(
    hand: [Card; 2],
    range: &lynx_eval::Range,
    board: &[Card],
    dead: &[Card],
    options: Options,
) -> Result<Outcome, EvalError> {
    let exact_possible = !options.force_mc && board.len() >= 3;
    let e = if exact_possible {
        equity_vs_range(hand, board, range, dead)?
    } else {
        equity_vs_range_mc(hand, board, range, dead, options.samples, options.seed)?
    };
    Ok(Outcome {
        hero_wins: e.wins,
        ties: e.ties,
        villain_wins: e.losses,
        hero_equity: e.hero_equity(),
        villain_equity: e.villain_equity(),
        samples: e.samples,
        exact: e.exact,
        hero_combos: None,
        villain_combos: Some(e.combos),
        fell_back_to_mc: !options.force_mc && !exact_possible,
        elapsed: Duration::ZERO,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hero: &str, villain: &str, board: &str) -> Outcome {
        run_text(hero, villain, board, "", Options::default()).expect("calc")
    }

    #[test]
    fn hand_vs_hand_preflop_is_exact_and_known() {
        let out = run("AsAh", "KsKd", "");
        assert!(out.exact);
        assert_eq!(out.samples, 1_712_304);
        assert!(
            (out.hero_equity - 0.8195).abs() < 0.0002,
            "{}",
            out.hero_equity
        );
        assert!((out.hero_wins + out.ties + out.villain_wins - 1.0).abs() < 1e-9);
    }

    #[test]
    fn swapping_sides_mirrors_the_result_for_every_mode() {
        let board = "2c 7d 9h";
        for (a, b) in [
            ("AsAh", "KsKd"),
            ("AsAh", "KK"),
            ("QQ+, AKs", "AhKh"),
            ("QQ+, AKs", "JJ, TT, AQs+"),
        ] {
            let forward = run(a, b, board);
            let backward = run(b, a, board);
            assert!(
                (forward.hero_equity - backward.villain_equity).abs() < 1e-9,
                "{a} vs {b}"
            );
            assert!((forward.hero_wins - backward.villain_wins).abs() < 1e-9);
            assert_eq!(forward.hero_combos, backward.villain_combos);
        }
    }

    #[test]
    fn preflop_ranges_fall_back_to_monte_carlo_with_a_margin() {
        let out = run("AsAh", "22+, A2s+, KQo", "");
        assert!(!out.exact);
        assert!(out.fell_back_to_mc);
        assert!(out.margin_pp().expect("mc margin") < 0.5);
        let forced = run_text(
            "AsAh",
            "KsKd",
            "",
            "",
            Options {
                force_mc: true,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(!forced.exact && !forced.fell_back_to_mc);
    }

    #[test]
    fn errors_name_the_field_and_the_language() {
        let err = run_text("AsAh", "AsKd", "", "", Options::default()).unwrap_err();
        assert_eq!(
            err,
            CalcError::Eval(EvalError::DuplicateCard("As".parse().unwrap()))
        );
        assert!(err.render(Lang::Ru).contains("дважды"));
        let err = run_text("AsAh", "KK", "2c 7d", "", Options::default()).unwrap_err();
        assert!(err.render(Lang::En).contains("board"));
        let err = run_text("AsAh", "KK", "2z", "", Options::default()).unwrap_err();
        assert!(err.render(Lang::Ru).starts_with("Борд:"));
        let err = run_text("AsAh", "AXs", "", "", Options::default()).unwrap_err();
        assert!(err.render(Lang::En).starts_with("Villain:"));
    }
}
