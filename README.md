# lynx-eval

Fast 5–7 card hand evaluator, hand-vs-hand equity, equity against a range, and
range-vs-range equity with weights and dead cards. Rust, dependency-free, no
`unsafe`, Apache-2.0. Not a solver, not GTO.

```rust
use lynx_eval::{Card, Range, equity_range_vs_range, equity_vs_hand, equity_vs_range};

let hero = ["As".parse::<Card>().unwrap(), "Ah".parse().unwrap()];
let villain = ["Ks".parse().unwrap(), "Kd".parse().unwrap()];
let flop = ["2c".parse().unwrap(), "7d".parse().unwrap(), "9h".parse().unwrap()];
let equity = equity_vs_hand(hero, villain, &flop, &[]).unwrap();
println!("{:.1}%", equity.hero_equity() * 100.0);

let range = Range::parse("22+, A2s+, KQo:0.8").unwrap();
let range_equity = equity_vs_range(hero, &flop, &range, &[]).unwrap();
println!("{:.1}% vs range", range_equity.hero_equity() * 100.0);

// Range vs range: only compatible combo pairs.
let hero_range = Range::parse("QQ+, AKs").unwrap();
let villain_range = Range::parse("JJ+, AQs+").unwrap();
let duel = equity_range_vs_range(&hero_range, &villain_range, &flop, &[]).unwrap();
println!("{:.1}% / {:.1}%", duel.hero_equity * 100.0, duel.villain_equity * 100.0);
```

Exact enumeration covers every board for hand-vs-hand; hand-vs-range and
range-vs-range are exact on flop/turn/river, with range-vs-range bounded by
`EXACT_COMPARISON_BUDGET` (5M combo-pair × runout comparisons). Otherwise use
`equity_vs_range_mc` / `equity_range_vs_range_mc` with `samples`, `seed`, and
`exact: false`. `dead` — known dead cards: removed from the deck and from combos
on both sides.

Tests: `cargo test`; all 7462 hand classes — `cargo test --release -- --ignored`.
API docs: `cargo doc --open`; example: `cargo run --example equity_range`.

## Terminal UI / CLI

[`lynx-cli/`](lynx-cli/) is a separate crate (the library stays dependency-free): an equity
calculator, a live 13×13 range grid and built-in self-checks (`lynx check`) that verify the
engine against known poker mathematics, in English and Russian. See
[`lynx-cli/README.md`](lynx-cli/README.md).
