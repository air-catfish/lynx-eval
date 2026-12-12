//! Отрисовка. Чистые функции от `App`: удобно тестировать через `TestBackend`.

use lynx_eval::Range;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Gauge, Paragraph, Tabs, Wrap};

use super::app::{App, CheckStatus, EqState, FIELD_COUNT, Tab};
use crate::calc::Field;
use crate::checks;
use crate::i18n::{self, K, Lang, t};

const RANKS: &[u8; 13] = b"23456789TJQKA";
const FIELDS: [Field; FIELD_COUNT] = [Field::Hero, Field::Villain, Field::Board, Field::Dead];

/// Нарисовать весь экран.
pub fn draw(frame: &mut Frame, app: &App) {
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let titles: Vec<Line> = [K::TabEquity, K::TabRange, K::TabChecks]
        .iter()
        .enumerate()
        .map(|(i, key)| Line::from(format!(" F{} {} ", i + 1, t(app.lang, *key))))
        .collect();
    let tabs = Tabs::new(titles)
        .select(app.tab.index())
        .highlight_style(
            Style::new()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .block(
            Block::bordered()
                .title(Line::from(format!(" {} ", t(app.lang, K::AppTitle))))
                .title_top(Line::from(format!(" [{}] F4 ", app.lang.code())).right_aligned()),
        );
    frame.render_widget(tabs, head);

    match app.tab {
        Tab::Equity => draw_equity(frame, body, app),
        Tab::Range => draw_range(frame, body, app),
        Tab::Checks => draw_checks(frame, body, app),
    }

    let help = match app.tab {
        Tab::Equity => K::HelpEquity,
        Tab::Range => K::HelpRange,
        Tab::Checks => K::HelpChecks,
    };
    frame.render_widget(
        Paragraph::new(t(app.lang, help)).style(Style::new().fg(Color::DarkGray)),
        foot,
    );
}

fn dim() -> Style {
    Style::new().fg(Color::DarkGray)
}

// ----------------------------------------------------------------------------
// Эквити
// ----------------------------------------------------------------------------

fn input_line<'a>(label: &str, value: &'a str, focused: bool, width: usize) -> Line<'a> {
    let label_style = if focused {
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)
    } else {
        Style::new()
    };
    let pad = width.saturating_sub(label.chars().count());
    let mut spans = vec![
        Span::styled(format!("{label}{}", " ".repeat(pad)), label_style),
        Span::raw(": "),
        Span::styled(value.to_string(), Style::new().add_modifier(Modifier::BOLD)),
    ];
    if focused {
        spans.push(Span::styled(
            "▏",
            Style::new()
                .fg(Color::Cyan)
                .add_modifier(Modifier::SLOW_BLINK),
        ));
    }
    Line::from(spans)
}

fn draw_equity(frame: &mut Frame, area: Rect, app: &App) {
    let [fields_area, result_area] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(0)]).areas(area);

    let label_w = FIELDS
        .iter()
        .map(|f| f.label(app.lang).chars().count())
        .max()
        .unwrap_or(8);
    let mut lines: Vec<Line> = FIELDS
        .iter()
        .enumerate()
        .map(|(i, field)| {
            input_line(
                field.label(app.lang),
                &app.fields[i],
                app.focus == i,
                label_w,
            )
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::styled(t(app.lang, K::FieldHint), dim()));
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::bordered().title(format!(" {} ", t(app.lang, K::Equity)))),
        fields_area,
    );

    let block = Block::bordered();
    let inner = block.inner(result_area);
    frame.render_widget(block, result_area);
    match &app.equity {
        EqState::Idle => frame.render_widget(
            Paragraph::new(t(app.lang, K::PressEnter)).style(dim()),
            inner,
        ),
        EqState::Running => frame.render_widget(
            Paragraph::new(t(app.lang, K::Computing)).style(Style::new().fg(Color::Yellow)),
            inner,
        ),
        EqState::Error(error) => frame.render_widget(
            Paragraph::new(format!(
                "{}: {}",
                t(app.lang, K::ErrorWord),
                error.render(app.lang)
            ))
            .style(Style::new().fg(Color::Red))
            .wrap(Wrap { trim: true }),
            inner,
        ),
        EqState::Done(out) => draw_outcome(frame, inner, app.lang, out),
    }
}

fn gauge<'a>(label: String, ratio: f64, color: Color) -> Gauge<'a> {
    Gauge::default()
        .ratio(ratio.clamp(0.0, 1.0))
        .label(label)
        .use_unicode(true)
        .gauge_style(Style::new().fg(color).bg(Color::DarkGray))
}

fn draw_outcome(frame: &mut Frame, area: Rect, lang: Lang, out: &crate::calc::Outcome) {
    let [hero, villain, _gap, details] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(area);
    frame.render_widget(
        gauge(
            format!("{} {:.2} %", t(lang, K::Hero), out.hero_equity * 100.0),
            out.hero_equity,
            Color::Green,
        ),
        hero,
    );
    frame.render_widget(
        gauge(
            format!(
                "{} {:.2} %",
                t(lang, K::Villain),
                out.villain_equity * 100.0
            ),
            out.villain_equity,
            Color::Red,
        ),
        villain,
    );

    let row = |key: K, value: f64| {
        Line::from(vec![
            Span::raw(format!("{:<22}", t(lang, key))),
            Span::styled(
                format!("{:>7.2} %", value * 100.0),
                Style::new().add_modifier(Modifier::BOLD),
            ),
        ])
    };
    let samples = crate::numfmt::group(out.samples);
    let method = if out.exact {
        format!(
            "{} · {samples} {}",
            t(lang, K::MethodExact),
            t(lang, K::BoardsWord)
        )
    } else {
        let margin = out
            .margin_pp()
            .map(|m| format!(" · ±{m:.2} pp"))
            .unwrap_or_default();
        format!("{} · {samples}{margin}", t(lang, K::MethodMc))
    };
    let mut lines = vec![
        row(K::HeroWins, out.hero_wins),
        row(K::Split, out.ties),
        row(K::VillainWins, out.villain_wins),
        Line::from(""),
        Line::from(format!("{}: {method}", t(lang, K::Method))),
    ];
    if out.fell_back_to_mc {
        lines.push(Line::styled(
            format!("  {}", t(lang, K::FallbackMc)),
            Style::new().fg(Color::Yellow),
        ));
    }
    if out.hero_combos.is_some() || out.villain_combos.is_some() {
        let show = |c: Option<u32>| c.map_or("1".to_string(), |n| n.to_string());
        lines.push(Line::from(format!(
            "{}: {} {} / {} {}",
            t(lang, K::Combos),
            t(lang, K::Hero),
            show(out.hero_combos),
            t(lang, K::Villain),
            show(out.villain_combos)
        )));
    }
    let ms = out.elapsed.as_secs_f64() * 1000.0;
    lines.push(Line::from(format!("{}: {ms:.1} ms", t(lang, K::Time))));
    frame.render_widget(Paragraph::new(lines), details);
}

// ----------------------------------------------------------------------------
// Диапазон
// ----------------------------------------------------------------------------

/// Сетка 13×13 в порядке «туз сверху слева»: подпись клетки и вес `0..=1000`.
///
/// Пары — на диагонали, suited — выше диагонали, offsuit — ниже.
pub fn range_grid(range: &Range) -> Vec<Vec<(String, u16)>> {
    let matrix = range.matrix();
    (0..13)
        .map(|r| {
            (0..13)
                .map(|c| {
                    let (row, col) = (12 - r, 12 - c);
                    let label = if row == col {
                        format!("{0}{0}", RANKS[row] as char)
                    } else if row > col {
                        format!("{}{}s", RANKS[row] as char, RANKS[col] as char)
                    } else {
                        format!("{}{}o", RANKS[col] as char, RANKS[row] as char)
                    };
                    (label, matrix[row * 13 + col])
                })
                .collect()
        })
        .collect()
}

/// Доля диапазона от всех 1326 стартовых рук с учётом весов, в процентах.
pub fn range_share_percent(range: &Range) -> f64 {
    let matrix = range.matrix();
    let mut weighted = 0.0;
    for row in 0..13 {
        for col in 0..13 {
            let combos = if row == col {
                6.0
            } else if row > col {
                4.0
            } else {
                12.0
            };
            weighted += f64::from(matrix[row * 13 + col]) / 1000.0 * combos;
        }
    }
    weighted / 1326.0 * 100.0
}

fn weight_style(weight: u16) -> Style {
    match weight {
        0 => Style::new().fg(Color::DarkGray),
        950.. => Style::new().fg(Color::Black).bg(Color::Green),
        500.. => Style::new().fg(Color::Black).bg(Color::Yellow),
        _ => Style::new().fg(Color::White).bg(Color::Blue),
    }
}

fn draw_range(frame: &mut Frame, area: Rect, app: &App) {
    let [input_area, main] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let parsed = app.parsed_range();
    let input = Paragraph::new(Line::from(vec![
        Span::styled(
            app.range_text.clone(),
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "▏",
            Style::new()
                .fg(Color::Cyan)
                .add_modifier(Modifier::SLOW_BLINK),
        ),
    ]))
    .block(Block::bordered().title(format!(" {} ", t(app.lang, K::RangeInput))));
    frame.render_widget(input, input_area);

    let [grid_area, side] =
        Layout::horizontal([Constraint::Length(58), Constraint::Min(0)]).areas(main);
    match parsed {
        Ok(range) => {
            let mut lines = vec![Line::styled(
                format!(
                    "   {}",
                    RANKS
                        .iter()
                        .rev()
                        // буква ранга — над серединой клетки (колонка 3 + 4·c)
                        .map(|r| format!("{}   ", *r as char))
                        .collect::<String>()
                ),
                dim(),
            )];
            for (r, row) in range_grid(&range).iter().enumerate() {
                let mut spans = vec![Span::styled(format!("{} ", RANKS[12 - r] as char), dim())];
                for (label, weight) in row {
                    spans.push(Span::styled(format!("{label:<3}"), weight_style(*weight)));
                    spans.push(Span::raw(" "));
                }
                lines.push(Line::from(spans));
            }
            frame.render_widget(Paragraph::new(lines), grid_area);

            let share = range_share_percent(&range);
            let stats = vec![
                Line::from(format!(
                    "{}: {}",
                    t(app.lang, K::RangeCombosLine),
                    range.combo_count(&[])
                )),
                Line::from(vec![
                    Span::raw(format!("{}: ", t(app.lang, K::RangeShare))),
                    Span::styled(
                        format!("{share:.1} %"),
                        Style::new().add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("AA ", weight_style(1000)),
                    Span::raw(format!(" {}", t(app.lang, K::LegendFull))),
                ]),
                Line::from(vec![
                    Span::styled("AA ", weight_style(500)),
                    Span::raw(format!(" {}", t(app.lang, K::LegendPartial))),
                ]),
                Line::from(vec![
                    Span::styled("AA ", weight_style(100)),
                    Span::raw(format!(" {}", t(app.lang, K::LegendLow))),
                ]),
                Line::from(vec![
                    Span::styled("AA ", weight_style(0)),
                    Span::raw(format!(" {}", t(app.lang, K::LegendEmpty))),
                ]),
            ];
            frame.render_widget(Paragraph::new(stats).wrap(Wrap { trim: true }), side);
        }
        Err(error) => {
            let message = i18n::range_error(app.lang, &error);
            frame.render_widget(
                Paragraph::new(format!("{}: {message}", t(app.lang, K::ErrorWord)))
                    .style(Style::new().fg(Color::Red))
                    .wrap(Wrap { trim: true }),
                main,
            );
        }
    }
}

// ----------------------------------------------------------------------------
// Проверки
// ----------------------------------------------------------------------------

fn draw_checks(frame: &mut Frame, area: Rect, app: &App) {
    let [summary, main] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let (passed, done) = app.check_totals();
    let summary_line = if done == 0 {
        Line::styled(t(app.lang, K::ChecksHint), dim())
    } else {
        let color = if passed == done {
            Color::Green
        } else {
            Color::Red
        };
        Line::styled(
            format!(
                "{}: {}",
                t(app.lang, K::CliChecksSummary),
                i18n::checks_summary(app.lang, passed, done)
            ),
            Style::new().fg(color).add_modifier(Modifier::BOLD),
        )
    };
    frame.render_widget(Paragraph::new(summary_line), summary);

    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Length(48), Constraint::Min(0)]).areas(main);

    let items: Vec<Line> = app
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let (icon, style, suffix) = match &row.status {
                CheckStatus::Pending => ("·", dim(), String::new()),
                CheckStatus::Running(p) => (
                    "◌",
                    Style::new().fg(Color::Yellow),
                    format!(" {:>3.0} %", p * 100.0),
                ),
                CheckStatus::Done(r) if r.passed => (
                    "✓",
                    Style::new().fg(Color::Green),
                    format!(" {} ms", r.elapsed.as_millis()),
                ),
                CheckStatus::Done(r) => (
                    "✗",
                    Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
                    format!(" {} ms", r.elapsed.as_millis()),
                ),
            };
            let tag = if row.def.full_only {
                format!(" ({})", t(app.lang, K::FullOnlyTag))
            } else {
                String::new()
            };
            let mut line = Line::from(vec![
                Span::styled(format!("{icon} "), style),
                Span::raw(format!("{}{tag}", t(app.lang, row.def.name))),
                Span::styled(suffix, dim()),
            ]);
            if i == app.selected {
                line = line.style(Style::new().add_modifier(Modifier::REVERSED));
            }
            line
        })
        .collect();
    frame.render_widget(Paragraph::new(items).block(Block::bordered()), list_area);

    let row = &app.rows[app.selected.min(app.rows.len() - 1)];
    let mut lines = vec![
        Line::styled(
            t(app.lang, row.def.name),
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Line::styled(t(app.lang, row.def.desc), dim()),
        Line::from(""),
    ];
    match &row.status {
        CheckStatus::Pending => lines.push(Line::styled(t(app.lang, K::StatusPending), dim())),
        CheckStatus::Running(_) => lines.push(Line::styled(
            t(app.lang, K::StatusRunning),
            Style::new().fg(Color::Yellow),
        )),
        CheckStatus::Done(result) => {
            let (word, color) = if result.passed {
                (K::StatusPassed, Color::Green)
            } else {
                (K::StatusFailed, Color::Red)
            };
            lines.push(Line::styled(
                t(app.lang, word),
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            ));
            for fact in &result.facts {
                let (mark, style) = if fact.ok {
                    ("✓ ", Style::new().fg(Color::Green))
                } else {
                    ("✗ ", Style::new().fg(Color::Red))
                };
                lines.push(Line::from(vec![
                    Span::styled(mark, style),
                    Span::raw(checks::render_fact(app.lang, fact)),
                ]));
            }
        }
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(Block::bordered()),
        detail_area,
    );
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::tui::app::EqState;

    fn flatten(buf: &Buffer) -> String {
        let area = buf.area;
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn render(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal.draw(|frame| draw(frame, app)).expect("draw");
        flatten(terminal.backend().buffer())
    }

    fn settle(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while matches!(app.equity, EqState::Running) {
            app.poll();
            assert!(Instant::now() < deadline, "equity timeout");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn every_tab_renders_in_both_languages() {
        for (lang, equity, range, checks) in [
            (Lang::En, "Equity", "Range", "Checks"),
            (Lang::Ru, "Эквити", "Диапазон", "Проверки"),
        ] {
            let mut app = App::new(lang);
            for tab in Tab::ALL {
                app.tab = tab;
                let screen = render(&app, 100, 30);
                assert!(
                    screen.contains(t(lang, K::AppTitle)),
                    "{lang:?} {tab:?}: title"
                );
                for word in [equity, range, checks] {
                    assert!(screen.contains(word), "{lang:?} {tab:?}: tab title {word}");
                }
            }
        }
    }

    #[test]
    fn equity_tab_shows_localized_fields_and_the_result() {
        let mut app = App::new(Lang::En);
        app.start_equity();
        settle(&mut app);
        let en = render(&app, 100, 30);
        assert!(en.contains("Hero") && en.contains("Villain") && en.contains("Board"));
        assert!(en.contains("81.95 %"), "{en}");
        assert!(en.contains("exact (every board)"));
        // Язык меняется без пересчёта: результат тот же, подписи другие.
        app.on_key(KeyEvent::new(KeyCode::F(4), KeyModifiers::NONE));
        let ru = render(&app, 100, 30);
        assert!(ru.contains("Герой") && ru.contains("Оппонент") && ru.contains("Борд"));
        assert!(ru.contains("81.95 %"));
        assert!(ru.contains("точный (все борды)"));
    }

    #[test]
    fn errors_are_shown_in_the_selected_language() {
        let mut app = App::new(Lang::Ru);
        app.fields[0] = "AsAh".into();
        app.fields[1] = "AsKd".into();
        app.start_equity();
        settle(&mut app);
        let screen = render(&app, 100, 30);
        assert!(
            screen.contains("Ошибка") && screen.contains("дважды"),
            "{screen}"
        );
    }

    #[test]
    fn range_grid_has_the_standard_layout() {
        let range = Range::parse("AA, AKs, KQo:0.5").expect("range");
        let grid = range_grid(&range);
        assert_eq!(grid.len(), 13);
        assert!(grid.iter().all(|row| row.len() == 13));
        assert_eq!(grid[0][0], ("AA".to_string(), 1000), "top-left is AA");
        assert_eq!(grid[12][12].0, "22", "bottom-right is 22");
        assert_eq!(
            grid[0][1],
            ("AKs".to_string(), 1000),
            "suited above the diagonal"
        );
        assert_eq!(
            grid[1][0],
            ("AKo".to_string(), 0),
            "offsuit below the diagonal"
        );
        assert_eq!(grid[2][1], ("KQo".to_string(), 500), "weights are kept");
        assert_eq!(grid[1][2], ("KQs".to_string(), 0));
        // Каждая из 169 подписей уникальна.
        let mut labels: Vec<&str> = grid.iter().flatten().map(|(l, _)| l.as_str()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 169);
    }

    #[test]
    fn range_share_counts_combos_and_weights() {
        let share = |text: &str| range_share_percent(&Range::parse(text).expect("range"));
        assert!((share("AA") - 6.0 / 1326.0 * 100.0).abs() < 1e-9);
        assert!((share("AKs") - 4.0 / 1326.0 * 100.0).abs() < 1e-9);
        assert!((share("AKo") - 12.0 / 1326.0 * 100.0).abs() < 1e-9);
        assert!((share("AA:0.5") - 3.0 / 1326.0 * 100.0).abs() < 1e-9);
        let everything = Range::from_matrix([1000; 169]);
        assert!((range_share_percent(&everything) - 100.0).abs() < 1e-9);
        assert_eq!(everything.combo_count(&[]), 1326);
        let half = Range::from_matrix([500; 169]);
        assert!((range_share_percent(&half) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn grid_header_is_aligned_with_cells() {
        let mut app = App::new(Lang::En);
        app.tab = Tab::Range;
        app.range_text = "AA, AKs".into();
        let screen = render(&app, 100, 30);
        let lines: Vec<Vec<char>> = screen.lines().map(|l| l.chars().collect()).collect();
        let header = lines
            .iter()
            .position(|l| l.iter().collect::<String>().contains("A   K   Q"))
            .expect("header row");
        let first_row = &lines[header + 1];
        // Метка строки «A», затем клетки: «AA» с колонки 2 и «AKs» с колонки 6.
        assert_eq!(first_row[0], 'A');
        assert_eq!(first_row[2..4].iter().collect::<String>(), "AA");
        assert_eq!(first_row[6..9].iter().collect::<String>(), "AKs");
        // Буква заголовка стоит над серединой клетки: колонки 3 и 7.
        assert_eq!(lines[header][3], 'A');
        assert_eq!(lines[header][7], 'K');
        assert_eq!(lines[header][11], 'Q');
    }

    #[test]
    fn range_tab_draws_grid_stats_and_errors() {
        let mut app = App::new(Lang::En);
        app.tab = Tab::Range;
        app.range_text = "QQ+, AKs".into();
        let screen = render(&app, 100, 30);
        assert!(screen.contains("AA") && screen.contains("AKs") && screen.contains("22"));
        assert!(screen.contains("Combos: 22"), "{screen}");
        assert!(screen.contains("1.7 %"), "22/1326 = 1.66 %: {screen}");
        app.lang = Lang::Ru;
        assert!(render(&app, 100, 30).contains("Комбо: 22"));
        app.range_text = "QQ+, ZZ".into();
        let broken = render(&app, 100, 30);
        assert!(broken.contains("Ошибка"), "{broken}");
        assert!(!broken.contains("AKs"), "no stale grid next to an error");
    }

    #[test]
    fn checks_tab_lists_every_check_and_marks_full_only() {
        let mut app = App::new(Lang::En);
        app.tab = Tab::Checks;
        let screen = render(&app, 110, 30);
        for def in checks::DEFS {
            assert!(screen.contains(t(Lang::En, def.name)), "missing {}", def.id);
        }
        assert!(screen.contains("(full)"));
        assert!(screen.contains("not run"));
    }

    #[test]
    fn failed_check_is_shown_as_failed_with_expected_value() {
        use crate::checks::{CheckResult, Fact, Label};
        let mut app = App::new(Lang::En);
        app.tab = Tab::Checks;
        app.rows[0].status = crate::tui::app::CheckStatus::Done(CheckResult {
            passed: false,
            facts: vec![Fact {
                label: Label::Key(K::LblHands),
                got: "5".into(),
                expected: Some("6".into()),
                ok: false,
            }],
            elapsed: Duration::from_millis(3),
        });
        let screen = render(&app, 110, 30);
        assert!(screen.contains("FAILED"), "{screen}");
        assert!(screen.contains("hands: 5 (expected 6)"), "{screen}");
        assert!(screen.contains("0/1 passed"));
        app.lang = Lang::Ru;
        let ru = render(&app, 110, 30);
        assert!(ru.contains("ПРОВАЛЕНА") && ru.contains("ожидалось 6"));
    }

    #[test]
    fn survives_tiny_and_huge_terminals() {
        let mut app = App::new(Lang::Ru);
        for tab in Tab::ALL {
            app.tab = tab;
            for (w, h) in [(1, 1), (10, 3), (20, 5), (40, 12), (200, 60)] {
                let _ = render(&app, w, h);
            }
        }
    }
}
