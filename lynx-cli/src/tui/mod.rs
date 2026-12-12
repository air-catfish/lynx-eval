//! Интерактивный терминальный интерфейс на ratatui.

pub mod app;
pub mod ui;

use std::io;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use crate::i18n::Lang;
use app::App;

/// Запустить TUI; терминал восстанавливается и при панике (это делает `ratatui::init`).
pub fn run(lang: Lang) -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, App::new(lang));
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, mut app: App) -> io::Result<()> {
    app.start_equity();
    while !app.should_quit {
        app.poll();
        terminal.draw(|frame| ui::draw(frame, &app))?;
        if event::poll(Duration::from_millis(60))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.on_key(key);
        }
    }
    Ok(())
}
