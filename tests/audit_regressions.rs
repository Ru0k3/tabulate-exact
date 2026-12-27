#![allow(clippy::field_reassign_with_default)]
//! Regression tests for the 27 Dec 2026 swarm audit (AUDIT-1.md):
//! wrap infinite loop, format-spec panic/alloc DoS, numparse and spec
//! divergences, empty headers, MediaWiki escaping, width/ANSI rules.

use tabulate_exact::{
    display_width, tabulate, try_tabulate, Cell, ErrorKind, Options, TableFormat, MAX_PRECISION,
    MAX_WIDTH,
};

fn plain_float(spec: &str, value: f64) -> Result<String, tabulate_exact::Error> {
    let mut o = Options::default();
    o.format = TableFormat::Plain;
    o.floatfmt = spec.into();
    try_tabulate(&[vec![Cell::from(value)]], &o)
}

fn plain_int(spec: &str, value: i128) -> Result<String, tabulate_exact::Error> {
    let mut o = Options::default();
    o.format = TableFormat::Plain;
    o.intfmt = spec.into();
    try_tabulate(&[vec![Cell::from(value)]], &o)
}

#[test]
fn wrap_wide_char_at_width_one_terminates() {
    // Critical: maxcolwidths=1 with a width-2 char used to loop forever.
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into()]);
    o.maxcolwidths = vec![Some(1)];
    let out = tabulate(&[vec![Cell::from("你好世界")]], &o);
    assert!(out.contains("| 你"), "{out}");
    assert!(out.contains("| 界"), "{out}");
    assert!(!out.contains("|     |"), "phantom blank line: {out}");
    // Mixed narrow + wide, and header wrapping at width 1.
    let out = tabulate(&[vec![Cell::from("a你b好c")]], &o);
    assert!(out.contains("| 你"), "{out}");
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["你好".into()]);
    o.maxheadercolwidths = vec![Some(1)];
    let out = tabulate(&[vec![Cell::from("a")]], &o);
    assert!(out.contains("| 你"), "{out}");
    // ANSI-coloured wide text wraps without splitting the escape.
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into()]);
    o.maxcolwidths = vec![Some(1)];
    let out = tabulate(&[vec![Cell::from("\x1b[31m你好\x1b[0m")]], &o);
    assert!(out.contains("你"), "{out}");
    assert!(out.contains("好"), "{out}");
}

#[test]
fn spec_width_precision_capped() {
    // Critical: huge width/precision used to panic or allocate gigabytes.
    for spec in [
        "999999999f",
        ".999999999f",
        "10001f",
        ".10001f",
        "99999999999999999999999f", // overflows usize parse too
        ".99999999999999999999999f",
    ] {
        let err = plain_float(spec, 1.5).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidFormatSpec, "spec {spec}");
    }
    for spec in ["999999999d", "10001d"] {
        assert!(plain_int(spec, 5).is_err(), "spec {spec}");
    }
    // At the cap it still works.
    assert_eq!(plain_float("10000.2f", 1.5).unwrap().len(), MAX_WIDTH);
    assert_eq!(
        plain_float(".10000f", 1.5).unwrap().len(),
        2 + MAX_PRECISION
    );
    // tabulate() falls back instead of allocating.
    let mut o = Options::default();
    o.floatfmt = "999999999f".into();
    assert_eq!(tabulate(&[vec![Cell::from(1.5)]], &o), "---\n1.5\n---");
}

#[test]
fn spec_divergences_fixed() {
    // Empty type: Python repr-style.
    for (value, expected) in [
        (1.5, "1.5"),
        (1.0, "1.0"),
        (1234567.89, "1234567.89"),
        (1e20, "1e+20"),
        (1e-5, "1e-05"),
        (100.0, "100.0"),
        (-0.0, "-0.0"),
    ] {
        assert_eq!(plain_float("", value).unwrap(), expected, "{value}");
    }
    // Empty type with precision.
    assert_eq!(plain_float(".2", 1234567.89).unwrap(), "1.2e+06");
    assert_eq!(plain_float(".2", 1.0).unwrap(), "1.0");
    assert_eq!(plain_float(".2", 10.0).unwrap(), "1e+01");
    assert_eq!(plain_float(".3", 10.0).unwrap(), "10.0");
    assert_eq!(plain_float(".10", 100.0).unwrap(), "100.0");
    // n type: g-like for floats, d-like for ints, grouping rejected.
    assert_eq!(plain_float(".2n", 1.5).unwrap(), "1.5");
    assert_eq!(plain_float(".2n", 1234.5).unwrap(), "1.2e+03");
    assert_eq!(plain_int("n", 12345).unwrap(), "12345");
    assert!(plain_float(",n", 1.5).is_err());
    assert!(plain_int(",n", 5).is_err());
    assert!(plain_int(".2n", 5).is_err());
    // #.0g keeps the decimal point.
    assert_eq!(plain_float("#.0g", 1.0).unwrap(), "1.");
    assert_eq!(plain_float("#.0g", 12345.0).unwrap(), "1.e+04");
    assert_eq!(plain_float("#.0g", 0.0).unwrap(), "0.");
    // Zero-pad then group: 08, (Python format(5, "08,") == "0,000,005").
    assert_eq!(plain_int("08,", 5).unwrap(), "0,000,005");
    assert_eq!(plain_int("08,", -5).unwrap(), "-000,005");
    assert_eq!(plain_int("013,", 1234567).unwrap(), "0,001,234,567");
    assert_eq!(plain_float("08,", 1.5).unwrap(), "00,001.5");
    assert_eq!(plain_float("013,.2f", 1234.5).unwrap(), "00,001,234.50");
    assert_eq!(plain_int("0=8,", 5).unwrap(), "0,000,005");
    assert_eq!(plain_int("#012_x", 255).unwrap(), "0x0_0000_00ff");
    // Grouping/type combos Python rejects.
    assert!(plain_int(",x", 255).is_err());
    assert!(plain_int(",b", 5).is_err());
    assert!(plain_int("#c", 65).is_err());
    assert!(plain_int("+c", 65).is_err());
}

#[test]
fn numparse_divergences_fixed() {
    let col = |cells: Vec<&str>| {
        let rows: Vec<Vec<Cell>> = cells.iter().map(|c| vec![Cell::from(*c)]).collect();
        let mut o = Options::default();
        o.headers = Some(vec!["x".into()]);
        tabulate(&rows, &o)
    };
    // infinity / nan, any case, signed: parsed as floats (right-aligned
    // decimal column with the numeric cell below).
    for word in ["infinity", "Infinity", "INF", "+infinity", "-Infinity"] {
        let out = col(vec![word, "1.5"]);
        assert!(out.contains("inf") || out.contains("-inf"), "{word}: {out}");
        assert!(!out.to_lowercase().contains("infinity"), "{word}: {out}");
    }
    assert!(col(vec!["+nan", "1.5"]).contains("nan"));
    // Underscores between digits parse; misplaced ones stay text.
    let out = col(vec!["1_000", "2"]);
    assert!(out.contains("1_000"), "{out}");
    let mut o = Options::default();
    o.headers = Some(vec!["x".into()]);
    o.intfmt = ",".into();
    assert!(tabulate(&[vec![Cell::from("1_000")]], &o).contains("1,000"));
    for bad in ["_100", "100_", "1__000", "1_.5"] {
        let out = col(vec![bad, "abc"]);
        assert!(out.contains(bad), "{bad}: {out}");
    }
    // Unicode decimal digits parse (Arabic-Indic, Devanagari, fullwidth).
    let mut o = Options::default();
    o.headers = Some(vec!["x".into()]);
    o.intfmt = ",".into();
    assert!(tabulate(&[vec![Cell::from("١٢٣٤")]], &o).contains("1,234"));
    assert!(tabulate(&[vec![Cell::from("१२३४")]], &o).contains("1,234"));
    assert!(tabulate(&[vec![Cell::from("１２３４")]], &o).contains("1,234"));
    // Comma-grouped float is text, not a number: left-aligned string
    // column next to a plain string, and never reformatted.
    let out = col(vec!["1,234.5", "abc"]);
    assert!(out.contains("1,234.5"), "{out}");
    let mut o = Options::default();
    o.headers = Some(vec!["x".into()]);
    o.floatfmt = ".1f".into();
    let out = tabulate(&[vec![Cell::from("1,234.5")], vec![Cell::from("2.5")]], &o);
    assert!(out.contains("1,234.5"), "{out}");
    assert!(out.contains("2.5"), "{out}");
}

#[test]
fn empty_headers_no_phantom_row() {
    let rows = vec![vec![Cell::from(1), Cell::from(2)]];
    let mut o = Options::default();
    o.headers = Some(vec![]);
    assert_eq!(tabulate(&rows, &o), tabulate(&rows, &Options::default()));
    // Empty data + empty headers is empty, grid included.
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec![]);
    assert_eq!(tabulate(&[], &o), "");
    // A single empty-string header is still a real header.
    let mut o = Options::default();
    o.headers = Some(vec!["".into()]);
    assert_eq!(tabulate(&[vec![Cell::from(1)]], &o).lines().count(), 3);
}

#[test]
fn mediawiki_pipe_escaped() {
    let mut o = Options::default();
    o.format = TableFormat::MediaWiki;
    o.headers = Some(vec!["a|b".into(), "y".into()]);
    let rows = vec![vec![Cell::from("x||y |- z"), Cell::from(1)]];
    let out = tabulate(&rows, &o);
    assert!(out.contains("a&#124;b"), "{out}");
    assert!(out.contains("x&#124;&#124;y &#124;- z"), "{out}");
    // The only raw || left are the cell separators.
    for line in out.lines() {
        if line.starts_with('|')
            && !line.starts_with("|-")
            && !line.starts_with("|}")
            && !line.starts_with("|+")
        {
            assert_eq!(line.matches("||").count(), 1, "{line}");
        }
    }
}

#[test]
fn width_ansi_and_unicode() {
    // OSC 8 hyperlink: escape bytes are zero width.
    assert_eq!(
        display_width("\x1b]8;;https://example.com\x07link\x1b]8;;\x07"),
        4
    );
    assert_eq!(display_width("\x1b]0;title\x07hi"), 2);
    assert_eq!(display_width("\x1b[31mred\x1b[0m"), 3);
    assert_eq!(display_width("\x1b(Bhi"), 2);
    // Emoji ZWJ sequence, skin tone, flag pair: one glyph each.
    assert_eq!(display_width("👨\u{200d}👩\u{200d}👧"), 2);
    assert_eq!(display_width("👍🏽"), 2);
    assert_eq!(display_width("🇮🇳"), 2);
    assert_eq!(display_width("🇮🇳🇮🇳"), 4);
    // Devanagari matra joins its consonant.
    assert_eq!(display_width("का"), 1); // ka + aa-matra
    assert_eq!(display_width("कि"), 1); // ka + i-matra
    assert_eq!(display_width("नमस्ते"), 4);
}

#[test]
fn malformed_specs_never_panic() {
    // Deterministic sweep of malformed/hostile spec strings.
    let alphabet: Vec<char> = "<>^=+- #0,_.,fFeEgG%ndboxXc0123456789q".chars().collect();
    let mut state: u64 = 0x9e3779b97f4a7c15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..2000 {
        let len = (next() % 12) as usize;
        let spec: String = (0..len)
            .map(|_| alphabet[(next() as usize) % alphabet.len()])
            .collect();
        // Must return (Ok or Err), never panic or hang, and any output
        // is bounded by the width/precision caps.
        if let Ok(out) = plain_float(&spec, 1234.5678) {
            assert!(out.len() <= MAX_WIDTH + MAX_PRECISION + 64, "{spec:?}");
        }
        if let Ok(out) = plain_int(&spec, -1234567) {
            assert!(out.len() <= MAX_WIDTH + MAX_PRECISION + 64, "{spec:?}");
        }
    }
}
