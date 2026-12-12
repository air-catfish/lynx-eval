//! Состояние TUI и обработка клавиш. Тяжёлая работа идёт в потоках, UI не блокируется.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use lynx_eval::{Range, RangeError};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::calc::{self, CalcError, Options, Outcome};
use crate::checks::{self, CheckResult, Def};
use crate::i18n::Lang;

/// Вкладки.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    /// Эквити.
    Equity,
    /// Диапазон (сетка 13×13).
    Range,
    /// Самопроверки.
    Checks,
}

impl Tab {
    /// Порядок вкладок.
    pub const ALL: [Tab; 3] = [Tab::Equity, Tab::Range, Tab::Checks];

    /// Номер вкладки.
    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    fn step(self, delta: isize) -> Tab {
        let n = Tab::ALL.len() as isize;
        Tab::ALL[(self.index() as isize + delta).rem_euclid(n) as usize]
    }
}

/// Состояние расчёта эквити.
#[derive(Debug, Clone, PartialEq)]
pub enum EqState {
    /// Ещё не считали.
    Idle,
    /// Считается в фоне.
    Running,
    /// Готово.
    Done(Outcome),
    /// Ошибка (текст строится при показе, поэтому язык переключается на лету).
    Error(CalcError),
}

/// Состояние одной проверки.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckStatus {
    /// Не запускалась.
    Pending,
    /// Выполняется, прогресс `0..=1`.
    Running(f32),
    /// Завершена.
    Done(CheckResult),
}

/// Строка списка проверок.
pub struct CheckRow {
    /// Описание проверки.
    pub def: &'static Def,
    /// Текущее состояние.
    pub status: CheckStatus,
}

enum Msg {
    Equity(u64, Result<Outcome, CalcError>),
    CheckProgress(u64, usize, f32),
    CheckDone(u64, usize, CheckResult),
    ChecksFinished(u64),
}

/// Число полей ввода на вкладке «Эквити»: герой, оппонент, борд, мёртвые карты.
pub const FIELD_COUNT: usize = 4;

/// Всё состояние приложения.
pub struct App {
    /// Язык интерфейса.
    pub lang: Lang,
    /// Текущая вкладка.
    pub tab: Tab,
    /// Поля вкладки «Эквити».
    pub fields: [String; FIELD_COUNT],
    /// Номер поля в фокусе.
    pub focus: usize,
    /// Результат расчёта.
    pub equity: EqState,
    /// Текст диапазона на вкладке «Диапазон».
    pub range_text: String,
    /// Проверки.
    pub rows: Vec<CheckRow>,
    /// Выбранная строка проверок.
    pub selected: usize,
    /// Идёт прогон проверок.
    pub checks_running: bool,
    /// Пора выходить.
    pub should_quit: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    job: u64,
}

impl App {
    /// Новое приложение с примерами в полях.
    pub fn new(lang: Lang) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            lang,
            tab: Tab::Equity,
            fields: ["AsAh".into(), "KsKd".into(), String::new(), String::new()],
            focus: 0,
            equity: EqState::Idle,
            range_text: "22+, A2s+, K9s+, QTs+, JTs, ATo+, KQo".into(),
            rows: checks::DEFS
                .iter()
                .map(|def| CheckRow {
                    def,
                    status: CheckStatus::Pending,
                })
                .collect(),
            selected: 0,
            checks_running: false,
            should_quit: false,
            tx,
            rx,
            job: 0,
        }
    }

    /// Диапазон из текста вкладки «Диапазон».
    pub fn parsed_range(&self) -> Result<Range, RangeError> {
        if self.range_text.trim().is_empty() {
            return Err(RangeError::Empty);
        }
        Range::parse(&self.range_text)
    }

    /// Обработать нажатие клавиши.
    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('c') if ctrl => self.should_quit = true,
            KeyCode::F(1) => self.tab = Tab::Equity,
            KeyCode::F(2) => self.tab = Tab::Range,
            KeyCode::F(3) => self.tab = Tab::Checks,
            KeyCode::F(4) => self.lang = self.lang.toggle(),
            KeyCode::Char('l') if ctrl => self.lang = self.lang.toggle(),
            KeyCode::PageDown => self.tab = self.tab.step(1),
            KeyCode::PageUp => self.tab = self.tab.step(-1),
            _ => match self.tab {
                Tab::Equity => self.key_equity(key),
                Tab::Range => {
                    let mut text = std::mem::take(&mut self.range_text);
                    edit(&mut text, key);
                    self.range_text = text;
                }
                Tab::Checks => self.key_checks(key),
            },
        }
    }

    fn key_equity(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab | KeyCode::Down => self.focus = (self.focus + 1) % FIELD_COUNT,
            KeyCode::BackTab | KeyCode::Up => {
                self.focus = (self.focus + FIELD_COUNT - 1) % FIELD_COUNT;
            }
            KeyCode::Enter => self.start_equity(),
            _ => {
                let mut text = std::mem::take(&mut self.fields[self.focus]);
                edit(&mut text, key);
                self.fields[self.focus] = text;
            }
        }
    }

    fn key_checks(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('r') | KeyCode::Enter => self.start_checks(false),
            KeyCode::Char('f') => self.start_checks(true),
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(self.rows.len() - 1),
            _ => {}
        }
    }

    /// Запустить расчёт эквити в фоне. Устаревшие результаты отбрасываются.
    pub fn start_equity(&mut self) {
        self.job += 1;
        let job = self.job;
        self.equity = EqState::Running;
        let [hero, villain, board, dead] = self.fields.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = calc::run_text(&hero, &villain, &board, &dead, Options::default());
            let _ = tx.send(Msg::Equity(job, result));
        });
    }

    /// Запустить проверки в фоне (`full` — включая перебор всех 7-карточных рук).
    pub fn start_checks(&mut self, full: bool) {
        if self.checks_running {
            return;
        }
        self.job += 1;
        let job = self.job;
        self.checks_running = true;
        let mut todo = Vec::new();
        for (index, row) in self.rows.iter_mut().enumerate() {
            if full || !row.def.full_only {
                row.status = CheckStatus::Pending;
                todo.push((index, row.def));
            }
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            for (index, def) in todo {
                let tx_progress = tx.clone();
                let mut last = -1i32;
                let mut progress = move |p: f32| {
                    let step = (p * 50.0) as i32;
                    if step != last {
                        last = step;
                        let _ = tx_progress.send(Msg::CheckProgress(job, index, p));
                    }
                };
                let _ = tx.send(Msg::CheckProgress(job, index, 0.0));
                let result = checks::run(def, &mut progress);
                let _ = tx.send(Msg::CheckDone(job, index, result));
            }
            let _ = tx.send(Msg::ChecksFinished(job));
        });
    }

    /// Забрать готовые сообщения фоновых потоков.
    pub fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Equity(job, result) if job == self.job => {
                    self.equity = match result {
                        Ok(outcome) => EqState::Done(outcome),
                        Err(error) => EqState::Error(error),
                    };
                }
                Msg::CheckProgress(job, index, p) if job == self.job => {
                    self.rows[index].status = CheckStatus::Running(p);
                }
                Msg::CheckDone(job, index, result) if job == self.job => {
                    self.rows[index].status = CheckStatus::Done(result);
                }
                Msg::ChecksFinished(job) if job == self.job => self.checks_running = false,
                _ => {} // результат устаревшего запуска
            }
        }
    }

    /// Сколько проверок завершено успешно / сколько завершено вообще.
    pub fn check_totals(&self) -> (usize, usize) {
        let done: Vec<&CheckResult> = self
            .rows
            .iter()
            .filter_map(|r| match &r.status {
                CheckStatus::Done(res) => Some(res),
                _ => None,
            })
            .collect();
        (done.iter().filter(|r| r.passed).count(), done.len())
    }
}

/// Минимальный редактор строки: символы, Backspace, Ctrl-U.
fn edit(text: &mut String, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('u') if ctrl => text.clear(),
        KeyCode::Char(c) if !ctrl => text.push(c),
        KeyCode::Backspace => {
            text.pop();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            app.on_key(key(KeyCode::Char(c)));
        }
    }

    fn wait(app: &mut App, what: &str, mut done: impl FnMut(&App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            app.poll();
            if done(app) {
                return;
            }
            assert!(Instant::now() < deadline, "timeout waiting for: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn typing_editing_and_focus() {
        let mut app = App::new(Lang::En);
        assert_eq!(app.focus, 0);
        app.on_key(ctrl('u'));
        assert_eq!(app.fields[0], "");
        type_text(&mut app, "KhKd");
        assert_eq!(app.fields[0], "KhKd");
        app.on_key(key(KeyCode::Backspace));
        assert_eq!(app.fields[0], "KhK");
        app.on_key(key(KeyCode::Tab));
        assert_eq!(app.focus, 1);
        app.on_key(key(KeyCode::BackTab));
        app.on_key(key(KeyCode::BackTab));
        assert_eq!(app.focus, FIELD_COUNT - 1, "focus wraps backwards");
        type_text(&mut app, "As");
        assert_eq!(app.fields[3], "As");
        assert_eq!(app.fields[0], "KhK", "other fields untouched");
    }

    #[test]
    fn tabs_language_and_quit_keys() {
        let mut app = App::new(Lang::En);
        app.on_key(key(KeyCode::F(2)));
        assert_eq!(app.tab, Tab::Range);
        app.on_key(key(KeyCode::F(3)));
        assert_eq!(app.tab, Tab::Checks);
        app.on_key(key(KeyCode::PageDown));
        assert_eq!(app.tab, Tab::Equity, "wraps forwards");
        app.on_key(key(KeyCode::PageUp));
        assert_eq!(app.tab, Tab::Checks, "wraps backwards");
        app.on_key(key(KeyCode::F(1)));
        assert_eq!(app.tab, Tab::Equity);

        assert_eq!(app.lang, Lang::En);
        app.on_key(key(KeyCode::F(4)));
        assert_eq!(app.lang, Lang::Ru);
        app.on_key(ctrl('l'));
        assert_eq!(app.lang, Lang::En);

        assert!(!app.should_quit);
        app.on_key(key(KeyCode::Esc));
        assert!(app.should_quit);
        let mut app = App::new(Lang::En);
        app.on_key(ctrl('c'));
        assert!(app.should_quit);
    }

    #[test]
    fn typing_letters_never_triggers_commands_in_text_fields() {
        // 'q', 'r', 'f' — это команды только на вкладке проверок.
        let mut app = App::new(Lang::En);
        app.on_key(ctrl('u'));
        type_text(&mut app, "qrf");
        assert_eq!(app.fields[0], "qrf");
        assert!(!app.should_quit);
        assert!(!app.checks_running);
    }

    #[test]
    fn equity_runs_in_the_background_and_reports_exact_result() {
        let mut app = App::new(Lang::En);
        assert_eq!(app.equity, EqState::Idle);
        app.on_key(key(KeyCode::Enter));
        assert_eq!(app.equity, EqState::Running);
        wait(&mut app, "equity", |a| matches!(a.equity, EqState::Done(_)));
        let EqState::Done(out) = &app.equity else {
            unreachable!()
        };
        assert!(out.exact);
        assert!((out.hero_equity - 0.8195).abs() < 0.0002);
    }

    #[test]
    fn invalid_input_becomes_a_localizable_error_not_a_panic() {
        let mut app = App::new(Lang::En);
        app.fields[1] = "AsKx".into();
        app.start_equity();
        wait(&mut app, "error", |a| matches!(a.equity, EqState::Error(_)));
        let EqState::Error(error) = &app.equity else {
            unreachable!()
        };
        assert!(error.render(Lang::En).starts_with("Villain:"));
        assert!(error.render(Lang::Ru).starts_with("Оппонент:"));
    }

    #[test]
    fn stale_results_of_an_older_calculation_are_discarded() {
        let mut app = App::new(Lang::En);
        // Первый запрос — тяжёлый префлоп, второй — лёгкий флоп.
        app.start_equity();
        app.fields[2] = "2c 7d 9h".into();
        app.start_equity();
        wait(&mut app, "second job", |a| {
            matches!(a.equity, EqState::Done(_))
        });
        std::thread::sleep(Duration::from_millis(600)); // дать первому потоку дослать результат
        app.poll();
        let EqState::Done(out) = &app.equity else {
            panic!("{:?}", app.equity)
        };
        assert_eq!(
            out.samples, 990,
            "must keep the flop result, not the preflop one"
        );
    }

    #[test]
    fn quick_checks_run_in_background_and_all_pass() {
        let mut app = App::new(Lang::En);
        app.on_key(key(KeyCode::F(3)));
        assert_eq!(app.check_totals(), (0, 0));
        app.on_key(key(KeyCode::Char('r')));
        assert!(app.checks_running);
        app.on_key(key(KeyCode::Char('f'))); // игнорируется, пока идёт прогон
        wait(&mut app, "checks", |a| !a.checks_running);
        let quick = app.rows.iter().filter(|r| !r.def.full_only).count();
        assert_eq!(app.check_totals(), (quick, quick));
        let full_row = app.rows.iter().find(|r| r.def.full_only).unwrap();
        assert_eq!(
            full_row.status,
            CheckStatus::Pending,
            "full-only check must not run on r"
        );
    }

    #[test]
    fn selection_stays_in_bounds() {
        let mut app = App::new(Lang::En);
        app.on_key(key(KeyCode::F(3)));
        for _ in 0..50 {
            app.on_key(key(KeyCode::Down));
        }
        assert_eq!(app.selected, app.rows.len() - 1);
        for _ in 0..50 {
            app.on_key(key(KeyCode::Up));
        }
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn range_tab_edits_its_own_text() {
        let mut app = App::new(Lang::En);
        app.on_key(key(KeyCode::F(2)));
        app.on_key(ctrl('u'));
        assert_eq!(app.parsed_range(), Err(RangeError::Empty));
        type_text(&mut app, "QQ+, AKs");
        assert_eq!(app.parsed_range().unwrap().combo_count(&[]), 22);
        type_text(&mut app, ", ZZ");
        assert!(matches!(app.parsed_range(), Err(RangeError::BadClass(_))));
        assert_eq!(app.fields[0], "AsAh", "equity fields untouched");
    }
}
