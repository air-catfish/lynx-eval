//! `lynx` — калькулятор эквити, TUI и самопроверки поверх `lynx-eval`.

mod calc;
mod checks;
mod cli;
mod i18n;
mod input;
mod numfmt;
mod tui;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(cli::run(args));
}
