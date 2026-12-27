#![allow(clippy::field_reassign_with_default)]
//! Option semantics checked against observed Python tabulate 0.10.0 output.

use tabulate_exact::{
    tabulate, tabulate_maps, try_tabulate, Align, Cell, FmtSpec, NumParse, Options, RowAlign,
    ShowIndex, TableFormat,
};

fn sample() -> Vec<Vec<Cell>> {
    vec![
        vec![Cell::from("Alice"), Cell::from(24), Cell::from(1.5)],
        vec![Cell::from("Bob"), Cell::from(19), Cell::from(123.456)],
    ]
}
fn headed() -> Options {
    let mut o = Options::default();
    o.headers = Some(vec!["Name".into(), "Age".into(), "Score".into()]);
    o
}

#[test]
fn showindex_variants() {
    let mut o = headed();
    o.showindex = ShowIndex::Auto;
    assert_eq!(
        tabulate(&sample(), &o),
        "    Name      Age    Score\n--  ------  -----  -------\n 0  Alice      24    1.5\n 1  Bob        19  123.456"
    );
    o.showindex = ShowIndex::Labels(vec![Cell::from("x"), Cell::from("y")]);
    assert_eq!(
        tabulate(&sample(), &o),
        "    Name      Age    Score\n--  ------  -----  -------\nx   Alice      24    1.5\ny   Bob        19  123.456"
    );
    let mut o = Options::default();
    o.showindex = ShowIndex::Always;
    assert_eq!(
        tabulate(&sample(), &o),
        "-  -----  --  -------\n0  Alice  24    1.5\n1  Bob    19  123.456\n-  -----  --  -------"
    );
    // Auto without headers: no index.
    let mut o = Options::default();
    o.showindex = ShowIndex::Auto;
    assert!(!tabulate(&sample(), &o).contains("\n0 "));
}

#[test]
fn headers_first_row_and_keys() {
    let rows = vec![
        vec![Cell::from("Name"), Cell::from("Age"), Cell::from("Score")],
        vec![Cell::from("Alice"), Cell::from(24), Cell::from(1.5)],
        vec![Cell::from("Bob"), Cell::from(19), Cell::from(123.456)],
    ];
    let mut o = Options::default();
    o.headers_first_row = true;
    assert_eq!(tabulate(&rows, &o), tabulate(&sample(), &headed()));

    let maps = vec![
        vec![
            ("a".to_string(), Cell::from(1)),
            ("b".to_string(), Cell::from(2)),
        ],
        vec![("a".to_string(), Cell::from(3))],
    ];
    assert_eq!(
        tabulate_maps(&maps, &Options::default()),
        "  a    b\n---  ---\n  1    2\n  3"
    );
}

#[test]
fn floatfmt_and_intfmt() {
    let mut o = headed();
    o.floatfmt = ".2f".into();
    assert_eq!(
        tabulate(&sample(), &o),
        "Name      Age    Score\n------  -----  -------\nAlice      24     1.50\nBob        19   123.46"
    );
    // Per-column tuple: past the end falls back to default "g".
    let rows = vec![vec![
        Cell::from(1.1111),
        Cell::from(2.2222),
        Cell::from(3.3333),
    ]];
    let mut o = Options::default();
    o.floatfmt = FmtSpec::PerColumn(vec![".1f".into(), ".2f".into()]);
    assert_eq!(
        tabulate(&rows, &o),
        "---  ----  ------\n1.1  2.22  3.3333\n---  ----  ------"
    );

    let rows = vec![vec![Cell::from(1234567), Cell::from(1.5)]];
    let mut o = Options::default();
    o.intfmt = ",".into();
    assert_eq!(
        tabulate(&rows, &o),
        "---------  ---\n1,234,567  1.5\n---------  ---"
    );

    for (spec, value, expected) in [
        (".2e", 12345.678, "1.23e+04"),
        (".1%", 0.1234, "12.3%"),
        ("8.2f", 1.5, "    1.50"),
        (",.2f", 1234567.891, "1,234,567.89"),
        ("#g", 1.0, "1.00000"),
        ("f", 1.5, "1.500000"),
        ("08.2f", 1.5, "00001.50"),
        (" .2f", 1.5, " 1.50"),
        (".3g", 12345.0, "1.23e+04"),
        (".3g", 0.0012345, "0.00123"),
        ("e", 12345.0, "1.234500e+04"),
    ] {
        let mut o = Options::default();
        o.format = TableFormat::Plain;
        o.floatfmt = spec.into();
        assert_eq!(
            tabulate(&[vec![Cell::from(value)]], &o),
            expected,
            "spec {spec}"
        );
    }
    for (spec, value, expected) in [
        ("x", 255, "ff"),
        ("+d", 5, "+5"),
        ("_", 1234567, "1_234_567"),
        ("b", 5, "101"),
        ("o", 8, "10"),
        ("c", 65, "A"),
        ("5d", 5, "    5"),
        (".2f", 1234, "1234.00"),
    ] {
        let mut o = Options::default();
        o.format = TableFormat::Plain;
        o.intfmt = spec.into();
        assert_eq!(
            tabulate(&[vec![Cell::from(value)]], &o),
            expected,
            "spec {spec}"
        );
    }
    // Banker's rounding, like Python.
    let mut o = Options::default();
    o.floatfmt = ".0f".into();
    let rows = vec![
        vec![Cell::from(1.5)],
        vec![Cell::from(2.5)],
        vec![Cell::from(3.5)],
    ];
    assert_eq!(tabulate(&rows, &o), "-\n2\n2\n4\n-");
    // Invalid spec: try_ errors, plain tabulate falls back.
    let mut o = Options::default();
    o.floatfmt = ".2q".into();
    assert!(try_tabulate(&[vec![Cell::from(1.5)]], &o).is_err());
    assert_eq!(tabulate(&[vec![Cell::from(1.5)]], &o), "---\n1.5\n---");
}

#[test]
fn alignment_options() {
    let mut o = headed();
    o.numalign = Some(Align::Left);
    assert_eq!(
        tabulate(&sample(), &o),
        "Name    Age    Score\n------  -----  -------\nAlice   24     1.5\nBob     19     123.456"
    );
    o.numalign = Some(Align::Right);
    assert_eq!(
        tabulate(&sample(), &o),
        "Name      Age    Score\n------  -----  -------\nAlice      24      1.5\nBob        19  123.456"
    );
    let mut o = headed();
    o.stralign = Some(Align::Center);
    assert_eq!(
        tabulate(&sample(), &o),
        " Name     Age    Score\n------  -----  -------\nAlice      24    1.5\n Bob       19  123.456"
    );
    let mut o = headed();
    o.colalign = vec![Some(Align::Center), Some(Align::Left), Some(Align::Right)];
    assert_eq!(
        tabulate(&sample(), &o),
        " Name   Age      Score\n------  -----  -------\nAlice   24         1.5\n Bob    19     123.456"
    );
    // numalign=None is left.
    let mut o = Options::default();
    o.headers = Some(vec!["x".into()]);
    o.numalign = None;
    assert_eq!(tabulate(&[vec![Cell::from(1)]], &o), "x\n---\n1");
}

#[test]
fn decimal_alignment_edges() {
    let grid = |rows: Vec<Vec<Cell>>| {
        let mut o = Options::default();
        o.format = TableFormat::Grid;
        o.headers = Some(vec!["x".into()]);
        tabulate(&rows, &o)
    };
    assert_eq!(
        grid(vec![vec![Cell::from(1)], vec![Cell::from(2.5)], vec![Cell::from(100.25)]]),
        "+--------+\n|      x |\n+========+\n|   1    |\n+--------+\n|   2.5  |\n+--------+\n| 100.25 |\n+--------+"
    );
    assert_eq!(
        grid(vec![vec![Cell::from(-1.5)], vec![Cell::from(22.25)], vec![Cell::from(-333)]]),
        "+---------+\n|       x |\n+=========+\n|   -1.5  |\n+---------+\n|   22.25 |\n+---------+\n| -333    |\n+---------+"
    );
    assert_eq!(
        grid(vec![vec![Cell::from(1.5)], vec![Cell::from(f64::INFINITY)]]),
        "+-------+\n|     x |\n+=======+\n|   1.5 |\n+-------+\n| inf   |\n+-------+"
    );
    assert_eq!(
        grid(vec![vec![Cell::from(123.5)], vec![Cell::from(1e20)]]),
        "+---------+\n|       x |\n+=========+\n| 123.5   |\n+---------+\n|   1e+20 |\n+---------+"
    );
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into()]);
    o.floatfmt = ",.2f".into();
    assert_eq!(
        tabulate(&[vec![Cell::from(1234.5)], vec![Cell::from(1.25)]], &o),
        "+----------+\n|        x |\n+==========+\n| 1,234.50 |\n+----------+\n|     1.25 |\n+----------+"
    );
}

#[test]
fn missing_bool_ragged_empty() {
    let mut o = Options::default();
    o.headers = Some(vec!["a".into(), "b".into()]);
    o.missingval = "N/A".into();
    let rows = vec![
        vec![Cell::Empty, Cell::from("")],
        vec![Cell::from(1), Cell::Empty],
    ];
    assert_eq!(tabulate(&rows, &o), "  a  b\n---  ---\nN/A\n  1  N/A");

    let mut o = Options::default();
    o.headers = Some(vec!["a".into(), "b".into(), "c".into()]);
    let rows = vec![vec![Cell::from(true), Cell::from(false), Cell::Empty]];
    assert_eq!(
        tabulate(&rows, &o),
        "a     b      c\n----  -----  ---\nTrue  False"
    );

    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["a".into(), "b".into(), "c".into()]);
    let rows = vec![
        vec![Cell::from(1), Cell::from(2), Cell::from(3)],
        vec![Cell::from(4)],
    ];
    assert_eq!(
        tabulate(&rows, &o),
        "+-----+-----+-----+\n|   a |   b |   c |\n+=====+=====+=====+\n|   1 |   2 |   3 |\n+-----+-----+-----+\n|   4 |     |     |\n+-----+-----+-----+"
    );

    assert_eq!(tabulate(&[], &Options::default()), "");
    assert_eq!(
        tabulate(&[], &headed()),
        "Name    Age    Score\n------  -----  -------"
    );
    // Headers shorter than data pad on the left; longer truncate.
    let mut o = Options::default();
    o.headers = Some(vec!["a".into(), "b".into()]);
    assert_eq!(
        tabulate(&[vec![Cell::from(1), Cell::from(2), Cell::from(3)]], &o),
        "      a    b\n--  ---  ---\n 1    2    3"
    );
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(
        tabulate(&[vec![Cell::from(1)]], &o),
        "+-----+\n|   a |\n+=====+\n|   1 |\n+-----+"
    );
}

#[test]
fn numparse() {
    let rows = vec![
        vec![Cell::from("24"), Cell::from("1.5")],
        vec![Cell::from("100"), Cell::from("2")],
    ];
    let mut o = Options::default();
    o.headers = Some(vec!["a".into(), "b".into()]);
    assert_eq!(tabulate(&rows, &o), "  a    b\n---  ---\n 24  1.5\n100  2");
    o.disable_numparse = NumParse::Disabled;
    assert_eq!(tabulate(&rows, &o), "a    b\n---  ---\n24   1.5\n100  2");
    o.disable_numparse = NumParse::DisabledColumns(vec![1]);
    assert_eq!(tabulate(&rows, &o), "  a  b\n---  ---\n 24  1.5\n100  2");

    let mut o = Options::default();
    o.headers = Some(vec!["a".into(), "b".into()]);
    let rows = vec![
        vec![Cell::from("1,234"), Cell::from("$5")],
        vec![Cell::from("2,000"), Cell::from("x")],
    ];
    assert_eq!(
        tabulate(&rows, &o),
        "    a  b\n-----  ---\n1,234  $5\n2,000  x"
    );

    let mut o = Options::default();
    o.headers = Some(vec!["a".into()]);
    o.floatfmt = ".2f".into();
    let rows = vec![vec![Cell::from("1.2345")], vec![Cell::from("2")]];
    assert_eq!(tabulate(&rows, &o), "   a\n----\n1.23\n2.00");
}

#[test]
fn multiline_and_rowalign() {
    let rows = vec![
        vec![Cell::from("a\nbb"), Cell::from(1)],
        vec![Cell::from("c"), Cell::from(22)],
    ];
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into(), "y".into()]);
    assert_eq!(
        tabulate(&rows, &o),
        "+-----+-----+\n| x   |   y |\n+=====+=====+\n| a   |   1 |\n| bb  |     |\n+-----+-----+\n| c   |  22 |\n+-----+-----+"
    );
    let rows = vec![
        vec![Cell::from("a\nb\nc"), Cell::from(1)],
        vec![Cell::from("d"), Cell::from(2)],
    ];
    o.rowalign = RowAlign::Bottom;
    assert_eq!(
        tabulate(&rows, &o),
        "+-----+-----+\n| x   |   y |\n+=====+=====+\n| a   |     |\n| b   |     |\n| c   |   1 |\n+-----+-----+\n| d   |   2 |\n+-----+-----+"
    );
    o.rowalign = RowAlign::Center;
    assert!(tabulate(&rows, &o).contains("| b   |   1 |"));
    // HTML keeps the newline inside the cell.
    let mut o = Options::default();
    o.format = TableFormat::Html;
    o.headers = Some(vec!["x".into(), "y".into()]);
    let rows = vec![vec![Cell::from("a\nbb"), Cell::from(1)]];
    assert!(tabulate(&rows, &o).contains("<td>a\nbb</td>"));
}

#[test]
fn wrapping() {
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into(), "y".into()]);
    o.maxcolwidths = vec![Some(10), None];
    let rows = vec![vec![Cell::from("hello world foo bar"), Cell::from(1)]];
    assert_eq!(
        tabulate(&rows, &o),
        "+-----------+-----+\n| x         |   y |\n+===========+=====+\n| hello     |   1 |\n| world foo |     |\n| bar       |     |\n+-----------+-----+"
    );
    o.maxcolwidths = vec![Some(5)];
    let rows = vec![vec![Cell::from("abcdefghijklmnop"), Cell::from(1)]];
    assert!(tabulate(&rows, &o).contains("| abcde |"));
    // Numeric cells are not wrapped.
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into()]);
    o.maxcolwidths = vec![Some(4)];
    assert!(tabulate(&[vec![Cell::from(123456789)]], &o).contains("123456789"));
    // Header wrapping is separate.
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["hello world foo".into(), "y".into()]);
    o.maxheadercolwidths = vec![Some(5)];
    assert_eq!(
        tabulate(&[vec![Cell::from("a"), Cell::from(1)]], &o),
        "+---------+-----+\n| hello   |   y |\n| world   |     |\n| foo     |     |\n+=========+=====+\n| a       |   1 |\n+---------+-----+"
    );
}

#[test]
fn escaping() {
    let rows = vec![vec![Cell::from("<b>&"), Cell::from(1)]];
    let mut o = Options::default();
    o.headers = Some(vec!["x".into(), "y".into()]);
    o.format = TableFormat::Html;
    assert!(tabulate(&rows, &o).contains("<td>&lt;b&gt;&amp;</td>"));
    o.format = TableFormat::UnsafeHtml;
    assert!(tabulate(&rows, &o).contains("<td><b>&</td>"));

    let rows = vec![vec![Cell::from(r"a_b%c&d#e$f{g}~h^i\j"), Cell::from(1)]];
    let mut o = Options::default();
    o.headers = Some(vec!["x_y".into(), "y".into()]);
    o.format = TableFormat::Latex;
    let out = tabulate(&rows, &o);
    assert!(out.contains(r"a\_b\%c\&d\#e\$f\{g\}\textasciitilde{}h\^{}i\textbackslash{}j"));
    assert!(out.contains(r"x\_y"));
    o.format = TableFormat::LatexRaw;
    assert!(tabulate(&rows, &o).contains(r"a_b%c&d#e$f{g}~h^i\j"));
    // Pipe does not escape pipes (upstream behaviour).
    let mut o = Options::default();
    o.format = TableFormat::Pipe;
    o.headers = Some(vec!["x".into(), "y".into()]);
    assert!(tabulate(&[vec![Cell::from("a|b"), Cell::from(1)]], &o).contains("| a|b |"));
}

#[test]
fn unicode_and_ansi_width() {
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into(), "y".into()]);
    let rows = vec![
        vec![Cell::from("héllo"), Cell::from(1)],
        vec![Cell::from("你好世界"), Cell::from(22)],
    ];
    let out = tabulate(&rows, &o);
    // Wide chars count double (upstream with wcwidth installed).
    assert!(out.contains("| 你好世界 |"), "{out}");
    let rows = vec![
        vec![Cell::from("\x1b[31mred\x1b[0m"), Cell::from(1)],
        vec![Cell::from("plain"), Cell::from(22)],
    ];
    let out = tabulate(&rows, &o);
    assert!(out.contains("| \x1b[31mred\x1b[0m   |"), "{out:?}");
}

#[test]
fn float_g_format() {
    let rows = vec![
        vec![Cell::from(0.123456789)],
        vec![Cell::from(123456.789)],
        vec![Cell::from(1234567.89)],
        vec![Cell::from(0.000123456)],
        vec![Cell::from(100000.0)],
        vec![Cell::from(1000000.0)],
    ];
    assert_eq!(
        tabulate(&rows, &Options::default()),
        "----------------\n     0.123457\n123457\n     1.23457e+06\n     0.000123456\n100000\n     1e+06\n----------------"
    );
    let mut o = Options::default();
    o.headers = Some(vec![
        "a".into(),
        "b".into(),
        "c".into(),
        "d".into(),
        "e".into(),
        "f".into(),
    ]);
    let rows = vec![vec![
        Cell::from(f64::INFINITY),
        Cell::from(f64::NEG_INFINITY),
        Cell::from(f64::NAN),
        Cell::from(1e20),
        Cell::from(0.00001),
        Cell::from(-0.0),
    ]];
    assert_eq!(
        tabulate(&rows, &o),
        "  a     b    c      d      e    f\n---  ----  ---  -----  -----  ---\ninf  -inf  nan  1e+20  1e-05   -0"
    );
}

#[test]
fn mixed_column_is_string_aligned() {
    let mut o = Options::default();
    o.format = TableFormat::Grid;
    o.headers = Some(vec!["x".into(), "y".into()]);
    let rows = vec![
        vec![Cell::from("abc"), Cell::from(1)],
        vec![Cell::from(22), Cell::from("de")],
    ];
    assert_eq!(
        tabulate(&rows, &o),
        "+-----+-----+\n| x   | y   |\n+=====+=====+\n| abc | 1   |\n+-----+-----+\n| 22  | de  |\n+-----+-----+"
    );
}
