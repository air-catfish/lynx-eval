//! Разбор пользовательского ввода: карты, рука или диапазон.

use lynx_eval::{Card, CardError, Range, RangeError};

use crate::i18n::{self, Lang};

/// Ошибка разбора ввода.
#[derive(Debug, Clone, PartialEq)]
pub enum InputError {
    /// Поле пустое там, где нужно значение.
    Empty,
    /// Нечётное число символов: карты пишутся парами (`As Kd`).
    OddLength,
    /// Не удалось разобрать карту.
    Card {
        /// Фрагмент ввода.
        token: String,
        /// Причина.
        error: CardError,
    },
    /// Не удалось разобрать диапазон.
    Range(RangeError),
}

impl InputError {
    /// Текст ошибки на выбранном языке.
    pub fn render(&self, lang: Lang) -> String {
        match (lang, self) {
            (Lang::En, InputError::Empty) => "is empty".into(),
            (Lang::Ru, InputError::Empty) => "пусто".into(),
            (Lang::En, InputError::OddLength) => "cards come in pairs, e.g. As Kd".into(),
            (Lang::Ru, InputError::OddLength) => "карты пишутся парами, например As Kd".into(),
            (_, InputError::Card { token, error }) => {
                format!("{token}: {}", i18n::card_error(lang, error))
            }
            (_, InputError::Range(error)) => i18n::range_error(lang, error),
        }
    }
}

/// Одна сторона расчёта: конкретная рука или диапазон.
// Значение короткоживущее и создаётся один раз на расчёт: упаковка в Box ничего не даст.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Side {
    /// Две конкретные карты.
    Hand([Card; 2]),
    /// Диапазон с весами.
    Range(Range),
}

fn stripped(text: &str) -> Vec<char> {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect()
}

/// Список карт: `"2c 7d 9h"`, `"2c7d9h"` и `"2c, 7d, 9h"` — одно и то же. Пустая строка — пустой список.
pub fn parse_cards(text: &str) -> Result<Vec<Card>, InputError> {
    let chars = stripped(text);
    if chars.len() & 1 == 1 {
        return Err(InputError::OddLength);
    }
    chars
        .chunks(2)
        .map(|pair| {
            let token: String = pair.iter().collect();
            Card::parse(&token).map_err(|error| InputError::Card { token, error })
        })
        .collect()
}

fn is_rank_char(c: char) -> bool {
    matches!(
        c.to_ascii_uppercase(),
        '2'..='9' | 'T' | 'J' | 'Q' | 'K' | 'A'
    )
}

/// Похоже ли на попытку записать руку из двух карт («AsKx»): тогда ошибку
/// стоит показать как ошибку карты, а не диапазона.
fn looks_like_hand_attempt(chars: &[char]) -> bool {
    chars.len() == 4
        && chars
            .chunks(2)
            .all(|pair| is_rank_char(pair[0]) && pair[1].is_ascii_alphabetic())
}

/// Рука (`AsAh`, `As Ah`) или диапазон (`QQ+, AKs, KQo:0.8`).
pub fn parse_side(text: &str) -> Result<Side, InputError> {
    if text.trim().is_empty() {
        return Err(InputError::Empty);
    }
    if let Ok(cards) = parse_cards(text)
        && let [first, second] = cards[..]
    {
        return Ok(Side::Hand([first, second]));
    }
    match Range::parse(text) {
        Ok(range) => Ok(Side::Range(range)),
        Err(range_error) => {
            let chars = stripped(text);
            if looks_like_hand_attempt(&chars)
                && let Err(error) = parse_cards(text)
            {
                return Err(error);
            }
            Err(InputError::Range(range_error))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(text: &str) -> Card {
        text.parse().expect("valid card")
    }

    #[test]
    fn cards_accept_any_separator_style() {
        let expected = vec![card("2c"), card("7d"), card("9h")];
        assert_eq!(parse_cards("2c 7d 9h").unwrap(), expected);
        assert_eq!(parse_cards("2c7d9h").unwrap(), expected);
        assert_eq!(parse_cards("2c, 7d,9H").unwrap(), expected);
        assert_eq!(parse_cards("").unwrap(), vec![]);
        assert_eq!(parse_cards("   ").unwrap(), vec![]);
    }

    #[test]
    fn card_errors_are_specific() {
        assert_eq!(parse_cards("2c 7"), Err(InputError::OddLength));
        assert!(matches!(
            parse_cards("2x"),
            Err(InputError::Card {
                error: CardError::UnknownSuit('x'),
                ..
            })
        ));
        assert!(matches!(
            parse_cards("1c"),
            Err(InputError::Card {
                error: CardError::UnknownRank('1'),
                ..
            })
        ));
    }

    #[test]
    fn hand_versus_range_detection() {
        assert_eq!(
            parse_side("AsAh").unwrap(),
            Side::Hand([card("As"), card("Ah")])
        );
        assert_eq!(
            parse_side("as ah").unwrap(),
            Side::Hand([card("As"), card("Ah")])
        );
        assert!(matches!(parse_side("QQ+, AKs").unwrap(), Side::Range(_)));
        // Две пары — это диапазон, хотя без разделителей выглядит как 4 символа.
        assert!(matches!(parse_side("22 33").unwrap(), Side::Range(_)));
        assert!(matches!(parse_side("22,33").unwrap(), Side::Range(_)));
        assert!(matches!(parse_side("AKs").unwrap(), Side::Range(_)));
    }

    #[test]
    fn half_typed_input_gives_a_useful_error() {
        assert_eq!(parse_side(""), Err(InputError::Empty));
        // Похоже на руку с опечаткой в масти — ошибка карты, а не «неизвестный класс».
        assert!(matches!(
            parse_side("AsKx"),
            Err(InputError::Card {
                error: CardError::UnknownSuit('x'),
                ..
            })
        ));
        // Явно диапазон с опечаткой — ошибка диапазона.
        assert!(matches!(
            parse_side("QQ+, AXs"),
            Err(InputError::Range(RangeError::BadClass(_)))
        ));
        assert!(matches!(
            parse_side("AA:1.5"),
            Err(InputError::Range(RangeError::BadWeight(_)))
        ));
    }

    #[test]
    fn errors_render_in_both_languages() {
        let err = parse_side("AsKx").unwrap_err();
        assert!(err.render(Lang::En).contains("unknown suit"));
        assert!(err.render(Lang::Ru).contains("неизвестная масть"));
    }
}
