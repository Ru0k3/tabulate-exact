#![allow(clippy::field_reassign_with_default)]
//! Golden parity against Python tabulate 0.10.0 output for synthetic data
//! (MIT-licensed upstream; fixture generated from observed output, then the
//! isolated venv was deleted). All 37 formats, with and without headers.

use tabulate_exact::{tabulate, Cell, Options, TableFormat};

fn sample() -> Vec<Vec<Cell>> {
    vec![
        vec![Cell::from("Alice"), Cell::from(24), Cell::from(1.5)],
        vec![Cell::from("Bob"), Cell::from(19), Cell::from(123.456)],
    ]
}

#[test]
fn all_formats_match_upstream_golden() {
    let fixture = include_str!("golden_formats.txt");
    let mut cases: Vec<(String, bool, String)> = Vec::new();
    let mut current: Option<(String, bool, Vec<String>)> = None;
    for line in fixture.lines() {
        if let Some(rest) = line.strip_prefix("@@@ ") {
            if let Some((name, headers, body)) = current.take() {
                cases.push((name, headers, body.join("\n")));
            }
            let mut parts = rest.split_whitespace();
            let name = parts.next().unwrap().to_string();
            let headers = parts.next() == Some("headers");
            current = Some((name, headers, Vec::new()));
        } else if let Some((_, _, body)) = &mut current {
            body.push(line.to_string());
        }
    }
    if let Some((name, headers, body)) = current.take() {
        cases.push((name, headers, body.join("\n")));
    }
    assert_eq!(cases.len(), 74, "37 formats x headers/noheaders");

    for (name, headers, expected) in cases {
        let format = TableFormat::parse(&name).unwrap_or_else(|| panic!("unknown {name}"));
        let mut opts = Options::default();
        opts.format = format;
        if headers {
            opts.headers = Some(vec!["Name".into(), "Age".into(), "Score".into()]);
        }
        let got = tabulate(&sample(), &opts);
        assert_eq!(
            got, expected,
            "format {name} headers={headers}\n--- got ---\n{got}\n--- expected ---\n{expected}"
        );
    }
}

#[test]
fn format_names_round_trip() {
    assert_eq!(TableFormat::ALL.len(), 37);
    for f in TableFormat::ALL {
        assert_eq!(TableFormat::parse(f.name()), Some(f));
    }
    assert_eq!(TableFormat::parse("bogus"), None);
}
