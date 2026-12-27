# tabulate-exact

Python `tabulate` output from Rust, for the cases the golden tests
cover. All 37 formats: `plain`, `simple`, `github`, `grid`,
`fancy_grid`, `pipe`, `orgtbl`, `jira`, `presto`, `pretty`, `psql`,
`rst`, `mediawiki`, `moinmoin`, `youtrack`, `html`, `unsafehtml`,
`latex`, `latex_raw`, `latex_booktabs`, `latex_longtable`, `textile`,
`tsv`, `asciidoc`, `colon_grid`, and the `*_grid` / `*_outline`
family.

Use it when output has to match Python tooling or an existing golden
file. For styled terminal tables, `comfy-table` or `tabled` are the
usual picks. `tabulate-rs` exists too; it has not been compared
against this crate, so nothing is claimed about it either way.

No dependencies. MSRV 1.70.

```sh
cargo add tabulate-exact
```

## Example

```rust
use tabulate_exact::{tabulate, Cell, Options, TableFormat};

let rows = vec![
    vec![Cell::from("Alice"), Cell::from(24), Cell::from(1.5)],
    vec![Cell::from("Bob"), Cell::from(19), Cell::from(123.456)],
];
let mut opts = Options::default();
opts.format = TableFormat::Pipe;
opts.headers = Some(vec!["Name".into(), "Age".into(), "Score".into()]);
opts.floatfmt = ".2f".into();
assert_eq!(
    tabulate(&rows, &opts),
    "| Name   |   Age |   Score |\n\
     |:-------|------:|--------:|\n\
     | Alice  |    24 |    1.50 |\n\
     | Bob    |    19 |  123.46 |"
);
```

Options follow the Python keyword arguments: `headers` (or
`headers_first_row`, or `tabulate_maps` for `headers="keys"`),
`showindex`, `floatfmt` / `intfmt` (one spec or per column, Python
format-spec syntax), `numalign` / `stralign` / `colalign`,
`missingval`, `disable_numparse`, `maxcolwidths`,
`maxheadercolwidths`, `rowalign`.

Numeric strings are parsed and aligned as numbers unless
`disable_numparse` is set, same as upstream. That includes
`inf`/`nan` in any case, digit underscores (`1_000`), common Unicode
decimal digits, and comma-grouped integers (`1,234` is a number,
`1,234.5` is text).

## Width and escaping

Display width approximates `wcwidth`. East Asian wide characters
count double, common combining marks (Devanagari vowel signs
included) count zero, emoji ZWJ sequences, skin tones and flag pairs
collapse to one glyph. Some Indic conjuncts, unassigned codepoints
and newer emoji can still measure wrong, and columns will misalign
there.

ANSI sequences (CSI colours, OSC 8 hyperlinks, other ESC strings)
count as zero width and pass through unchanged.

Escaping is format-specific. `html` escapes cell text, the `latex`
formats escape LaTeX specials, `mediawiki` escapes `|` as `&#124;`.
Everything else emits cell text raw, matching upstream. Do not feed
untrusted text to those formats without escaping it first.

## Deviations from Python

- Integers are `i128`, not arbitrary precision. An integer formatted
  with a float spec goes through `f64`.
- Format-spec width and precision cap at 10,000. Bigger specs make
  `try_tabulate` return an error; `tabulate` falls back to the
  default spec. The cap is a DoS guard, not parity.
- Invalid format specs behave the same way: error from
  `try_tabulate`, fallback from `tabulate`.
- Per-column options (`colalign`, `floatfmt`, `intfmt`,
  `maxcolwidths`, `disable_numparse`) count final columns, index
  column included. With `showindex` on they shift by one vs Python.
- No custom `TableFormat` definitions, no single-integer
  `maxcolwidths`, no per-row `rowalign` list. Headers are `String`s,
  except through `headers_first_row`.
- Numparse covers common Unicode digit blocks, not every Nd block.
  Parsed ints keep their original text (`1_000`) when `intfmt` is
  empty.
- `headers = Some(vec![])` means no headers, not a blank header row.
- No `Decimal`/`datetime` cells. Pass them as `Text` or `Float`.

Clean-room reimplementation from observed output. Not affiliated
with the Python `tabulate` project.

## Licence

MIT.
