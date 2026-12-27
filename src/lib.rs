//! Exact-output table formatting, compatible with the format zoo of
//! Python's `tabulate` package (MIT): `fancy_grid`, `orgtbl`, `presto`,
//! `psql`, `pipe`, `github`, `mediawiki`, `latex`, `latex_booktabs`,
//! `latex_longtable`, `jira`, `textile`, `asciidoc`, `rst`, `tsv` and the
//! rest of the 37 named formats, with `floatfmt` / `intfmt` / `numalign` /
//! `stralign` / `colalign` / `missingval` / `showindex` semantics.
//!
//! Clean-room reimplementation from observed output. Not affiliated with
//! the Python project. Generic Rust table crates (`comfy-table`, `tabled`)
//! cover styling; this crate exists for byte-exact format parity when
//! output must match Python tooling, docs pipelines or golden files.
//! The direct namesake rival `tabulate-rs` has **not** been compared
//! against this crate; no claim is made about it either way.
//!
//! # Limits and deviations (read before feeding untrusted input)
//!
//! - Format-spec width/precision are capped at 10,000 each
//!   ([`MAX_WIDTH`]/[`MAX_PRECISION`]); larger specs are an error from
//!   [`try_tabulate`] (and make [`tabulate`] fall back to the default
//!   spec), never a huge allocation. Python accepts far larger specs.
//! - Display width is an approximation of `wcwidth`, not full Unicode
//!   width: East Asian wide/fullwidth chars count 2, common combining
//!   marks (including Devanagari vowel signs) count 0, emoji ZWJ
//!   sequences, skin-tone modifiers and regional-indicator pairs are
//!   collapsed, but other complex clusters (some Indic conjuncts,
//!   unassigned codepoints, newer emoji) can still be measured wrong.
//! - ANSI escape sequences (CSI, OSC including OSC 8 hyperlinks, and
//!   other ESC strings) are measured as zero width. They are passed
//!   through to the output unchanged.
//! - Escaping is format-specific and partial. `html` escapes cell text,
//!   `latex`/`latex_booktabs`/`latex_longtable` escape LaTeX specials,
//!   and `mediawiki` escapes `|` only. Every other markup format
//!   (`pipe`, `github`, `jira`, `orgtbl`, `textile`, `moinmoin`,
//!   `youtrack`, `asciidoc`, `rst`, `latex_raw`, `unsafehtml`, and
//!   MediaWiki link/bold/HTML syntax) emits cell text **raw**, matching
//!   upstream. Do not put untrusted text in those formats without
//!   escaping it yourself first.
//!
//! ```
//! use tabulate_exact::{tabulate, Cell, Options, TableFormat};
//!
//! let rows = vec![
//!     vec![Cell::from("Alice"), Cell::from(24), Cell::from(1.5)],
//!     vec![Cell::from("Bob"), Cell::from(19), Cell::from(123.456)],
//! ];
//! let mut opts = Options::default();
//! opts.format = TableFormat::FancyGrid;
//! opts.headers = Some(vec!["Name".into(), "Age".into(), "Score".into()]);
//! assert_eq!(
//!     tabulate(&rows, &opts),
//!     "╒════════╤═══════╤═════════╕\n\
//!      │ Name   │   Age │   Score │\n\
//!      ╞════════╪═══════╪═════════╡\n\
//!      │ Alice  │    24 │   1.5   │\n\
//!      ├────────┼───────┼─────────┤\n\
//!      │ Bob    │    19 │ 123.456 │\n\
//!      ╘════════╧═══════╧═════════╛"
//! );
//! ```

mod spec;

use std::fmt;

pub use spec::{MAX_PRECISION, MAX_WIDTH};

/// The README example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

/// One table cell. `Empty` is Python's `None` (rendered as `missingval`).
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Int(i128),
    Float(f64),
    Bool(bool),
}

impl From<&str> for Cell {
    fn from(v: &str) -> Self {
        Cell::Text(v.to_string())
    }
}
impl From<String> for Cell {
    fn from(v: String) -> Self {
        Cell::Text(v)
    }
}
impl From<bool> for Cell {
    fn from(v: bool) -> Self {
        Cell::Bool(v)
    }
}
impl From<f64> for Cell {
    fn from(v: f64) -> Self {
        Cell::Float(v)
    }
}
impl From<f32> for Cell {
    fn from(v: f32) -> Self {
        Cell::Float(v as f64)
    }
}
macro_rules! int_from {
    ($($t:ty),*) => {$(
        impl From<$t> for Cell {
            fn from(v: $t) -> Self {
                Cell::Int(v as i128)
            }
        }
    )*};
}
int_from!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, usize);
impl<T: Into<Cell>> From<Option<T>> for Cell {
    fn from(v: Option<T>) -> Self {
        match v {
            Some(v) => v.into(),
            None => Cell::Empty,
        }
    }
}

/// Column alignment. `Decimal` aligns numeric cells on the decimal point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
    Decimal,
}

impl Align {
    pub fn parse(s: &str) -> Option<Align> {
        match s {
            "left" => Some(Align::Left),
            "right" => Some(Align::Right),
            "center" => Some(Align::Center),
            "decimal" => Some(Align::Decimal),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Right => "right",
            Align::Center => "center",
            Align::Decimal => "decimal",
        }
    }
}

/// The 37 named formats, same names as Python `tabulate_formats`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFormat {
    Plain,
    Simple,
    Github,
    Grid,
    FancyGrid,
    Pipe,
    Orgtbl,
    Jira,
    Presto,
    Pretty,
    Psql,
    Rst,
    MediaWiki,
    MoinMoin,
    YouTrack,
    Html,
    UnsafeHtml,
    Latex,
    LatexRaw,
    LatexBooktabs,
    LatexLongtable,
    Textile,
    Tsv,
    Asciidoc,
    ColonGrid,
    DoubleGrid,
    DoubleOutline,
    FancyOutline,
    HeavyGrid,
    HeavyOutline,
    MixedGrid,
    MixedOutline,
    Outline,
    RoundedGrid,
    RoundedOutline,
    SimpleGrid,
    SimpleOutline,
}

impl TableFormat {
    pub fn parse(s: &str) -> Option<TableFormat> {
        use TableFormat::*;
        Some(match s {
            "plain" => Plain,
            "simple" => Simple,
            "github" => Github,
            "grid" => Grid,
            "fancy_grid" => FancyGrid,
            "pipe" => Pipe,
            "orgtbl" => Orgtbl,
            "jira" => Jira,
            "presto" => Presto,
            "pretty" => Pretty,
            "psql" => Psql,
            "rst" => Rst,
            "mediawiki" => MediaWiki,
            "moinmoin" => MoinMoin,
            "youtrack" => YouTrack,
            "html" => Html,
            "unsafehtml" => UnsafeHtml,
            "latex" => Latex,
            "latex_raw" => LatexRaw,
            "latex_booktabs" => LatexBooktabs,
            "latex_longtable" => LatexLongtable,
            "textile" => Textile,
            "tsv" => Tsv,
            "asciidoc" => Asciidoc,
            "colon_grid" => ColonGrid,
            "double_grid" => DoubleGrid,
            "double_outline" => DoubleOutline,
            "fancy_outline" => FancyOutline,
            "heavy_grid" => HeavyGrid,
            "heavy_outline" => HeavyOutline,
            "mixed_grid" => MixedGrid,
            "mixed_outline" => MixedOutline,
            "outline" => Outline,
            "rounded_grid" => RoundedGrid,
            "rounded_outline" => RoundedOutline,
            "simple_grid" => SimpleGrid,
            "simple_outline" => SimpleOutline,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use TableFormat::*;
        match self {
            Plain => "plain",
            Simple => "simple",
            Github => "github",
            Grid => "grid",
            FancyGrid => "fancy_grid",
            Pipe => "pipe",
            Orgtbl => "orgtbl",
            Jira => "jira",
            Presto => "presto",
            Pretty => "pretty",
            Psql => "psql",
            Rst => "rst",
            MediaWiki => "mediawiki",
            MoinMoin => "moinmoin",
            YouTrack => "youtrack",
            Html => "html",
            UnsafeHtml => "unsafehtml",
            Latex => "latex",
            LatexRaw => "latex_raw",
            LatexBooktabs => "latex_booktabs",
            LatexLongtable => "latex_longtable",
            Textile => "textile",
            Tsv => "tsv",
            Asciidoc => "asciidoc",
            ColonGrid => "colon_grid",
            DoubleGrid => "double_grid",
            DoubleOutline => "double_outline",
            FancyOutline => "fancy_outline",
            HeavyGrid => "heavy_grid",
            HeavyOutline => "heavy_outline",
            MixedGrid => "mixed_grid",
            MixedOutline => "mixed_outline",
            Outline => "outline",
            RoundedGrid => "rounded_grid",
            RoundedOutline => "rounded_outline",
            SimpleGrid => "simple_grid",
            SimpleOutline => "simple_outline",
        }
    }

    pub const ALL: [TableFormat; 37] = [
        TableFormat::Asciidoc,
        TableFormat::ColonGrid,
        TableFormat::DoubleGrid,
        TableFormat::DoubleOutline,
        TableFormat::FancyGrid,
        TableFormat::FancyOutline,
        TableFormat::Github,
        TableFormat::Grid,
        TableFormat::HeavyGrid,
        TableFormat::HeavyOutline,
        TableFormat::Html,
        TableFormat::Jira,
        TableFormat::Latex,
        TableFormat::LatexBooktabs,
        TableFormat::LatexLongtable,
        TableFormat::LatexRaw,
        TableFormat::MediaWiki,
        TableFormat::MixedGrid,
        TableFormat::MixedOutline,
        TableFormat::MoinMoin,
        TableFormat::Orgtbl,
        TableFormat::Outline,
        TableFormat::Pipe,
        TableFormat::Plain,
        TableFormat::Presto,
        TableFormat::Pretty,
        TableFormat::Psql,
        TableFormat::RoundedGrid,
        TableFormat::RoundedOutline,
        TableFormat::Rst,
        TableFormat::Simple,
        TableFormat::SimpleGrid,
        TableFormat::SimpleOutline,
        TableFormat::Textile,
        TableFormat::Tsv,
        TableFormat::UnsafeHtml,
        TableFormat::YouTrack,
    ];
}

/// Python `showindex`: `False`, `True`, `"always"`, `"never"`, or labels.
#[derive(Debug, Clone, PartialEq)]
pub enum ShowIndex {
    /// `showindex=False` / `"never"` (default).
    Never,
    /// `showindex=True`: index column when headers are present.
    Auto,
    /// `showindex="always"`: index column even without headers.
    Always,
    /// Explicit row labels.
    Labels(Vec<Cell>),
}

/// Python `disable_numparse`: `False`, `True`, or a list of column indexes.
/// Indexes count final columns, including a shown index column.
#[derive(Debug, Clone, PartialEq)]
pub enum NumParse {
    Enabled,
    Disabled,
    DisabledColumns(Vec<usize>),
}

/// Vertical alignment of short cells in multiline rows (`rowalign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAlign {
    Top,
    Center,
    Bottom,
}

/// A format spec applied to every column, or per column (columns past the
/// end of the list fall back to the default spec, matching Python tuples).
#[derive(Debug, Clone, PartialEq)]
pub enum FmtSpec {
    Single(String),
    PerColumn(Vec<String>),
}

impl FmtSpec {
    fn get<'a>(&'a self, col: usize, default: &'a str) -> &'a str {
        match self {
            FmtSpec::Single(s) => s,
            FmtSpec::PerColumn(v) => v.get(col).map(|s| s.as_str()).unwrap_or(default),
        }
    }
}

impl From<&str> for FmtSpec {
    fn from(v: &str) -> Self {
        FmtSpec::Single(v.to_string())
    }
}
impl From<Vec<String>> for FmtSpec {
    fn from(v: Vec<String>) -> Self {
        FmtSpec::PerColumn(v)
    }
}

/// Options mirroring Python `tabulate()` keyword arguments.
///
/// `#[non_exhaustive]`: build with `Options::default()` and set fields,
/// so new options can be added without breaking your code.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Options {
    pub format: TableFormat,
    /// `headers=[...]`. Shorter than the data: padded on the left with an
    /// empty header (Python quirk). Longer than the data: truncated.
    /// `Some(vec![])` means no headers (no phantom blank header row).
    pub headers: Option<Vec<String>>,
    /// `headers="firstrow"`: take headers from the first data row.
    pub headers_first_row: bool,
    pub showindex: ShowIndex,
    /// Default `"g"`.
    pub floatfmt: FmtSpec,
    /// Default `""`.
    pub intfmt: FmtSpec,
    /// Default `Decimal`. `None` is Python `numalign=None` (left).
    pub numalign: Option<Align>,
    /// Default `Left`. `None` is Python `stralign=None` (left).
    pub stralign: Option<Align>,
    /// Per-column alignment override; `None` entries keep the default.
    pub colalign: Vec<Option<Align>>,
    /// Rendered for `Cell::Empty`. Default `""`.
    pub missingval: String,
    pub disable_numparse: NumParse,
    /// Wrap text cells to at most this many columns (per column or single).
    pub maxcolwidths: Vec<Option<usize>>,
    /// Wrap header cells to at most this many columns.
    pub maxheadercolwidths: Vec<Option<usize>>,
    pub rowalign: RowAlign,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            format: TableFormat::Simple,
            headers: None,
            headers_first_row: false,
            showindex: ShowIndex::Never,
            floatfmt: FmtSpec::Single("g".to_string()),
            intfmt: FmtSpec::Single(String::new()),
            numalign: Some(Align::Decimal),
            stralign: Some(Align::Left),
            colalign: Vec::new(),
            missingval: String::new(),
            disable_numparse: NumParse::Enabled,
            maxcolwidths: Vec::new(),
            maxheadercolwidths: Vec::new(),
            rowalign: RowAlign::Top,
        }
    }
}

/// What went wrong. `#[non_exhaustive]` so new kinds can be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// A `floatfmt`/`intfmt` format spec is invalid, or its width or
    /// precision exceeds [`MAX_WIDTH`]/[`MAX_PRECISION`].
    InvalidFormatSpec,
}

/// Error returned by [`try_tabulate`].
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn invalid_spec(message: String) -> Error {
        Error {
            kind: ErrorKind::InvalidFormatSpec,
            message,
        }
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for Error {}

// ---------- internal rendering ----------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Str,
    Int,
    Float,
    Bool,
    Missing,
}

#[derive(Debug, Clone)]
enum Raw {
    Missing,
    Bool(bool),
    Int(i128),
    Float(f64),
    /// Parsed from text; keep original for comma-grouped ints.
    ParsedInt(i128, String, bool),
    ParsedFloat(f64),
    Str(String),
}

impl Raw {
    fn kind(&self) -> Kind {
        match self {
            Raw::Missing => Kind::Missing,
            Raw::Bool(_) => Kind::Bool,
            Raw::Int(_) | Raw::ParsedInt(..) => Kind::Int,
            Raw::Float(_) | Raw::ParsedFloat(_) => Kind::Float,
            Raw::Str(_) => Kind::Str,
        }
    }
}

#[derive(Debug, Clone)]
struct Prepared {
    text: String,
    kind: Kind,
}

/// Value of a Unicode decimal digit (category Nd) in the common blocks,
/// so numparse accepts e.g. Arabic-Indic, Devanagari and fullwidth digits
/// like Python's `float()`/`int()` do. Exotic Nd blocks not listed here
/// are treated as text (documented deviation).
fn digit_value(c: char) -> Option<u8> {
    let cp = c as u32;
    const BLOCKS: &[u32] = &[
        0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66,
        0x0CE6, 0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946,
        0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0,
        0xA9F0, 0xAA50, 0xABF0, 0xFF10, 0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0,
        0x112F0, 0x11450, 0x114D0, 0x11650, 0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50, 0x11D50,
        0x11DA0, 0x11F50, 0x16A60, 0x16AC0, 0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6,
        0x1E140, 0x1E2F0,
    ];
    BLOCKS
        .iter()
        .find(|&&base| (base..base + 10).contains(&cp))
        .map(|&base| (cp - base) as u8)
}

fn parse_number(s: &str) -> Option<Raw> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    // inf / infinity / nan, any case, optional sign (Python float()).
    let lower = t.to_ascii_lowercase();
    match lower.as_str() {
        "inf" | "+inf" | "infinity" | "+infinity" => return Some(Raw::ParsedFloat(f64::INFINITY)),
        "-inf" | "-infinity" => return Some(Raw::ParsedFloat(f64::NEG_INFINITY)),
        "nan" | "+nan" | "-nan" => return Some(Raw::ParsedFloat(f64::NAN)),
        _ => {}
    }
    // Normalise Unicode decimal digits to ASCII for validation/parsing;
    // the original text is kept for display of parsed ints.
    let normalized: String = t
        .chars()
        .map(|c| match digit_value(c) {
            Some(d) => (b'0' + d) as char,
            None => c,
        })
        .collect();
    let t_norm = normalized.as_str();
    let bytes = t_norm.as_bytes();
    let mut i = 0;
    if matches!(bytes[0], b'+' | b'-') {
        i = 1;
    }
    let rest = &t_norm[i..];
    if rest.is_empty() {
        return None;
    }
    let has_comma = rest.contains(',');
    let has_underscore = rest.contains('_');
    if has_comma && has_underscore {
        return None;
    }
    if has_underscore {
        // Python underscore rules: single underscores between digits only.
        let chars: Vec<char> = rest.chars().collect();
        for (idx, c) in chars.iter().enumerate() {
            if *c == '_'
                && (idx == 0
                    || idx + 1 == chars.len()
                    || !chars[idx - 1].is_ascii_digit()
                    || !chars[idx + 1].is_ascii_digit())
            {
                return None;
            }
        }
    }
    let rest_clean: String = rest.chars().filter(|c| *c != '_').collect();
    let rest = rest_clean.as_str();
    // Validate shape: digits/commas [. digits] [eE [+-] digits], or .digits...
    let (mantissa, exp) = match rest.find(['e', 'E']) {
        Some(p) => (&rest[..p], Some(&rest[p + 1..])),
        None => (rest, None),
    };
    if let Some(exp) = exp {
        let exp = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if exp.is_empty() || !exp.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (mantissa, None),
    };
    if let Some(frac) = frac_part {
        if !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    // Comma grouping is an integer-only form: "1,234" parses,
    // "1,234.5" and "1,234e5" are text (upstream behaviour).
    if has_comma && (frac_part.is_some() || exp.is_some()) {
        return None;
    }
    if int_part.is_empty() {
        // ".5" form
        match frac_part {
            Some(f) if !f.is_empty() => {}
            _ => return None,
        }
    } else if has_comma {
        // int part: comma groups of three
        let groups: Vec<&str> = int_part.split(',').collect();
        if groups[0].is_empty()
            || groups[0].len() > 3
            || !groups[0].bytes().all(|b| b.is_ascii_digit())
            || groups[1..]
                .iter()
                .any(|g| g.len() != 3 || !g.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
    } else if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sign = &t_norm[..i];
    let is_float = frac_part.is_some() || exp.is_some();
    if is_float {
        let cleaned: String = format!("{sign}{rest}")
            .chars()
            .filter(|c| *c != ',')
            .collect();
        cleaned.parse::<f64>().ok().map(Raw::ParsedFloat)
    } else {
        let cleaned: String = format!("{sign}{rest}")
            .chars()
            .filter(|c| *c != ',')
            .collect();
        cleaned
            .parse::<i128>()
            .ok()
            .map(|v| Raw::ParsedInt(v, t.to_string(), has_comma))
    }
}

/// Length in chars of the ANSI escape sequence starting at `chars[0]`
/// (which must be ESC), or 1 for a lone ESC. Handles CSI (`ESC [ ...`),
/// OSC (`ESC ] ...` BEL- or ST-terminated, including OSC 8 hyperlinks),
/// other string sequences (`ESC P/X/^/_ ... ST`), charset selects
/// (`ESC ( X`) and single-char escapes (`ESC c`).
fn escape_len(chars: &[char]) -> usize {
    debug_assert_eq!(chars.first(), Some(&'\x1b'));
    if chars.len() < 2 {
        return 1;
    }
    match chars[1] {
        '[' => {
            // CSI: parameter/intermediate bytes, then a final 0x40..=0x7e.
            let mut i = 2;
            while i < chars.len() {
                let c = chars[i];
                i += 1;
                if ('\x40'..='\x7e').contains(&c) {
                    break;
                }
            }
            i
        }
        ']' | 'P' | 'X' | '^' | '_' => {
            // String sequence: ends at BEL (OSC only) or ST (ESC \\).
            let mut i = 2;
            while i < chars.len() {
                if chars[1] == ']' && chars[i] == '\x07' {
                    return i + 1;
                }
                if chars[i] == '\x1b' && chars.get(i + 1) == Some(&'\\') {
                    return i + 2;
                }
                i += 1;
            }
            chars.len()
        }
        '(' | ')' | '*' | '+' | '-' | '.' | '/' => chars.len().min(3),
        _ => 2,
    }
}

/// Display width, approximating `wcwidth`: ANSI escape sequences (CSI,
/// OSC, other ESC strings) are zero-width, common combining marks are
/// zero-width, East Asian wide/fullwidth chars count double, and emoji
/// ZWJ sequences / skin-tone modifiers / regional-indicator pairs are
/// collapsed. It is not full Unicode width; complex clusters outside
/// those rules can be measured wrong (see crate docs).
pub fn display_width(s: &str) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let mut width = 0;
    let mut i = 0;
    let mut prev_zwj = false;
    let mut prev_ri = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\x1b' {
            i += escape_len(&chars[i..]);
            continue;
        }
        i += 1;
        if c == '\u{200d}' {
            prev_zwj = true;
            prev_ri = false;
            continue;
        }
        let is_ri = ('\u{1f1e6}'..='\u{1f1ff}').contains(&c);
        if prev_zwj {
            // Joined into the previous emoji: no extra width.
        } else if is_ri && prev_ri {
            // Second half of a flag pair: no extra width.
        } else {
            width += char_width(c);
        }
        prev_ri = is_ri && !prev_ri;
        prev_zwj = false;
    }
    width
}

fn char_width(c: char) -> usize {
    let cp = c as u32;
    if cp == 0 {
        return 0;
    }
    // Combining marks, vowel signs and zero-width joiners/spaces.
    // Includes Devanagari and other Indic matras/virama (approximate:
    // spacing vowel signs are counted zero, as terminals join them).
    if matches!(cp,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x0610..=0x061A
        | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC
        | 0x0900..=0x0902 | 0x093A | 0x093C | 0x093E..=0x0940 | 0x0941..=0x0948
        | 0x094D | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x0981 | 0x09BC | 0x09BE..=0x09C0 | 0x09C1..=0x09C4 | 0x09CD | 0x09E2..=0x09E3
        | 0x0A01..=0x0A02 | 0x0A3C | 0x0A3E..=0x0A40 | 0x0A41..=0x0A42
        | 0x0A47..=0x0A48 | 0x0A4B..=0x0A4D | 0x0A51 | 0x0A70..=0x0A71 | 0x0A75
        | 0x0A81..=0x0A82 | 0x0ABC | 0x0ABE..=0x0AC0 | 0x0AC1..=0x0AC5
        | 0x0AC7..=0x0AC8 | 0x0ACD | 0x0AE2..=0x0AE3
        | 0x0B01 | 0x0B3C | 0x0B3E..=0x0B40 | 0x0B41..=0x0B44 | 0x0B4D | 0x0B56
        | 0x0B62..=0x0B63 | 0x0B82 | 0x0BBE..=0x0BC0 | 0x0BCD
        | 0x0C3E..=0x0C40 | 0x0C41..=0x0C44 | 0x0C4D | 0x0C62..=0x0C63
        | 0x0C81 | 0x0CBC | 0x0CBE..=0x0CC0 | 0x0CC1..=0x0CC4 | 0x0CCD | 0x0CE2..=0x0CE3
        | 0x0D01 | 0x0D3E..=0x0D40 | 0x0D41..=0x0D44 | 0x0D4D | 0x0D62..=0x0D63
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200B..=0x200F
        | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0xFEFF
        | 0x1F3FB..=0x1F3FF)
    {
        return 0;
    }
    // East Asian wide / fullwidth ranges (approximation of wcwidth).
    if matches!(cp,
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF
        | 0xFE10..=0xFE19 | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6
        | 0x1F1E6..=0x1F1FF | 0x1F300..=0x1F64F | 0x1F900..=0x1F9FF | 0x20000..=0x3FFFD)
    {
        return 2;
    }
    1
}

fn wrap_text(text: &str, width: usize) -> String {
    if width == 0 {
        return text.to_string();
    }
    let mut out_lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        if display_width(line) <= width {
            out_lines.push(line.to_string());
            continue;
        }
        let mut cur = String::new();
        for word in line.split(' ') {
            // Hard-break words longer than the width. Every iteration
            // must consume at least one char: a single char wider than
            // `width` (e.g. a wide CJK char at width 1) is emitted on
            // its own line, exceeding the width, rather than looping.
            let mut word = word.to_string();
            while display_width(&word) > width {
                if !cur.is_empty() {
                    out_lines.push(std::mem::take(&mut cur));
                }
                let chars: Vec<char> = word.chars().collect();
                let mut taken = String::new();
                let mut w = 0;
                let mut idx = 0;
                while idx < chars.len() {
                    let c = chars[idx];
                    if c == '\x1b' {
                        // Keep escape sequences whole and zero-width.
                        let n = escape_len(&chars[idx..]);
                        taken.extend(&chars[idx..idx + n]);
                        idx += n;
                        continue;
                    }
                    let cw = char_width(c);
                    if w + cw > width && !taken.is_empty() {
                        break;
                    }
                    // Always take at least the first visible char, even
                    // if it alone is wider than `width`: progress first.
                    taken.push(c);
                    w += cw;
                    idx += 1;
                    if w >= width {
                        // Attach following zero-width marks/escapes to
                        // this chunk instead of orphaning them.
                        while idx < chars.len() {
                            let n = chars[idx];
                            if n == '\x1b' {
                                let len = escape_len(&chars[idx..]);
                                taken.extend(&chars[idx..idx + len]);
                                idx += len;
                            } else if char_width(n) == 0 {
                                taken.push(n);
                                idx += 1;
                            } else {
                                break;
                            }
                        }
                        break;
                    }
                }
                debug_assert!(idx > 0, "wrap must make progress");
                out_lines.push(taken);
                word = chars[idx..].iter().collect();
            }
            if cur.is_empty() {
                cur = word;
            } else if display_width(&cur) + 1 + display_width(&word) <= width {
                cur.push(' ');
                cur.push_str(&word);
            } else {
                out_lines.push(std::mem::take(&mut cur));
                cur = word;
            }
        }
        // A word hard-broken exactly at the end leaves `cur` empty:
        // don't add a phantom blank line for it.
        if !cur.is_empty() || out_lines.is_empty() {
            out_lines.push(cur);
        }
    }
    out_lines.join("\n")
}

fn escape_latex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\^{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

/// MediaWiki cell escape: `|` would break the table structure, so it
/// becomes the `&#124;` entity. Other wiki markup (links, bold, HTML)
/// passes through raw, matching upstream; see crate docs.
fn escape_mediawiki(s: &str) -> String {
    s.replace('|', "&#124;")
}

/// (dot position, fraction length) for decimal alignment.
/// Exponent forms without a dot act as if the dot sat after the first
/// character; plain integers / inf / nan have fraction length -1.
fn dot_frac(s: &str) -> (usize, i64) {
    let len = s.chars().count();
    if let Some(pos) = s.find('.') {
        let dot = s[..pos].chars().count();
        (dot, (len - dot - 1) as i64)
    } else if s.contains(['e', 'E']) {
        (1, len as i64 - 2)
    } else {
        (len, -1)
    }
}

struct LineDef {
    begin: &'static str,
    fill: char,
    sep: &'static str,
    end: &'static str,
}

const fn line(begin: &'static str, fill: char, sep: &'static str, end: &'static str) -> LineDef {
    LineDef {
        begin,
        fill,
        sep,
        end,
    }
}

fn render_line(def: &LineDef, widths: &[usize], pad: usize) -> String {
    let segs: Vec<String> = widths
        .iter()
        .map(|w| def.fill.to_string().repeat(w + pad * 2))
        .collect();
    format!("{}{}{}", def.begin, segs.join(def.sep), def.end)
}

/// Grid-family border definitions: (top, header_sep, row_sep, bottom, row char)
fn grid_defs(
    format: TableFormat,
) -> Option<(LineDef, LineDef, Option<LineDef>, LineDef, &'static str)> {
    use TableFormat::*;
    let d = match format {
        Grid => (
            line("+", '-', "+", "+"),
            line("+", '=', "+", "+"),
            Some(line("+", '-', "+", "+")),
            line("+", '-', "+", "+"),
            "|",
        ),
        Outline => (
            line("+", '-', "+", "+"),
            line("+", '=', "+", "+"),
            None,
            line("+", '-', "+", "+"),
            "|",
        ),
        ColonGrid => (
            line("+", '-', "+", "+"),
            line("+", '=', "+", "+"), // replaced by colon line at render
            Some(line("+", '-', "+", "+")),
            line("+", '-', "+", "+"),
            "|",
        ),
        FancyGrid => (
            line("╒", '═', "╤", "╕"),
            line("╞", '═', "╪", "╡"),
            Some(line("├", '─', "┼", "┤")),
            line("╘", '═', "╧", "╛"),
            "│",
        ),
        FancyOutline => (
            line("╒", '═', "╤", "╕"),
            line("╞", '═', "╪", "╡"),
            None,
            line("╘", '═', "╧", "╛"),
            "│",
        ),
        SimpleGrid => (
            line("┌", '─', "┬", "┐"),
            line("├", '─', "┼", "┤"),
            Some(line("├", '─', "┼", "┤")),
            line("└", '─', "┴", "┘"),
            "│",
        ),
        SimpleOutline => (
            line("┌", '─', "┬", "┐"),
            line("├", '─', "┼", "┤"),
            None,
            line("└", '─', "┴", "┘"),
            "│",
        ),
        RoundedGrid => (
            line("╭", '─', "┬", "╮"),
            line("├", '─', "┼", "┤"),
            Some(line("├", '─', "┼", "┤")),
            line("╰", '─', "┴", "╯"),
            "│",
        ),
        RoundedOutline => (
            line("╭", '─', "┬", "╮"),
            line("├", '─', "┼", "┤"),
            None,
            line("╰", '─', "┴", "╯"),
            "│",
        ),
        HeavyGrid => (
            line("┏", '━', "┳", "┓"),
            line("┣", '━', "╋", "┫"),
            Some(line("┣", '━', "╋", "┫")),
            line("┗", '━', "┻", "┛"),
            "┃",
        ),
        HeavyOutline => (
            line("┏", '━', "┳", "┓"),
            line("┣", '━', "╋", "┫"),
            None,
            line("┗", '━', "┻", "┛"),
            "┃",
        ),
        DoubleGrid => (
            line("╔", '═', "╦", "╗"),
            line("╠", '═', "╬", "╣"),
            Some(line("╠", '═', "╬", "╣")),
            line("╚", '═', "╩", "╝"),
            "║",
        ),
        DoubleOutline => (
            line("╔", '═', "╦", "╗"),
            line("╠", '═', "╬", "╣"),
            None,
            line("╚", '═', "╩", "╝"),
            "║",
        ),
        MixedGrid => (
            line("┍", '━', "┯", "┑"),
            line("┝", '━', "┿", "┥"),
            Some(line("├", '─', "┼", "┤")),
            line("┕", '━', "┷", "┙"),
            "│",
        ),
        MixedOutline => (
            line("┍", '━', "┯", "┑"),
            line("┝", '━', "┿", "┥"),
            None,
            line("┕", '━', "┷", "┙"),
            "│",
        ),
        Pretty => (
            line("+", '-', "+", "+"),
            line("+", '-', "+", "+"),
            None,
            line("+", '-', "+", "+"),
            "|",
        ),
        Psql => (
            line("+", '-', "+", "+"),
            line("|", '-', "+", "|"),
            None,
            line("+", '-', "+", "+"),
            "|",
        ),
        _ => return None,
    };
    Some(d)
}

fn splits_lines(format: TableFormat) -> bool {
    use TableFormat::*;
    !matches!(
        format,
        Html | UnsafeHtml
            | Latex
            | LatexRaw
            | LatexBooktabs
            | LatexLongtable
            | MediaWiki
            | MoinMoin
            | YouTrack
            | Textile
            | Asciidoc
            | Tsv
    )
}

struct Ctx {
    widths: Vec<usize>,
    col_align: Vec<Align>,
    cell_align: Vec<Vec<Align>>, // per data row
    header_align: Vec<Align>,
    dec: Vec<Option<(usize, i64)>>, // (max_int, max_frac) per column
    split: bool,
    rowalign: RowAlign,
}

impl Ctx {
    fn pad_line(&self, text: &str, col: usize, align: Align, numeric: bool) -> String {
        let width = self.widths[col];
        let dw = display_width(text);
        if align == Align::Decimal && numeric {
            if let Some((max_int, max_frac)) = self.dec[col] {
                let (dot, frac) = dot_frac(text);
                let left = max_int.saturating_sub(dot);
                let right = (max_frac - frac).max(0) as usize;
                let total = left + dw + right;
                let extra = width.saturating_sub(total);
                return format!("{}{}{}", " ".repeat(left + extra), text, " ".repeat(right));
            }
        }
        if dw >= width {
            return text.to_string();
        }
        let pad = width - dw;
        match align {
            Align::Left => format!("{text}{}", " ".repeat(pad)),
            Align::Right | Align::Decimal => format!("{}{text}", " ".repeat(pad)),
            Align::Center => {
                let left = pad / 2;
                format!("{}{text}{}", " ".repeat(left), " ".repeat(pad - left))
            }
        }
    }

    /// Physical lines for one logical row of prepared cells.
    fn row_lines(&self, cells: &[Prepared], aligns: &[Align]) -> Vec<Vec<String>> {
        let cell_lines: Vec<Vec<String>> = cells
            .iter()
            .map(|c| {
                if self.split {
                    c.text.split('\n').map(|s| s.to_string()).collect()
                } else {
                    vec![c.text.clone()]
                }
            })
            .collect();
        let height = cell_lines.iter().map(|l| l.len()).max().unwrap_or(1);
        let mut out = Vec::with_capacity(height);
        for r in 0..height {
            let mut row = Vec::with_capacity(cells.len());
            for (col, lines) in cell_lines.iter().enumerate() {
                let offset = match self.rowalign {
                    RowAlign::Top => 0,
                    RowAlign::Bottom => height - lines.len(),
                    RowAlign::Center => (height - lines.len()) / 2,
                };
                let numeric =
                    matches!(cells[col].kind, Kind::Int | Kind::Float) && lines.len() == 1;
                if r >= offset && r < offset + lines.len() {
                    row.push(self.pad_line(&lines[r - offset], col, aligns[col], numeric));
                } else {
                    row.push(" ".repeat(self.widths[col]));
                }
            }
            out.push(row);
        }
        out
    }

    fn header_lines(&self, headers: &[String]) -> Vec<Vec<String>> {
        let cells: Vec<Prepared> = headers
            .iter()
            .map(|h| Prepared {
                text: h.clone(),
                kind: Kind::Str,
            })
            .collect();
        self.row_lines(&cells, &self.header_align)
    }
}

fn join_row(cells: &[String], begin: &str, sep: &str, end: &str, pad: usize) -> String {
    let p = " ".repeat(pad);
    let inner: Vec<String> = cells.iter().map(|c| format!("{p}{c}{p}")).collect();
    format!("{begin}{}{end}", inner.join(sep))
}

fn style_align(align: Align) -> Option<&'static str> {
    match align {
        Align::Left => None,
        Align::Right | Align::Decimal => Some("right"),
        Align::Center => Some("center"),
    }
}

fn header_cell_text(cell: &Cell) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Text(s) => s.clone(),
        Cell::Int(v) => v.to_string(),
        Cell::Float(v) => spec::format_float(*v, "g").unwrap_or_default(),
        Cell::Bool(b) => if *b { "True" } else { "False" }.to_string(),
    }
}

/// Format rows into a table string. Invalid format specs fall back to the
/// default spec (`"g"` / `""`); use [`try_tabulate`] to surface errors.
pub fn tabulate(rows: &[Vec<Cell>], opts: &Options) -> String {
    match try_tabulate(rows, opts) {
        Ok(s) => s,
        Err(_) => {
            let mut fallback = opts.clone();
            fallback.floatfmt = FmtSpec::Single("g".to_string());
            fallback.intfmt = FmtSpec::Single(String::new());
            try_tabulate(rows, &fallback).unwrap_or_default()
        }
    }
}

/// Like [`tabulate`], but returns an error for invalid `floatfmt`/`intfmt`
/// specs (Python raises `ValueError` for those), including specs whose
/// width/precision exceed [`MAX_WIDTH`]/[`MAX_PRECISION`].
pub fn try_tabulate(rows: &[Vec<Cell>], opts: &Options) -> Result<String, Error> {
    let mut data: Vec<Vec<Cell>> = rows.to_vec();
    // An empty header list means no headers, not a phantom blank row.
    let mut headers: Option<Vec<String>> = opts.headers.clone().filter(|h| !h.is_empty());
    if opts.headers_first_row && !data.is_empty() {
        let first = data.remove(0);
        headers = Some(first.iter().map(header_cell_text).collect())
            .filter(|h: &Vec<String>| !h.is_empty());
    }
    if data.is_empty() && headers.is_none() {
        return Ok(String::new());
    }
    let max_row_len = data.iter().map(|r| r.len()).max().unwrap_or(0);
    let ncols = if max_row_len == 0 {
        headers.as_ref().map(|h| h.len()).unwrap_or(0)
    } else {
        max_row_len
    };
    if ncols == 0 {
        return Ok(String::new());
    }
    if let Some(h) = &mut headers {
        if h.len() > ncols {
            h.truncate(ncols);
        } else if h.len() < ncols {
            // Python aligns short headers to the right columns.
            let mut padded = vec![String::new(); ncols - h.len()];
            padded.append(h);
            *h = padded;
        }
    }
    for row in &mut data {
        row.resize(ncols, Cell::Empty);
    }

    // showindex
    let show_index = match &opts.showindex {
        ShowIndex::Never => false,
        ShowIndex::Auto => headers.is_some(),
        ShowIndex::Always | ShowIndex::Labels(_) => true,
    };
    if show_index {
        if let Some(h) = &mut headers {
            h.insert(0, String::new());
        }
        for (i, row) in data.iter_mut().enumerate() {
            let label = match &opts.showindex {
                ShowIndex::Labels(labels) => labels.get(i).cloned().unwrap_or(Cell::Empty),
                _ => Cell::Int(i as i128),
            };
            row.insert(0, label);
        }
    }
    let ncols = if show_index { ncols + 1 } else { ncols };

    let numparse_enabled = |col: usize| match &opts.disable_numparse {
        NumParse::Enabled => true,
        NumParse::Disabled => false,
        NumParse::DisabledColumns(cols) => !cols.contains(&col),
    };

    // Classify cells.
    let raw: Vec<Vec<Raw>> = data
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(col, cell)| match cell {
                    Cell::Empty => Raw::Missing,
                    Cell::Bool(b) => Raw::Bool(*b),
                    Cell::Int(v) => Raw::Int(*v),
                    Cell::Float(v) => Raw::Float(*v),
                    Cell::Text(s) => {
                        if numparse_enabled(col) {
                            parse_number(s).unwrap_or_else(|| Raw::Str(s.trim().to_string()))
                        } else {
                            Raw::Str(s.trim().to_string())
                        }
                    }
                })
                .collect()
        })
        .collect();

    // Column kinds: any Str makes the column Str; else Float beats Int.
    // Bool/Missing don't decide.
    let mut col_kind = vec![Kind::Str; ncols];
    for col in 0..ncols {
        let mut kind = Kind::Str;
        let mut seen_numeric = false;
        for row in &raw {
            match row[col].kind() {
                Kind::Str => {
                    kind = Kind::Str;
                    seen_numeric = false;
                    break;
                }
                Kind::Float => {
                    kind = Kind::Float;
                    seen_numeric = true;
                }
                Kind::Int => {
                    if kind != Kind::Float {
                        kind = Kind::Int;
                    }
                    seen_numeric = true;
                }
                _ => {}
            }
        }
        if !seen_numeric && kind != Kind::Str {
            kind = Kind::Str;
        }
        col_kind[col] = kind;
    }

    // Format cell text.
    let latex_escape = matches!(
        opts.format,
        TableFormat::Latex | TableFormat::LatexBooktabs | TableFormat::LatexLongtable
    );
    let mut prepared: Vec<Vec<Prepared>> = Vec::with_capacity(raw.len());
    for row in &raw {
        let mut prow = Vec::with_capacity(ncols);
        for (col, cell) in row.iter().enumerate() {
            let float_spec = opts.floatfmt.get(col, "g");
            let int_spec = opts.intfmt.get(col, "");
            let text = match cell {
                Raw::Missing => opts.missingval.clone(),
                Raw::Bool(b) => if *b { "True" } else { "False" }.to_string(),
                Raw::Int(v) => {
                    if col_kind[col] == Kind::Float {
                        spec::format_float(*v as f64, float_spec).map_err(Error::invalid_spec)?
                    } else {
                        spec::format_int(*v, int_spec).map_err(Error::invalid_spec)?
                    }
                }
                Raw::ParsedInt(v, original, _comma) => {
                    if col_kind[col] == Kind::Float {
                        spec::format_float(*v as f64, float_spec).map_err(Error::invalid_spec)?
                    } else if int_spec.is_empty() {
                        original.clone()
                    } else {
                        spec::format_int(*v, int_spec).map_err(Error::invalid_spec)?
                    }
                }
                Raw::Float(v) | Raw::ParsedFloat(v) => {
                    spec::format_float(*v, float_spec).map_err(Error::invalid_spec)?
                }
                Raw::Str(s) => s.clone(),
            };
            let text = match opts.maxcolwidths.get(col).copied().flatten() {
                Some(w) if cell.kind() == Kind::Str => wrap_text(&text, w),
                _ => text,
            };
            let text = if latex_escape {
                escape_latex(&text)
            } else if opts.format == TableFormat::MediaWiki {
                escape_mediawiki(&text)
            } else {
                text
            };
            prow.push(Prepared {
                text,
                kind: cell.kind(),
            });
        }
        prepared.push(prow);
    }

    // Headers: wrap, escape.
    let headers: Option<Vec<String>> = headers.map(|hs| {
        hs.iter()
            .enumerate()
            .map(|(col, h)| {
                let h = match opts.maxheadercolwidths.get(col).copied().flatten() {
                    Some(w) => wrap_text(h, w),
                    None => h.clone(),
                };
                if latex_escape {
                    escape_latex(&h)
                } else if opts.format == TableFormat::MediaWiki {
                    escape_mediawiki(&h)
                } else {
                    h
                }
            })
            .collect()
    });

    // Alignment resolution.
    let numalign = opts.numalign.unwrap_or(Align::Left);
    let stralign = opts.stralign.unwrap_or(Align::Left);
    let mut col_align = vec![Align::Left; ncols];
    let mut header_align = vec![Align::Left; ncols];
    for col in 0..ncols {
        let default = if matches!(col_kind[col], Kind::Int | Kind::Float) {
            numalign
        } else {
            stralign
        };
        let resolved = match opts.colalign.get(col).copied().flatten() {
            Some(a) => a,
            None => match opts.format {
                TableFormat::Pretty => Align::Center,
                TableFormat::ColonGrid => Align::Left,
                _ => default,
            },
        };
        col_align[col] = resolved;
        header_align[col] = resolved;
    }
    let cell_align: Vec<Vec<Align>> = prepared
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(col, cell)| {
                    if opts.format == TableFormat::ColonGrid {
                        return Align::Left;
                    }
                    if cell.kind == Kind::Bool
                        && opts.colalign.get(col).copied().flatten().is_none()
                    {
                        return stralign;
                    }
                    col_align[col]
                })
                .collect()
        })
        .collect();

    // Widths.
    let split = splits_lines(opts.format);
    let text_width = |text: &str| -> usize {
        if split {
            text.split('\n').map(display_width).max().unwrap_or(0)
        } else {
            display_width(text)
        }
    };
    let mut widths = vec![0usize; ncols];
    for row in &prepared {
        for (col, cell) in row.iter().enumerate() {
            widths[col] = widths[col].max(text_width(&cell.text));
        }
    }
    if let Some(hs) = &headers {
        for (col, h) in hs.iter().enumerate() {
            // Python reserves header length + 2 (pretty: + 0).
            let bonus = if opts.format == TableFormat::Pretty {
                0
            } else {
                2
            };
            widths[col] = widths[col].max(text_width(h) + bonus);
        }
    }
    // Decimal expansion.
    let mut dec: Vec<Option<(usize, i64)>> = vec![None; ncols];
    for col in 0..ncols {
        if col_align[col] != Align::Decimal {
            continue;
        }
        let mut max_int: Option<usize> = None;
        let mut max_frac: i64 = -1;
        for row in &prepared {
            let cell = &row[col];
            if matches!(cell.kind, Kind::Int | Kind::Float) && !cell.text.contains('\n') {
                let (dot, frac) = dot_frac(&cell.text);
                max_int = Some(max_int.map_or(dot, |m: usize| m.max(dot)));
                max_frac = max_frac.max(frac);
            }
        }
        if let Some(max_int) = max_int {
            let dec_width = if max_frac >= 0 {
                max_int + 1 + max_frac as usize
            } else {
                max_int
            };
            widths[col] = widths[col].max(dec_width);
            dec[col] = Some((max_int, max_frac));
        }
    }

    let ctx = Ctx {
        widths,
        col_align,
        cell_align,
        header_align,
        dec,
        split,
        rowalign: opts.rowalign,
    };

    Ok(render(opts, &ctx, &headers, &prepared))
}

/// `headers="keys"` equivalent: union of keys in first-appearance order.
pub fn tabulate_maps(rows: &[Vec<(String, Cell)>], opts: &Options) -> String {
    let mut keys: Vec<String> = Vec::new();
    for row in rows {
        for (k, _) in row {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
    }
    let data: Vec<Vec<Cell>> = rows
        .iter()
        .map(|row| {
            keys.iter()
                .map(|k| {
                    row.iter()
                        .find(|(rk, _)| rk == k)
                        .map(|(_, v)| v.clone())
                        .unwrap_or(Cell::Empty)
                })
                .collect()
        })
        .collect();
    let mut opts = opts.clone();
    if opts.headers.is_none() && !opts.headers_first_row {
        opts.headers = Some(keys);
    }
    tabulate(&data, &opts)
}

/// Convenience for all-text tables.
pub fn tabulate_strs(rows: &[Vec<&str>], opts: &Options) -> String {
    let data: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| r.iter().map(|s| Cell::from(*s)).collect())
        .collect();
    tabulate(&data, opts)
}

fn render(
    opts: &Options,
    ctx: &Ctx,
    headers: &Option<Vec<String>>,
    prepared: &[Vec<Prepared>],
) -> String {
    use TableFormat::*;
    let format = opts.format;
    let widths = &ctx.widths;
    let header_rows: Vec<Vec<String>> = match headers {
        Some(hs) => ctx.header_lines(hs),
        None => Vec::new(),
    };
    let data_rows: Vec<Vec<Vec<String>>> = prepared
        .iter()
        .enumerate()
        .map(|(i, row)| ctx.row_lines(row, &ctx.cell_align[i]))
        .collect();
    let mut lines: Vec<String> = Vec::new();

    // Grid family (incl. pretty / psql / colon_grid).
    if let Some((top, header_sep, row_sep, bottom, border)) = grid_defs(format) {
        lines.push(render_line(&top, widths, 1));
        if headers.is_some() {
            for row in &header_rows {
                lines.push(join_row(row, border, border, border, 1));
            }
            if format == ColonGrid {
                lines.push(colon_sep_line(opts, widths));
            } else {
                lines.push(render_line(&header_sep, widths, 1));
            }
        }
        for (i, row) in data_rows.iter().enumerate() {
            if i > 0 {
                if let Some(sep) = &row_sep {
                    lines.push(render_line(sep, widths, 1));
                }
            }
            for phys in row {
                lines.push(join_row(phys, border, border, border, 1));
            }
        }
        lines.push(render_line(&bottom, widths, 1));
        return lines.join("\n");
    }

    match format {
        Plain | Simple | Rst => {
            let dash_line = |widths: &[usize]| -> String {
                widths
                    .iter()
                    .map(|w| "-".repeat(*w))
                    .collect::<Vec<_>>()
                    .join("  ")
            };
            let eq_line = |widths: &[usize]| -> String {
                widths
                    .iter()
                    .map(|w| "=".repeat(*w))
                    .collect::<Vec<_>>()
                    .join("  ")
            };
            match format {
                Rst => lines.push(eq_line(widths)),
                Simple if headers.is_none() => lines.push(dash_line(widths)),
                _ => {}
            }
            for row in &header_rows {
                lines.push(join_row(row, "", "  ", "", 0).trim_end().to_string());
            }
            if headers.is_some() {
                match format {
                    Simple => lines.push(dash_line(widths)),
                    Rst => lines.push(eq_line(widths)),
                    _ => {}
                }
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "", "  ", "", 0).trim_end().to_string());
                }
            }
            match format {
                Rst => lines.push(eq_line(widths)),
                Simple if headers.is_none() => lines.push(dash_line(widths)),
                _ => {}
            }
            lines.join("\n")
        }
        Tsv => {
            for row in &header_rows {
                lines.push(join_row(row, "", "\t", "", 0).trim_end().to_string());
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "", "\t", "", 0).trim_end().to_string());
                }
            }
            lines.join("\n")
        }
        Presto => {
            for row in &header_rows {
                lines.push(join_row(row, "", "|", "", 1).trim_end().to_string());
            }
            if headers.is_some() {
                let segs: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
                lines.push(segs.join("+"));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "", "|", "", 1).trim_end().to_string());
                }
            }
            lines.join("\n")
        }
        Orgtbl => {
            for row in &header_rows {
                lines.push(join_row(row, "|", "|", "|", 1));
            }
            if headers.is_some() {
                let segs: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
                lines.push(format!("|{}|", segs.join("+")));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "|", "|", "|", 1));
                }
            }
            lines.join("\n")
        }
        Pipe | Github => {
            let sep_line = if format == Pipe {
                let segs: Vec<String> = widths
                    .iter()
                    .enumerate()
                    .map(|(col, w)| match ctx.col_align[col] {
                        Align::Left => format!(":{}", "-".repeat(w + 1)),
                        Align::Right | Align::Decimal => {
                            format!("{}:", "-".repeat(w + 1))
                        }
                        Align::Center => format!(":{}:", "-".repeat(*w)),
                    })
                    .collect();
                format!("|{}|", segs.join("|"))
            } else {
                let segs: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
                format!("|{}|", segs.join("|"))
            };
            for row in &header_rows {
                lines.push(join_row(row, "|", "|", "|", 1));
            }
            lines.push(sep_line);
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "|", "|", "|", 1));
                }
            }
            lines.join("\n")
        }
        Jira => {
            for row in &header_rows {
                lines.push(join_row(row, "||", "||", "||", 1));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "|", "|", "|", 1));
                }
            }
            lines.join("\n")
        }
        YouTrack => {
            for row in &header_rows {
                lines.push(join_row(row, "||", "||", "||", 2));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "|", "|", "|", 2));
                }
            }
            lines.join("\n")
        }
        Textile => {
            // Upstream textile pads the first column one extra space
            // (leading in the header, trailing in data rows).
            for row in &header_rows {
                let cells: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(col, c)| {
                        if col == 0 {
                            format!("|_.  {c} ")
                        } else {
                            format!("|_. {c} ")
                        }
                    })
                    .collect();
                lines.push(format!("{}|", cells.concat()));
            }
            for (i, row) in data_rows.iter().enumerate() {
                for phys in row {
                    let cells: Vec<String> = phys
                        .iter()
                        .enumerate()
                        .map(|(col, c)| {
                            let marker = match ctx.cell_align[i][col] {
                                Align::Left => "<",
                                Align::Right | Align::Decimal => ">",
                                Align::Center => "=",
                            };
                            if col == 0 {
                                format!("|{marker}. {c}  ")
                            } else {
                                format!("|{marker}. {c} ")
                            }
                        })
                        .collect();
                    lines.push(format!("{}|", cells.concat()));
                }
            }
            lines.join("\n")
        }
        MoinMoin => {
            let style = |col: usize| -> String {
                match style_align(ctx.col_align[col]) {
                    Some(a) => format!("<style=\"text-align: {a};\">"),
                    None => String::new(),
                }
            };
            for row in &header_rows {
                let cells: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(col, c)| format!("||{} ''' {c} ''' ", style(col)))
                    .collect();
                lines.push(format!("{}||", cells.concat()));
            }
            for row in &data_rows {
                for phys in row {
                    let cells: Vec<String> = phys
                        .iter()
                        .enumerate()
                        .map(|(col, c)| format!("||{}  {c}  ", style(col)))
                        .collect();
                    lines.push(format!("{}||", cells.concat()));
                }
            }
            lines.join("\n")
        }
        Asciidoc => {
            let cols: Vec<String> = widths
                .iter()
                .enumerate()
                .map(|(col, w)| {
                    let a = match ctx.col_align[col] {
                        Align::Left => "<",
                        Align::Right | Align::Decimal => ">",
                        Align::Center => "^",
                    };
                    format!("{a}{}", w + 2)
                })
                .collect();
            if headers.is_some() {
                lines.push(format!("[cols=\"{}\",options=\"header\"]", cols.join(",")));
            } else {
                lines.push(format!("[cols=\"{}\"]", cols.join(",")));
            }
            lines.push("|====".to_string());
            for row in &header_rows {
                lines.push(join_row(row, "|", "|", "", 1));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(join_row(phys, "|", "|", "", 1));
                }
            }
            lines.push("|====".to_string());
            lines.join("\n")
        }
        MediaWiki => {
            lines.push("{| class=\"wikitable\" style=\"text-align: left;\"".to_string());
            lines.push("|+ <!-- caption -->".to_string());
            // MediaWiki first-cell style placement differs: `! style=...| x`
            // and `| style=...| x`. Rebuild those rows explicitly.
            let mw_row_fixed = |cells: &[String], header: bool| -> String {
                let mut out = String::new();
                for (col, c) in cells.iter().enumerate() {
                    let last = col + 1 == cells.len();
                    let content = if last { c.trim_end() } else { c.as_str() };
                    let style = style_align(ctx.col_align[col]);
                    if col == 0 {
                        let marker = if header { "!" } else { "|" };
                        match style {
                            Some(a) => out.push_str(&format!(
                                "{marker} style=\"text-align: {a};\"| {content}"
                            )),
                            None => out.push_str(&format!("{marker} {content}")),
                        }
                    } else {
                        let sep = if header { "!!" } else { "||" };
                        match style {
                            Some(a) => out
                                .push_str(&format!(" {sep} style=\"text-align: {a};\"| {content}")),
                            None => out.push_str(&format!(" {sep} {content}")),
                        }
                    }
                }
                out
            };
            for row in &header_rows {
                lines.push("|-".to_string());
                lines.push(mw_row_fixed(row, true));
            }
            for row in &data_rows {
                for phys in row {
                    lines.push("|-".to_string());
                    lines.push(mw_row_fixed(phys, false));
                }
            }
            lines.push("|}".to_string());
            lines.join("\n")
        }
        Html | UnsafeHtml => {
            let escape = format == Html;
            let cell_html = |tag: &str, col: usize, content: &str| -> String {
                let content = if escape {
                    escape_html(content)
                } else {
                    content.to_string()
                };
                match style_align(ctx.col_align[col]) {
                    Some(a) => {
                        format!("<{tag} style=\"text-align: {a};\">{content}</{tag}>")
                    }
                    None => format!("<{tag}>{content}</{tag}>"),
                }
            };
            lines.push("<table>".to_string());
            if headers.is_some() {
                lines.push("<thead>".to_string());
                for row in &header_rows {
                    let cells: Vec<String> = row
                        .iter()
                        .enumerate()
                        .map(|(col, c)| cell_html("th", col, c))
                        .collect();
                    lines.push(format!("<tr>{}</tr>", cells.concat()));
                }
                lines.push("</thead>".to_string());
            }
            lines.push("<tbody>".to_string());
            for row in &data_rows {
                for phys in row {
                    let cells: Vec<String> = phys
                        .iter()
                        .enumerate()
                        .map(|(col, c)| cell_html("td", col, c))
                        .collect();
                    lines.push(format!("<tr>{}</tr>", cells.concat()));
                }
            }
            lines.push("</tbody>".to_string());
            lines.push("</table>".to_string());
            lines.join("\n")
        }
        Latex | LatexRaw | LatexBooktabs | LatexLongtable => {
            let align_spec: String = ctx
                .col_align
                .iter()
                .map(|a| match a {
                    Align::Left => 'l',
                    Align::Right | Align::Decimal => 'r',
                    Align::Center => 'c',
                })
                .collect();
            let env = if format == LatexLongtable {
                "longtable"
            } else {
                "tabular"
            };
            let (top_rule, mid_rule, bottom_rule) = if format == LatexBooktabs {
                ("\\toprule", "\\midrule", "\\bottomrule")
            } else {
                ("\\hline", "\\hline", "\\hline")
            };
            lines.push(format!("\\begin{{{env}}}{{{align_spec}}}"));
            lines.push(top_rule.to_string());
            for row in &header_rows {
                lines.push(format!(" {} \\\\", row.join(" & ")));
            }
            if headers.is_some() {
                lines.push(mid_rule.to_string());
                if format == LatexLongtable {
                    lines.push("\\endhead".to_string());
                }
            }
            for row in &data_rows {
                for phys in row {
                    lines.push(format!(" {} \\\\", phys.join(" & ")));
                }
            }
            lines.push(bottom_rule.to_string());
            lines.push(format!("\\end{{{env}}}"));
            lines.join("\n")
        }
        _ => String::new(),
    }
}

fn colon_sep_line(opts: &Options, widths: &[usize]) -> String {
    let segs: Vec<String> = widths
        .iter()
        .enumerate()
        .map(|(col, w)| {
            // Separator encodes colalign (default left); cells stay left.
            match opts.colalign.get(col).copied().flatten() {
                Some(Align::Right) | Some(Align::Decimal) => {
                    format!("{}:", "=".repeat(w + 1))
                }
                Some(Align::Center) => format!(":{}:", "=".repeat(*w)),
                _ => format!(":{}", "=".repeat(w + 1)),
            }
        })
        .collect();
    format!("+{}+", segs.join("+"))
}
