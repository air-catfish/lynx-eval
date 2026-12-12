//! Командная строка: разбор аргументов и обычный (не интерактивный) вывод.

use std::io::{IsTerminal, Write};
use std::time::Duration;

use lynx_eval::{best_five, describe, evaluate};

use crate::calc::{self, Options, Outcome};
use crate::checks;
use crate::i18n::{self, K, Lang, t};
use crate::input;
use crate::numfmt::group;

/// Печать в stdout, которая молча завершает программу при закрытом канале
/// (`lynx ... | head`), вместо паники `println!`.
macro_rules! say {
    () => { say!("") };
    ($($arg:tt)*) => {{
        if writeln!(std::io::stdout(), $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}

#[derive(Default)]
struct Parsed {
    lang: Option<Lang>,
    command: Option<String>,
    positional: Vec<String>,
    board: String,
    dead: String,
    mc: bool,
    samples: Option<u32>,
    seed: Option<u64>,
    full: bool,
    list: bool,
    verbose: bool,
    help: bool,
    version: bool,
}

enum ArgError {
    UnknownOption(String),
    MissingValue(String),
    BadNumber(String),
    BadLang(String),
}

fn parse_args(args: &[String]) -> Result<Parsed, ArgError> {
    let mut parsed = Parsed::default();
    let mut i = 0;
    // Значение опции: `--flag value` или `--flag=value`.
    let value = |i: &mut usize, flag: &str, inline: Option<&str>| -> Result<String, ArgError> {
        if let Some(v) = inline {
            return Ok(v.to_string());
        }
        *i += 1;
        args.get(*i)
            .cloned()
            .ok_or_else(|| ArgError::MissingValue(flag.to_string()))
    };
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "--lang" | "-l" => {
                let v = value(&mut i, flag, inline)?;
                parsed.lang = Some(Lang::parse(&v).ok_or(ArgError::BadLang(v))?);
            }
            "--board" | "-b" => parsed.board = value(&mut i, flag, inline)?,
            "--dead" | "-d" => parsed.dead = value(&mut i, flag, inline)?,
            "--samples" => {
                let v = value(&mut i, flag, inline)?;
                parsed.samples = Some(
                    v.parse()
                        .map_err(|_| ArgError::BadNumber(flag.to_string()))?,
                );
            }
            "--seed" => {
                let v = value(&mut i, flag, inline)?;
                parsed.seed = Some(
                    v.parse()
                        .map_err(|_| ArgError::BadNumber(flag.to_string()))?,
                );
            }
            "--mc" => parsed.mc = true,
            "--full" => parsed.full = true,
            "--list" => parsed.list = true,
            "--verbose" | "-v" => parsed.verbose = true,
            "--help" | "-h" => parsed.help = true,
            "--version" | "-V" => parsed.version = true,
            other if other.starts_with('-') && other.len() > 1 && !looks_like_card(other) => {
                return Err(ArgError::UnknownOption(other.to_string()));
            }
            _ => {
                if parsed.command.is_none() {
                    parsed.command = Some(arg.clone());
                } else {
                    parsed.positional.push(arg.clone());
                }
            }
        }
        i += 1;
    }
    Ok(parsed)
}

fn looks_like_card(_: &str) -> bool {
    false
}

/// Точка входа CLI. Возвращает код выхода.
pub fn run(args: Vec<String>) -> i32 {
    // Язык нужен для сообщений об ошибках разбора, поэтому ищем его заранее.
    let early_lang = args
        .windows(2)
        .find(|w| w[0] == "--lang" || w[0] == "-l")
        .and_then(|w| Lang::parse(&w[1]))
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--lang=").and_then(Lang::parse))
        })
        .unwrap_or_else(Lang::detect);

    let parsed = match parse_args(&args) {
        Ok(p) => p,
        Err(error) => {
            let message = match error {
                ArgError::UnknownOption(o) => {
                    format!("{}: {o}", t(early_lang, K::CliUnknownOption))
                }
                ArgError::MissingValue(o) => format!("{}: {o}", t(early_lang, K::CliMissingArgs)),
                ArgError::BadNumber(o) => format!("{o}: {}", t(early_lang, K::CliBadNumber)),
                ArgError::BadLang(v) => format!("--lang: {v:?} (en | ru)"),
            };
            eprintln!("lynx: {message}");
            return 2;
        }
    };
    let lang = parsed.lang.unwrap_or_else(Lang::detect);
    if parsed.version {
        say!("lynx {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    let command = match parsed.command.as_deref() {
        Some(c) => c,
        None if parsed.help => "help",
        None if std::io::stdout().is_terminal() && std::io::stdin().is_terminal() => "tui",
        None => "help",
    };
    if parsed.help {
        say!("{}", i18n::help(lang).trim_end());
        return 0;
    }
    match command {
        "tui" => cmd_tui(lang),
        "equity" | "eq" => cmd_equity(lang, &parsed),
        "eval" => cmd_eval(lang, &parsed),
        "check" => cmd_check(lang, &parsed),
        "bench" => cmd_bench(lang),
        "help" => {
            say!("{}", i18n::help(lang).trim_end());
            0
        }
        other => {
            eprintln!("lynx: {}: {other}\n", t(lang, K::CliUnknownCommand));
            eprintln!("{}", i18n::help(lang).trim_end());
            2
        }
    }
}

fn cmd_tui(lang: Lang) -> i32 {
    if !(std::io::stdout().is_terminal() && std::io::stdin().is_terminal()) {
        eprintln!("lynx: {}", t(lang, K::CliNoTty));
        return 2;
    }
    match crate::tui::run(lang) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("lynx: {error}");
            1
        }
    }
}

fn use_color() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn paint(code: &str, text: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

/// Горизонтальная полоска из блоков.
pub fn bar(ratio: f64, width: usize) -> String {
    let filled = ((ratio.clamp(0.0, 1.0)) * width as f64).round() as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(width - filled))
}

fn pad(text: &str, width: usize) -> String {
    let len = text.chars().count();
    format!("{text}{}", " ".repeat(width.saturating_sub(len)))
}

fn millis(d: Duration) -> String {
    if d.as_secs_f64() >= 1.0 {
        format!("{:.2} s", d.as_secs_f64())
    } else {
        format!("{:.1} ms", d.as_secs_f64() * 1000.0)
    }
}

/// Строки результата (общие для CLI; TUI рисует по-своему).
pub fn outcome_lines(lang: Lang, out: &Outcome, options: Options) -> Vec<String> {
    let label_w = [K::Hero, K::Villain, K::HeroWins, K::Split, K::VillainWins]
        .iter()
        .map(|k| t(lang, *k).chars().count())
        .max()
        .unwrap_or(8)
        + 2;
    let pct = |v: f64| format!("{:>6.2} %", v * 100.0);
    let mut lines = vec![
        format!(
            "{} {}  {}",
            pad(t(lang, K::Hero), label_w),
            bar(out.hero_equity, 30),
            pct(out.hero_equity)
        ),
        format!(
            "{} {}  {}",
            pad(t(lang, K::Villain), label_w),
            bar(out.villain_equity, 30),
            pct(out.villain_equity)
        ),
        String::new(),
        format!(
            "{} {}",
            pad(t(lang, K::HeroWins), label_w),
            pct(out.hero_wins)
        ),
        format!("{} {}", pad(t(lang, K::Split), label_w), pct(out.ties)),
        format!(
            "{} {}",
            pad(t(lang, K::VillainWins), label_w),
            pct(out.villain_wins)
        ),
        String::new(),
    ];
    let method = if out.exact {
        format!(
            "{}, {} {}",
            t(lang, K::MethodExact),
            group(out.samples),
            t(lang, K::BoardsWord)
        )
    } else {
        let margin = out
            .margin_pp()
            .map(|m| format!(", ±{m:.2} pp (95 %)"))
            .unwrap_or_default();
        format!(
            "{}, {} / seed {}{margin}",
            t(lang, K::MethodMc),
            group(out.samples),
            options.seed
        )
    };
    lines.push(format!("{}: {method}", t(lang, K::Method)));
    if out.fell_back_to_mc {
        lines.push(format!("  ({})", t(lang, K::FallbackMc)));
    }
    if out.hero_combos.is_some() || out.villain_combos.is_some() {
        let show = |c: Option<u32>| c.map_or("1".to_string(), |n| n.to_string());
        lines.push(format!(
            "{}: {} {} / {} {}",
            t(lang, K::Combos),
            t(lang, K::Hero),
            show(out.hero_combos),
            t(lang, K::Villain),
            show(out.villain_combos)
        ));
    }
    lines.push(format!("{}: {}", t(lang, K::Time), millis(out.elapsed)));
    lines
}

fn cmd_equity(lang: Lang, parsed: &Parsed) -> i32 {
    let (Some(hero), Some(villain)) = (parsed.positional.first(), parsed.positional.get(1)) else {
        eprintln!("lynx: {}", t(lang, K::CliMissingArgs));
        return 2;
    };
    let options = Options {
        samples: parsed.samples.unwrap_or(Options::default().samples),
        seed: parsed.seed.unwrap_or(Options::default().seed),
        force_mc: parsed.mc,
    };
    match calc::run_text(hero, villain, &parsed.board, &parsed.dead, options) {
        Ok(out) => {
            say!("{}: {hero}", t(lang, K::Hero));
            say!("{}: {villain}", t(lang, K::Villain));
            if !parsed.board.trim().is_empty() {
                say!("{}: {}", t(lang, K::Board), parsed.board.trim());
            }
            if !parsed.dead.trim().is_empty() {
                say!("{}: {}", t(lang, K::Dead), parsed.dead.trim());
            }
            say!();
            for line in outcome_lines(lang, &out, options) {
                say!("{line}");
            }
            0
        }
        Err(error) => {
            eprintln!("lynx: {}", error.render(lang));
            2
        }
    }
}

fn cmd_eval(lang: Lang, parsed: &Parsed) -> i32 {
    if parsed.positional.is_empty() {
        eprintln!("lynx: {}", t(lang, K::CliMissingArgs));
        return 2;
    }
    let text = parsed.positional.join(" ");
    let cards = match input::parse_cards(&text) {
        Ok(c) => c,
        Err(error) => {
            eprintln!("lynx: {}", error.render(lang));
            return 2;
        }
    };
    let result = evaluate(&cards).and_then(|value| best_five(&cards).map(|five| (value, five)));
    match result {
        Ok((value, five)) => {
            let description = describe(value);
            let ranks: String = description
                .ranks
                .iter()
                .flatten()
                .map(|r| r.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            say!(
                "{}: {} ({ranks})",
                t(lang, K::CliCategory),
                i18n::category(lang, description.category)
            );
            let five: Vec<String> = five.iter().map(|c| c.to_string()).collect();
            say!("{}: {}", t(lang, K::CliBestFive), five.join(" "));
            0
        }
        Err(error) => {
            eprintln!("lynx: {}", i18n::eval_error(lang, &error));
            2
        }
    }
}

fn cmd_check(lang: Lang, parsed: &Parsed) -> i32 {
    if parsed.list {
        say!("{}:", t(lang, K::CliAvailableChecks));
        for def in checks::DEFS {
            let tag = if def.full_only {
                format!(" [--full: {}]", t(lang, K::FullOnlyTag))
            } else {
                String::new()
            };
            say!("  {:<12} {}{tag}", def.id, t(lang, def.name));
            say!("  {:<12} {}", "", t(lang, def.desc));
        }
        return 0;
    }
    let color = use_color();
    let live = std::io::stderr().is_terminal();
    let defs: Vec<&checks::Def> = if parsed.positional.is_empty() {
        checks::selected(parsed.full)
    } else {
        // Явно названные проверки запускаются всегда, в том числе полные.
        let mut chosen = Vec::new();
        for id in &parsed.positional {
            match checks::DEFS.iter().find(|d| d.id == id) {
                Some(def) => chosen.push(def),
                None => {
                    eprintln!(
                        "lynx: {}: {id} (lynx check --list)",
                        t(lang, K::CliUnknownCheck)
                    );
                    return 2;
                }
            }
        }
        chosen
    };
    let mut passed = 0usize;
    for def in &defs {
        let name = t(lang, def.name);
        let mut last_pct = -1i32;
        let mut progress = |p: f32| {
            let pct = (p * 100.0) as i32;
            if live && pct != last_pct {
                last_pct = pct;
                eprint!("\r  … {name} {pct:>3} %");
                let _ = std::io::stderr().flush();
            }
        };
        let result = checks::run(def, &mut progress);
        if live && last_pct >= 0 {
            eprint!("\r{}\r", " ".repeat(name.chars().count() + 16));
        }
        let mark = if result.passed {
            paint("32", "✓", color)
        } else {
            paint("31;1", "✗", color)
        };
        say!("{mark} {}  ({})", name, millis(result.elapsed));
        if parsed.verbose {
            say!("    {}", t(lang, def.desc));
        }
        for fact in &result.facts {
            if parsed.verbose || !fact.ok {
                say!(
                    "    {} {}",
                    if fact.ok { " " } else { "!" },
                    checks::render_fact(lang, fact)
                );
            }
        }
        if result.passed {
            passed += 1;
        }
    }
    say!();
    say!(
        "{}: {}",
        t(lang, K::CliChecksSummary),
        i18n::checks_summary(lang, passed, defs.len())
    );
    if passed == defs.len() {
        say!("{}", paint("32;1", t(lang, K::CliAllPassed), color));
        if !parsed.full && parsed.positional.is_empty() {
            say!("{}", t(lang, K::CliFullHint));
        }
        0
    } else {
        say!("{}", paint("31;1", t(lang, K::CliSomeFailed), color));
        1
    }
}

fn cmd_bench(lang: Lang) -> i32 {
    let b = checks::bench();
    say!(
        "{:<44} {:.1} {}",
        t(lang, K::CliBenchEval),
        b.eval_ns,
        t(lang, K::CliBenchPerHand)
    );
    say!(
        "{:<44} {}",
        t(lang, K::CliBenchExact),
        millis(b.preflop_exact)
    );
    say!("{:<44} {}", t(lang, K::CliBenchMc), millis(b.range_mc));
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_flags_and_positionals() {
        let p = parse_args(&args(&[
            "equity",
            "AsAh",
            "QQ+, AKs",
            "--board",
            "2c 7d 9h",
            "--lang=ru",
            "--mc",
            "--samples",
            "5000",
        ]))
        .ok()
        .expect("parse");
        assert_eq!(p.command.as_deref(), Some("equity"));
        assert_eq!(p.positional, ["AsAh", "QQ+, AKs"]);
        assert_eq!(p.board, "2c 7d 9h");
        assert_eq!(p.lang, Some(Lang::Ru));
        assert!(p.mc);
        assert_eq!(p.samples, Some(5000));
    }

    #[test]
    fn rejects_unknown_options_and_bad_numbers() {
        assert!(matches!(
            parse_args(&args(&["--wat"])),
            Err(ArgError::UnknownOption(_))
        ));
        assert!(matches!(
            parse_args(&args(&["equity", "--samples", "many"])),
            Err(ArgError::BadNumber(_))
        ));
        assert!(matches!(
            parse_args(&args(&["equity", "--board"])),
            Err(ArgError::MissingValue(_))
        ));
        assert!(matches!(
            parse_args(&args(&["--lang", "de"])),
            Err(ArgError::BadLang(_))
        ));
    }

    #[test]
    fn bar_has_fixed_width() {
        assert_eq!(bar(0.0, 10).chars().count(), 10);
        assert_eq!(bar(1.0, 10), "██████████");
        assert_eq!(bar(0.5, 10).chars().filter(|c| *c == '█').count(), 5);
        assert_eq!(bar(7.0, 4), "████");
    }

    #[test]
    fn outcome_lines_are_localized() {
        let opts = Options::default();
        let out = calc::run_text("AsAh", "KsKd", "", "", opts).unwrap();
        let en = outcome_lines(Lang::En, &out, opts).join("\n");
        let ru = outcome_lines(Lang::Ru, &out, opts).join("\n");
        assert!(en.contains("Hero") && en.contains("exact"));
        assert!(ru.contains("Герой") && ru.contains("точный"));
        assert!(en.contains("81.95"));
    }

    #[test]
    fn calc_error_is_displayed_not_panicked() {
        let err = calc::run_text("AsAh", "KsKd", "2c 7d", "", Options::default()).unwrap_err();
        assert!(matches!(err, crate::calc::CalcError::Eval(_)));
    }
}
